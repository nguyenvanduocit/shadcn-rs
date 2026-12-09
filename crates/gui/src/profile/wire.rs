//! FIELD-WIRE (ADR-0051 §3, §4): the UI thread's profile and the hooks the
//! engine's counting sites call.
//!
//! One [`Field`] per thread, a `[Fresh]` engine piece: a cold frame or a
//! check gets an empty one of its own, dropped with it, so what a check
//! runs (setups, bindings) is never charged to the live frame (class 12).
//!
//! **Where.** What runs now runs at a [`Site`] ([`Field::site`]): a
//! component's setup at its instance's site, an effect or a render at the
//! site its node was made at (the reactive runtime stamps every node with
//! the site current when it is made). An op is charged where it ran.
//!
//! **Why.** A write takes the cause of what runs now when that is itself
//! caused (an effect woken by `Signal(a)` that writes `b` passes `Signal(a)`
//! on): propagated work names the write at the root of its chain. Code that
//! is a root (a handler, a timer, mail, code outside any op) runs with an
//! unknown cause, and its write is `Signal(its name)`. The runtime marks
//! each node a write wakes with that cause, the first mark winning until
//! the node runs (§3.2).
//!
//! Every hook does nothing while profiling is off ([`super::enable`]), and
//! nothing once the thread's state is gone (a thread ending).

use std::cell::{Cell, RefCell};
use std::panic::Location;

use super::pool::Out;
use super::record::{BlockScratch, COUNTS, Count, FrameRecord, UI_TIMES, UiTime};
use super::site::{Name, NameId, Names, Page, PageName, Pages, Site, Sites};
use super::span::{Held, Profiler, Token};
use super::{Cause, CauseKind, InputKind, Key, Op, Phase};

/// The distinct signals a frame's write table keeps apart; past them,
/// writes are counted under `<other>` (class 13).
const WRITE_SLOTS: usize = 64;

/// What a frame gathers besides its tally, reset at its end.
#[derive(Debug)]
struct Acc {
    writes: u64,
    inputs: u32,
    first_input_seq: u32,
    cause_bits: u16,
    input_ns: u64,
    /// When the first invalidation since the last frame was made.
    first_mark_ns: Option<u64>,
    /// Writes per signal name, in first-write order.
    top: [(NameId, u32); WRITE_SLOTS],
    top_len: usize,
}

impl Default for Acc {
    fn default() -> Self {
        Self {
            writes: 0,
            inputs: 0,
            first_input_seq: 0,
            cause_bits: 0,
            input_ns: 0,
            first_mark_ns: None,
            top: [(NameId::OTHER, 0); WRITE_SLOTS],
            top_len: 0,
        }
    }
}

impl Acc {
    fn wrote(&mut self, name: NameId) {
        self.writes = self.writes.saturating_add(1);
        self.named(name, 1);
    }

    /// Fold `other` (the thread's own gathering, no window's) into this one.
    fn absorb(&mut self, other: &Self) {
        self.writes = self.writes.saturating_add(other.writes);
        for &(name, n) in other.top() {
            self.named(name, n);
        }
        if self.inputs == 0 {
            self.first_input_seq = other.first_input_seq;
        }
        self.inputs = self.inputs.saturating_add(other.inputs);
        self.cause_bits |= other.cause_bits;
        self.input_ns = self.input_ns.saturating_add(other.input_ns);
        self.first_mark_ns = match (self.first_mark_ns, other.first_mark_ns) {
            (Some(a), Some(b)) => Some(a.min(b)),
            (a, b) => a.or(b),
        };
    }

    /// Whether it gathered nothing.
    fn is_empty(&self) -> bool {
        self.writes == 0 && self.inputs == 0 && self.cause_bits == 0 && self.first_mark_ns.is_none()
    }

