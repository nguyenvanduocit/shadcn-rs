//! The reactive graph: a thread-local arena of nodes and links, and the
//! alien-signals algorithm over it as Vue 3.6 adopted it
//! (`references/alien-signals/src/system.ts`, `index.ts`;
//! `references/vue-minor/packages/reactivity/src/system.ts`). ADR-0012.
//!
//! Every node and link lives in one `RefCell<Runtime>`; no borrow of it is
//! held while user code runs (a computed's getter, an effect, a cleanup, a
//! value's `Drop`). The algorithms that touch only the graph (`link`,
//! `unlink`, `propagate`, `shallow_propagate`) run inside one borrow;
//! `check_dirty`, which recomputes computeds on its way, borrows per step.
//! Propagation and the dirty check are loops over an explicit stack kept in
//! the runtime, so they allocate nothing once it has grown and never recurse.

use std::any::Any;
use std::cell::RefCell;
use std::marker::PhantomData;
use std::panic::Location;
use std::rc::Rc;

use super::trace::{ReactiveTrace, SignalRef};

/// No node or link.
pub(crate) const NONE: usize = usize::MAX;

/// The bit of a node's index that puts it in a cold frame's own region
/// (`Runtime::fork_nodes`); [`NONE`] is in no region's range.
const FORK_NODE: usize = 1 << (usize::BITS - 2);

/// The bit of a link's index that puts it in a cold frame's own region
/// (`Runtime::fork_links`), as [`FORK_NODE`] does for nodes: the live
/// links, their free list and their numbering are never changed by a
/// frame, only written in place under its log. Debug only, as forks are
/// until F2 (ADR-0028).
#[cfg(debug_assertions)]
const FORK_LINK: usize = 1 << (usize::BITS - 2);

/// alien-signals' `ReactiveFlags`, plus `HAS_CHILD`, which marks an owner
/// (effect, computed, scope) whose deps include a child effect or scope,
/// and `FAILED`, which marks a computed whose last run panicked: its cached
/// value is not its value. It computes on its next read or check, and a
/// clean run then is a change for every reader that followed it (Vue 3.6's
/// `FAILED`; [`recovered`]). Unlike `DIRTY` it does not stop a
/// propagation: what read the computed must still hear the writes that
/// reach it.
pub(crate) mod flag {
    pub(crate) const NONE: u8 = 0;
    pub(crate) const MUTABLE: u8 = 1;
    pub(crate) const WATCHING: u8 = 2;
    pub(crate) const RECURSED_CHECK: u8 = 4;
    pub(crate) const RECURSED: u8 = 8;
    pub(crate) const DIRTY: u8 = 16;
    pub(crate) const PENDING: u8 = 32;
    pub(crate) const HAS_CHILD: u8 = 64;
    pub(crate) const FAILED: u8 = 128;
}

/// What the engine keeps of a node beside alien-signals' flags, in a byte
/// of its own: `set_flags` and every run write the flag byte whole, so a
/// state that must outlive a run cannot live there (D037).
pub(crate) mod state {
    #[cfg(debug_assertions)]
    pub(crate) const CAPTURED: u8 = 128;
    /// Frozen (ADR-0026, "Leaving"): it runs nothing, reads nothing, and is
    /// woken by nothing until thawed.
    pub(crate) const FROZEN: u8 = 1;
    /// Owned under a control node's scope (inherited at creation): while a
    /// structure commit is pending its runs are parked until the commit
    /// is whole, so it never sees state its branch is leaving for.
    pub(crate) const CONTROLLED: u8 = 2;
    /// A control node's source tracker: notified, a structure commit is
    /// pending.
    pub(crate) const STRUCTURE: u8 = 4;
    /// Where a freeze started: a thaw of what owns it leaves it frozen.
    pub(crate) const FREEZE_ROOT: u8 = 8;
    /// On a control node's scope: its source changed and its structure
    /// commit has not run yet (K4d r1, A). What it holds waits for that
    /// commit alone, never for another node's or another root's.
    pub(crate) const PENDING: u8 = 16;
    /// In the runtime's held list (ADR-0036): once, however often it falls
    /// due while held.
    pub(crate) const HELD: u8 = 32;
    /// On a pending control node's scope: its source was written again
    /// (during its commit): the commit's end leaves it pending.
    pub(crate) const AGAIN: u8 = 64;
}

/// How many times one effect may run in one flush before it is taken for a
/// cycle and stopped (Vue's `RECURSION_LIMIT`).
const RECURSION_LIMIT: u32 = 100;

/// A node's slot and the generation it had when the handle was made: a slot
/// reused for another node has a new generation, so a stale handle is told
/// apart from a live one.
///
/// It names a node of this thread's arena, so it is neither `Send` nor
/// `Sync`, nor is any handle holding it (`Signal`, `Computed`, `Effect`,
/// `Scope`): moved to another thread, its slot and generation would name
/// that thread's node, a fork's dead handle aliasing a live one there
/// (Codex 1, F1 review 7), as a `SlabId` would ([`crate::engine::SlabId`]).
/// The type says it, so no access pays a thread check (compile-fail tests
/// on [`super::Signal`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) struct NodeId {
    // (Slots with `FORK_NODE` set are a cold frame's region.)
    pub(crate) index: usize,
    pub(crate) generation: u32,
    thread: PhantomData<*const ()>,
}

/// A node's identity as plain data, for what crosses threads (the render
/// thread carries the instance that made a node, to route input back to
/// it): its slot and generation, and the thread whose arena they are in.
/// It is turned back into a node only on that thread ([`Self::node`]), so
/// on another it names nothing rather than that thread's node of the same
/// slot (Codex 1, F1 review 7). The arena is named by its thread's serial
/// ([`crate::engine::arena`]: an id, never handed out twice in a process),
/// read from the thread's own slots, with no `thread::current()` handle
/// cloned per call (Opus nit 6, F1 review 8).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) struct OwnerId {
    index: usize,
    generation: u32,
    arena: u64,
}

crate::engine::parts_whole!(OwnerId);

impl OwnerId {
    /// The node it names, on the thread whose arena it is in; else none.
    pub(crate) fn node(self) -> Option<NodeId> {
        (self.arena == crate::engine::arena()).then(|| NodeId::new(self.index, self.generation))
    }

    /// The site its node was made at, while it lives (a timer's cause,
    /// ADR-0051 §3.2); the root once it is gone.
    pub(crate) fn site(self) -> crate::profile::site::Site {
        live_owner(Some(self))
            .and_then(|o| try_with(|rt| rt.live(o).map(|n| n.site)).flatten())
            .unwrap_or_default()
    }
}

impl NodeId {
    pub(crate) const fn new(index: usize, generation: u32) -> Self {
        Self {
            index,
            generation,
            thread: PhantomData,
        }
    }

    /// Its identity as plain data that may cross threads.
    pub(crate) fn owner_id(self) -> OwnerId {
        OwnerId {
            index: self.index,
            generation: self.generation,
            arena: crate::engine::arena(),
        }
    }

    /// One number for the devtools: the generation above the slot.
    pub(crate) fn as_u64(self) -> u64 {
        let index = u64::try_from(self.index).unwrap_or(u64::MAX) & 0xFFFF_FFFF;
        u64::from(self.generation).wrapping_shl(32) | index
    }

    /// Whether a fork made it (its generation is the forks' space, its
    /// slot in the forks' region, `FORK_NODE`). Tests.
    #[cfg(test)]
    pub(crate) fn made_in_fork(self) -> bool {
        self.generation & crate::engine::FORK_GENERATION != 0
    }
}

impl super::RenderNode {
    pub(crate) fn field_cause(self) -> crate::profile::Cause {
        try_with(|rt| rt.live(self.0).map(|n| n.cause))
            .flatten()
            .unwrap_or_default()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    Signal,
    Computed,
    Effect,
    Scope,
    /// A component's render (ADR-0013): notified like an effect, but a
    /// change only marks it (its `run`), and the tracked run happens when the
    /// frame resolves the instance.
    Render,
}

/// A computed's recomputation: runs the getter, stores the value, says
/// whether it changed.
pub(crate) type Update = Rc<dyn Fn() -> bool>;
/// An effect's body.
pub(crate) type Run = Rc<dyn Fn()>;
/// A signal's check, made for its type by the first `set`: whether its value
/// differs from the one it had before it was written, forgetting that one.
pub(crate) type Check = fn(&dyn Any) -> bool;
type Cleanup = Box<dyn FnOnce()>;

pub(crate) struct Node {
    pub(crate) generation: u32,
    pub(crate) alive: bool,
    pub(crate) kind: Kind,
    pub(crate) flags: u8,
    /// Bits of [`state`]: what no run of it overwrites.
    pub(crate) state: u8,
    pub(crate) deps: usize,
    pub(crate) deps_tail: usize,
    pub(crate) subs: usize,
    pub(crate) subs_tail: usize,
    /// A signal's or computed's value, as `Rc<RefCell<T>>`.
    pub(crate) value: Option<Rc<dyn Any>>,
    pub(crate) update: Option<Update>,
    pub(crate) check: Option<Check>,
    pub(crate) run: Option<Run>,
    /// What `on_cleanup` registered during the last run (effect) or the
    /// scope's life (scope).
    pub(crate) cleanups: Vec<Cleanup>,
    /// Signals, computeds and collections made while this node ran or was the
    /// owner; disposed with it, and before an effect or computed runs again.
    pub(crate) owned: Vec<NodeId>,
    pub(crate) created_at: &'static Location<'static>,
    pub(crate) label: Option<&'static str>,
    /// Where it was made (ADR-0051 §3.1): the site its runs are charged to.
    site: crate::profile::site::Site,
    /// A signal's own cause (`Signal(its name)`, §3.2); a reader's, the
    /// cause of the first mark since it last ran (first mark wins).
    cause: crate::profile::Cause,
    flush_epoch: u32,
    flush_runs: u32,
    /// The frame ([`Runtime::frame`]) its last tracked read was in, and the
    /// phases that read it in that frame (bits of [`Phase`]): the late-write
    /// check (ADR-0013).
    read_frame: u32,
    read_phases: u8,
    /// An effect that runs again when a run of it changed what it read (a
    /// watch, whose callback may write its source; Vue's `ALLOW_RECURSE`),
    /// at most up to the recursion limit.
    follows_own_writes: bool,
    /// The render ([`Runtime::rendering`]) it was made in, `0` for none: a
    /// render may write what it made itself, and nothing else.
    born_in: u64,
}

impl Node {
    fn new(kind: Kind, flags: u8, created_at: &'static Location<'static>) -> Self {
        Self {
            generation: 0,
            alive: true,
            kind,
            flags,
            state: 0,
            deps: NONE,
            deps_tail: NONE,
            subs: NONE,
            subs_tail: NONE,
            value: None,
            update: None,
            check: None,
            run: None,
            cleanups: Vec::new(),
            owned: Vec::new(),
            created_at,
            label: None,
            site: crate::profile::site::Site::ROOT,
            cause: crate::profile::Cause::UNKNOWN,
            flush_epoch: 0,
            flush_runs: 0,
            read_frame: 0,
            read_phases: 0,
            follows_own_writes: false,
            born_in: 0,
        }
    }

    /// Whether a cold frame's version of a node, replaced at the switch,
    /// holds nothing whose drop is user code (ADR-0034, S1): no cleanup,
    /// and, if the frame owned its value (`owned`: it gave the node one of
    /// its own, or made it), no value or closure; one it only read holds
    /// handles shared with the live node put back.
    #[cfg(debug_assertions)]
    fn is_shell(&self, owned: bool) -> bool {
        self.cleanups.is_empty() && (!owned || (self.value.is_none() && self.update.is_none() && self.run.is_none()))
    }

    /// This node as a cold frame writes it, the live one kept in the undo
    /// log ([`ColdLog`]): the same, its value shared (never written in
    /// place: [`cold_owns`]); no cleanup of the live one's (the frame runs
    /// none, and the live ones go back with the node).
    #[cfg(debug_assertions)]
    fn cold_copy(&self) -> Self {
        Self {
            generation: self.generation,
            alive: self.alive,
            kind: self.kind,
            flags: self.flags,
            state: self.state,
            deps: self.deps,
            deps_tail: self.deps_tail,
            subs: self.subs,
            subs_tail: self.subs_tail,
            value: self.value.clone(),
            update: self.update.clone(),
            check: self.check,
            run: self.run.clone(),
            cleanups: Vec::new(),
            owned: self.owned.clone(),
            created_at: self.created_at,
            label: self.label,
            site: self.site,
            cause: self.cause,
            flush_epoch: self.flush_epoch,
            flush_runs: self.flush_runs,
            read_frame: self.read_frame,
            read_phases: self.read_phases,
            follows_own_writes: self.follows_own_writes,
            born_in: self.born_in,
        }
    }
}

/// The phase of a frame the UI thread runs now (ADR-0013's phases, Chrome's
/// document lifecycle): a signal read in one phase and written in a later
/// one of the same frame left what the earlier phase made stale.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Phase {
    /// Between frames: input, timers, effects. Writes here start the next frame.
    #[default]
    Idle,
    /// The effects a render or setup made, run once it returns: what they
    /// read is no render's (their writes are theirs to make).
    Effect,
    /// Component renders.
    Render,
    /// Layout: patching the retained tree, bindings, placing nodes.
    Layout,
    /// Recording paint chunks.
    Paint,
    /// Building what a screen reader is sent.
    Access,
}

impl Phase {
    fn bit(self) -> u8 {
        match self {
            Self::Idle | Self::Effect => 0,
            Self::Render => 1,
            Self::Layout => 2,
            Self::Paint => 4,
            Self::Access => 8,
        }
    }

    /// The phases before this one.
    fn earlier(self) -> u8 {
        self.bit().wrapping_sub(1) & !Self::Idle.bit()
    }

    fn name(self) -> &'static str {
        match self {
            Self::Idle => "idle",
            Self::Effect => "effect",
            Self::Render => "render",
            Self::Layout => "layout",
            Self::Paint => "paint",
            Self::Access => "accessibility",
        }
    }

    fn of_bits(bits: u8) -> Self {
        [Self::Render, Self::Layout, Self::Paint, Self::Access]
            .into_iter()
            .find(|p| bits & p.bit() != 0)
            .unwrap_or(Self::Idle)
    }
}

impl std::fmt::Display for Phase {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.name())
    }
}

/// A signal written in a phase after an earlier phase of the same frame
/// read it (Chrome's lifecycle asserts): what the earlier phase made from
/// it is stale on screen until another frame.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct LateWrite {
    /// Signal whose write triggered the diagnostic.
    pub signal: SignalRef,
    /// Where the signal was made.
    pub created_at: &'static Location<'static>,
    /// The earliest phase that read it this frame.
    pub read_in: Phase,
    /// Reactive phase active when the signal was written.
    pub written_in: Phase,
}

impl std::fmt::Display for LateWrite {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "{} (made at {}) was written during {} after {} read it in the same frame",
            self.signal, self.created_at, self.written_in, self.read_in
        )
    }
}

#[derive(Clone, Copy)]
pub(crate) struct Link {
    version: u32,
    dep: usize,
    sub: usize,
    prev_sub: usize,
    next_sub: usize,
    prev_dep: usize,
    next_dep: usize,
}

const FREE_LINK: Link = Link {
    version: 0,
    dep: NONE,
    sub: NONE,
    prev_sub: NONE,
    next_sub: NONE,
    prev_dep: NONE,
    next_dep: NONE,
};

/// What leaves the graph and must run or drop after the borrow ends: user
/// cleanups, and values and closures whose `Drop` may be user code.
#[derive(Default)]
pub(crate) struct Settle {
    cleanups: Vec<Cleanup>,
    garbage: Vec<Garbage>,
}