    /// Count `by` writes of `name` in the write table.
    fn named(&mut self, name: NameId, by: u32) {
        let len = self.top_len.min(WRITE_SLOTS);
        if let Some(slot) = self
            .top
            .get_mut(..len)
            .and_then(|t| t.iter_mut().find(|(n, _)| *n == name))
        {
            slot.1 = slot.1.saturating_add(by);
            return;
        }
        // A new name: its own slot while one is left, else `<other>`'s.
        let name = if len < WRITE_SLOTS.saturating_sub(1) {
            name
        } else {
            NameId::OTHER
        };
        if name == NameId::OTHER
            && let Some(slot) = self
                .top
                .get_mut(..len)
                .and_then(|t| t.iter_mut().find(|(n, _)| *n == NameId::OTHER))
        {
            slot.1 = slot.1.saturating_add(by);
            return;
        }
        if let Some(slot) = self.top.get_mut(len) {
            *slot = (name, by);
            self.top_len = len.saturating_add(1);
        }
    }

    fn top(&self) -> &[(NameId, u32)] {
        self.top.get(..self.top_len.min(WRITE_SLOTS)).unwrap_or(&[])
    }
}

/// What a window that is not the current one gathered so far: its tally
/// and its [`Acc`], set aside until its code runs again (class 16).
struct Parked {
    /// Its window's salt (`focus::window_id`; 0, no window's turn).
    salt: u64,
    held: Held,
    acc: Box<Acc>,
}

/// A thread's profile: the profiler (tally and span stack), the
/// interners, what runs now, the frame's gathering and, once attached, the
/// pool its records go to. Allocated in full at its first touch.
///
/// **Whose.** What is gathered for a record (its writes, causes, inputs,
/// tally) is the window's whose turn did it, not the thread's: the live
/// tally and [`Acc`] are those of [`Field::window`], the window whose code
/// runs now, and each other window's are [`Parked`] until a turn enters it
/// again ([`window`], as `focus`'s window stack moves). So a window's
/// frame never takes what another window's turn wrote. What runs in no
/// window's turn (the thread's own, salt 0: a test's top level) is folded
/// into the next record drawn on the thread, once.
pub(crate) struct Field {
    on: Cell<bool>,
    pub(super) profiler: Profiler,
    /// The window whose gathering is live.
    window: Cell<u64>,
    /// The other windows' gatherings, one per window seen and not gone.
    parked: RefCell<Vec<Parked>>,
    pub(super) sites: RefCell<Sites>,
    pub(super) names: RefCell<Names>,
    pub(super) pages: RefCell<Pages>,
    site: Cell<Site>,
    cause: Cell<Cause>,
    /// The input being routed: a handler reached under it is an op.
    input: Cell<Option<Cause>>,
    /// A handler's op is open: what it reaches is part of it.
    handler: Cell<bool>,
    /// A binding counted whose tracked run has not started yet.
    binding: Cell<bool>,
    /// The cause the last body ran with: what its commit mounts by.
    last_body: Cell<Cause>,
    /// Inputs routed on this thread.
    seq: Cell<u32>,
    page: Cell<Page>,
    acc: RefCell<Box<Acc>>,
    out: RefCell<Option<Out>>,
    scratch: RefCell<BlockScratch>,
}

impl crate::engine::FreshValue for Field {}

impl Field {
    fn new() -> Self {
        Self {
            on: Cell::new(true),
            profiler: Profiler::new(),
            window: Cell::new(0),
            parked: RefCell::new(Vec::new()),
            sites: RefCell::new(Sites::new()),
            names: RefCell::new(Names::default()),
            pages: RefCell::new(Pages::default()),
            site: Cell::new(Site::ROOT),
            cause: Cell::new(Cause::UNKNOWN),
            input: Cell::new(None),
            handler: Cell::new(false),
            binding: Cell::new(false),
            last_body: Cell::new(Cause::UNKNOWN),
            seq: Cell::new(0),
            page: Cell::new(Page::NONE),
            acc: RefCell::new(Box::default()),
            out: RefCell::new(None),
            scratch: RefCell::new(BlockScratch::new()),
        }
    }

    /// Send what the interners added, if a pool is attached.
    fn send_names(&self) {
        if let (Ok(mut out), Ok(sites), Ok(names), Ok(pages)) = (
            self.out.try_borrow_mut(),
            self.sites.try_borrow(),
            self.names.try_borrow(),
            self.pages.try_borrow(),
        ) && let Some(out) = out.as_mut()
        {
            out.send_names(&sites, &names, &pages);
        }
    }

    /// Charge the binding counted and not yet run, as an op counted alone.
    fn flush_binding(&self) {
        if self.binding.replace(false) {
            let key = Key::new(self.site.get(), self.cause.get(), Phase::Layout, Op::Binding);
            self.profiler.count(key, 0, 1, 0);
        }
    }

    /// The window whose code runs now is `salt`: its gathering goes live,
    /// the one live till now is parked under its own window. Swaps, never
    /// copies: a window's first turn on the thread allocates its slot, no
    /// later one does.
    fn switch(&self, salt: u64) {
        let was = self.window.get();
        if was == salt {
            return;
        }
        if !self.on.get() || crate::engine::forking() {
            // Off, nothing is gathered ([`set_on`] emptied it all); a
            // fork's profile is dropped with it: neither keeps windows apart.
            self.window.set(salt);
            return;
        }
        self.flush_binding();
        let (Ok(mut parked), Ok(mut acc)) = (self.parked.try_borrow_mut(), self.acc.try_borrow_mut()) else {
            return;
        };
        let at = match parked.iter().position(|p| p.salt == salt) {
            Some(at) => at,
            None => {
                parked.push(Parked {
                    salt,
                    held: Held::new(),
                    acc: Box::default(),
                });
                parked.len().saturating_sub(1)
            }
        };
        let Some(slot) = parked.get_mut(at) else { return };
        if !self.profiler.swap(&mut slot.held) {
            return;
        }
        std::mem::swap(&mut *acc, &mut slot.acc);
        slot.salt = was;
        self.window.set(salt);
    }

    /// Fold what ran in no window's turn into the live window's frame.
    fn absorb_thread(&self) {
        if self.window.get() == 0 {
            return;
        }
        let (Ok(mut parked), Ok(mut acc)) = (self.parked.try_borrow_mut(), self.acc.try_borrow_mut()) else {
            return;
        };
        if let Some(slot) = parked.iter_mut().find(|p| p.salt == 0)
            && !(slot.held.is_empty() && slot.acc.is_empty())
        {
            self.profiler.absorb(&mut slot.held);
            acc.absorb(&slot.acc);
            *slot.acc = Acc::default();
        }
    }

    /// Drop everything gathered, live and parked (buffers kept).
    fn clear(&self) {
        self.binding.set(false);
        self.profiler.reset();
        if let Ok(mut acc) = self.acc.try_borrow_mut() {
            **acc = Acc::default();
        }
        if let Ok(mut parked) = self.parked.try_borrow_mut() {
            for p in parked.iter_mut() {
                p.held.clear();
                *p.acc = Acc::default();
            }
        }
    }
}

crate::engine::engine_local! {
    /// The thread's profile (ADR-0051). A cold frame's is its own, empty,
    /// dropped with it: nothing a check runs is charged to the live frame.
    [Fresh] static FIELD: Field = Field::new();
}

/// `f` on the thread's profile while it is on; `None` when it is off or
/// gone. The runtime's own bookkeeping reaches here (a signal made in a
/// Shared init), so the read is the arena's unchecked one. A macro, so each
/// hook is its own non-generic fn (D262: no fn generic over a closure).
macro_rules! on {
    (|$f:ident| $body:expr) => {
        FIELD
            .try_with_arena(|$f: &Field| $f.on.get().then(|| $body))
            .ok()
            .flatten()
    };
}

/// The session's real clock, nanoseconds: what spans and the frame's
/// work start read (never the frame clock a UI turn pins).
pub(crate) fn real_ns() -> u64 {
    crate::clock::nanos(std::time::Instant::now())
}