/// A value or closure let go by a disposed node, held as it was (no box of
/// its own: a render that ends thousands of signals allocates nothing for it).
enum Garbage {
    Value(#[expect(dead_code, reason = "held only to be dropped after the borrow ends")] Rc<dyn Any>),
    Update(#[expect(dead_code, reason = "held only to be dropped after the borrow ends")] Update),
    Run(#[expect(dead_code, reason = "held only to be dropped after the borrow ends")] Run),
}

#[derive(Clone, Copy, Default)]
pub(crate) struct Counts {
    pub(crate) signals: usize,
    pub(crate) computeds: usize,
    pub(crate) effects: usize,
    pub(crate) scopes: usize,
    pub(crate) renders: usize,
    pub(crate) links: usize,
}

impl Counts {
    /// One more node of `kind`.
    fn count(&mut self, kind: Kind) {
        let n = match kind {
            Kind::Signal => &mut self.signals,
            Kind::Computed => &mut self.computeds,
            Kind::Effect => &mut self.effects,
            Kind::Scope => &mut self.scopes,
            Kind::Render => &mut self.renders,
        };
        *n = n.saturating_add(1);
    }
}

#[derive(Default)]
pub(crate) struct Runtime {
    #[cfg(debug_assertions)]
    body: Option<(NodeId, &'static str)>,
    #[cfg(debug_assertions)]
    captures: crate::hash::Map<NodeId, std::collections::BTreeMap<(usize, u32), BodyReads>>,
    #[cfg(debug_assertions)]
    body_signals: crate::hash::Map<NodeId, crate::hash::Set<NodeId>>,
    nodes: Vec<Node>,
    /// Each slot's next generations, live and a fork's, by the one slot
    /// rule of every arena ([`crate::engine::Generations`], ADR-0028 rule
    /// 3): each only grows, a cold frame's rollback included, which neither
    /// logs nor truncates them. So no handle is named twice, live or a
    /// fork's (Codex 3, Opus 1, F1 review 4), and the live ids are as
    /// without the frame (F1 review 5).
    generations: crate::engine::Generations,
    /// The nodes a cold frame makes, in a region of their own (indices
    /// `FORK_NODE | k`): the live slots, the free ones and their numbering
    /// are as without the frame, so what live code makes after it (a
    /// Shared piece's init, run once the fork rolled back) takes the very
    /// id a run with no check gives. Emptied by each rollback; their next
    /// generations (the forks' space) never put back.
    #[cfg(debug_assertions)]
    fork_nodes: Vec<Node>,
    #[cfg(debug_assertions)]
    fork_generations: crate::engine::Generations,
    free_nodes: Vec<usize>,
    links: Vec<Link>,
    free_links: Vec<usize>,
    /// The links a cold frame makes (indices `FORK_LINK | k`), and those of
    /// them it freed; emptied by each rollback.
    #[cfg(debug_assertions)]
    fork_links: Vec<Link>,
    #[cfg(debug_assertions)]
    fork_free_links: Vec<usize>,
    pub(crate) cycle: u32,
    pub(crate) run_depth: u32,
    pub(crate) batch_depth: u32,
    /// The run whose reads are tracked. By id: a run may dispose its own node,
    /// and what is made next takes the slot ([`Self::subscriber`]).
    pub(crate) active_sub: Option<NodeId>,
    /// The node that owns what is made now: an effect or computed running, or
    /// a scope inside `Scope::run`.
    pub(crate) active_owner: Option<NodeId>,
    /// The effects and renders to run, by id: one disposed before its turn
    /// is skipped, whatever took its slot.
    queued: Vec<NodeId>,
    notify_index: usize,
    flushing: bool,
    /// How many links were freed, wrapping: a check compares it across the
    /// app code it runs, which may free those it stands on ([`check_dirty`]).
    unlinks: u32,
    /// How many failed computeds have computed cleanly again ([`recovered`]),
    /// wrapping: a read compares it across its computing
    /// ([`refresh_computed`]).
    recoveries: u32,
    epoch: u32,
    /// The explicit stack `propagate` and `check_dirty` use; nested calls
    /// work above the length they found.
    stack: Vec<usize>,
    unwatched_stack: Vec<usize>,
    unwatching: bool,
    pub(crate) settle: Settle,
    pub(crate) counts: Counts,
    pub(crate) trace: Option<ReactiveTrace>,
    /// The cause the write being propagated marks its readers with
    /// (ADR-0051 §3.2); unknown outside a write's propagation.
    mark: crate::profile::Cause,
    /// The frame running now and its phase (the late-write check). In the
    /// layout phase, `settles` says another pass follows a write that
    /// dirties what was read (the frame's layout loop): such a write is not late.
    pub(crate) frame: u32,
    pub(crate) phase: Phase,
    pub(crate) settles: bool,
    pub(crate) late: Vec<LateWrite>,
    /// The enclosing frame collects writers across its layout passes.
    feedback: Option<FeedbackPass>,
    /// Where the signals were made that a layout wrote with readers and no
    /// pass sure to follow, since [`LayoutFeedback::take_unsettled`].
    unsettled: LayoutSites,
    /// While a cold frame runs: its undo log ([`ColdLog`]).
    #[cfg(debug_assertions)]
    cold: Option<Box<ColdLog>>,
    /// The one node the engine's re-run retirement disposes now
    /// ([`Runtime::retire`]): a cold frame's disposal of any other live
    /// node is refused (ADR-0035, D3).
    #[cfg(debug_assertions)]
    retiring: Option<usize>,
    /// While a component's render or setup runs ([`rendering`]), or a
    /// computed's getter: its number (from 1, one per run) and what runs. A
    /// render is pure and a getter too, so neither writes a live signal but
    /// those it made itself.
    rendering: Option<(u64, Pure)>,
    renders_run: u64,
    /// Renders and setups running ([`rendering`]): an effect made in one
    /// waits in `deferred` for it to return (Vue's pre-flush watchers).
    in_render: u32,
    deferred: Vec<NodeId>,
    /// How deep Shared inits run ([`making_shared`]), and what they made
    /// so far: kept only when the outermost returns.
    making: u32,
    made: Vec<NodeId>,
    /// How many nodes are frozen ([`state::FROZEN`]).
    frozen: usize,
    /// How many control nodes' scopes are [`state::PENDING`] (D037, K4d r1
    /// A): a controlled effect under one of them is parked until its
    /// commit.
    structure_pending: usize,
    /// `frozen > 0 || structure_pending > 0`: the one branch an effect run
    /// pays for freezing and parking when neither is in use.
    gate: bool,
    /// Effects and render nodes whose run fell due while the gate held
    /// them (ADR-0036: frozen, or under a pending control node), in the
    /// order it fell due, each once ([`state::HELD`]). Each asks the gate
    /// again at the first flush after a hold-state change
    /// ([`Runtime::release_held`]); released ones go to the queue in this
    /// order, the rest stay.
    held: Vec<NodeId>,
    /// Moves on every freeze, thaw, structure commit's start and end, and
    /// disposal ([`super::hold_epoch`]).
    hold_epoch: u64,
    /// `hold_epoch` as `held` was last asked.
    held_seen: u64,
    /// Owners the pending walk stepped over so far (tests: class 13).
    #[cfg(test)]
    pub(crate) walked: std::cell::Cell<u64>,
    /// Each control node's source tracker ([`state::STRUCTURE`]), by arena
    /// index, and the control node's scope: what its notification marks
    /// pending. A render node is owned through its owner's `owned` list,
    /// not a link, so this is its one way up. One entry per control node.
    structures: crate::hash::Map<usize, NodeId>,
}

/// What runs that must write nothing live: a component's render or setup
/// (its name), or a computed's getter.
#[derive(Clone, Copy)]
enum Pure {
    #[cfg(debug_assertions)]
    Render(&'static str),
    #[cfg(debug_assertions)]
    Getter,
    BindGetter,
}

crate::engine::engine_local! {
    /// The reactive arena. A cold frame writes it in place, each slot's
    /// live state kept on its first write and put back at the end.
    [Fork(cold_enter, cold_drain, cold_exit)] static RUNTIME: RefCell<Runtime> = RefCell::new(Runtime {
        frame: 1,
        ..Runtime::default()
    });
}

impl Runtime {
    /// The bytes the arena holds: its nodes, links, free lists, queue and
    /// stacks at their capacity (what signals' values own aside).
    /// The cleanups the live nodes hold, run as they are disposed.
    pub(crate) fn cleanup_count(&self) -> usize {
        self.nodes.iter().filter(|n| n.alive).map(|n| n.cleanups.len()).sum()
    }

    pub(crate) fn held_bytes(&self) -> u64 {
        fn of<T>(v: &Vec<T>) -> u64 {
            u64::try_from(v.capacity().saturating_mul(std::mem::size_of::<T>())).unwrap_or(u64::MAX)
        }
        [
            of(&self.nodes),
            self.generations.held_bytes(),
            of(&self.free_nodes),
            of(&self.links),
            of(&self.free_links),
            of(&self.queued),
            of(&self.held),
            u64::try_from(
                self.structures
                    .capacity()
                    .saturating_mul(std::mem::size_of::<(usize, NodeId)>()),
            )
            .unwrap_or(u64::MAX),
            of(&self.stack),
            of(&self.unwatched_stack),
        ]
        .iter()
        .fold(0, |n, b| n.saturating_add(*b))
    }
}

/// Run `f` on this thread's runtime: every access to it goes through here
/// or [`try_with`], so R4 has its one gate here (ADR-0028, F1 review 12): a
/// Shared init reads nothing of the runtime (a node, its liveness or value,
/// a count, the graph, a trace), as a fork changes all of it. The engine's
/// own bookkeeping making a handle passes ([`crate::engine::allocating`]),
/// and gives the init nothing but the handle.
pub(crate) fn with<R>(f: impl FnOnce(&mut Runtime) -> R) -> R {
    #[cfg(debug_assertions)]
    crate::engine::no_forked_read("the reactive runtime (a node, a count, the graph)");
    RUNTIME.with_arena(|rt| f(&mut rt.borrow_mut()))
}

/// Run `f` on this thread's runtime unless the thread is ending.
pub(crate) fn try_with<R>(f: impl FnOnce(&mut Runtime) -> R) -> Option<R> {
    #[cfg(debug_assertions)]
    crate::engine::no_forked_read("the reactive runtime (a node, a count, the graph)");
    RUNTIME
        .try_with_arena(|rt| rt.try_borrow_mut().ok().map(|mut rt| f(&mut rt)))
        .ok()
        .flatten()
}

// Steps of the runtime that fns generic over a caller's closure take
// (GUI-MONO, D269 step 3): defined here, outside them, so the closure each
// hands to [`with`] is one type, not one per caller's closure. The
// release-path ones are `#[inline]`, so the release code is what the
// closure inline was.

/// Whether node `id` is alive.
#[inline]
pub(crate) fn alive(id: NodeId) -> bool {
    with(|rt| rt.live(id).is_some())
}

/// A new node of `kind` made and adopted by the running owner, holding
/// `value` or `run`: the arena's own bookkeeping
/// ([`crate::engine::allocating`]).
#[inline]
pub(crate) fn make_node(
    kind: Kind,
    flags: u8,
    created_at: &'static Location<'static>,
    value: Option<Rc<dyn Any>>,
    run: Option<Run>,
) -> NodeId {
    let _allocating = crate::engine::Allocating::enter();
    with(|rt| {
        let id = rt.alloc(kind, flags, created_at);
        if let Some(n) = rt.live_mut(id) {
            if value.is_some() {
                n.value = value;
            }
            if run.is_some() {
                n.run = run;
            }
        }
        rt.adopt(id);
        id
    })
}

/// A node made and left unadopted (an effect refused at once).
pub(crate) fn make_bare(kind: Kind, flags: u8, created_at: &'static Location<'static>) -> NodeId {
    let _allocating = crate::engine::Allocating::enter();
    with(|rt| rt.alloc(kind, flags, created_at))
}

/// Computed `id`'s recompute set: the arena's own bookkeeping.
#[inline]
pub(crate) fn set_update(id: NodeId, update: Update) {
    let _allocating = crate::engine::Allocating::enter();
    with(|rt| {
        if let Some(n) = rt.live_mut(id) {
            n.update = Some(update);
        }
    });
}

/// Node `id`'s value cell, if it is alive and has one.
#[inline]
pub(crate) fn value_of(id: NodeId) -> Option<Rc<dyn Any>> {
    with(|rt| rt.live(id).and_then(|n| n.value.clone()))
}

/// The running reader linked to node `id`, if it is alive.
#[inline]
pub(crate) fn link(id: NodeId) {
    with(|rt| {
        if rt.live(id).is_some() {
            rt.track(id.index);
        }
    });
}

/// The read of node `id` at `site`, captured for the stale-snapshot check;
/// debug only, so out of line.
#[cfg(debug_assertions)]
#[inline(never)]
pub(crate) fn capture_at(id: NodeId, site: &'static Location<'static>) {
    with(|rt| rt.capture(id, site));
}

/// A new signal holding `value`, shown by `label`, adopted by the running
/// owner: the arena's own bookkeeping ([`crate::engine::allocating`]).
pub(crate) fn make_signal(
    created_at: &'static Location<'static>,
    value: Rc<dyn Any>,
    label: Option<&'static str>,
) -> NodeId {
    let _allocating = crate::engine::Allocating::enter();
    // Its name is interned as it is made (a mount), so a write interns
    // nothing (ADR-0051 §3.2, D300).
    let cause = crate::profile::wire::signal_cause(label, created_at);
    with(|rt| {
        let id = rt.alloc(Kind::Signal, flag::MUTABLE, created_at);
        if let Some(n) = rt.live_mut(id) {
            n.value = Some(value);
            n.label = label;
            n.cause = cause;
        }
        rt.adopt(id);
        id
    })
}

/// Node `id`'s value cell, if it is alive and has one, and whether it was
/// written since it was last checked.
#[inline]
pub(crate) fn slot_of(id: NodeId) -> Option<(Rc<dyn Any>, bool)> {
    with(|rt| {
        let value = rt.live(id)?.value.clone()?;
        Some((value, is_dirty(rt, id.index)))
    })
}

/// The running reader linked to signal `id`, and the read recorded; nothing
/// once its check ([`settle_signal`]) disposed it.
#[inline]
pub(crate) fn track_read(id: NodeId) {
    with(|rt| {
        if rt.live(id).is_some() {
            rt.track(id.index);
            rt.record_read(id.index);
        }
    });
}

/// Signal `id`'s check set to `check`, its value type's.
#[inline]
pub(crate) fn set_check(id: NodeId, check: Check) {
    with(|rt| {
        if let Some(n) = rt.live_mut(id) {
            n.check = Some(check);
        }
    });
}

/// The live owner `owner` names, if it is of this thread.
pub(crate) fn live_owner(owner: Option<OwnerId>) -> Option<NodeId> {
    owner.and_then(OwnerId::node).filter(|&o| alive(o))
}

/// The running owner, if it is alive.
#[inline]
pub(crate) fn running_owner() -> Option<NodeId> {
    with(|rt| rt.active_owner.filter(|&o| rt.live(o).is_some()))
}

/// `cleanup` added to `owner`'s; whether it was alive. One refused is
/// dropped after the runtime is let go: its captures' destructors are app
/// code, which may reach the runtime.
#[inline]
pub(crate) fn push_cleanup(owner: NodeId, cleanup: Box<dyn FnOnce()>) -> bool {
    let refused = with(|rt| match rt.live_mut(owner) {
        Some(n) => {
            n.cleanups.push(cleanup);
            None
        }
        None => Some(cleanup),
    });
    let registered = refused.is_none();
    drop(refused);
    registered
}

/// Run what left the graph: cleanups in the order they were queued (each may
/// queue more), then drop what was let go.
pub(crate) fn settle() {
    // Held runs of what left go with it (ADR-0036): nothing of a disposed
    // node waits. Only while something is held, linear in what is.
    try_with(|rt| {
        if !rt.held.is_empty() {
            let mut held = std::mem::take(&mut rt.held);
            held.retain(|&id| rt.live(id).is_some());
            rt.held = held;
        }
    });
    // Every round runs, though a cleanup of one panics: what a cleanup
    // queued is let go too, and the first panic goes on once all have.
    // Inside a turn, each to its arbiter as it is caught.
    let mut all = crate::engine::Gather::new();
    // Live, what a fork left to run live runs here, as cleanups do
    // ([`crate::engine::run_releases`]); none while a fork runs.
    if let Some(p) = crate::engine::released() {
        all.add(p);
    }
    loop {
        let Some(Settle { cleanups, garbage }) = try_with(|rt| std::mem::take(&mut rt.settle)) else {
            break;
        };
        if cleanups.is_empty() && garbage.is_empty() {
            break;
        }
        // A cold frame runs no cleanup: what it registered is dropped.
        #[cfg(debug_assertions)]
        if crate::engine::is_cold() {
            drop(cleanups);
            drop(garbage);
            continue;
        }
        // Every one runs, though one panics (taken out, a cleanup a panic
        // skipped would never run). A user's goes through the gate in its
        // window, in a turn (`on_cleanup`); the engine's own runs as is.
        for cleanup in cleanups {
            all.run(|| untracked_call(cleanup));
        }
        drop(garbage);
    }
    all.finish();
}

/// Run `f` with no subscriber, so what it reads tracks nothing.
fn untracked_call(f: impl FnOnce()) {
    let _guard = OwnerGuard::enter(None, false);
    f();
}

/// Clears the running subscriber, and sets the owner if asked, until dropped
/// (on return or unwind).
pub(crate) struct OwnerGuard {
    #[cfg(debug_assertions)]
    prev_body: Option<(NodeId, &'static str)>,
    #[cfg(debug_assertions)]
    building: Option<NodeId>,
    prev_sub: Option<NodeId>,
    prev_owner: Option<Option<NodeId>>,
    /// What runs under it is user code: a check opened in it is refused
    /// (ADR-0035 D4).
    _user: crate::engine::UserCode,
}

/// Its steps are the engine's own scoping, which a Shared init may take
/// (`detached`, `untracked`): what they read goes back into the runtime,
/// never to the caller ([`crate::engine::allocating`]).
impl OwnerGuard {
    pub(crate) fn enter(owner: Option<NodeId>, set_owner: bool) -> Self {
        crate::engine::allocating(|| {
            with(|rt| Self {
                #[cfg(debug_assertions)]
                // Changing allocation owner preserves synchronous body construction.
                // Entering it from a subscriber keeps that subscriber's reads excluded.
                prev_body: if set_owner && rt.active_sub.is_none() {
                    rt.body
                } else {
                    rt.body.take()
                },
                #[cfg(debug_assertions)]
                building: None,
                prev_sub: rt.active_sub.take(),
                prev_owner: set_owner.then(|| std::mem::replace(&mut rt.active_owner, owner)),
                _user: crate::engine::UserCode::enter(),
            })
        })
    }
}

impl Drop for OwnerGuard {
    fn drop(&mut self) {
        let (sub, owner) = (self.prev_sub, self.prev_owner);
        crate::engine::allocating(|| {
            try_with(|rt| {
                rt.active_sub = sub;
                #[cfg(debug_assertions)]
                {
                    rt.body = self.prev_body;
                    if rt.cold.is_none()
                        && let Some(scope) = self.building
                    {
                        rt.forget_captures(scope);
                    }
                }
                if let Some(owner) = owner {
                    rt.active_owner = owner;
                }
            });
        });
    }
}

/// A misuse of the API that cannot be recovered from (reading a value while
/// it is being changed); the message says what happened and where.
#[expect(clippy::panic, reason = "misuse is a bug; the report names it")]
pub(crate) fn misuse(message: &str) -> ! {
    panic!("{message}")
}

/// Using a handle whose node was disposed: a programming error, reported with
/// where the handle was made.
#[expect(
    clippy::panic,
    reason = "a disposed handle is a bug; the report names where it was made"
)]
pub(crate) fn disposed(what: &str, created_at: &'static Location<'static>) -> ! {
    panic!("this {what} was disposed (its owner scope ended); it was created at {created_at}")
}

impl Runtime {
    // ── Arena ────────────────────────────────────────────────────────────

    /// Slot `i`, in the live region or a cold frame's.
    fn slot(&self, i: usize) -> Option<&Node> {
        if i & FORK_NODE != 0 {
            #[cfg(debug_assertions)]
            return self.fork_nodes.get(i & !FORK_NODE);
            #[cfg(not(debug_assertions))]
            return None;
        }
        self.nodes.get(i)
    }

    fn slot_mut(&mut self, i: usize) -> Option<&mut Node> {
        if i & FORK_NODE != 0 {
            #[cfg(debug_assertions)]
            return self.fork_nodes.get_mut(i & !FORK_NODE);
            #[cfg(not(debug_assertions))]
            return None;
        }
        self.nodes.get_mut(i)
    }

    pub(crate) fn node(&self, i: usize) -> Option<&Node> {
        self.slot(i)
    }

    pub(crate) fn node_mut(&mut self, i: usize) -> Option<&mut Node> {
        self.log_node(i);
        self.slot_mut(i)
    }

    /// The live node `id` names, if it was not disposed.
    pub(crate) fn live(&self, id: NodeId) -> Option<&Node> {
        self.slot(id.index).filter(|n| n.alive && n.generation == id.generation)
    }

    pub(crate) fn live_mut(&mut self, id: NodeId) -> Option<&mut Node> {
        if self.live(id).is_some() {
            self.log_node(id.index);
        }
        self.slot_mut(id.index)
            .filter(|n| n.alive && n.generation == id.generation)
    }

    pub(crate) fn id_of(&self, i: usize) -> Option<NodeId> {
        self.slot(i).filter(|n| n.alive).map(|n| NodeId::new(i, n.generation))
    }

    /// How many subscribers node `i` has.
    pub(crate) fn sub_count(&self, i: usize) -> usize {
        let mut n: usize = 0;
        let mut link = self.node(i).map_or(NONE, |n| n.subs);
        while link != NONE {
            n = n.saturating_add(1);
            link = self.l(link).next_sub;
        }
        n
    }

    fn flags(&self, i: usize) -> u8 {
        self.slot(i).map_or(flag::NONE, |n| n.flags)
    }

    fn set_flags(&mut self, i: usize, flags: u8) {
        if let Some(n) = self.node_mut(i) {
            n.flags = flags;
        }
    }

    /// A new node owned by the active owner.
    pub(crate) fn alloc(&mut self, kind: Kind, flags: u8, created_at: &'static Location<'static>) -> NodeId {
        let mut node = Node::new(kind, flags, created_at);
        // Charged where it was made (ADR-0051 §3.1): the site running now.
        node.site = crate::profile::wire::site();
        let id = self.alloc_slot(node);
        if let Some((run, _)) = self.rendering
            && let Some(n) = self.node_mut(id.index)
        {
            n.born_in = run;
        }
        self.counts.count(kind);
        if self.making > 0 {
            self.made.push(id);
        }
        id
    }

    /// Undo `id`, made by a Shared init that failed: disposed.
    fn unmake(&mut self, id: NodeId) {
        self.dispose(id);
    }

    /// Whether slot `index` may hold another node (its generations did not
    /// run out).
    fn reusable(&self, index: usize) -> bool {
        self.generations.reusable(index)
    }

    /// The index the next pushed live node takes, with its generation:
    /// retired slots past the end are pushed dead first.
    fn push_index(&mut self, created_at: &'static Location<'static>) -> (usize, u32) {
        loop {
            let index = self.nodes.len();
            if let Some(generation) = self.generations.take(index, false) {
                return (index, generation);
            }
            let mut retired = Node::new(Kind::Signal, flag::NONE, created_at);
            retired.alive = false;
            self.nodes.push(retired);
        }
    }

    /// Whether a cold frame runs: what is done now is the frame's. The
    /// engine's answer, which a fork never leaves until it ends: it runs
    /// no live code (ADR-0028). Read as `is_cold`, not the public
    /// `engine::forking`: a Shared init allocates here, and may not ask
    /// whether a fork runs ([`crate::engine::shared_init`]).
    #[cfg(debug_assertions)]
    fn forking(&self) -> bool {
        self.cold.is_some() && crate::engine::is_cold()
    }

    fn alloc_slot(&mut self, node: Node) -> NodeId {
        // A cold frame's (the one answer, at the moment it is made): in its
        // own region, under the forks' generations, which a rollback never
        // puts back (ADR-0028, rule 3), so a handle a frame hands out
        // names nothing after it, in a live run or another frame.
        #[cfg(debug_assertions)]
        if self.forking() {
            loop {
                let k = self.fork_nodes.len();
                if let Some(generation) = self.fork_generations.take(k, true) {
                    self.fork_nodes.push(Node { generation, ..node });
                    return NodeId::new(k | FORK_NODE, generation);
                }
                let mut retired = Node::new(Kind::Signal, flag::NONE, node.created_at);
                retired.alive = false;
                self.fork_nodes.push(retired);
            }
        }
        // Live: exactly as without any frame, its slot and generation the
        // very ones a run with no check takes.
        while let Some(index) = self.free_nodes.pop() {
            let Some(generation) = self.generations.take(index, false) else {
                continue;
            };
            if let Some(slot) = self.nodes.get_mut(index) {
                // A freed slot holds no lists (`dispose_index` took them).
                *slot = Node { generation, ..node };
                return NodeId::new(index, generation);
            }
        }
        let (index, generation) = self.push_index(node.created_at);
        self.nodes.push(Node { generation, ..node });
        NodeId::new(index, generation)
    }

    /// The room the free slots' `owned` lists hold (none: a list goes with
    /// its node).
    #[cfg(test)]
    pub(crate) fn free_owned_capacity(&self) -> usize {
        self.free_nodes
            .iter()
            .filter_map(|&i| self.nodes.get(i))
            .map(|n| n.owned.capacity())
            .sum()
    }

    /// Record `id` as owned by the active owner: effects and scopes are linked
    /// as its deps (so the owner runs first and disposes them when it runs
    /// again), everything else joins its `owned` list.
    pub(crate) fn adopt(&mut self, id: NodeId) {
        let Some(owner) = self.active_owner.filter(|o| self.live(*o).is_some()) else {
            return;
        };
        let kind = self.live(id).map(|n| n.kind);
        match kind {
            Some(Kind::Effect | Kind::Scope) => {
                self.link(id.index, owner.index, 0);
                if let Some(o) = self.node_mut(owner.index) {
                    o.flags |= flag::HAS_CHILD;
                }
            }
            Some(_) => {
                if let Some(o) = self.node_mut(owner.index) {
                    o.owned.push(id);
                }
            }
            None => {}
        }
        // What runs under a control node, or under a frozen owner, is so
        // too (D037): made while its owner is frozen, it waits for the thaw.
        let inherit = self
            .live(owner)
            .map_or(0, |o| o.state & (state::FROZEN | state::CONTROLLED));
        if inherit != 0 && matches!(kind, Some(Kind::Effect | Kind::Scope | Kind::Render)) {
            if let Some(n) = self.node_mut(id.index) {
                n.state |= inherit;
            }
            if inherit & state::FROZEN != 0 {
                self.frozen = self.frozen.saturating_add(1);
                self.regate();
            }
        }
    }

    fn regate(&mut self) {
        self.gate = self.frozen != 0 || self.structure_pending != 0;
    }

    /// Node `root` and the effects, scopes and render nodes it owns, each
    /// before what it owns: a node, the render nodes it owns, then its
    /// child effects and scopes, each list in the order it was made. A node
    /// below the root that `prune` takes is left out with all it owns. No
    /// recursion: a deep tree is a loop.
    fn owned_tree(&self, root: usize, prune: impl Fn(&Node) -> bool) -> Vec<usize> {
        let mut out = Vec::new();
        let mut stack = vec![root];
        let mut kids = Vec::new();
        while let Some(i) = stack.pop() {
            let Some(n) = self.slot(i).filter(|n| n.alive) else {
                continue;
            };
            if i != root && prune(n) {
                continue;
            }
            out.push(i);
            for id in &n.owned {
                if self
                    .live(*id)
                    .is_some_and(|o| o.kind == Kind::Render && (i == root || !prune(o)))
                {
                    out.push(id.index);
                }
            }
            kids.clear();
            let mut link = n.deps;
            while link != NONE {
                let l = self.l(link);
                if self
                    .slot(l.dep)
                    .is_some_and(|d| d.alive && matches!(d.kind, Kind::Effect | Kind::Scope))
                {
                    kids.push(l.dep);
                }
                link = l.next_dep;
            }
            stack.extend(kids.iter().rev());
        }
        out
    }

    /// Freeze `root` and what it owns (ADR-0026, "Leaving"; ADR-0036):
    /// each effect, scope and render node is marked frozen and keeps what
    /// it read and its flags (Vue 3.5's `pause`): a write notifies it once
    /// (its flags dedupe), and its run, as it falls due, waits in `held`.
    /// Values are kept: signals, computeds, cleanups, what each owns. A
    /// part already frozen by a freeze of its own stays as it is. A bit
    /// flip over the tree, once.
    pub(crate) fn freeze(&mut self, root: NodeId) {
        let Some(was) = self.live(root).map(|r| r.state) else {
            return;
        };
        self.bump_hold();
        if was & state::FROZEN != 0 {
            // Inside a frozen tree: frozen already, and a root of its own,
            // so a thaw of the outer tree leaves it frozen.
            if let Some(n) = self.node_mut(root.index) {
                n.state |= state::FREEZE_ROOT;
            }
            return;
        }
        let tree = self.owned_tree(root.index, |n| n.state & state::FROZEN != 0);
        for i in tree {
            if let Some(n) = self.node_mut(i) {
                n.state |= state::FROZEN;
            }
            self.frozen = self.frozen.saturating_add(1);
        }
        if let Some(n) = self.node_mut(root.index) {
            n.state |= state::FREEZE_ROOT;
        }
        self.regate();
    }

    /// The hold state may have changed ([`super::hold_epoch`]).
    fn bump_hold(&mut self) {
        self.hold_epoch = self.hold_epoch.wrapping_add(1);
    }

    /// What `hold_epoch` is now.
    pub(crate) fn hold_epoch(&self) -> u64 {
        self.hold_epoch
    }

    /// Thaw `root`, frozen by [`Self::freeze`]: each node of its tree is
    /// live again; nothing is queued here. What fell due while it was
    /// frozen waits in `held` for the next flush ([`Self::release_held`]),
    /// so one commit that thaws several releases them all in the order
    /// they fell due. A part frozen by a freeze of its own stays frozen;
    /// so does `root` while what owns it is frozen. Whether a flush is due
    /// now (outside a batch, with work held).
    pub(crate) fn thaw(&mut self, root: NodeId) -> bool {
        let Some(r) = self.live(root) else { return false };
        if r.state & state::FREEZE_ROOT == 0 {
            return false;
        }
        if let Some(n) = self.node_mut(root.index) {
            n.state &= !state::FREEZE_ROOT;
        }
        if self.owner_frozen(root.index) {
            return false;
        }
        self.bump_hold();
        let tree = self.owned_tree(root.index, |n| n.state & state::FREEZE_ROOT != 0);
        for i in tree {
            let was = self.slot(i).map_or(0, |n| n.state);
            if was & state::FROZEN == 0 {
                continue;
            }
            if let Some(n) = self.node_mut(i) {
                n.state &= !state::FROZEN;
            }
            self.frozen = self.frozen.saturating_sub(1);
        }
        self.regate();
        !self.held.is_empty() && self.batch_depth == 0
    }

    /// The gate's predicate (ADR-0036) for node `id`: gone, frozen, or
    /// (asked with `pending`) under a control node whose structure commit
    /// has not ended. Only the liveness is asked while nothing is frozen
    /// or pending.
    pub(crate) fn hold_of(&self, id: NodeId, pending: bool) -> Option<crate::engine::Hold> {
        let Some(n) = self.live(id) else {
            return Some(crate::engine::Hold::Gone);
        };
        if !self.gate {
            return None;
        }
        if n.state & state::FROZEN != 0 {
            return Some(crate::engine::Hold::Frozen);
        }
        (pending
            && self.structure_pending != 0
            && n.state & state::CONTROLLED != 0
            && self.pending_over(id.index).is_some())
        .then_some(crate::engine::Hold::Pending)
    }

    /// [`Self::hold_of`] for a queued run of node `i` (an effect or render
    /// node): a render node waits only while frozen (its render is ordered
    /// by the resolve, parent first, after its control node's commit).
    fn hold_of_run(&self, i: usize) -> Option<crate::engine::Hold> {
        let id = self.id_of(i)?;
        let pending = self.slot(i).is_some_and(|n| n.kind == Kind::Effect);
        // Gone is no hold here: a disposed node is not queued.
        let h = self.hold_of(id, pending).filter(|&h| h != crate::engine::Hold::Gone)?;
        crate::engine::ruled(crate::engine::HeldAs::Defer, h)
    }

    /// Keep node `i`'s run for later (ADR-0036): in `held`, once, its
    /// flags left as they are (a node notified while held is not notified
    /// again until it runs).
    fn hold_run(&mut self, i: usize) {
        let Some(id) = self.id_of(i) else { return };
        let fresh = self.node_mut(i).is_some_and(|n| {
            let fresh = n.state & state::HELD == 0;
            n.state |= state::HELD;
            fresh
        });
        if fresh {
            self.held.push(id);
        }
    }

    /// Render node `id` belongs to a frozen instance whose output stays as
    /// it was: if it is marked, its mark runs again once it is released.
    pub(crate) fn hold_marked(&mut self, id: NodeId) {
        if self.live(id).is_some_and(|n| n.flags & flag::DIRTY != 0) {
            self.hold_run(id.index);
        }
    }

    /// Ask every held run again (ADR-0036), once per change of the hold
    /// state: those no longer held go to the queue in the order they fell
    /// due, the gone are dropped, the rest stay in place. O(held), at most
    /// once per flush and only after a freeze, thaw, structure commit or
    /// disposal.
    fn release_held(&mut self) {
        if self.held.is_empty() || self.held_seen == self.hold_epoch {
            return;
        }
        self.held_seen = self.hold_epoch;
        #[cfg(debug_assertions)]
        if self.cold.is_some() {
            return;
        }
        let mut held = std::mem::take(&mut self.held);
        held.retain(|&id| {
            if self.live(id).is_none() {
                return false;
            }
            match self.hold_of_run(id.index) {
                Some(crate::engine::Hold::Frozen | crate::engine::Hold::Pending) => true,
                Some(crate::engine::Hold::Gone) => false,
                None => {
                    if let Some(n) = self.node_mut(id.index) {
                        n.state &= !state::HELD;
                    }
                    self.queued.push(id);
                    false
                }
            }
        });
        // What was held meanwhile (nothing: the borrow is ours) stays after.
        held.append(&mut self.held);
        self.held = held;
    }

    /// Whether what owns node `i` (the effect or scope it is a child of)
    /// is frozen.
    fn owner_frozen(&self, i: usize) -> bool {
        let subs = self.node(i).map_or(NONE, |n| n.subs);
        subs != NONE
            && self
                .slot(self.l(subs).sub)
                .is_some_and(|o| o.alive && o.state & state::FROZEN != 0)
    }

    /// What owns node `i` (the effect or scope it is a child of).
    fn owner_of(&self, i: usize) -> Option<usize> {
        let subs = self.node(i).map_or(NONE, |n| n.subs);
        (subs != NONE).then(|| self.l(subs).sub)
    }

    pub(crate) fn field_owners(&self, node: NodeId, mut visit: impl FnMut(OwnerId) -> bool) {
        if self.live(node).is_none() {
            return;
        }
        let mut next = Some(node.index);
        while let Some(i) = next {
            let Some(id) = self.id_of(i) else { break };
            if !visit(id.owner_id()) {
                break;
            }
            next = self.owner_of(i);
        }
    }

    /// The nearest scope above node `i` marked [`state::PENDING`]: a
    /// control node whose structure commit has not run. O(depth), asked
    /// only while one is pending.
    fn pending_over(&self, i: usize) -> Option<NodeId> {
        let mut at = self.owner_of(i);
        while let Some(o) = at {
            #[cfg(test)]
            self.walked.set(self.walked.get().saturating_add(1));
            let n = self.slot(o)?;
            if !n.alive {
                return None;
            }
            if n.state & state::PENDING != 0 {
                return self.id_of(o);
            }
            at = self.owner_of(o);
        }
        None
    }

    /// Node `tracker` (a control node's source tracker, [`state::STRUCTURE`])
    /// was notified: its owner, the control node's scope, is pending.
    fn mark_pending(&mut self, tracker: usize) {
        let Some(&scope) = self.structures.get(&tracker) else {
            return;
        };
        let fresh = self.live_mut(scope).is_some_and(|n| {
            let fresh = n.state & state::PENDING == 0;
            // Pending already: a write during its commit (or before it)
            // asks for another commit, so its end leaves it pending.
            n.state |= if fresh { state::PENDING } else { state::AGAIN };
            fresh
        });
        if fresh {
            if let Some(pass) = &mut self.feedback {
                pass.requested = true;
            }
            self.structure_pending = self.structure_pending.saturating_add(1);
            self.gate = true;
            self.bump_hold();
        }
    }

    /// Node `tracker` (a control node's source tracker) was notified and
    /// found clean: a computed between it and the write re-ran to an equal
    /// value, so no commit comes. Undo what its [`Self::mark_pending`] did,
    /// or what it holds stays held until the source really changes
    /// (GUI-SHOW-DEDUP, issue 309; research 2026-12-05-show-dedup). A
    /// commit under way (`AGAIN` set by this notification) only loses the
    /// second commit it asked for; its own end ends the pending. What was
    /// held joins the running flush's queue, in the order it fell due
    /// (alien-signals `run`: a clean check leaves nothing behind).
    fn unmark_pending(&mut self, tracker: usize) {
        if self.structure_pending == 0 {
            return;
        }
        let Some(&scope) = self.structures.get(&tracker) else {
            return;
        };
        let ended = self.live_mut(scope).is_some_and(|n| {
            if n.state & state::AGAIN != 0 {
                n.state &= !state::AGAIN;
                return false;
            }
            let was = n.state & state::PENDING != 0;
            n.state &= !state::PENDING;
            was
        });
        if ended {
            self.structure_pending = self.structure_pending.saturating_sub(1);
            self.regate();
            self.bump_hold();
            self.release_held();
        }
    }

    /// The structure commit of the control node whose scope is `scope`
    /// starts (K4d r1, A; ADR-0036): it stays pending until its end, so no
    /// flush inside the commit releases what it holds; a write the commit
    /// makes to its source from here on keeps it pending past its end.
    pub(crate) fn begin_structure(&mut self, scope: NodeId) {
        if let Some(n) = self.live_mut(scope) {
            n.state &= !state::AGAIN;
        }
    }

    /// The structure commit of the control node whose scope is `scope` is
    /// whole: it is pending no more (unless its commit wrote its source
    /// again), and what it held is asked again at the next flush (each
    /// frozen meanwhile, gone, or under another control node still
    /// pending, waits on or goes). Whether a flush is due now.
    pub(crate) fn end_structure(&mut self, scope: NodeId) -> bool {
        let was = self.live_mut(scope).is_some_and(|n| {
            let was = n.state & state::PENDING != 0 && n.state & state::AGAIN == 0;
            if was {
                n.state &= !state::PENDING;
            }
            n.state &= !state::AGAIN;
            was
        });
        if !was {
            return false;
        }
        self.structure_pending = self.structure_pending.saturating_sub(1);
        self.regate();
        self.bump_hold();
        !self.held.is_empty() && self.batch_depth == 0
    }

    fn alloc_link(&mut self, link: Link) -> usize {
        self.counts.links = self.counts.links.saturating_add(1);
        // A cold frame's in its own region (as its nodes are): the live
        // free list and numbering are as without it.
        #[cfg(debug_assertions)]
        if self.forking() {
            if let Some(k) = self.fork_free_links.pop()
                && let Some(slot) = self.fork_links.get_mut(k)
            {
                *slot = link;
                return k | FORK_LINK;
            }
            self.fork_links.push(link);
            return self.fork_links.len().saturating_sub(1) | FORK_LINK;
        }
        if let Some(i) = self.free_links.pop()
            && let Some(slot) = self.links.get_mut(i)
        {
            *slot = link;
            return i;
        }
        self.links.push(link);
        self.links.len().saturating_sub(1)
    }

    fn free_link(&mut self, i: usize) {
        self.unlinks = self.unlinks.wrapping_add(1);
        #[cfg(debug_assertions)]
        if i != NONE && i & FORK_LINK != 0 {
            let k = i & !FORK_LINK;
            if let Some(slot) = self.fork_links.get_mut(k) {
                *slot = FREE_LINK;
                self.fork_free_links.push(k);
                self.counts.links = self.counts.links.saturating_sub(1);
            }
            return;
        }
        self.log_link(i);
        // A live link a running frame frees is not handed to the live free
        // list (the log puts it back).
        #[cfg(debug_assertions)]
        let freed = !self.forking();
        #[cfg(not(debug_assertions))]
        let freed = true;
        if let Some(slot) = self.links.get_mut(i) {
            *slot = FREE_LINK;
            if freed {
                self.free_links.push(i);
            }
            self.counts.links = self.counts.links.saturating_sub(1);
        }
    }

    fn l(&self, i: usize) -> Link {
        #[cfg(debug_assertions)]
        if i != NONE && i & FORK_LINK != 0 {
            return self.fork_links.get(i & !FORK_LINK).copied().unwrap_or(FREE_LINK);
        }
        self.links.get(i).copied().unwrap_or(FREE_LINK)
    }

    fn l_mut(&mut self, i: usize) -> Option<&mut Link> {
        #[cfg(debug_assertions)]
        if i != NONE && i & FORK_LINK != 0 {
            return self.fork_links.get_mut(i & !FORK_LINK);
        }
        self.log_link(i);
        self.links.get_mut(i)
    }

    // ── alien-signals: system.ts ─────────────────────────────────────────

    pub(crate) fn link(&mut self, dep: usize, sub: usize, version: u32) {
        let Some(s) = self.node(sub) else { return };
        let prev_dep = s.deps_tail;
        let sub_deps = s.deps;
        if prev_dep != NONE && self.l(prev_dep).dep == dep {
            return;
        }
        let next_dep = if prev_dep == NONE {
            sub_deps
        } else {
            self.l(prev_dep).next_dep
        };
        if next_dep != NONE && self.l(next_dep).dep == dep {
            if let Some(l) = self.l_mut(next_dep) {
                l.version = version;
            }
            if let Some(s) = self.node_mut(sub) {
                s.deps_tail = next_dep;
            }
            return;
        }
        let Some(d) = self.node(dep) else { return };
        let prev_sub = d.subs_tail;
        if prev_sub != NONE {
            let p = self.l(prev_sub);
            if p.version == version && p.sub == sub {
                return;
            }
        }
        let new = self.alloc_link(Link {
            version,
            dep,
            sub,
            prev_dep,
            next_dep,
            prev_sub,
            next_sub: NONE,
        });
        if let Some(s) = self.node_mut(sub) {
            s.deps_tail = new;
        }
        if let Some(d) = self.node_mut(dep) {
            d.subs_tail = new;
        }
        if next_dep != NONE
            && let Some(l) = self.l_mut(next_dep)
        {
            l.prev_dep = new;
        }
        if prev_dep != NONE {
            if let Some(l) = self.l_mut(prev_dep) {
                l.next_dep = new;
            }
        } else if let Some(s) = self.node_mut(sub) {
            s.deps = new;
        }
        if prev_sub != NONE {
            if let Some(l) = self.l_mut(prev_sub) {
                l.next_sub = new;
            }
        } else if let Some(d) = self.node_mut(dep) {
            d.subs = new;
        }
    }

    /// Remove `link` from both lists; its next dep. A dep left with no
    /// subscriber is unwatched.
    pub(crate) fn unlink(&mut self, link: usize) -> usize {
        let Link {
            dep,
            sub,
            prev_dep,
            next_dep,
            prev_sub,
            next_sub,
            ..
        } = self.l(link);
        if next_dep != NONE {
            if let Some(l) = self.l_mut(next_dep) {
                l.prev_dep = prev_dep;
            }
        } else if let Some(s) = self.node_mut(sub) {
            s.deps_tail = prev_dep;
        }
        if prev_dep != NONE {
            if let Some(l) = self.l_mut(prev_dep) {
                l.next_dep = next_dep;
            }
        } else if let Some(s) = self.node_mut(sub) {
            s.deps = next_dep;
        }
        if next_sub != NONE {
            if let Some(l) = self.l_mut(next_sub) {
                l.prev_sub = prev_sub;
            }
        } else if let Some(d) = self.node_mut(dep) {
            d.subs_tail = prev_sub;
        }
        let mut unwatched = false;
        if prev_sub != NONE {
            if let Some(l) = self.l_mut(prev_sub) {
                l.next_sub = next_sub;
            }
        } else if let Some(d) = self.node_mut(dep) {
            d.subs = next_sub;
            unwatched = next_sub == NONE;
        }
        self.free_link(link);
        if unwatched {
            self.unwatched(dep);
        }
        next_dep
    }

    /// `dep` lost its last subscriber. A computed lets go of its deps (it is
    /// lazy again, recomputed when next read); a chain of computeds unwinds
    /// through a stack, not recursion. An effect or scope was a child of the
    /// owner that let go of it, and is disposed.
    fn unwatched(&mut self, dep: usize) {
        let Some(node) = self.node(dep) else { return };
        match node.kind {
            Kind::Computed => {
                self.unwatched_stack.push(dep);
                if self.unwatching {
                    return;
                }
                self.unwatching = true;
                while let Some(c) = self.unwatched_stack.pop() {
                    if self.node(c).is_some_and(|n| n.alive && n.deps_tail != NONE) {
                        self.set_flags(c, flag::MUTABLE | flag::DIRTY);
                        self.dispose_deps_in_reverse(c);
                    }
                }
                self.unwatching = false;
            }
            Kind::Effect | Kind::Scope => self.dispose_index(dep),
            Kind::Signal | Kind::Render => {}
        }
    }

    pub(crate) fn propagate(&mut self, start: usize, inner_write: bool) {
        let base = self.stack.len();
        let mut link = start;
        let mut next = self.l(link).next_sub;
        'top: loop {
            let sub = self.l(link).sub;
            let mut flags = self.flags(sub);
            if flags & (flag::RECURSED_CHECK | flag::RECURSED | flag::DIRTY | flag::PENDING) == 0 {
                let mut f = flags | flag::PENDING;
                if inner_write {
                    f |= flag::RECURSED;
                }
                self.set_flags(sub, f);
                self.mark_cause(sub);
            } else if flags & (flag::RECURSED_CHECK | flag::RECURSED) == 0 {
                flags = flag::NONE;
            } else if flags & flag::RECURSED_CHECK == 0 {
                self.set_flags(sub, (flags & !flag::RECURSED) | flag::PENDING);
                self.mark_cause(sub);
            } else if flags & (flag::DIRTY | flag::PENDING) == 0 && self.is_valid_link(link, sub) {
                // A write the running node made to what it read: its next
                // run is for that write's cause.
                self.set_flags(sub, flags | flag::RECURSED | flag::PENDING);
                self.mark_cause(sub);
                flags &= flag::MUTABLE;
            } else {
                flags = flag::NONE;
            }

            if flags & flag::WATCHING != 0 {
                self.notify(sub);
            }

            if flags & flag::MUTABLE != 0 {
                let sub_subs = self.node(sub).map_or(NONE, |n| n.subs);
                if sub_subs != NONE {
                    link = sub_subs;
                    let next_sub = self.l(link).next_sub;
                    if next_sub != NONE {
                        self.stack.push(next);
                        next = next_sub;
                    }
                    continue;
                }
            }

            link = next;
            if link != NONE {
                next = self.l(link).next_sub;
                continue;
            }

            while self.stack.len() > base {
                link = self.stack.pop().unwrap_or(NONE);
                if link != NONE {
                    next = self.l(link).next_sub;
                    continue 'top;
                }
            }
            break;
        }
        self.stack.truncate(base);
    }

    /// Mark `sub`, made pending, by the write's cause unless a mark since its
    /// last run already named one (ADR-0051 §3.2, first mark wins). Only an
    /// effect or a render runs as an op for it; a computed only passes it on.
    #[inline]
    fn mark_cause(&mut self, sub: usize) {
        let mark = self.mark;
        if let Some(n) = self.node_mut(sub)
            && n.cause == crate::profile::Cause::UNKNOWN
            && matches!(n.kind, Kind::Effect | Kind::Render)
        {
            n.cause = mark;
        }
    }

    /// Effect or render `i`'s pending flag was retired without a run (a
    /// clean check, a cycle's stop, a check that unwound): its mark goes
    /// with it, as a mark lives exactly as long as the flag (class 37). The
    /// next write that wakes it names the next run.
    #[inline]
    fn forget_mark(&mut self, i: usize) {
        if let Some(n) = self.node_mut(i) {
            n.cause = crate::profile::Cause::UNKNOWN;
        }
    }

    pub(crate) fn shallow_propagate(&mut self, start: usize) {
        let mut link = start;
        while link != NONE {
            let sub = self.l(link).sub;
            let flags = self.flags(sub);
            if flags & (flag::PENDING | flag::DIRTY) == flag::PENDING {
                self.set_flags(sub, flags | flag::DIRTY);
                if flags & (flag::WATCHING | flag::RECURSED_CHECK) == flag::WATCHING {
                    self.notify(sub);
                }
            }
            link = self.l(link).next_sub;
        }
    }

    fn is_valid_link(&self, check: usize, sub: usize) -> bool {
        let mut link = self.node(sub).map_or(NONE, |n| n.deps_tail);
        while link != NONE {
            if link == check {
                return true;
            }
            link = self.l(link).prev_dep;
        }
        false
    }

    // ── alien-signals: index.ts ──────────────────────────────────────────

    /// Queue `effect`, and every watching effect that owns it, owners first.
    fn notify(&mut self, effect: usize) {
        let structure = self.node(effect).is_some_and(|n| n.state & state::STRUCTURE != 0);
        // A control node's source changed: its commit is pending, and
        // controlled effects wait for it (D037).
        if structure {
            self.mark_pending(effect);
        }
        let first = self.queued.len();
        let mut e = effect;
        while let Some(id) = self.id_of(e) {
            self.queued.push(id);
            let f = self.flags(e);
            self.set_flags(e, f & !flag::WATCHING);
            let subs = self.node(e).map_or(NONE, |n| n.subs);
            if subs == NONE {
                break;
            }
            e = self.l(subs).sub;
            if self.node(e).is_none_or(|n| n.kind != Kind::Effect) || self.flags(e) & flag::WATCHING == 0 {
                break;
            }
        }
        if let Some(inserted) = self.queued.get_mut(first..) {
            inserted.reverse();
        }
    }

    fn dispose_deps_in_reverse(&mut self, sub: usize) {
        let mut link = self.node(sub).map_or(NONE, |n| n.deps_tail);
        while link != NONE {
            let prev = self.l(link).prev_dep;
            self.unlink(link);
            link = prev;
        }
    }

    /// Unlink the deps of `sub` that are child effects or scopes, last made
    /// first, disposing them, before `sub` runs again.
    fn dispose_children(&mut self, sub: usize) {
        if self.flags(sub) & flag::HAS_CHILD == 0 {
            return;
        }
        let mut link = self.node(sub).map_or(NONE, |n| n.deps_tail);
        while link != NONE {
            let Link { prev_dep, dep, .. } = self.l(link);
            if self
                .node(dep)
                .is_some_and(|n| matches!(n.kind, Kind::Effect | Kind::Scope))
            {
                self.unlink(link);
            }
            link = prev_dep;
        }
    }

    /// Before `sub` runs again: its child effects and scopes, then the nodes
    /// its last run made, then its own cleanups.
    pub(crate) fn before_rerun(&mut self, sub: usize) {
        self.dispose_children(sub);
        self.dispose_owned(sub);
        if let Some(n) = self.node_mut(sub) {
            let cleanups = std::mem::take(&mut n.cleanups);
            self.settle.cleanups.extend(cleanups);
        }
    }

    fn dispose_owned(&mut self, sub: usize) {
        let mut owned = self
            .node_mut(sub)
            .map(|n| std::mem::take(&mut n.owned))
            .unwrap_or_default();
        for id in owned.iter().rev() {
            if self.live(*id).is_some() {
                self.dispose_index(id.index);
            }
        }
        // Give the list back, emptied, so its capacity is reused.
        owned.clear();
        if let Some(n) = self.node_mut(sub)
            && n.owned.is_empty()
        {
            n.owned = owned;
        }
    }

    pub(crate) fn purge_deps(&mut self, sub: usize) {
        let Some(n) = self.node(sub) else { return };
        let mut dep = if n.deps_tail == NONE {
            n.deps
        } else {
            self.l(n.deps_tail).next_dep
        };
        while dep != NONE {
            dep = self.unlink(dep);
        }
    }

    /// The engine's re-run retirement of scope `id` (ADR-0035, D3): a live
    /// instance rendered again retires its old render scope, a failed
    /// render's tree is torn down. In a cold frame, the arena's own
    /// transaction, logged and rolled back with its owner still holding it.
    /// It permits exactly this node: whatever its cascade reaches through
    /// [`Self::dispose`] (an app value dropped, a cleanup) is refused as any
    /// other disposal is.
    pub(crate) fn retire(&mut self, id: NodeId) {
        #[cfg(debug_assertions)]
        {
            self.retiring = Some(id.index);
        }
        self.dispose(id);
        #[cfg(debug_assertions)]
        {
            self.retiring = None;
        }
    }

    /// Dispose `id`'s node if it is alive. Inside a cold frame, a live
    /// node's disposal, of any kind, is refused, the frame's fault
    /// (ADR-0035, D3), unless it is the one node the engine retires now
    /// ([`Self::retire`]): a disposal from anywhere else is a value's end,
    /// and a live value's ends live (rolled back, the node would come back
    /// with no Rust owner). The discriminator is the cause, never the kind.
    pub(crate) fn dispose(&mut self, id: NodeId) {
        #[cfg(debug_assertions)]
        let retired = self.retiring.take() == Some(id.index);
        if self.live(id).is_none() {
            return;
        }
        #[cfg(debug_assertions)]
        if self.cold.is_some() && !retired && ColdLog::live(id.index) {
            let made_at = self.live(id).map(|n| n.created_at);
            crate::engine::foreign_disposal(format!(
                "{} (made at {})",
                self.signal_ref(id.index),
                made_at.map_or_else(String::new, ToString::to_string)
            ));
            return;
        }
        self.dispose_index(id.index);
    }

    /// Take node `i` out of the graph: its children and owned nodes first
    /// (last made first), then its subscriptions and its own cleanups; the
    /// slot is freed with a new generation.
    pub(crate) fn dispose_index(&mut self, i: usize) {
        if !self.node(i).is_some_and(|n| n.alive) {
            return;
        }
        #[cfg(debug_assertions)]
        if self.cold.is_none()
            && let Some(id) = self.id_of(i)
        {
            self.forget_captures(id);
        }
        if crate::field::enabled()
            && let Some(owner) = self.id_of(i)
        {
            crate::field::forget_owner(owner.owner_id());
        }
        self.set_flags(i, flag::NONE);
        // Mark it gone first so an unlink that reaches it again stops here.
        let was = self.node_mut(i).map_or(0, |n| {
            n.alive = false;
            std::mem::take(&mut n.state)
        });
        if was & state::FROZEN != 0 {
            self.frozen = self.frozen.saturating_sub(1);
        }
        if was & state::PENDING != 0 {
            // A control node gone before its commit: what waited for it
            // is gone with it (owned below it).
            self.structure_pending = self.structure_pending.saturating_sub(1);
        }
        // Held work of what is gone is dropped at the next ask (ADR-0036).
        self.bump_hold();
        if was & state::STRUCTURE != 0 {
            self.structures.remove(&i);
        }
        if was & (state::FROZEN | state::PENDING) != 0 {
            self.regate();
        }
        // Disposed as it runs, its list goes on past what this run read:
        // what the last one read after that, which its run's end would let
        // go of. Left, it would wake what takes the slot.
        self.purge_deps(i);
        self.dispose_deps_in_reverse(i);
        let owned = self
            .node_mut(i)
            .map(|n| std::mem::take(&mut n.owned))
            .unwrap_or_default();
        for id in owned.iter().rev() {
            if self.live(*id).is_some() {
                self.dispose_index(id.index);
            }
        }
        // Whoever read it (or owns it) forgets it.
        let mut link = self.node(i).map_or(NONE, |n| n.subs);
        while link != NONE {
            let next = self.l(link).next_sub;
            self.unlink(link);
            link = next;
        }
        let Some(n) = self.node_mut(i) else { return };
        let kind = n.kind;
        let cleanups = std::mem::take(&mut n.cleanups);
        let value = n.value.take();
        let update = n.update.take();
        let run = n.run.take();
        n.check = None;
        n.label = None;
        n.deps = NONE;
        n.deps_tail = NONE;
        n.subs = NONE;
        n.subs_tail = NONE;
        // A free slot holds no list: the one it had goes with the node. Kept
        // for whatever is made in the slot next (most often a signal, which
        // owns nothing), lists would spread over the free slots, a render
        // scope's table's worth of entries among them, and stay there.
        drop(owned);
        self.settle.cleanups.extend(cleanups);
        if let Some(v) = value {
            self.settle.garbage.push(Garbage::Value(v));
        }
        if let Some(u) = update {
            self.settle.garbage.push(Garbage::Update(u));
        }
        if let Some(r) = run {
            self.settle.garbage.push(Garbage::Run(r));
        }
        // Its handles are dead (`alive` is false); the slot's next node
        // takes a generation none had before. A slot whose generations ran
        // out is retired. A frame's own slots are never freed (its region
        // goes whole), nor a live one a running frame disposes (the log
        // puts it back): the live free slots are as without the frame.
        #[cfg(debug_assertions)]
        let freed = i & FORK_NODE == 0 && !self.forking();
        #[cfg(not(debug_assertions))]
        let freed = true;
        if freed && self.reusable(i) {
            self.free_nodes.push(i);
        }
        match kind {
            Kind::Signal => self.counts.signals = self.counts.signals.saturating_sub(1),
            Kind::Computed => self.counts.computeds = self.counts.computeds.saturating_sub(1),
            Kind::Effect => self.counts.effects = self.counts.effects.saturating_sub(1),
            Kind::Scope => self.counts.scopes = self.counts.scopes.saturating_sub(1),
            Kind::Render => self.counts.renders = self.counts.renders.saturating_sub(1),
        }
    }

    /// The slot of the running subscriber: none with no run under way, and
    /// none once the run's node was disposed (what it reads then wakes
    /// nothing).
    pub(crate) fn subscriber(&self) -> Option<usize> {
        self.active_sub.filter(|&id| self.live(id).is_some()).map(|id| id.index)
    }

    /// Link the dep `dep` to the running subscriber, if any.
    pub(crate) fn track(&mut self, dep: usize) {
        if let Some(sub) = self.subscriber() {
            self.link(dep, sub, self.cycle);
            if cfg!(debug_assertions) && self.phase != Phase::Idle {
                let (frame, bit) = (self.frame, self.phase.bit());
                if let Some(n) = self.node_mut(dep) {
                    if n.read_frame != frame {
                        n.read_frame = frame;
                        n.read_phases = 0;
                    }
                    n.read_phases |= bit;
                }
            }
        }
    }

    /// A render wrote signal `i`: a bug unless the render made it (a render
    /// is pure, as in Compose and Flutter; its writes belong in an effect,
    /// a layout hook or a handler). Allocates nothing unless it fails.
    fn check_render_write(&self, i: usize) {
        let Some((run, pure)) = self.rendering else {
            return;
        };
        let Some(n) = self.node(i) else { return };
        let own = n.born_in == run;
        match pure {
            Pure::BindGetter => assert!(
                own,
                "Bind::value getter wrote live state: {} (made at {})",
                self.signal_ref(i),
                n.created_at,
            ),
            #[cfg(debug_assertions)]
            Pure::Render(component) => assert!(
                own,
                "a render wrote live state, which a render must not: {} (made at {}) written by the render of \
                 `{component}`; write it in an effect, a layout hook or a handler",
                self.signal_ref(i),
                n.created_at,
            ),
            #[cfg(debug_assertions)]
            Pure::Getter => assert!(
                own,
                "a computed's getter wrote live state, which a getter must not: {} (made at {}); a getter \
                 only reads",
                self.signal_ref(i),
                n.created_at,
            ),
        }
    }

    /// Whether writing signal `i` now is late (ADR-0013's debug check): an
    /// earlier phase of this frame read it, and no pass of that phase
    /// follows in this frame.
    fn check_late(&mut self, i: usize) {
        let phase = self.phase;
        if phase <= Phase::Render {
            return;
        }
        let Some(n) = self.node(i) else { return };
        if n.read_frame != self.frame {
            return;
        }
        let mut earlier = n.read_phases & phase.earlier();
        if phase == Phase::Layout && self.settles {
            // Another render and layout pass follows (as Chrome's
            // ResizeObserver loop): what they read is read again.
            earlier &= !(Phase::Render.bit() | Phase::Layout.bit());
        } else if phase == Phase::Layout {
            earlier |= n.read_phases & Phase::Layout.bit();
        }
        if earlier == 0 {
            return;
        }
        let late = LateWrite {
            signal: self.signal_ref(i),
            created_at: n.created_at,
            read_in: Phase::of_bits(earlier),
            written_in: phase,
        };
        if !self.late.contains(&late) {
            eprintln!("gui: {late}");
            self.late.push(late);
        }
    }

    /// A signal's value changed: mark it and its subscribers; whether a
    /// flush is due now.
    pub(crate) fn wrote_signal(&mut self, i: usize) -> bool {
        if cfg!(debug_assertions) {
            self.check_late(i);
        }
        self.set_flags(i, flag::MUTABLE | flag::DIRTY);
        let subs = self.node(i).map_or(NONE, |n| n.subs);
        let mark = self.wrote_cause(i, subs != NONE);
        if subs != NONE {
            let inner = self.run_depth > 0;
            self.mark = mark;
            self.propagate(subs, inner);
            self.mark = crate::profile::Cause::UNKNOWN;
            return self.batch_depth == 0;
        }
        false
    }

    /// Signal `i` was written (ADR-0051 §3.2): counted for the frame, and
    /// the cause its readers are marked with: the write's own, or what the
    /// code that wrote it runs for, when that is caused.
    fn wrote_cause(&mut self, i: usize, wakes: bool) -> crate::profile::Cause {
        if wakes
            && self.phase == Phase::Layout
            && !self.settles
            && self.feedback.is_none()
            && let Some(site) = self.node(i).map(|n| n.created_at)
            && !self.unsettled.contains(&site)
        {
            self.unsettled.push(site);
        }
        if self.feedback.is_some()
            && self.flushing
            && let Some(site) = self
                .active_owner
                .and_then(|id| self.live(id))
                .filter(|owner| owner.kind == Kind::Effect)
                .map(|owner| owner.created_at)
            && let Some(FeedbackPass { writers, .. }) = &mut self.feedback
            && writers.last() != Some(&site)
        {
            writers.push(site);
        }
        let own = self.node(i).map_or(crate::profile::Cause::UNKNOWN, |n| n.cause);
        crate::profile::wire::wrote(own, wakes)
    }

    /// A forced write of signal `i` (`trigger`, `replace`, `update`): its
    /// readers are dirty now, as alien-signals' `trigger` makes them, and
    /// the signal keeps no mark of it, so the force ends with this
    /// propagation (a mark left for a check that never comes woke a later
    /// written-back batch; ephyra, issue 435). `replace` also records the
    /// value it replaced as `set` does (`written`): the signal is then
    /// written since it was last checked. Whether to flush.
    pub(crate) fn forced_signal(&mut self, i: usize, written: bool) -> bool {
        if cfg!(debug_assertions) {
            self.check_late(i);
        }
        if written {
            self.set_flags(i, flag::MUTABLE | flag::DIRTY);
        }
        let subs = self.node(i).map_or(NONE, |n| n.subs);
        let mark = self.wrote_cause(i, subs != NONE);
        if subs != NONE {
            let inner = self.run_depth > 0;
            self.mark = mark;
            self.propagate(subs, inner);
            self.mark = crate::profile::Cause::UNKNOWN;
            self.shallow_propagate(subs);
            return self.batch_depth == 0;
        }
        false
    }

    /// Record a read for the trace.
    fn signal_ref(&self, i: usize) -> SignalRef {
        SignalRef {
            id: self.id_of(i).map_or(u64::MAX, NodeId::as_u64),
            label: self.slot(i).and_then(|n| n.label),
            created_at: self.slot(i).map(|n| n.created_at),
        }
    }

    pub(crate) fn record_read(&mut self, i: usize) {
        if self.trace.is_none() {
            return;
        }
        let me = self.signal_ref(i);
        if let Some(trace) = &mut self.trace
            && !trace.reads.contains(&me)
        {
            trace.reads.push(me);
        }
    }

    pub(crate) fn record_write(&mut self, i: usize, at: &'static std::panic::Location<'static>) {
        if self.trace.is_none() {
            return;
        }
        let me = self.signal_ref(i);
        if let Some(trace) = &mut self.trace {
            trace.writes.push(me);
            trace.write_sites.push(at);
        }
    }

    /// The flush counter for effect `i`: false once it ran too often in this
    /// flush (a cycle), reported once.
    fn may_run(&mut self, i: usize) -> bool {
        let epoch = self.epoch;
        let Some(n) = self.node_mut(i) else { return false };
        if n.flush_epoch == epoch {
            n.flush_runs = n.flush_runs.saturating_add(1);
        } else {
            n.flush_epoch = epoch;
            n.flush_runs = 1;
        }
        if n.flush_runs == RECURSION_LIMIT.saturating_add(1) {
            eprintln!(
                "gui: an effect created at {} ran {RECURSION_LIMIT} times in one update; it writes what it reads \
                 through other effects. It is stopped for this update.",
                n.created_at
            );
        }
        n.flush_runs <= RECURSION_LIMIT
    }
}

// ── Running user code ────────────────────────────────────────────────────

/// Restores the running subscriber and owner, and ends a run of `node`, when
/// dropped: on return or while a panic unwinds.
struct RunGuard {
    /// By id: its run may dispose it, and nothing is ended for what took
    /// its slot. None for a render node already gone.
    node: Option<NodeId>,
    prev_sub: Option<NodeId>,
    prev_owner: Option<NodeId>,
    effect: bool,
    /// A computed's run: whether its last run failed too.
    failed_before: bool,
    /// An effect's or render's run: [`Runtime::recoveries`] as it started.
    recoveries_at: u32,
    /// The run is user code: a check opened in it is refused (ADR-0035 D4).
    _user: crate::engine::UserCode,
    /// Its op (ADR-0051 §3.3): charged where and for what it ran once the
    /// run, and what its end flushes, is done. Dropped after the guard.
    _op: crate::profile::wire::Within,
}

impl Drop for RunGuard {
    fn drop(&mut self) {
        let requeued = try_with(|rt| -> Option<bool> {
            rt.active_sub = self.prev_sub;
            rt.active_owner = self.prev_owner;
            if self.effect {
                rt.run_depth = rt.run_depth.saturating_sub(1);
            }
            // Disposed by its own run: there is nothing left to end.
            let node = self.node.filter(|&id| rt.live(id).is_some())?.index;
            let mut f = rt.flags(node) & !flag::RECURSED_CHECK;
            // A computed's run that panicked left its old value in the
            // cache: the next read computes again (failure class 1).
            // `FAILED` stands for `DIRTY` and `PENDING`, which would stop a
            // propagation short of its readers.
            let failing = std::thread::panicking() && rt.node(node).is_some_and(|n| n.kind == Kind::Computed);
            if failing {
                f = (f & !(flag::DIRTY | flag::PENDING)) | flag::FAILED;
            }
            rt.set_flags(node, f);
            // Failing is a change, once (Vue 3.5's `dep.version++` in its
            // `catch`): its pending readers are dirty and see the panic. A
            // failed one that fails again changes nothing (`update_in_check`).
            if failing && !self.failed_before {
                let subs = rt.node(node).map_or(NONE, |n| n.subs);
                if subs != NONE {
                    rt.shallow_propagate(subs);
                }
            }
            rt.purge_deps(node);
            // A recovery reached this effect or render while it ran: what it
            // read failed and computes again. A later read of this run, or an
            // effect run inside it (a thaw flushes at once), can recover a
            // computed it read and caught the panic of; the in-run rule of `propagate`
            // (alien-signals: a run is not woken by what it set off) left it
            // dirty and unqueued. It is queued now that its run is over, and
            // `run`'s own check says whether it runs. Each such wake needs a
            // computed that failed and computed cleanly since the run began
            // (seeded generator, seed 5639 of 10000).
            // A watch whose callback changed its source runs again the same
            // way: [`settle_reads`] left it dirty.
            let follows = rt.node(node).is_some_and(|n| n.follows_own_writes);
            let woken = self.effect
                && (follows || rt.recoveries != self.recoveries_at)
                && f & flag::WATCHING != 0
                && f & (flag::DIRTY | flag::PENDING) != 0;
            if woken {
                rt.notify(node);
            }
            Some(woken)
        })
        .flatten()
            == Some(true);
        // While a panic unwinds no user code runs (a second panic would
        // abort); what is queued runs at the next settle.
        if !std::thread::panicking() {
            settle();
            if requeued {
                flush_unbatched();
            }
        }
    }
}

/// Recompute computed `id`; whether its value changed (always, after a run
/// that failed: what read it last saw a panic).
fn update_computed(id: NodeId) -> bool {
    let _batch = RunBatch::new();
    let i = id.index;
    let Some((update, guard, failed)) = with(|rt| {
        rt.live(id)?;
        rt.before_rerun(i);
        let update = rt.node(i)?.update.clone()?;
        let mut failed = false;
        if let Some(n) = rt.node_mut(i) {
            failed = n.flags & flag::FAILED != 0;
            n.deps_tail = NONE;
            n.flags = flag::MUTABLE | flag::RECURSED_CHECK;
        }
        let guard = RunGuard {
            node: Some(id),
            prev_sub: rt.active_sub.replace(id),
            prev_owner: rt.active_owner.replace(id),
            effect: false,
            failed_before: failed,
            recoveries_at: rt.recoveries,
            _user: crate::engine::UserCode::enter(),
            _op: crate::profile::wire::Within::NONE,
        };
        rt.cycle = rt.cycle.wrapping_add(1);
        Some((update, guard, failed))
    }) else {
        return false;
    };
    let changed = {
        let _guard = guard;
        #[cfg(debug_assertions)]
        let _pure = Marked::enter(Some(Pure::Getter));
        // Cleanups of the last run go before the new one starts.
        settle();
        update()
    };
    if failed {
        recovered(id);
        return true;
    }
    changed
}

/// Computed `id` computed cleanly after a run that panicked: a change for
/// every reader that followed it, clean ones too (a reader that caught the
/// panic cached its fallback), as a source's write is: propagated, and the
/// effects among them run (EPHYRA-FIX r2, decision C). A check's own
/// `shallow_propagate` reaches only readers already pending.
fn recovered(id: NodeId) {
    with(|rt| {
        rt.recoveries = rt.recoveries.wrapping_add(1);
        let subs = rt.live(id).map_or(NONE, |n| n.subs);
        if subs == NONE {
            return;
        }
        let inner = rt.run_depth > 0;
        rt.propagate(subs, inner);
        rt.shallow_propagate(subs);
    });
}

/// Holds a batch over a computed's run, so that effects the run queues
/// ([`recovered`]) run once the outermost computing ends, never inside a
/// getter; a run that queues nothing ends with no flush. A read holds one
/// from before it computes until its reader has linked the computed
/// ([`refresh_computed`]): an effect run there that changes the computed
/// again reaches that reader.
pub(crate) struct RunBatch;

impl RunBatch {
    fn new() -> Self {
        with(|rt| rt.batch_depth = rt.batch_depth.saturating_add(1));
        Self
    }
}

impl Drop for RunBatch {
    fn drop(&mut self) {
        let unwinding = std::thread::panicking();
        let flush_now = try_with(|rt| {
            rt.batch_depth = rt.batch_depth.saturating_sub(1);
            !unwinding && rt.batch_depth == 0 && rt.queued.len() > rt.notify_index
        });
        if flush_now == Some(true) {
            flush();
        }
    }
}

/// Run effect `id`'s body, tracking what it reads.
fn run_effect_body(id: NodeId) {
    let i = id.index;
    let Some((run, guard)) = with(|rt| {
        let run = rt.live(id)?.run.clone()?;
        let mut why = (crate::profile::site::Site::ROOT, crate::profile::Cause::UNKNOWN);
        if let Some(n) = rt.node_mut(i) {
            n.deps_tail = NONE;
            n.flags = flag::WATCHING | flag::RECURSED_CHECK | (n.flags & flag::HAS_CHILD);
            // Its mark is spent by this run (a panic in it included).
            why = (n.site, std::mem::take(&mut n.cause));
        }
        let guard = RunGuard {
            node: Some(id),
            prev_sub: rt.active_sub.replace(id),
            prev_owner: rt.active_owner.replace(id),
            effect: true,
            failed_before: false,
            recoveries_at: rt.recoveries,
            _user: crate::engine::UserCode::enter(),
            _op: crate::profile::wire::run(why.0, why.1, crate::profile::Phase::Effects, crate::profile::Op::Effect),
        };
        rt.cycle = rt.cycle.wrapping_add(1);
        rt.run_depth = rt.run_depth.saturating_add(1);
        if let Some(trace) = &mut rt.trace {
            trace.effect_runs = trace.effect_runs.saturating_add(1);
        }
        Some((run, guard))
    }) else {
        return;
    };
    let since = guard.recoveries_at;
    let _guard = guard;
    // User code: its run goes through the gate in its window, in a turn
    // (`Effect::new`'s `Here::run`), so a turn goes on past its panic by
    // every path that runs it (ADR-0015, the turn rule).
    let out = crate::engine::attempt(|| run());
    // Its writes end with it, a run that panicked included.
    settle_reads(id, since);
    if let Err(failure) = out {
        failure.go_on();
    }
}

/// Bring what effect `id` read up to date with no run of it to come: at the
/// end of a run that wrote what it read, and as the recursion limit stops it.
///
/// A run is not woken by its own writes, so nothing else would settle what
/// they marked, and the effect would lose later writes for good (T-094):
/// - a computed left pending stops the next write there, its readers
///   presumed told ([`Runtime::propagate`]). `RECURSED` lets one write
///   through (alien-signals #112), but a second write of the run, or a
///   second way to the computed (a diamond), spends it;
/// - a computed that would now read something else is not linked to it.
///
/// It would also run again once another reader settled them, up to the
/// limit. Settled here, its own writes are behind it. Two things still wake
/// it ([`RunGuard`]): a recovery, one `since` its run began
/// ([`Runtime::recoveries`]) or one made here, and, for a watch
/// ([`Node::follows_own_writes`]), a write of its own that changed what it
/// read.
///
/// By id, the effect and what it read: its run, or a getter run here, may
/// dispose any of them, and what is made next takes the slot.
fn settle_reads(id: NodeId, since: u32) {
    let Some(mut unsettled) = with(|rt| {
        let n = rt.live(id)?;
        if n.flags & (flag::DIRTY | flag::PENDING) == 0 {
            return None;
        }
        // The last read first: they are taken from the end.
        let mut unsettled: smallvec::SmallVec<[NodeId; 4]> = smallvec::SmallVec::new();
        let mut link = n.deps_tail;
        while link != NONE {
            let Link { dep, prev_dep, .. } = rt.l(link);
            if let Some(dep) = rt.id_of(dep).filter(|&dep| is_unsettled(rt, dep)) {
                unsettled.push(dep);
            }
            link = prev_dep;
        }
        Some(unsettled)
    }) else {
        return;
    };
    // What a recovery queues runs once all are settled.
    let _batch = RunBatch::new();
    while let Some(dep) = unsettled.pop() {
        // One settled with one before it, or gone with it, is skipped.
        if with(|rt| is_unsettled(rt, dep)) {
            settle_dep(dep);
        }
    }
    with(|rt| {
        let Some(n) = rt.live(id) else { return };
        let f = n.flags;
        let follows = f & flag::DIRTY != 0 && n.follows_own_writes;
        if !follows && rt.recoveries == since {
            rt.set_flags(id.index, f & !(flag::DIRTY | flag::PENDING | flag::RECURSED));
            rt.forget_mark(id.index);
        }
    });
}

/// Whether `id` is a signal written since it was last checked, or a computed
/// something it read may have changed.
fn is_unsettled(rt: &Runtime, id: NodeId) -> bool {
    rt.live(id)
        .is_some_and(|n| n.flags & flag::MUTABLE != 0 && n.flags & (flag::DIRTY | flag::PENDING) != 0)
}

/// Bring live `id` up to date with no reader, as a check does: a panic of its
/// getter or its `PartialEq` is dropped, and the next read has it again
/// ([`update_in_check`]).
fn settle_dep(id: NodeId) {
    let i = id.index;
    let changed = with(|rt| rt.flags(i) & flag::DIRTY != 0) || check_dirty(id);
    // The check ran getters, which may have disposed it.
    if with(|rt| rt.live(id).is_none()) {
        return;
    }
    if !changed {
        with(|rt| {
            let f = rt.flags(i);
            rt.set_flags(i, f & !flag::PENDING);
        });
    } else if update_in_check(id) {
        with(|rt| {
            let subs = rt.live(id).map_or(NONE, |n| n.subs);
            if subs != NONE {
                rt.shallow_propagate(subs);
            }
        });
    }
}

/// The enclosing write restriction, restored on return or unwind.
struct Marked(Option<(u64, Pure)>);

impl Marked {
    fn enter(pure: Option<Pure>) -> Self {
        Self(with(|rt| {
            let outer = rt.rendering;
            // A nested render or effect flush cannot lift a getter's write restriction.
            if !matches!(outer, Some((_, Pure::BindGetter))) || matches!(pure, Some(Pure::BindGetter)) {
                rt.rendering = pure.map(|p| {
                    assert!(rt.renders_run < u64::MAX, "reactive read-only scope IDs exhausted");
                    rt.renders_run = rt.renders_run.saturating_add(1);
                    (rt.renders_run, p)
                });
            }
            outer
        }))
    }
}

impl Drop for Marked {
    fn drop(&mut self) {
        let outer = self.0;
        try_with(|rt| rt.rendering = outer);
    }
}

/// Reject writes to existing signals from a bind getter, and in debug
/// builds from a render or computed getter, before the signal changes.
pub(crate) fn check_write(signal: NodeId) {
    with(|rt| {
        // Its own comparison may have disposed it.
        if rt.live(signal).is_some() {
            rt.check_render_write(signal.index);
        }
    });
    #[cfg(debug_assertions)]
    if let Some(message) = with(|rt| {
        let node = rt.live(signal)?;
        if rt.cold.is_some() || node.state & state::CAPTURED == 0 {
            return None;
        }
        rt.snapshot_fault(signal)
    }) {
        misuse(&message);
    }
}

#[cfg(debug_assertions)]
enum BodyReads {
    Body {
        name: &'static str,
        sites: Vec<&'static Location<'static>>,
    },
    /// A captured computed depended on this node when its value was read.
    Computed(NodeId),
}

#[cfg(debug_assertions)]
impl Runtime {
    fn snapshot_fault(&self, source: NodeId) -> Option<String> {
        let mut pending = vec![source];
        let mut visited = crate::hash::Set::default();
        while let Some(id) = pending.pop() {
            if !visited.insert(id) {
                continue;
            }
            for read in self.captures.get(&id)?.values() {
                match read {
                    BodyReads::Computed(parent) => pending.push(*parent),
                    BodyReads::Body { name, sites } => {
                        let site = sites.first()?;
                        let node = self.live(id)?;
                        if id != source {
                            return Some(format!(
                                "stale snapshot in `{name}`: computed made at {} read at {site}, invalidated by {} (made at {})",
                                node.created_at,
                                self.signal_ref(source.index),
                                self.live(source)?.created_at
                            ));
                        }
                        let kind = if node.kind == Kind::Computed { "computed " } else { "" };
                        return Some(format!(
                            "stale snapshot in `{name}`: {kind}{} (made at {}) read at {site}",
                            self.signal_ref(id.index),
                            node.created_at
                        ));
                    }
                }
            }
        }
        None
    }

    pub(crate) fn capture(&mut self, signal: NodeId, site: &'static Location<'static>) {
        let Some((owner, name)) = self.body else { return };
        if self.active_sub.is_some()
            || self.cold.is_some()
            || self.live(owner).is_none()
            || self.live(signal).is_none()
            || matches!(self.rendering, Some((_, Pure::BindGetter)))
        {
            return;
        }
        let first = self.live(signal).is_some_and(|n| n.state & state::CAPTURED == 0);
        let reads = self
            .captures
            .entry(signal)
            .or_default()
            .entry((owner.index, owner.generation))
            .or_insert_with(|| BodyReads::Body {
                name,
                sites: Vec::new(),
            });
        if let BodyReads::Body { sites, .. } = reads
            && !sites.contains(&site)
        {
            sites.push(site);
        }
        self.body_signals.entry(owner).or_default().insert(signal);
        if let Some(node) = self.live_mut(signal) {
            node.state |= state::CAPTURED;
        }
        if first && self.live(signal).is_some_and(|n| n.kind == Kind::Computed) {
            self.capture_inputs(signal);
        }
    }

    /// Index the actual dependencies of the cached value. Any write that could change
    /// them is rejected before mutation, so repeated reads share this index.
    fn capture_inputs(&mut self, root: NodeId) {
        let mut pending = vec![root];
        while let Some(computed) = pending.pop() {
            let mut link = self.live(computed).map_or(NONE, |n| n.deps);
            while link != NONE {
                let index = self.l(link).dep;
                link = self.l(link).next_dep;
                let Some(input) = self.id_of(index) else { continue };
                let Some(node) = self.live_mut(input) else { continue };
                if !matches!(node.kind, Kind::Signal | Kind::Computed) {
                    continue;
                }
                if node.kind == Kind::Computed && node.state & state::CAPTURED == 0 {
                    pending.push(input);
                }
                node.state |= state::CAPTURED;
                self.captures
                    .entry(input)
                    .or_default()
                    .insert((computed.index, computed.generation), BodyReads::Computed(computed));
                self.body_signals.entry(computed).or_default().insert(input);
            }
        }
    }

    fn forget_captures(&mut self, id: NodeId) {
        let mut retiring = Vec::new();
        let mut owner = Some(id);
        while let Some(id) = owner {
            if let Some(signals) = self.body_signals.remove(&id) {
                for signal in signals {
                    if let Some(bodies) = self.captures.get_mut(&signal) {
                        bodies.remove(&(id.index, id.generation));
                        if bodies.is_empty() {
                            self.captures.remove(&signal);
                            if let Some(node) = self.live_mut(signal) {
                                node.state &= !state::CAPTURED;
                                if node.kind == Kind::Computed {
                                    retiring.push(signal);
                                }
                            }
                        }
                    }
                }
            }
            owner = retiring.pop();
        }
        if let Some(bodies) = self.captures.remove(&id) {
            for (index, generation) in bodies.into_keys() {
                if let Some(owner) = self.id_of(index).filter(|owner| owner.generation == generation)
                    && let Some(signals) = self.body_signals.get_mut(&owner)
                {
                    signals.remove(&id);
                    if signals.is_empty() {
                        self.body_signals.remove(&owner);
                    }
                }
            }
        }
    }
}

/// Run setup under its scope. The untracked guard restores the enclosing
/// body across nested setup, callback entry, or unwind.
pub(crate) fn body<R>(scope: super::Scope, name: &'static str, f: impl FnOnce() -> R) -> R {
    scope.run(|| {
        rendering(name, || {
            let guard = OwnerGuard::enter(None, false);
            #[cfg(debug_assertions)]
            let mut guard = guard;
            #[cfg(debug_assertions)]
            {
                guard.building = Some(scope.id());
                building(scope.id(), name);
            }
            let result = f();
            #[cfg(debug_assertions)]
            {
                guard.building = None;
            }
            drop(guard);
            result
        })
    })
}

/// The body of `scope`'s component `name` being built ([`body`]); debug
/// only, out of line and not generic (GUI-MONO, D269).
#[cfg(debug_assertions)]
#[inline(never)]
fn building(scope: NodeId, name: &'static str) {
    with(|rt| rt.body = Some((scope, name)));
}

/// A callback's reads belong to the callback, even when setup called it synchronously.
#[cfg(debug_assertions)]
pub(crate) fn outside_body<R>(f: impl FnOnce() -> R) -> R {
    // The read is not generic (GUI-MONO, D264 form G): one copy, whatever `f`.
    let _guard = if in_body() {
        Some(OwnerGuard::enter(None, false))
    } else {
        None
    };
    f()
}

/// Whether a body is being built with no reader running.
#[cfg(debug_assertions)]
fn in_body() -> bool {
    let _allocating = crate::engine::Allocating::enter();
    with(|rt| rt.body.is_some() && rt.active_sub.is_none())
}

/// Run a bind getter in the current reader, permitting writes only to signals it creates.
/// The engine enters it by its guard ([`BindGetting`]); the closure form is the tests'.
#[cfg(test)]
pub(crate) fn bind_getter<R>(f: impl FnOnce() -> R) -> R {
    let _getting = BindGetting::enter();
    f()
}

/// A bind getter's scope as a guard, for generic code (GUI-MONO, D264 form G):
/// held, writes are refused but to signals made under it.
pub(crate) struct BindGetting(#[expect(dead_code, reason = "held for its drop")] Marked);

impl BindGetting {
    pub(crate) fn enter() -> Self {
        Self(Marked::enter(Some(Pure::BindGetter)))
    }
}

/// The first run of new effect `id`: now, or once the render or setup making
/// it returns (it is not the render's; Vue's pre-flush, Solid's
/// `createEffect`).
pub(crate) fn first_run_or_defer(id: NodeId) {
    // An effect made anywhere in a cold frame (a render, a binding, paint)
    // never runs: the frame is thrown away. The engine's own scheduling,
    // not a read of a Shared init: the effect's run reads what it reads,
    // each read checked ([`crate::engine::no_forked_read`]).
    #[cfg(debug_assertions)]
    if crate::engine::is_cold() {
        return;
    }
    let deferred = with(|rt| {
        if rt.in_render > 0 {
            rt.deferred.push(id);
            return true;
        }
        rt.held_first(id.index)
    });
    if !deferred {
        first_run(id);
    }
}

impl Runtime {
    /// Whether the first run of new effect `i` is held (ADR-0036: made
    /// under a frozen owner, or under a control node whose commit is
    /// pending), as every later run is: then it waits in `held`, marked
    /// dirty, and runs on its release, or never if its owner goes.
    fn held_first(&mut self, i: usize) -> bool {
        if !self.gate || self.hold_of_run(i).is_none() {
            return false;
        }
        let f = self.flags(i);
        self.set_flags(i, f | flag::DIRTY);
        self.hold_run(i);
        true
    }
}

/// The first run of a new effect. What its writes wake runs once it is
/// over, as in a rerun, where the flush reaches it after: run inside it, an
/// effect's answer to what it wrote would be taken for its own write, and
/// it would keep the value from before (T-094). A panic of it goes on once
/// they ran, as in a flush, and all of it is one turn, as a flush is: what
/// its run settles may run a cleanup, whose panic goes to the turn.
pub(crate) fn first_run(id: NodeId) {
    crate::engine::in_turn(|_| {
        let hold = BatchGuard::new();
        let mut all = crate::engine::Gather::new();
        all.run(|| run_effect_body(id));
        all.run(|| drop(hold));
        all.finish();
    });
}

/// Effect `id`, not run yet, runs again when a run of it changed what it
/// read ([`Node::follows_own_writes`]).
pub(crate) fn follow_own_writes(id: NodeId) {
    with(|rt| {
        if let Some(n) = rt.live_mut(id) {
            n.follows_own_writes = true;
        }
    });
}

/// `run(e)` of alien-signals: run the effect when one of its deps changed.
///
/// By id, asked again after each piece of app code (the check's getters, the
/// cleanups): any of it may dispose the effect, and what is made next takes
/// the slot.
fn run(id: NodeId) {
    let i = id.index;
    // Held by the gate (ADR-0036: frozen, or an effect under a pending
    // control node): it waits in `held`, its flags as they are; one
    // branch when nothing is frozen or pending.
    let Some((flags, held)) = with(|rt| {
        // Disposed since it was queued: nothing to run.
        let flags = rt.live(id)?.flags;
        let held = rt.gate && rt.hold_of_run(i).is_some();
        if held {
            rt.hold_run(i);
        }
        Some((flags, held))
    }) else {
        return;
    };
    if held {
        return;
    }
    let dirty = flags & flag::DIRTY != 0 || (flags & flag::PENDING != 0 && check_dirty(id));
    let Some(render) = with(|rt| rt.live(id).map(|n| n.kind == Kind::Render)) else {
        return;
    };
    if dirty && render {
        // Marked, not run: it stays dirty (and is not notified again) until
        // the frame renders it through `track_render`.
        let mark = with(|rt| {
            rt.set_flags(i, flag::DIRTY);
            rt.node(i).and_then(|n| n.run.clone().map(|run| (run, n.site, n.cause)))
        });
        if let Some((mark, site, cause)) = mark {
            // Its mark runs for the write that woke it (ADR-0051 §3.2,
            // FIELD-ATTR): a layout tracker's mark keeps that cause on the
            // node it marks. Peeked, not taken: the tracked run spends it.
            let _why = crate::profile::wire::enter(site, cause);
            untracked_call(|| mark());
        }
        return;
    }
    if dirty {
        let go = with(|rt| {
            if !rt.may_run(i) {
                return false;
            }
            rt.before_rerun(i);
            true
        });
        if !go {
            stop(id);
            return;
        }
        settle();
        // A cleanup may have disposed the effect.
        if with(|rt| rt.live(id).is_some_and(|n| n.flags != flag::NONE)) {
            run_effect_body(id);
        }
    } else {
        with(|rt| {
            if rt.node(i).is_some_and(|n| n.deps != NONE) {
                let f = rt.flags(i);
                rt.set_flags(i, flag::WATCHING | (f & flag::HAS_CHILD));
            }
            // Its notification was a maybe that came to nothing (a computed
            // it reads gave an equal value): the pending it made goes too
            // (GUI-SHOW-DEDUP).
            rt.unmark_pending(i);
            rt.forget_mark(i);
        });
    }
}

/// Effect `id` ran too often in this update ([`Runtime::may_run`]): it is
/// let go, and hears the next one.
fn stop(id: NodeId) {
    settle_reads(id, with(|rt| rt.recoveries));
    with(|rt| {
        // A getter run just now may have disposed it.
        let Some(f) = rt.live(id).map(|n| n.flags) else { return };
        rt.set_flags(id.index, (f & !(flag::DIRTY | flag::PENDING)) | flag::WATCHING);
        rt.forget_mark(id.index);
    });
}

/// Bring dep `id` up to date inside a check; whether it changed. A computed
/// that panics here is left `FAILED` (its run's guard) and counts as
/// changed: the check does not decide what its panic means. The reader is
/// dirty and runs, and its own read runs the computed again, in the reader,
/// which catches the panic or lets it go on (failure class 1; EPHYRA-FIX
/// r2, decision A). This panic is dropped, so the writer never sees one
/// that app code catches.
fn update_in_check(id: NodeId) -> bool {
    let failed_before = with(|rt| rt.live(id).is_some_and(|n| n.flags & flag::FAILED != 0));
    match crate::engine::attempt(|| update(id)) {
        Ok(changed) => changed,
        Err(failure) => {
            failure.dismiss();
            // Failing again is no change: its readers were made dirty when
            // it first failed (`RunGuard`), and saw that panic.
            !failed_before
        }
    }
}

/// Ends a check that unwinds for a cause other than a computed's panic,
/// which [`update_in_check`] catches: a signal's `PartialEq` that panics,
/// hostile code that gets a fault. The computeds it descended into, and
/// the node it checks if a computed, are `FAILED` rather than `PENDING` or
/// `DIRTY`, and the effect or render it checks watches again. A pending or
/// dirty node stops a propagation, its readers presumed told; theirs were
/// not, as the check never finished.
struct CheckGuard {
    base: usize,
    /// The nodes from the one checked down to the reader of the link the
    /// walk is at. By id: app code run on the way may dispose any of them.
    path: smallvec::SmallVec<[NodeId; 8]>,
}

impl Drop for CheckGuard {
    fn drop(&mut self) {
        if !std::thread::panicking() {
            return;
        }
        try_with(|rt| {
            // `DIRTY` too: the check may have marked it so (a dep it shares
            // with the computed that panicked changed), and a dirty node
            // stops a propagation as a pending one does.
            rt.stack.truncate(self.base);
            for &id in &self.path {
                let Some((kind, f)) = rt.live(id).map(|n| (n.kind, n.flags)) else {
                    continue;
                };
                match kind {
                    Kind::Computed => {
                        rt.set_flags(id.index, (f & !(flag::PENDING | flag::DIRTY)) | flag::FAILED);
                    }
                    Kind::Effect | Kind::Render if f != flag::NONE => {
                        rt.set_flags(id.index, flag::WATCHING | (f & flag::HAS_CHILD));
                        rt.forget_mark(id.index);
                    }
                    Kind::Effect | Kind::Render | Kind::Signal | Kind::Scope => {}
                }
            }
        });
    }
}

/// `checkDirty` of alien-signals, borrowing the runtime per step so a
/// computed's getter can run between steps.
///
/// Whether a dep of pending node `id` changed. App code run on the way (a
/// getter, a `PartialEq`) may free the links the walk stands on: it disposes
/// a node on the way, or the only reader of one, which then lets go of what
/// it read. The walk is then cut ([`Runtime::cut`]) and starts again: what it
/// settled stays settled, and what it found out is marked. Links freed
/// elsewhere (of the nodes a getter's last run made) do not count.
///
/// It ends: a walk stands only on nodes that are pending and not dirty, and
/// each cut leaves one of them disposed, computed again or dirty. So there is
/// one fewer to stand on, unless app code run on the way makes one pending
/// again: a recovery ([`recovered`]), or a getter's write, which a release
/// build lets through. For those the walks are bounded. Past the bound the
/// answer is "changed", which is always safe: the node runs, and brings what
/// it reads up to date itself.
fn check_dirty(id: NodeId) -> bool {
    for _ in 0..RECURSION_LIMIT {
        match check_walk(id) {
            Some(dirty) => return dirty,
            None if with(|rt| rt.live(id).is_none()) => return false,
            None => {}
        }
    }
    true
}

impl Runtime {
    /// Whether app code run for `dep`, read by the last node of `path`
    /// through `link`, freed a link the walk of `path` stands on; the links
    /// between its nodes are on the stack from `base`.
    ///
    /// By what each link joins, not by who is alive: a computed whose only
    /// reader went lives on, its links freed, and may have taken others.
    ///
    /// Cut there, a node that was still pending is dirty: what it waited to
    /// hear of came through the link it lost. One computed again meanwhile
    /// is not pending, and stays as it is. And if `dep` `changed`, its
    /// pending readers are dirty, as at any change.
    fn cut(&mut self, base: usize, path: &[NodeId], link: usize, dep: NodeId, changed: bool) -> bool {
        let links = self.stack.get(base..).unwrap_or_default().iter().copied().chain([link]);
        let below = path.iter().skip(1).copied().chain([dep]);
        let lost: smallvec::SmallVec<[NodeId; 4]> = path
            .iter()
            .copied()
            .zip(below)
            .zip(links)
            .filter(|&((sub, dep), link)| !self.joins(link, dep, sub))
            .map(|((sub, _), _)| sub)
            .collect();
        if lost.is_empty() {
            return false;
        }
        for sub in lost {
            if let Some(f) = self.live(sub).map(|n| n.flags)
                && f & flag::PENDING != 0
            {
                self.set_flags(sub.index, f | flag::DIRTY);
            }
        }
        let subs = self.live(dep).map_or(NONE, |n| n.subs);
        if changed && subs != NONE {
            self.shallow_propagate(subs);
        }
        true
    }

    /// Whether `link` joins live `dep` to its live reader `sub`.
    fn joins(&self, link: usize, dep: NodeId, sub: NodeId) -> bool {
        let l = self.l(link);
        l.dep == dep.index && l.sub == sub.index && self.live(dep).is_some() && self.live(sub).is_some()
    }
}

/// One walk of [`check_dirty`]; `None` when it was cut.
fn check_walk(id: NodeId) -> Option<bool> {
    let (base, start, mut unlinks) = with(|rt| {
        let n = rt.live(id);
        (rt.stack.len(), n.map_or(NONE, |n| n.deps), rt.unlinks)
    });
    if start == NONE {
        return Some(with(|rt| rt.live(id).is_some_and(|n| n.flags & flag::DIRTY != 0)));
    }
    let mut walk = CheckGuard {
        base,
        path: smallvec::smallvec![id],
    };
    // Dep `dep`, read through `link` by the last of `path`, brought up to
    // date: whether it changed, or `None` when the walk is cut.
    let mut settled = |dep: usize, link: usize, path: &[NodeId]| -> Option<bool> {
        let Some(dep) = with(|rt| rt.id_of(dep)) else {
            return Some(false);
        };
        let changed = update_in_check(dep);
        with(|rt| {
            if rt.unlinks != unlinks {
                if rt.cut(base, path, link, dep, changed) {
                    rt.stack.truncate(base);
                    return None;
                }
                unlinks = rt.unlinks;
            }
            Some(changed)
        })
    };
    let mut link = start;
    let mut sub = id.index;
    let mut depth: u32 = 0;
    let mut dirty = false;
    'top: loop {
        enum Step {
            Dirty,
            Update(usize),
            Descend(usize),
            Next,
        }
        let step = with(|rt| {
            let dep = rt.l(link).dep;
            let flags = rt.flags(dep);
            if rt.flags(sub) & flag::DIRTY != 0 {
                Step::Dirty
            } else if flags & flag::MUTABLE != 0 && flags & (flag::DIRTY | flag::FAILED) != 0 {
                Step::Update(dep)
            } else if flags & (flag::MUTABLE | flag::PENDING) == flag::MUTABLE | flag::PENDING {
                rt.stack.push(link);
                Step::Descend(dep)
            } else {
                Step::Next
            }
        });
        match step {
            Step::Dirty => dirty = true,
            Step::Update(dep) => {
                if settled(dep, link, &walk.path)? {
                    with(|rt| {
                        let subs = rt.node(dep).map_or(NONE, |n| n.subs);
                        if subs != NONE && rt.l(subs).next_sub != NONE {
                            rt.shallow_propagate(subs);
                        }
                    });
                    dirty = true;
                }
            }
            Step::Descend(dep) => {
                link = with(|rt| rt.node(dep).map_or(NONE, |n| n.deps));
                sub = dep;
                depth = depth.saturating_add(1);
                if link == NONE {
                    // A pending computed with no deps cannot have changed.
                    link = with(|rt| rt.stack.pop().unwrap_or(NONE));
                    sub = with(|rt| rt.l(link).sub);
                    depth = depth.saturating_sub(1);
                } else {
                    walk.path.extend(with(|rt| rt.id_of(dep)));
                    continue;
                }
            }
            Step::Next => {}
        }

        if !dirty {
            let next_dep = with(|rt| rt.l(link).next_dep);
            if next_dep != NONE {
                link = next_dep;
                continue;
            }
        }

        while depth > 0 {
            depth = depth.saturating_sub(1);
            link = with(|rt| rt.stack.pop().unwrap_or(NONE));
            walk.path.pop();
            if dirty {
                if settled(sub, link, &walk.path)? {
                    with(|rt| {
                        let subs = rt.node(sub).map_or(NONE, |n| n.subs);
                        if subs != NONE && rt.l(subs).next_sub != NONE {
                            rt.shallow_propagate(subs);
                        }
                    });
                    sub = with(|rt| rt.l(link).sub);
                    continue;
                }
                dirty = false;
            } else {
                with(|rt| {
                    let f = rt.flags(sub);
                    rt.set_flags(sub, f & !flag::PENDING);
                });
            }
            sub = with(|rt| rt.l(link).sub);
            let next_dep = with(|rt| rt.l(link).next_dep);
            if next_dep != NONE {
                link = next_dep;
                continue 'top;
            }
        }

        with(|rt| rt.stack.truncate(base));
        return Some(dirty && with(|rt| rt.flags(sub)) != flag::NONE);
    }
}

/// `update` of alien-signals: bring dep `id` up to date; whether it changed.
fn update(id: NodeId) -> bool {
    let kind = with(|rt| rt.live(id).map(|n| n.kind));
    match kind {
        Some(Kind::Computed) => update_computed(id),
        Some(Kind::Signal) => update_signal(id),
        Some(Kind::Scope | Kind::Effect | Kind::Render) => {
            with(|rt| rt.set_flags(id.index, flag::MUTABLE));
            true
        }
        None => false,
    }
}

/// `updateSignal` of alien-signals: signal `id` was written since it was
/// last checked; whether its value now differs from the one before (a value
/// written and written back within a batch did not change). Its check is app
/// code, which may dispose it: the caller asks for it again by id.
fn update_signal(id: NodeId) -> bool {
    let i = id.index;
    let found = with(|rt| {
        let n = rt.live(id)?;
        let value = n.value.clone()?;
        // A cold frame's copy of a live signal: its check would write the
        // live value's record of what it was; changed, as far as it knows.
        #[cfg(debug_assertions)]
        let check = if rt.inherited(i) { None } else { n.check };
        #[cfg(not(debug_assertions))]
        let check = n.check;
        rt.set_flags(i, flag::MUTABLE);
        Some((value, check))
    });
    match found {
        Some((value, Some(check))) => check(&*value),
        Some((_, None)) => true,
        None => false,
    }
}

/// Before signal `id` is read: if it was written since it was last checked,
/// check it, and if it changed, its pending readers are dirty.
pub(crate) fn settle_signal(id: NodeId) {
    if with(|rt| rt.live(id).is_none_or(|n| n.flags & flag::DIRTY == 0)) {
        return;
    }
    if update_signal(id) {
        with(|rt| {
            let subs = rt.live(id).map_or(NONE, |n| n.subs);
            if subs != NONE {
                rt.shallow_propagate(subs);
            }
        });
    }
}

/// Whether signal `i` was written since it was last checked.
pub(crate) fn is_dirty(rt: &Runtime, i: usize) -> bool {
    rt.flags(i) & flag::DIRTY != 0
}

/// Bring computed `id` up to date before it is read (`computedOper`). When
/// it may compute, the batch it returns is held until the reader has
/// linked `i`: what the computing queued (a recovery, [`recovered`]) runs
/// then, so a write it makes that reaches `i` reaches that reader too. Up
/// to date, it opens none.
///
/// A recovery is the one write made inside a getter. One made while `i`
/// computes, by a dep `i` reads, can change a dep `i` read before it: `i`
/// is then pending again, its value mixed, and its reader not yet linked
/// for the propagation to reach (seeded generator, seed 607 of 3000). So
/// `i` computes again before it is read, as long as its computing
/// recovered something and left it pending or dirty. A getter's ordinary
/// write (refused in debug builds) does not repeat it; each repeat needs a
/// computed that failed and computes cleanly again.
#[must_use = "dropped only once the reader has linked the computed"]
pub(crate) fn refresh_computed(id: NodeId) -> Option<RunBatch> {
    let i = id.index;
    #[cfg(debug_assertions)]
    with(|rt| rt.distrust(i));
    let flags = with(|rt| rt.flags(i));
    let batch = (flags & (flag::DIRTY | flag::FAILED | flag::PENDING) != 0 || flags == flag::NONE).then(RunBatch::new);
    let mut flags = flags;
    loop {
        let recoveries = with(|rt| rt.recoveries);
        refresh_once(id, flags);
        let again = with(|rt| {
            flags = rt.live(id).map_or(flag::NONE, |n| n.flags);
            rt.recoveries != recoveries && flags & (flag::DIRTY | flag::PENDING) != 0
        });
        if !again {
            return batch;
        }
    }
}

/// One `computedOper` refresh of computed `id`, whose flags were `flags`. A
/// getter run here may dispose it: its reader then finds it gone.
fn refresh_once(id: NodeId, flags: u8) {
    if flags & (flag::DIRTY | flag::FAILED) != 0
        || (flags & flag::PENDING != 0 && {
            let dirty = check_dirty(id);
            if !dirty {
                with(|rt| {
                    if let Some(f) = rt.live(id).map(|n| n.flags) {
                        rt.set_flags(id.index, f & !flag::PENDING);
                    }
                });
            }
            dirty
        })
    {
        if update_computed(id) {
            with(|rt| {
                let subs = rt.live(id).map_or(NONE, |n| n.subs);
                if subs != NONE {
                    rt.shallow_propagate(subs);
                }
            });
        }
    } else if flags == flag::NONE {
        // First read: compute without comparing.
        update_computed(id);
    }
}

pub(crate) type LayoutSites = smallvec::SmallVec<[&'static Location<'static>; 4]>;
type CutLists = smallvec::SmallVec<[Option<&'static Location<'static>>; 1]>;

/// Commands can run under an effect or a binding. Keep the allocation
/// owner and suspend only its dependency collection, even on unwind.
struct Command {
    _untracked: OwnerGuard,
    #[cfg(debug_assertions)]
    caller: Option<(NodeId, usize, &'static str)>,
}

impl Drop for Command {
    fn drop(&mut self) {
        #[cfg(debug_assertions)]
        if let Some((id, before, name)) = self.caller
            && try_with(|rt| rt.live(id).is_some_and(|n| n.deps_tail != before)) == Some(true)
        {
            eprintln!("gui: scroll command {name} subscribed its caller");
            crate::field::fault("scroll-command-subscription", name, "layout");
        }
    }
}

struct FeedbackPass {
    // A watcher may execute under a different ambient window from the
    // one whose layout is being settled.
    window: crate::focus::WindowId,
    writers: LayoutSites,
    /// The lists that end the frame wanting another window or offset, by
    /// where their rows are declared.
    cut: CutLists,
    requested: bool,
    deferred: Vec<Box<dyn FnOnce()>>,
    round: Round,
    /// An earlier round of the frame holds outputs for the next one.
    held: bool,
    /// A list took one of the rounds kept for lists.
    list_round: bool,
}

/// What may still lay out again after a round of the frame's layout loop.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Round {
    /// Whatever changed.
    Open,
    /// A list that wants another window or offset, nothing else.
    Lists,
    /// Nothing: the frame is drawn as it is.
    Last,
}

/// Observe only the synchronous flush. Restore an outer frame's
/// observation on re-entry or unwind.
pub(crate) struct LayoutFeedback(Option<FeedbackPass>);

impl LayoutFeedback {
    pub(crate) fn command(_name: &'static str) -> impl Drop {
        let guard = OwnerGuard::enter(None, false);
        #[cfg(debug_assertions)]
        let caller = with(|rt| {
            let id = guard.prev_sub?;
            Some((id, rt.live(id)?.deps_tail, _name))
        });
        Command {
            _untracked: guard,
            #[cfg(debug_assertions)]
            caller,
        }
    }

    /// A list or handle request can need a pass even when it does
    /// not change the viewport's tracked inputs.
    pub(crate) fn requested(window: crate::focus::WindowId) {
        with(|rt| {
            if let Some(pass) = &mut rt.feedback
                && pass.window == window
            {
                pass.requested = true;
            }
        });
    }

    pub(crate) fn has_request(&self) -> bool {
        with(|rt| rt.feedback.as_ref().is_some_and(|p| p.requested))
    }

    /// Only used at the limit. The window takes this queue before
    /// leaving feedback and drains it before its next first layout.
    pub(crate) fn defer(f: Box<dyn FnOnce()>) {
        with(|rt| {
            if let Some(pass) = &mut rt.feedback {
                pass.deferred.push(f);
            }
        });
    }

    pub(crate) fn take_deferred(&self) -> Vec<Box<dyn FnOnce()>> {
        with(|rt| {
            rt.feedback
                .as_mut()
                .map(|p| std::mem::take(&mut p.deferred))
                .unwrap_or_default()
        })
    }

    pub(crate) fn active_for(window: crate::focus::WindowId) -> bool {
        with(|rt| rt.feedback.as_ref().is_some_and(|pass| pass.window == window))
    }

    /// Only publish while there is budget to lay out a dependent node.
    pub(crate) fn can_relayout() -> bool {
        with(|rt| {
            rt.feedback
                .as_ref()
                .is_none_or(|pass| matches!(pass.round, Round::Open))
        })
    }

    /// A list wants another window or offset than it was laid out with:
    /// whether it gets a round for it. The one place that lets a frame go
    /// past the rounds everything shares; only a list's layout step asks.
    pub(crate) fn ask_round() -> bool {
        with(|rt| match &mut rt.feedback {
            Some(pass) => {
                let granted = pass.round != Round::Last;
                pass.list_round |= granted;
                granted
            }
            None => true,
        })
    }

    pub(crate) fn list_round(&self) -> bool {
        with(|rt| rt.feedback.as_ref().is_some_and(|p| p.list_round))
    }

    /// Whether this frame holds outputs for the next one.
    pub(crate) fn holds() -> bool {
        with(|rt| {
            rt.feedback
                .as_ref()
                .is_some_and(|pass| pass.held || !pass.deferred.is_empty())
        })
    }

    /// `held`: an earlier round of the frame holds outputs already.
    pub(crate) fn begin(round: Round, held: bool) -> Self {
        Self(with(|rt| {
            rt.feedback.replace(FeedbackPass {
                window: crate::focus::window_id(),
                writers: LayoutSites::new(),
                cut: CutLists::new(),
                requested: false,
                deferred: Vec::new(),
                round,
                held,
                list_round: false,
            })
        }))
    }

    /// The list of rows declared at `of` ends the frame unsettled.
    pub(crate) fn cut(of: Option<&'static Location<'static>>) {
        with(|rt| {
            if let Some(pass) = &mut rt.feedback {
                pass.cut.push(of);
            }
        });
    }

    pub(crate) fn take_cut(&self) -> CutLists {
        with(|rt| {
            rt.feedback
                .as_mut()
                .map(|pass| std::mem::take(&mut pass.cut))
                .unwrap_or_default()
        })
    }

    /// The signals written in a layout that nothing was sure to follow,
    /// since this was last asked.
    pub(crate) fn take_unsettled() -> LayoutSites {
        with(|rt| std::mem::take(&mut rt.unsettled))
    }

    pub(crate) fn finish(self) -> LayoutSites {
        with(|rt| rt.feedback.take().map(|pass| pass.writers).unwrap_or_default())
    }
}

impl Drop for LayoutFeedback {
    fn drop(&mut self) {
        try_with(|rt| rt.feedback = self.0.take());
    }
}

/// Run the queued effects, unless a flush is running already (it will reach
/// them): no flush nests in another.
pub(crate) fn flush() {
    // What the gate held and lets go now joins the queue, in the order it
    // fell due (ADR-0036): once per change of the hold state.
    try_with(Runtime::release_held);
    // The effects run in a turn (ADR-0015, no bare mode): the one under
    // way, or, a write made with none (a test's top level), one of the
    // current window's, so their panics have one arbiter.
    if !crate::engine::dispatching()
        && !crate::engine::forking()
        && try_with(|rt| rt.queued.len() > rt.notify_index && !rt.flushing).unwrap_or(false)
    {
        crate::engine::in_turn(|_| flush());
        return;
    }
    let start = with(|rt| {
        // A cold frame runs no effect: what it queued is dropped.
        #[cfg(debug_assertions)]
        if rt.cold.is_some() {
            rt.queued.clear();
            rt.notify_index = 0;
            return false;
        }
        if rt.flushing {
            return false;
        }
        rt.flushing = true;
        rt.epoch = rt.epoch.wrapping_add(1);
        true
    });
    if !start {
        return;
    }
    let guard = FlushGuard;
    // A panicking effect does not stop the others: the flush goes on and the
    // first panic is raised again at its end (Vue's `callWithErrorHandling`).
    // Inside a dispatch, each goes to the dispatch's one arbiter as it is
    // caught: a later effect may dispatch again (input to another window)
    // and panic there, and the first in time must stay first.
    let mut all = crate::engine::Gather::new();
    loop {
        let next = with(|rt| {
            let e = rt.queued.get(rt.notify_index).copied()?;
            rt.notify_index = rt.notify_index.saturating_add(1);
            Some(e)
        });
        let Some(e) = next else { break };
        // An engine commit step publishes all its writes at once: an effect
        // run inside one would read it half done (`engine::commit`).
        debug_assert!(
            !crate::engine::in_commit(),
            "an effect ran inside an engine commit step: its writes are not one batch"
        );
        all.run(|| run(e));
    }
    drop(guard);
    all.finish();
}

/// Run what is queued when no batch is open: the effects a batch left as a
/// panic unwound it ([`BatchGuard`]), run by the dispatch that caught the
/// panic ([`crate::engine::call_out`]) before it goes on.
pub(crate) fn flush_unbatched() {
    if try_with(|rt| rt.batch_depth == 0 && rt.queued.len() > rt.notify_index).unwrap_or(false) {
        flush();
    }
}

/// The structure commit of the control node whose scope is `scope` starts
/// (K4d r1, A): it is no longer pending.
pub(crate) fn begin_structure(scope: NodeId) {
    with(|rt| rt.begin_structure(scope));
}

/// The structure commit of the control node whose scope is `scope` is
/// whole (ADR-0026 frame step 2, D037; K4d r1, A): what was parked for it,
/// and for it alone, runs now, in the order it was due, a frozen or
/// disposed one skipped, one still under another pending node parked
/// again there.
pub(crate) fn end_structure(scope: NodeId) {
    if with(|rt| rt.end_structure(scope)) {
        flush();
    }
}

/// Whether a control node's source changed and its commit has not run.
pub(crate) fn structure_pending() -> bool {
    with(|rt| rt.structure_pending != 0)
}

/// Whether `id` names a live frozen node.
pub(crate) fn is_frozen(id: NodeId) -> bool {
    try_with(|rt| rt.live(id).is_some_and(|n| n.state & state::FROZEN != 0)).unwrap_or(false)
}

/// Make live render node `tracker` the source tracker of the control node
/// whose scope is `scope` ([`state::STRUCTURE`]): its notification marks
/// that scope, and only it, pending.
pub(crate) fn mark_structure(tracker: NodeId, scope: NodeId) {
    with(|rt| {
        let live = rt.live_mut(tracker).is_some_and(|n| {
            n.state |= state::STRUCTURE;
            true
        });
        if live {
            rt.structures.insert(tracker.index, scope);
        }
    });
}

/// Give live node `id` the state bits `bits` (a control node's scope its
/// [`state::CONTROLLED`]).
pub(crate) fn mark_state(id: NodeId, bits: u8) {
    with(|rt| {
        if let Some(n) = rt.live_mut(id) {
            n.state |= bits;
        }
    });
}

/// Ends a flush: on return or while a panic unwinds, effects still queued
/// watch again (they run on the next write) and the queue empties.
struct FlushGuard;

impl Drop for FlushGuard {
    fn drop(&mut self) {
        try_with(|rt| {
            while let Some(&e) = rt.queued.get(rt.notify_index) {
                rt.notify_index = rt.notify_index.saturating_add(1);
                if let Some(f) = rt.live(e).map(|n| n.flags) {
                    rt.set_flags(e.index, f | flag::WATCHING | flag::RECURSED);
                }
            }
            rt.queued.clear();
            rt.notify_index = 0;
            rt.flushing = false;
        });
    }
}

pub(crate) fn start_batch() {
    with(|rt| rt.batch_depth = rt.batch_depth.saturating_add(1));
}

pub(crate) fn end_batch() {
    let flush_now = with(|rt| {
        rt.batch_depth = rt.batch_depth.saturating_sub(1);
        rt.batch_depth == 0
    });
    if flush_now {
        flush();
    }
}

/// Ends a batch when dropped, on return or unwind.
pub(crate) struct BatchGuard;

impl BatchGuard {
    pub(crate) fn new() -> Self {
        start_batch();
        Self
    }
}

impl Drop for BatchGuard {
    fn drop(&mut self) {
        if std::thread::panicking() {
            // The effects queued stay queued, and run at the next flush.
            try_with(|rt| rt.batch_depth = rt.batch_depth.saturating_sub(1));
        } else if try_with(|_| ()).is_some() {
            end_batch();
        }
    }
}

/// `trigger` of alien-signals: run `f` reading through a temporary
/// subscriber, then wake what depends on each thing it read, as if each had
/// changed.
pub(crate) fn trigger(f: impl FnOnce(), created_at: &'static Location<'static>) {
    // The steps around `f` are fns of their own, not generic over it
    // (GUI-MONO, D269).
    let temp = trigger_reader(created_at);
    // One batch around it all: a write inside `f` and the wake after it run
    // what depends on them once.
    let _batch = BatchGuard::new();
    let collected = crate::engine::attempt(|| {
        let _restore = trigger_reading(temp);
        f();
        trigger_preflight(temp);
    });
    if let Err(failure) = collected {
        trigger_dispose(temp);
        failure.go_on();
    }
    trigger_wake(temp);
}

/// [`trigger`]'s reader, made.
fn trigger_reader(created_at: &'static Location<'static>) -> NodeId {
    with(|rt| rt.alloc(Kind::Scope, flag::WATCHING | flag::RECURSED_CHECK, created_at))
}

/// [`trigger`]'s reader, gone after `f` failed.
fn trigger_dispose(temp: NodeId) {
    with(|rt| rt.dispose(temp));
}

/// [`trigger`]'s reader `temp` made the running subscriber, until dropped.
fn trigger_reading(temp: NodeId) -> RestoreSub {
    let prev = with(|rt| rt.active_sub.replace(temp));
    RestoreSub(prev, crate::engine::UserCode::enter())
}

/// Preflight the whole batch [`trigger`]'s `temp` read before unlinking a
/// reader or delivering a notification.
fn trigger_preflight(temp: NodeId) {
    let mut link = with(|rt| rt.node(temp.index).map_or(NONE, |n| n.deps));
    while link != NONE {
        let (dep, next) = with(|rt| (rt.id_of(rt.l(link).dep), rt.l(link).next_dep));
        if let Some(dep) = dep {
            check_write(dep);
        }
        link = next;
    }
}

/// What [`trigger`]'s `temp` read woken, and `temp` gone.
fn trigger_wake(temp: NodeId) {
    with(|rt| {
        rt.set_flags(temp.index, flag::NONE);
        let mut link = rt.node(temp.index).map_or(NONE, |n| n.deps);
        while link != NONE {
            let dep = rt.l(link).dep;
            link = rt.unlink(link);
            let subs = rt.node(dep).map_or(NONE, |n| n.subs);
            if subs != NONE {
                let inner = rt.run_depth > 0;
                rt.propagate(subs, inner);
                rt.shallow_propagate(subs);
            }
        }
        rt.dispose(temp);
    });
    settle();
}

/// Restores the running subscriber; what runs meanwhile is user code
/// (ADR-0035 D4).
struct RestoreSub(Option<NodeId>, crate::engine::UserCode);

impl Drop for RestoreSub {
    fn drop(&mut self) {
        let prev = self.0;
        try_with(|rt| rt.active_sub = prev);
    }
}

/// Run `f` as render node `i`'s tracked run: what it reads is what the
/// render depends on from now on. The owner is left as it is (a render
/// creates no state of its own; ADR-0013).
pub(crate) fn track_render<R>(i: usize, f: impl FnOnce() -> R) -> R {
    let _guard = render_run(i);
    f()
}

/// Render node `i`'s tracked run entered ([`track_render`]): not generic
/// over the run (GUI-MONO, D269).
#[inline]
fn render_run(i: usize) -> RunGuard {
    with(|rt| {
        let mut why = (crate::profile::site::Site::ROOT, crate::profile::Cause::UNKNOWN);
        if let Some(n) = rt.node_mut(i) {
            n.deps_tail = NONE;
            n.flags = flag::WATCHING | flag::RECURSED_CHECK;
            why = (n.site, std::mem::take(&mut n.cause));
        }
        rt.cycle = rt.cycle.wrapping_add(1);
        rt.run_depth = rt.run_depth.saturating_add(1);
        // A body in the render phase; the binding just counted in layout
        // or paint; a frame's own tracker is no op (ADR-0051 §3.3).
        let rendering = rt.phase == Phase::Render;
        let id = rt.id_of(i);
        RunGuard {
            node: id,
            prev_sub: std::mem::replace(&mut rt.active_sub, id),
            prev_owner: rt.active_owner,
            effect: true,
            failed_before: false,
            recoveries_at: rt.recoveries,
            _user: crate::engine::UserCode::enter(),
            _op: crate::profile::wire::tracked(why.0, why.1, rendering),
        }
    })
}

/// Whether node `i` read anything in its last run.
pub(crate) fn has_deps(i: usize) -> bool {
    with(|rt| rt.node(i).is_some_and(|n| n.deps != NONE))
}

/// Move what node `from` read in its last run to node `to` (which has read
/// nothing): `to` is woken by those from now on, `from` by none of them. A
/// tracker made only once its first run is known to read something
/// (ADR-0013's per-node phase subscribers).
pub(crate) fn transfer_deps(from: usize, to: usize) {
    with(|rt| {
        rt.cycle = rt.cycle.wrapping_add(1);
        let cycle = rt.cycle;
        let mut link = rt.node(from).map_or(NONE, |n| n.deps);
        while link != NONE {
            let dep = rt.l(link).dep;
            rt.link(dep, to, cycle);
            link = rt.l(link).next_dep;
        }
        if let Some(n) = rt.node_mut(from) {
            n.deps_tail = NONE;
        }
        rt.purge_deps(from);
    });
    settle();
}

/// Start frame `frame`'s late-write record: reads from here on are this frame's.
pub(crate) fn begin_frame() {
    with(|rt| rt.frame = rt.frame.wrapping_add(1).max(1));
}

/// Run `f` as phase `phase` of the running frame; `settles` for a layout
/// pass another pass follows when it dirties what was read.
pub(crate) fn in_phase<R>(phase: Phase, settles: bool, f: impl FnOnce() -> R) -> R {
    struct Restore(Phase, bool);
    impl Drop for Restore {
        fn drop(&mut self) {
            let (phase, settles) = (self.0, self.1);
            try_with(|rt| {
                rt.phase = phase;
                rt.settles = settles;
            });
        }
    }
    /// The phase entered: not generic over `f` (GUI-MONO, D269).
    #[inline]
    fn enter(phase: Phase, settles: bool) -> Restore {
        with(|rt| {
            let r = Restore(rt.phase, rt.settles);
            rt.phase = phase;
            rt.settles = settles;
            r
        })
    }
    let _restore = enter(phase, settles);
    f()
}

/// Run `f`, the render (or setup) of component `name`: a live signal it
/// writes, one it did not make, panics in a debug build. The effects it
/// makes run once it returns, before its children resolve and before
/// layout; in a cold re-render they never run (they go with its scope).
pub(crate) fn rendering<R>(name: &'static str, f: impl FnOnce() -> R) -> R {
    struct Leave(usize);
    impl Drop for Leave {
        fn drop(&mut self) {
            let mark = self.0;
            try_with(|rt| {
                rt.in_render = rt.in_render.saturating_sub(1);
                if std::thread::panicking() {
                    rt.deferred.truncate(mark);
                }
            });
        }
    }
    /// The render entered: not generic over `f` (GUI-MONO, D269).
    #[inline]
    fn enter() -> Leave {
        with(|rt| {
            rt.in_render = rt.in_render.saturating_add(1);
            Leave(rt.deferred.len())
        })
    }
    let leave = enter();
    // Debug render checks end before effects flush.
    let out = {
        let _field = crate::field::context(crate::engine::Site::Render, None, Some(name));
        #[cfg(debug_assertions)]
        let _marked = Marked::enter(Some(Pure::Render(name)));
        // User code runs: no check opens inside it (ADR-0035, D4). Held as
        // a guard, not passed `f` (GUI-MONO, D264 form G).
        let _lent = crate::engine::UserCode::enter();
        f()
    };
    let mark = leave.0;
    drop(leave);
    flush_deferred(mark);
    out
}

/// Run the effects queued from `mark` on, as effects (no render's), unless
/// a cold re-render made them.
fn flush_deferred(mark: usize) {
    let (queued, cold) = with(|rt| {
        let at = mark.min(rt.deferred.len());
        (rt.deferred.split_off(at), is_cold_rt(rt))
    });
    if cold || queued.is_empty() {
        return;
    }
    struct Outer(u32);
    impl Drop for Outer {
        fn drop(&mut self) {
            let depth = self.0;
            try_with(|rt| rt.in_render = depth);
        }
    }
    let _outer = with(|rt| Outer(std::mem::take(&mut rt.in_render)));
    #[cfg(debug_assertions)]
    let _effects = Marked::enter(None);
    let settles = with(|rt| rt.settles);
    // Every one runs, though one panics: the first panic goes on once all
    // have (a panic leaves nothing queued behind it).
    let mut all = crate::engine::Gather::new();
    in_phase(Phase::Effect, settles, || {
        for id in queued {
            // Held since it was made (frozen, or under a pending control
            // node): it runs first when released (ADR-0036).
            if with(|rt| rt.live(id).is_some() && !rt.held_first(id.index)) {
                all.run(|| first_run(id));
            }
        }
    });
    all.finish();
}

/// Whether `rt` is a cold frame's.
#[cfg(debug_assertions)]
fn is_cold_rt(rt: &Runtime) -> bool {
    rt.cold.is_some()
}

#[cfg(not(debug_assertions))]
fn is_cold_rt(_: &Runtime) -> bool {
    false
}

/// Whether a cold frame runs ([`crate::engine::ColdFrame`]). Checked where
/// it is read (ADR-0028, R4, F1 review 11): a Shared init may not ask, as
/// its answer differs in a fork and live. The engine's own scheduling and
/// allocation read `crate::engine::is_cold`, unchecked.
#[cfg(debug_assertions)]
#[must_use]
pub(crate) fn is_cold() -> bool {
    crate::engine::no_forked_read("whether a fork runs");
    crate::engine::is_cold()
}

/// Never in a release build. This and the other release halves of the
/// cold check are `const fn`, which cannot reach a thread local: the
/// compiler proves the release read and write paths look nothing up for
/// the check, and the assertion below pins it.
#[cfg(not(debug_assertions))]
#[must_use]
pub(crate) const fn is_cold() -> bool {
    false
}

#[cfg(not(debug_assertions))]
const _: () = {
    let id = NodeId::new(0, 0);
    assert!(!is_cold() && !cold_refuses(id) && !cold_owns(id));
};

/// One step a cold frame took on the arena, undone at its end, last first.
#[cfg(debug_assertions)]
enum Undo {
    /// A slot that was there before the frame, as it was then.
    Node(usize, Box<Node>),
    /// A live link, as it was then.
    Link(usize, Link),
}

/// What a cold frame did to the arena, to undo (decision B): each slot
/// that was there before it, kept as it was on its first write, and the
/// free lists' steps; the rest of the runtime set aside whole. A check
/// costs what the frame writes, not what the thread holds.
#[cfg(debug_assertions)]
pub(crate) struct ColdLog {
    /// The live signals the frame tried to write (never: a render, a
    /// getter or a binding is pure).
    wrote: Vec<String>,
    undo: Vec<Undo>,
    /// Each live node the frame wrote, and where its record is in `undo`.
    logged_nodes: crate::hash::Map<usize, usize>,
    /// Each live link the frame wrote, and where its record is in `undo`.
    logged_links: crate::hash::Map<usize, usize>,
    /// Live nodes whose value the frame replaced with its own.
    owned: crate::hash::Set<usize>,
    /// Live computeds the frame computed again (it trusts no live cache).
    distrusted: crate::hash::Set<usize>,
    /// The live queues and counters while the frame runs.
    aside: Aside,
}

#[cfg(debug_assertions)]
impl ColdLog {
    /// Slot `i` holds a live node the running frame forks (its own region
    /// is never logged).
    fn live(i: usize) -> bool {
        i & FORK_NODE == 0
    }
}

/// The runtime's queues and counters, set aside while a cold frame runs.
#[cfg(debug_assertions)]
struct Aside {
    queued: Vec<NodeId>,
    notify_index: usize,
    flushing: bool,
    epoch: u32,
    cycle: u32,
    run_depth: u32,
    batch_depth: u32,
    active_sub: Option<NodeId>,
    active_owner: Option<NodeId>,
    stack: Vec<usize>,
    unwatched_stack: Vec<usize>,
    unwatching: bool,
    settle: Settle,
    counts: Counts,
    trace: Option<ReactiveTrace>,
    frame: u32,
    phase: Phase,
    settles: bool,
    late: Vec<LateWrite>,
    rendering: Option<(u64, Pure)>,
    renders_run: u64,
    in_render: u32,
    deferred: Vec<NodeId>,
    /// Freezing and parking (D037): a fork's are its own.
    frozen: usize,
    structure_pending: usize,
    /// The held runs and the hold epoch (ADR-0036): a fork holds and
    /// releases none of the live ones; rolled back, they are as they were.
    held: Vec<NodeId>,
    hold_epoch: u64,
    held_seen: u64,
    /// The live control nodes' trackers: the fork starts from a copy, and
    /// what it adds goes with it.
    structures: crate::hash::Map<usize, NodeId>,
}

impl Runtime {
    #[cfg(debug_assertions)]
    #[inline]
    fn log_node(&mut self, i: usize) {
        let Some(log) = self.cold.as_deref_mut() else { return };
        if i & FORK_NODE != 0 {
            return;
        }
        if !log.logged_nodes.contains_key(&i)
            && let Some(n) = self.nodes.get_mut(i)
        {
            let copy = n.cold_copy();
            // The copy, and each node of the owned list it copies.
            crate::engine::fork_work(u64::try_from(copy.owned.len()).unwrap_or(u64::MAX).saturating_add(1));
            log.logged_nodes.insert(i, log.undo.len());
            log.undo.push(Undo::Node(i, Box::new(std::mem::replace(n, copy))));
        }
    }

    #[cfg(not(debug_assertions))]
    #[inline]
    fn log_node(&mut self, _: usize) {}

    #[cfg(debug_assertions)]
    #[inline]
    fn log_link(&mut self, i: usize) {
        if let Some(log) = self.cold.as_deref_mut()
            && i & FORK_LINK == 0
            && !log.logged_links.contains_key(&i)
            && let Some(&l) = self.links.get(i)
        {
            log.logged_links.insert(i, log.undo.len());
            log.undo.push(Undo::Link(i, l));
            crate::engine::fork_work(1);
        }
    }

    #[cfg(not(debug_assertions))]
    #[inline]
    fn log_link(&mut self, _: usize) {}

    /// In a cold frame, node `i` is a live one whose value the frame shares
    /// and has not made its own.
    #[cfg(debug_assertions)]
    fn inherited(&self, i: usize) -> bool {
        self.cold
            .as_deref()
            .is_some_and(|log| ColdLog::live(i) && !log.owned.contains(&i))
    }

    /// In a cold frame, live computed `i` read the first time: marked dirty,
    /// so the frame computes it again rather than trust the live cache.
    #[cfg(debug_assertions)]
    fn distrust(&mut self, i: usize) {
        let first = self
            .cold
            .as_deref_mut()
            .is_some_and(|log| ColdLog::live(i) && log.distrusted.insert(i));
        if first && self.node(i).is_some_and(|n| n.alive && n.kind == Kind::Computed) {
            let f = self.flags(i);
            self.set_flags(i, f | flag::DIRTY);
        }
    }

    /// What the cold frame made, taken out while it still runs: the
    /// cleanups, values and closures of what it wrote or made, and its
    /// queues; dropped still cold, one box per element (ADR-0034, S9), so a
    /// drop that panics is a fault and the rest are still dropped, each on
    /// its own, never in its unwind (S2). A live node it only read keeps its fields: they are handles
    /// to the live node's own (`Node::cold_copy`), and what reads them while
    /// the frame disposes finds them.
    #[cfg(debug_assertions)]
    fn drain_cold(&mut self) -> Vec<Box<dyn Any>> {
        fn each<T: 'static>(made: &mut Vec<Box<dyn Any>>, items: impl IntoIterator<Item = T>) {
            made.extend(items.into_iter().map(|t| -> Box<dyn Any> { Box::new(t) }));
        }
        let mut made: Vec<Box<dyn Any>> = Vec::new();
        let Some(log) = self.cold.as_deref() else { return made };
        // Fork slots were created after the inherited slots. Their indices
        // follow creation order, and the undo log follows first writes.
        let own: Vec<(usize, bool)> = (0..self.fork_nodes.len())
            .rev()
            .map(|k| (k | FORK_NODE, true))
            .chain(log.undo.iter().rev().filter_map(|step| match *step {
                Undo::Node(i, _) => Some((i, log.owned.contains(&i))),
                Undo::Link(..) => None,
            }))
            .collect();
        for (i, whole) in own {
            let Some(n) = self.slot_mut(i) else { continue };
            each(&mut made, std::mem::take(&mut n.cleanups));
            if whole {
                each(&mut made, n.value.take());
                each(&mut made, n.update.take());
                each(&mut made, n.run.take());
                each(&mut made, n.check.take());
            }
        }
        let Settle { cleanups, garbage } = std::mem::take(&mut self.settle);
        each(&mut made, cleanups);
        each(&mut made, garbage);
        made.push(Box::new(std::mem::take(&mut self.late)));
        made.push(Box::new(std::mem::take(&mut self.deferred)));
        made.push(Box::new(std::mem::take(&mut self.held)));
        made
    }

    /// Put back what the cold frame changed, by moves (ADR-0034, S1). What
    /// is replaced is the frame's shells, which the drain emptied of every
    /// value and closure of its own: a node it only read holds handles to
    /// the live node's (`Node::cold_copy`), whose drop runs no code while
    /// the live node, just put back, holds them too. A shell holding more
    /// is quarantined ([`Node::is_shell`]).
    #[cfg(debug_assertions)]
    fn rollback(&mut self) {
        fn put_by(made: Vec<Box<dyn Any>>) {
            if !made.is_empty() {
                crate::engine::quarantined("RUNTIME", Box::new(made));
            }
        }
        let mut made: Vec<Box<dyn Any>> = Vec::new();
        let Some(log) = self.cold.take() else { return };
        let ColdLog {
            wrote,
            undo,
            aside,
            owned,
            ..
        } = *log;
        drop(wrote);
        for step in undo.into_iter().rev() {
            match step {
                Undo::Node(i, old) => {
                    if let Some(n) = self.nodes.get_mut(i) {
                        let shell = std::mem::replace(n, *old);
                        if !shell.is_shell(owned.contains(&i)) {
                            made.push(Box::new(shell));
                        }
                    }
                }
                Undo::Link(i, old) => {
                    if let Some(l) = self.links.get_mut(i) {
                        *l = old;
                    }
                }
            }
        }
        // The frame's own regions go; the live ones were only written
        // where the log puts them back, their free slots never touched.
        for shell in self.fork_nodes.drain(..) {
            if !shell.is_shell(true) {
                made.push(Box::new(shell));
            }
        }
        self.fork_links.clear();
        self.fork_free_links.clear();
        let Aside {
            queued,
            notify_index,
            flushing,
            epoch,
            cycle,
            run_depth,
            batch_depth,
            active_sub,
            active_owner,
            stack,
            unwatched_stack,
            unwatching,
            settle,
            counts,
            trace,
            frame,
            phase,
            settles,
            late,
            rendering,
            renders_run,
            in_render,
            deferred,
            frozen,
            structure_pending,
            held,
            hold_epoch,
            held_seen,
            structures,
        } = aside;
        // The frame's queue of cleanups and garbage was drained; the rest
        // are ids and records, data.
        let left = std::mem::replace(&mut self.settle, settle);
        if !left.cleanups.is_empty() || !left.garbage.is_empty() {
            made.push(Box::new(left));
        }
        self.queued = queued;
        self.stack = stack;
        self.unwatched_stack = unwatched_stack;
        self.late = late;
        self.deferred = deferred;
        self.trace = trace;
        self.notify_index = notify_index;
        self.flushing = flushing;
        self.epoch = epoch;
        self.cycle = cycle;
        self.run_depth = run_depth;
        self.batch_depth = batch_depth;
        self.active_sub = active_sub;
        self.active_owner = active_owner;
        self.unwatching = unwatching;
        self.counts = counts;
        self.frame = frame;
        self.phase = phase;
        self.settles = settles;
        self.rendering = rendering;
        self.renders_run = renders_run;
        self.in_render = in_render;
        self.frozen = frozen;
        self.structure_pending = structure_pending;
        self.held = held;
        self.hold_epoch = hold_epoch;
        self.held_seen = held_seen;
        self.structures = structures;
        self.regate();
        put_by(made);
    }
}

/// The arena's cold policy ([`RUNTIME`], Fork by undo log): the log starts.
#[cfg(debug_assertions)]
fn cold_enter() -> Box<dyn Any> {
    with(|rt| {
        assert!(rt.cold.is_none(), "a cold frame inside a cold frame");
        let aside = Aside {
            queued: std::mem::take(&mut rt.queued),
            notify_index: std::mem::take(&mut rt.notify_index),
            flushing: std::mem::take(&mut rt.flushing),
            epoch: rt.epoch,
            cycle: rt.cycle,
            run_depth: rt.run_depth,
            batch_depth: rt.batch_depth,
            active_sub: rt.active_sub,
            active_owner: rt.active_owner,
            stack: std::mem::take(&mut rt.stack),
            unwatched_stack: std::mem::take(&mut rt.unwatched_stack),
            unwatching: std::mem::take(&mut rt.unwatching),
            settle: std::mem::take(&mut rt.settle),
            counts: rt.counts,
            trace: rt.trace.take(),
            frame: rt.frame,
            phase: rt.phase,
            settles: rt.settles,
            late: std::mem::take(&mut rt.late),
            rendering: rt.rendering,
            renders_run: rt.renders_run,
            in_render: rt.in_render,
            deferred: std::mem::take(&mut rt.deferred),
            frozen: rt.frozen,
            structure_pending: rt.structure_pending,
            held: std::mem::take(&mut rt.held),
            hold_epoch: rt.hold_epoch,
            held_seen: rt.held_seen,
            structures: rt.structures.clone(),
        };
        rt.cold = Some(Box::new(ColdLog {
            wrote: Vec::new(),
            undo: Vec::new(),
            logged_nodes: crate::hash::Map::default(),
            logged_links: crate::hash::Map::default(),
            owned: crate::hash::Set::default(),
            distrusted: crate::hash::Set::default(),
            aside,
        }));
    });
    Box::new(())
}

/// What the cold frame made, taken out of the arena while it still runs:
/// the values and closures of the nodes it made or made its own, the
/// cleanups it queued, its queues.
#[cfg(debug_assertions)]
fn cold_drain(_: &dyn Any) -> Vec<Box<dyn Any>> {
    try_with(Runtime::drain_cold).unwrap_or_default()
}

/// The arena's slots, and how many hold a live node (the fork tests).
#[cfg(all(debug_assertions, test))]
pub(crate) fn arena() -> (usize, usize) {
    with(|rt| (rt.nodes.len(), rt.nodes.iter().filter(|n| n.alive).count()))
}

/// How many nodes are frozen, whether a structure commit is pending, the
/// gate an effect run pays, and how many effects are parked (tests).
#[cfg(test)]
pub(crate) fn freezing() -> (usize, bool, bool, usize) {
    with(|rt| (rt.frozen, rt.structure_pending != 0, rt.gate, rt.held.len()))
}

/// The arena's graph as data (tests): every live slot's node (its kind,
/// flags, state, lists and what it owns), every link, the free lists and
/// the freezing and parking state. Two equal digests are the same graph.
#[cfg(all(debug_assertions, test))]
pub(crate) fn digest() -> String {
    with(|rt| {
        let mut out = String::new();
        for (i, n) in rt.nodes.iter().enumerate() {
            out.push_str(&format!(
                "n{i} {} g{} {:?} f{} s{} d{} {} s{} {} o{:?}\n",
                n.alive, n.generation, n.kind, n.flags, n.state, n.deps, n.deps_tail, n.subs, n.subs_tail, n.owned
            ));
        }
        for (i, l) in rt.links.iter().enumerate() {
            out.push_str(&format!(
                "l{i} v{} {}->{} {} {} {} {}\n",
                l.version, l.dep, l.sub, l.prev_sub, l.next_sub, l.prev_dep, l.next_dep
            ));
        }
        out.push_str(&format!(
            "free {:?} {:?} frozen {} pending {} gate {} held {:?} epoch {} seen {} queued {:?}\n",
            rt.free_nodes,
            rt.free_links,
            rt.frozen,
            rt.structure_pending,
            rt.gate,
            rt.held,
            rt.hold_epoch,
            rt.held_seen,
            rt.queued
        ));
        out
    })
}

/// Run `f`, a Shared piece's init, as a step of its own: what it allocates
/// is kept once it returns, and is then no longer the record of an init
/// it ran within (a piece made is made, whatever becomes of the init that
/// first asked for it); if it panics, what it allocated itself is undone
/// ([`Runtime::unmake`]), so a failed init retried leaves nothing behind.
pub(crate) fn making_shared<R>(f: impl FnOnce() -> R) -> R {
    /// Ends the step however `f` ends.
    struct Step {
        mark: usize,
        returned: bool,
    }
    impl Drop for Step {
        fn drop(&mut self) {
            let (mark, returned) = (self.mark, self.returned);
            let undone = try_with(|rt| {
                rt.making = rt.making.saturating_sub(1);
                // Its own record, above the mark: kept, or undone.
                if returned {
                    rt.made.truncate(mark);
                    Vec::new()
                } else {
                    rt.made.split_off(mark.min(rt.made.len()))
                }
            })
            .unwrap_or_default();
            if undone.is_empty() {
                return;
            }
            // Last made first, as a scope disposes what it owns: the
            // arena's own bookkeeping ([`crate::engine::allocating`]).
            crate::engine::allocating(|| try_with(|rt| undone.into_iter().rev().for_each(|id| rt.unmake(id))));
            // While unwinding, what disposing runs waits for the next settle.
            if !std::thread::panicking() {
                settle();
            }
        }
    }
    /// The step entered: not generic over `f` (GUI-MONO, D269).
    #[inline]
    fn enter() -> usize {
        with(|rt| {
            rt.making = rt.making.saturating_add(1);
            rt.made.len()
        })
    }
    let mut step = Step {
        mark: enter(),
        returned: false,
    };
    let out = f();
    step.returned = true;
    out
}

/// The arena put back as it was, by moves (ADR-0034, S1).
#[cfg(debug_assertions)]
fn cold_exit(_: Box<dyn Any>) {
    RUNTIME.switch_with(|rt| {
        if let Ok(mut rt) = rt.try_borrow_mut() {
            rt.rollback();
        }
    });
}

/// How many steps the running cold frame's undo log holds (its cost).
#[cfg(all(debug_assertions, test))]
pub(crate) fn cold_steps() -> usize {
    try_with(|rt| rt.cold.as_ref().map_or(0, |l| l.undo.len())).unwrap_or(0)
}

/// The live signals the running cold frame tried to write.
#[cfg(debug_assertions)]
pub(crate) fn cold_wrote() -> Vec<String> {
    try_with(|rt| rt.cold.as_ref().map(|l| l.wrote.clone()).unwrap_or_default()).unwrap_or_default()
}

/// Before live state is written in place: in a cold frame, a value it
/// shares with the live runtime is not, and the write is recorded (a
/// render, a getter or a binding never writes live state). Whether the
/// write is refused. Compiled away in a release build.
#[cfg(debug_assertions)]
#[inline]
pub(crate) fn cold_refuses(id: NodeId) -> bool {
    with(|rt| {
        if rt.live(id).is_none() || !rt.inherited(id.index) {
            return false;
        }
        let made_at = rt.live(id).map(|n| n.created_at);
        let what = format!(
            "{} (made at {})",
            rt.signal_ref(id.index),
            made_at.map_or_else(String::new, ToString::to_string)
        );
        if let Some(log) = rt.cold.as_deref_mut() {
            log.wrote.push(what);
        }
        true
    })
}

#[cfg(not(debug_assertions))]
#[inline]
pub(crate) const fn cold_refuses(_: NodeId) -> bool {
    false
}

/// In a cold frame, node `id`'s value made the frame's own: whether it was
/// the live one's until now (the caller then gives it `value`, a new one,
/// copied on write). Outside one, `false`.
#[cfg(debug_assertions)]
pub(crate) fn cold_owns(id: NodeId) -> bool {
    with(|rt| {
        if rt.live(id).is_none() || !rt.inherited(id.index) {
            return false;
        }
        rt.log_node(id.index);
        if let Some(log) = rt.cold.as_deref_mut() {
            log.owned.insert(id.index);
        }
        true
    })
}

#[cfg(not(debug_assertions))]
#[inline]
pub(crate) const fn cold_owns(_: NodeId) -> bool {
    false
}

/// Give node `id` `value`, the one it now holds (copied on write in a cold
/// frame, [`cold_owns`]).
pub(crate) fn replace_value(id: NodeId, value: Rc<dyn Any>) {
    let old = with(|rt| rt.live_mut(id).and_then(|n| n.value.replace(value)));
    drop(old);
}

/// The late writes reported since the last call.
pub(crate) fn take_late_writes() -> Vec<LateWrite> {
    with(|rt| std::mem::take(&mut rt.late))
}

/// What node `i` read in its last run (signals and computeds), for the devtools.
pub(crate) fn deps_of(i: usize) -> Vec<SignalRef> {
    with(|rt| {
        let mut out = Vec::new();
        let mut link = rt.node(i).map_or(NONE, |n| n.deps);
        while link != NONE {
            let dep = rt.l(link).dep;
            out.push(rt.signal_ref(dep));
            link = rt.l(link).next_dep;
        }
        out
    })
}

/// Walk both intrusive lists independently between turns. Use checked
/// lookups here even when the ordinary iterator trusts its links.
pub(crate) fn audit_edges() -> Result<String, String> {
    with(|rt| {
        let mut deps = std::collections::BTreeSet::new();
        let mut subs = std::collections::BTreeSet::new();
        for (i, n) in rt.nodes.iter().enumerate().filter(|(_, n)| n.alive) {
            for (forward, mut at, tail) in [(true, n.deps, n.deps_tail), (false, n.subs, n.subs_tail)] {
                let mut prev = NONE;
                while at != NONE {
                    let edge = rt.links.get(at).ok_or_else(|| format!("missing link {at}"))?;
                    let (owner, back, next, fresh) = if forward {
                        (edge.sub, edge.prev_dep, edge.next_dep, deps.insert(at))
                    } else {
                        (edge.dep, edge.prev_sub, edge.next_sub, subs.insert(at))
                    };
                    if !fresh || owner != i || back != prev {
                        return Err(format!("invalid link {at} at node {i}"));
                    }
                    prev = at;
                    at = next;
                }
                if prev != tail {
                    return Err(format!("invalid list tail at node {i}"));
                }
            }
        }
        if deps != subs || deps.len().saturating_add(rt.free_links.len()) != rt.links.len() {
            return Err("unpaired or orphaned dependency link".into());
        }
        Ok(format!("{} reciprocal dependency links", deps.len()))
    })
}

/// Direct reads and the inputs of their computed values, without evaluating
/// anything. Each computed expands once, even if several paths share it.
pub(crate) fn inspect_reads(root: NodeId) -> Vec<(Option<u64>, SignalRef)> {
    with(|rt| {
        let mut pending = vec![(None, root)];
        let mut visited = std::collections::BTreeSet::new();
        let mut out = Vec::new();
        while let Some((via, id)) = pending.pop() {
            if !visited.insert(id.as_u64()) {
                continue;
            }
            let mut link = rt.live(id).map_or(NONE, |n| n.deps);
            while link != NONE {
                let edge = rt.l(link);
                if let Some(dep) = rt.id_of(edge.dep) {
                    let signal = rt.signal_ref(edge.dep);
                    out.push((via, signal));
                    if rt.live(dep).is_some_and(|n| matches!(n.kind, Kind::Computed)) {
                        pending.push((Some(signal.id), dep));
                    }
                }
                link = edge.next_dep;
            }
        }
        out
    })
}