/// Switch this thread's profile on or off (D300's "telemetry off"):
/// either way what was gathered so far is dropped, so a record never
/// mixes what ran on with what ran off.
pub(crate) fn set_on(on_: bool) {
    FIELD
        .try_with_arena(|f| {
            f.clear();
            f.on.set(on_);
        })
        .ok();
}

/// Whether this thread's profile is on: a caller that reads a clock only
/// for the profile asks first (D300: off reads none).
pub(crate) fn is_on() -> bool {
    on!(|_f| ()).is_some()
}

/// The window whose code runs now is `salt` (`focus`'s window stack, as a
/// turn enters or leaves one, or a closing window is struck out): what is
/// gathered from now on is that window's (class 16).
pub(crate) fn window(salt: u64) {
    FIELD.try_with_arena(|f| f.switch(salt)).ok();
}

/// The window `salt` is gone (its last handle dropped): what it gathered
/// and never drew goes with it.
pub(crate) fn window_gone(salt: u64) {
    FIELD
        .try_with_arena(|f| {
            if let Ok(mut parked) = f.parked.try_borrow_mut() {
                parked.retain(|p| p.salt != salt);
            }
        })
        .ok();
}

/// Attach a pool's UI side: the interners so far are sent first.
pub(crate) fn attach(out: Out) {
    FIELD
        .try_with_arena(|f| {
            if let Ok(mut slot) = f.out.try_borrow_mut() {
                *slot = Some(out);
            }
            f.send_names();
        })
        .ok();
}

/// Set the page every record carries from now on (`None`: no page).
pub(crate) fn set_page(name: Option<&'static str>) {
    on!(|f| {
        let page = match name {
            Some(name) => {
                let page = f
                    .pages
                    .try_borrow_mut()
                    .map_or(Page::OTHER, |mut p| p.intern(PageName::Named(name)));
                f.send_names();
                page
            }
            None => Page::NONE,
        };
        f.page.set(page);
    });
}

/// The site and cause of what runs now.
pub(crate) fn now() -> (Site, Cause) {
    on!(|f| (f.site.get(), f.cause.get())).unwrap_or_default()
}

/// The site of what runs now: what a node made now is stamped with.
pub(crate) fn site() -> Site {
    on!(|f| f.site.get()).unwrap_or_default()
}

/// The site of `name` under `parent` (a mount: the one place a new site
/// may allocate, D300).
pub(crate) fn intern_site(parent: Site, name: &'static str) -> Site {
    on!(|f| {
        let (site, grew) = match f.sites.try_borrow_mut() {
            Ok(mut sites) => {
                let before = sites.len();
                let site = sites.intern(parent, name);
                (site, sites.len() > before)
            }
            Err(_) => (Site::OTHER, false),
        };
        if grew {
            f.send_names();
        }
        site
    })
    .unwrap_or_default()
}

/// The cause a write to a signal named `label`, made at `at`, is (§3.2):
/// interned as the signal is made, so its writes intern nothing.
pub(crate) fn signal_cause(label: Option<&'static str>, at: &'static Location<'static>) -> Cause {
    on!(|f| {
        let name = label.map_or(Name::At(at), Name::Label);
        let (id, grew) = match f.names.try_borrow_mut() {
            Ok(mut names) => {
                let before = names.len();
                let id = names.intern(name);
                (id, names.len() > before)
            }
            Err(_) => (NameId::OTHER, false),
        };
        if grew {
            f.send_names();
        }
        Cause::signal(id)
    })
    .unwrap_or_default()
}

/// A signal whose cause is `own` was written; `wakes` when anything reads
/// it. Counted for the frame; what the write propagates: the cause of what
/// runs now if that is caused, else `own` (a root, whose kind joins the
/// frame's causes when it wakes anything).
pub(crate) fn wrote(own: Cause, wakes: bool) -> Cause {
    on!(|f| {
        let inherited = f.cause.get();
        if let Ok(mut acc) = f.acc.try_borrow_mut() {
            acc.wrote(NameId::from_raw(own.id()));
            if wakes {
                if acc.first_mark_ns.is_none() {
                    acc.first_mark_ns = Some(real_ns());
                }
                if inherited == Cause::UNKNOWN {
                    acc.cause_bits |= own.kind().bit();
                }
            }
        }
        if inherited == Cause::UNKNOWN { own } else { inherited }
    })
    .unwrap_or_default()
}

/// A root cause of the frame that is not a write (a resize, a scroll).
pub(crate) fn caused(kind: CauseKind) {
    on!(|f| {
        if let Ok(mut acc) = f.acc.try_borrow_mut() {
            acc.cause_bits |= kind.bit();
            if acc.first_mark_ns.is_none() {
                acc.first_mark_ns = Some(real_ns());
            }
        }
    });
}

/// What runs now is at `site` for `cause`, until the guard drops; with an
/// op, the op is charged when it does (timed if it is, §3.4).
#[must_use = "what runs is at its site and cause until the guard drops"]
pub(crate) struct Within {
    prev_site: Site,
    prev_cause: Cause,
    prev_handler: bool,
    token: Option<Token>,
    entered: bool,
}

impl Within {
    /// No site, cause or op entered.
    pub(crate) const NONE: Self = Self {
        prev_site: Site::ROOT,
        prev_cause: Cause::UNKNOWN,
        prev_handler: false,
        token: None,
        entered: false,
    };

    /// Record the op's outcome (§3.3).
    #[expect(dead_code, reason = "a binding's and a layout's outcome are FIELD-ATTR's to record")]
    pub(crate) fn unchanged(&mut self, unchanged: bool) {
        if let Some(t) = &mut self.token {
            t.unchanged(unchanged);
        }
    }
}

impl Drop for Within {
    fn drop(&mut self) {
        if !self.entered {
            return;
        }
        FIELD
            .try_with_arena(|f| {
                if let Some(token) = &self.token {
                    f.profiler.close(token);
                }
                f.site.set(self.prev_site);
                f.cause.set(self.prev_cause);
                f.handler.set(self.prev_handler);
            })
            .ok();
    }
}

fn enter_with(f: &Field, site: Site, cause: Cause, op: Option<(Phase, Op)>) -> Within {
    let within = Within {
        prev_site: f.site.replace(site),
        prev_cause: f.cause.replace(cause),
        prev_handler: f.handler.get(),
        token: op.map(|(phase, op)| f.profiler.open(Key::new(site, cause, phase, op))),
        entered: true,
    };
    if op.is_some_and(|(_, op)| op == Op::Body) {
        f.last_body.set(cause);
    }
    within
}

/// What runs until the guard drops is at `site` for `cause` (an unknown
/// cause inherits what runs now).
pub(crate) fn enter(site: Site, cause: Cause) -> Within {
    on!(|f| {
        let cause = if cause == Cause::UNKNOWN { f.cause.get() } else { cause };
        enter_with(f, site, cause, None)
    })
    .unwrap_or(Within::NONE)
}

/// Run op `op` of `phase` at `site` for `cause` until the guard drops: an
/// unknown cause inherits what runs now (an effect's first run takes its
/// maker's). The site is the op's own: one made outside any instance is
/// at the root, never at whatever site runs when it does.
pub(crate) fn run(site: Site, cause: Cause, phase: Phase, op: Op) -> Within {
    on!(|f| {
        let cause = if cause == Cause::UNKNOWN { f.cause.get() } else { cause };
        enter_with(f, site, cause, Some((phase, op)))
    })
    .unwrap_or(Within::NONE)
}

/// A tracked run of a render node at `site`, marked for `cause`, in the
/// reactive `phase`: a body in the render phase, the binding just counted
/// in layout or paint ([`binding`]), and no op otherwise (a frame's own
/// tracker).
pub(crate) fn tracked(site: Site, cause: Cause, rendering: bool) -> Within {
    on!(|f| {
        let op = if rendering {
            (Phase::Build, Op::Body)
        } else if f.binding.replace(false) {
            (Phase::Layout, Op::Binding)
        } else {
            return Within::NONE;
        };
        let cause = if cause == Cause::UNKNOWN { f.cause.get() } else { cause };
        enter_with(f, site, cause, Some(op))
    })
    .unwrap_or(Within::NONE)
}

/// A binding is about to run (`component::count_binding`, the one counter
/// of bindings): charged as the next tracked run's op, or alone.
pub(crate) fn binding() {
    on!(|f| {
        f.flush_binding();
        f.binding.set(true);
    });
}

/// A phase's own tracker is about to run: a binding counted and not run
/// tracked is charged alone, never as that tracker.
pub(crate) fn settle_binding() {
    on!(|f| f.flush_binding());
}

/// The cause the last body ran with.
pub(crate) fn last_body() -> Cause {
    on!(|f| f.last_body.get()).unwrap_or_default()
}

/// Count `n` ops `op` of `phase` at `site`, for the cause of what runs now.
pub(crate) fn count(site: Site, phase: Phase, op: Op, n: u32) {
    on!(|f| {
        let key = Key::new(site, f.cause.get(), phase, op);
        f.profiler.count(key, 0, n, 0);
    });
}

/// An input of `kind` is routed until the guard drops: a handler reached
/// under it is an op ([`handler`]).
#[must_use = "the input is routed until the guard drops"]
pub(crate) struct Routing {
    /// The input routed before, and when this one started; `None` off.
    prev: Option<(Option<Cause>, u64)>,
}

impl Drop for Routing {
    fn drop(&mut self) {
        let Some((prev, start)) = self.prev else { return };
        let took = real_ns().saturating_sub(start);
        FIELD
            .try_with_arena(|f| {
                f.input.set(prev);
                if let Ok(mut acc) = f.acc.try_borrow_mut() {
                    acc.input_ns = acc.input_ns.saturating_add(took);
                }
            })
            .ok();
    }
}

/// Route an input of `kind`: its sequence is the thread's next.
pub(crate) fn input(kind: InputKind) -> Routing {
    let prev = on!(|f| {
        let start = real_ns();
        let seq = f.seq.get().wrapping_add(1);
        f.seq.set(seq);
        if let Ok(mut acc) = f.acc.try_borrow_mut() {
            if acc.inputs == 0 {
                acc.first_input_seq = seq;
            }
            acc.inputs = acc.inputs.saturating_add(1);
        }
        (f.input.replace(Some(Cause::input(kind, seq))), start)
    });
    Routing { prev }
}

/// No input is routed until the guard drops (a refresh inside one: its
/// mounts are no handler's).
pub(crate) fn no_input() -> Suspended {
    Suspended(on!(|f| f.input.replace(None)))
}

/// [`no_input`]'s guard.
#[must_use = "no input is routed until the guard drops"]
pub(crate) struct Suspended(Option<Option<Cause>>);

impl Drop for Suspended {
    fn drop(&mut self) {
        if let Some(prev) = self.0 {
            FIELD.try_with_arena(|f| f.input.set(prev)).ok();
        }
    }
}

/// User code owned by the instance at `site` is reached: a handler's op
/// when an input is routed and no handler's op is open (what one handler
/// reaches is part of it). Its writes are roots.
pub(crate) fn handler(site: Site) -> Option<Within> {
    on!(|f| {
        let input = f.input.get()?;
        if f.handler.get() {
            return None;
        }
        if let Ok(mut acc) = f.acc.try_borrow_mut() {
            acc.cause_bits |= CauseKind::Input.bit();
            if acc.first_mark_ns.is_none() {
                acc.first_mark_ns = Some(real_ns());
            }
        }
        let mut within = enter_with(f, site, Cause::UNKNOWN, None);
        within.token = Some(f.profiler.open(Key::new(site, input, Phase::Input, Op::Handler)));
        f.handler.set(true);
        Some(within)
    })
    .flatten()
}

/// Delivered work runs at `site` for `cause` (mail, a timer) until the
/// guard drops: what it writes is caused by the delivery, and the frame's
/// causes name it.
fn deliver(f: &Field, site: Site, cause: Cause) -> Within {
    if let Ok(mut acc) = f.acc.try_borrow_mut() {
        acc.cause_bits |= cause.kind().bit();
        if acc.first_mark_ns.is_none() {
            acc.first_mark_ns = Some(real_ns());
        }
    }
    enter_with(f, site, cause, None)
}

/// A value is delivered to the handler of the mailbox made at `site`.
pub(crate) fn mail(site: Site) -> Within {
    on!(|f| deliver(f, site, Cause::mail(site))).unwrap_or(Within::NONE)
}

/// A due timer owned by `owner` runs (`clock::run_timer`, inside its
/// window): named by its owner's site.
#[expect(
    dead_code,
    reason = "issue 844: clock::run_timer (REPLAY-TURN's file) is the one hook that covers every path"
)]
pub(crate) fn timer(owner: Option<crate::reactive::OwnerId>) -> Within {
    on!(|f| {
        let site = owner.map_or(Site::ROOT, crate::reactive::OwnerId::site);
        deliver(f, site, Cause::timer(site))
    })
    .unwrap_or(Within::NONE)
}

/// What `app` knows of a frame as it ends, for its record.
#[derive(Clone, Copy, Debug)]
pub(crate) struct FrameEnd {
    pub(crate) window: u16,
    pub(crate) frame: u64,
    pub(crate) commit: u64,
    /// When the frame was granted (real clock, session ns).
    pub(crate) grant_ns: u64,
    /// UI times, ns ([`UiTime`] order); effects, bindings and input are
    /// the profile's own.
    pub(crate) build_ns: u64,
    pub(crate) layout_ns: u64,
    pub(crate) paint_ns: u64,
    pub(crate) commit_ns: u64,
    pub(crate) forgiven_ns: u64,
    /// The counters the frame report already holds ([`COUNTS`] order;
    /// those the profile owns are written over).
    pub(crate) counts: [u64; COUNTS.len()],
}

impl Default for FrameEnd {
    fn default() -> Self {
        Self {
            window: 0,
            frame: 0,
            commit: 0,
            grant_ns: 0,
            build_ns: 0,
            layout_ns: 0,
            paint_ns: 0,
            commit_ns: 0,
            forgiven_ns: 0,
            counts: [0; COUNTS.len()],
        }
    }
}

impl FrameEnd {
    /// Set count `c` to `n`.
    pub(crate) fn set(&mut self, c: Count, n: u64) {
        if let Some(slot) = COUNTS.iter().position(|x| *x == c).and_then(|i| self.counts.get_mut(i)) {
            *slot = n;
        }
    }

    /// Set count `c` to a size.
    pub(crate) fn set_len(&mut self, c: Count, n: usize) {
        self.set(c, u64::try_from(n).unwrap_or(u64::MAX));
    }
}

/// The frame ended: fill its record (the fields FIELD-WIRE owns; layout,
/// paint and present attribution are FIELD-ATTR's and FIELD-PRESENT's),
/// copy its attribution into `frame`, write both into the pool if one is
/// attached, and start the next frame's tally. Allocates nothing once
/// `frame`'s buffer has grown to the frame's entries.
pub(crate) fn end_frame(end: &FrameEnd, frame: &mut super::Frame) {
    let done = on!(|f| {
        f.flush_binding();
        f.absorb_thread();
        let mut record = FrameRecord {
            window: end.window,
            frame: end.frame,
            commit: end.commit,
            page: f.page.get(),
            ..FrameRecord::default()
        };
        for (c, n) in COUNTS.iter().zip(end.counts) {
            record.set_count(*c, n);
        }
        let (mut effects_ns, mut bindings_ns) = (0u64, 0u64);
        let mut own = [0u64; 4];
        if let Some(entries) = f.profiler.entries() {
            for e in entries.iter() {
                let slot = match e.key.op {
                    Op::Setup => Some(0),
                    Op::Effect => {
                        effects_ns = effects_ns.saturating_add(e.self_ns);
                        Some(1)
                    }
                    Op::Unmount => Some(2),
                    Op::Binding => {
                        bindings_ns = bindings_ns.saturating_add(e.self_ns);
                        Some(3)
                    }
                    _ => None,
                };
                if let Some(n) = slot.and_then(|s| own.get_mut(s)) {
                    *n = n.saturating_add(u64::from(e.count));
                }
            }
            // The buffer is the report's, kept frame to frame, sized once
            // to the tally's bound: no allocation after the first frame.
            frame.entries.clear();
            if frame.entries.capacity() < super::tally::TALLY_ENTRIES {
                frame.entries.reserve_exact(super::tally::TALLY_ENTRIES);
            }
            frame.entries.extend_from_slice(&entries);
        } else {
            frame.entries.clear();
        }
        let [setups, effects, unmounts, bindings] = own;
        record.set_count(Count::Setups, setups);
        record.set_count(Count::Effects, effects);
        record.set_count(Count::Unmounts, unmounts);
        record.set_count(Count::BindingsRan, bindings);
        if let Ok(acc) = f.acc.try_borrow() {
            record.cause_bits = acc.cause_bits;
            record.inputs = acc.inputs;
            record.first_input_seq = acc.first_input_seq;
            record.set_count(Count::Writes, acc.writes);
            record.set_top_writes(acc.top());
            record.t0_ns = acc.first_mark_ns.map_or(end.grant_ns, |m| m.max(end.grant_ns));
            record.set_time(UiTime::Input, acc.input_ns);
        }
        let times = [
            (UiTime::Effects, effects_ns),
            (UiTime::Build, end.build_ns),
            (UiTime::Bindings, bindings_ns),
            (UiTime::Layout, end.layout_ns),
            (UiTime::Paint, end.paint_ns),
            (UiTime::Commit, end.commit_ns),
            (UiTime::Forgiven, end.forgiven_ns),
        ];
        for (t, ns) in times {
            record.set_time(t, ns);
        }
        frame.record = record;
        frame.timed = f.profiler.timed();
        frame.touches = f.profiler.touches();
        frame.folded = f.profiler.folded();
        let detach = match (f.out.try_borrow_mut(), f.scratch.try_borrow_mut()) {
            (Ok(mut out), Ok(mut scratch)) => match out.as_mut() {
                Some(o) => !o.write(&record, &frame.entries, &mut scratch, record.t0_ns),
                None => false,
            },
            _ => false,
        };
        if detach && let Ok(mut out) = f.out.try_borrow_mut() {
            // The consumer is gone: nothing more is written.
            drop(out.take());
        }
        f.profiler.reset();
        if let Ok(mut acc) = f.acc.try_borrow_mut() {
            **acc = Acc::default();
        }
    });
    if done.is_none() {
        *frame = super::Frame::default();
    }
}

/// Every UI time is set by [`end_frame`] but shape and timers-mail (FIELD-ATTR's, the gate's).
const _: () = assert!(UI_TIMES.len() == 10);

#[cfg(test)]
pub(crate) fn site_path(site: Site) -> String {
    on!(|f| f.sites.borrow().path(site)).unwrap_or_default()
}

#[cfg(test)]
pub(crate) fn name_of(cause: Cause) -> Option<Name> {
    on!(|f| f.names.borrow().get(NameId::from_raw(cause.id()))).flatten()
}

#[cfg(test)]
pub(crate) fn faults() -> super::span::Faults {
    on!(|f| f.profiler.faults()).unwrap_or_default()
}

#[cfg(test)]
pub(crate) fn depth() -> usize {
    on!(|f| f.profiler.depth()).unwrap_or_default()
}

/// Whether an input is being routed.
#[cfg(test)]
fn routing() -> bool {
    on!(|f| f.input.get().is_some()).unwrap_or_default()
}

#[cfg(test)]
mod tests;
