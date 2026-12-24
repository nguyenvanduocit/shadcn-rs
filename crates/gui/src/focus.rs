//! Keyboard focus: which focusable element receives keys, how the user
//! acts ([`Modality`]), and the focus scopes of open layers
//! ([`FocusScope`], kept by the engine's focus manager, ADR-0024).
//!
//! A component creates a [`FocusHandle`] once (it is part of the component's
//! state, like a signal) and attaches it to an element with `track_focus`.
//! Which handle holds focus is a signal, so reading it re-renders on change.

use std::cell::RefCell;
use std::fmt;
use std::rc::Rc;

use crate::edit::TextEdit;
use crate::engine::{Commit, Owned, OwnedSelector};
use crate::geometry::{NodeId, NodePath, PathSeg};
use crate::layer::{Entry, Layer, Stack};
use crate::layout::{Frame, ScopeChain};

/// The focus handles made, numbered.
static NEXT: crate::engine::IdKind = crate::engine::IdKind::new("focus handle");
/// The windows made, for each one's own path-derived ids.
static WINDOWS: crate::engine::IdKind = crate::engine::IdKind::new("focus window");

/// The windows whose code runs now, one inside another (ADR-0015, the
/// window stack), written only here: pushed by the guard a turn or work
/// scheduled in a window enters it with ([`enter_window`],
/// [`enter_thread`], which take the engine's leave, `engine::Entering`),
/// popped as that guard drops, and a closing window struck out of every
/// place in it ([`cx::forget`]). Nothing else in this module or outside it
/// reaches it.
mod cx {
    use super::FocusRoot;
    use std::cell::{Cell, RefCell};
    use std::rc::{Rc, Weak};

    /// How deep turns of windows may nest, one inside another's code: a
    /// handler sending input to another window, work scheduled in one run
    /// from another's turn. Deeper is runaway recursion, an engine fault.
    const DEPTH: usize = 64;

    /// One place in the stack.
    #[derive(Clone, Copy, PartialEq, Eq)]
    enum Entry {
        /// The thread's own window ([`NOWHERE`]): code from outside any
        /// turn that names no window (ADR-0015, the thread-window rule).
        Thread,
        /// A window, by its salt ([`WINDOW_OF`] finds it).
        Window(u64),
        /// A window that closed while its entry was below the top: never
        /// current again; what is above or below it is.
        Gone,
    }

    /// The stack: plain data in a `Copy` cell, so a check's pushes, pops
    /// and strikes are undone by the switch, and a turn allocates nothing.
    #[derive(Clone, Copy)]
    struct Stack {
        len: usize,
        at: [Entry; DEPTH],
    }

    impl Stack {
        /// The window current: the top entry alone (ADR-0038, rule 1);
        /// `None` for the thread's own (an empty stack, or `Thread` on
        /// top) and for a closed window's, `Gone` on top: a guard cuts
        /// the stack back below its entry as it returns, so a `Gone` on
        /// top is a closed window's own code still running, which runs in
        /// no window ([`in_closed_window`]).
        fn top(&self) -> Option<u64> {
            match self.top_entry() {
                Some(Entry::Window(salt)) => Some(salt),
                Some(Entry::Thread | Entry::Gone) | None => None,
            }
        }

        /// The top entry, if any.
        fn top_entry(&self) -> Option<Entry> {
            self.len.checked_sub(1).and_then(|i| self.at.get(i).copied())
        }
    }

    /// Whether the code running is a closed window's own, after its close
    /// (ADR-0038): `Gone` on top. What it registers is `Held(Gone)` and
    /// dropped by its registrar; what it reads is the thread window's.
    pub(crate) fn in_closed_window() -> bool {
        STACK
            .try_with(|s| s.get().top_entry() == Some(Entry::Gone))
            .unwrap_or(false)
    }

    /// Whether the thread's own window is current: no entry, or `Thread`
    /// on top (not a window's code, nor a closed window's).
    pub(crate) fn in_thread_window() -> bool {
        STACK
            .try_with(|s| matches!(s.get().top_entry(), None | Some(Entry::Thread)))
            .unwrap_or(true)
    }

    crate::engine::engine_local! {
        /// The windows whose code runs now ([`Stack`]): its top (struck
        /// entries skipped) is what [`super::focused`],
        /// [`super::set_focus`], a handle's `focus()` and the window's
        /// ambient signals ([`super::WindowSignals`]) read and write. A
        /// turn pushes its window ([`enter_window`]), and its guard pops it
        /// as it ends, on return or unwind; with nothing on it, no turn
        /// runs, and the window current is the thread's own ([`NOWHERE`]),
        /// never the window of the last turn.
        [Fork] static STACK: Cell<Stack> = const { Cell::new(Stack { len: 0, at: [Entry::Gone; DEPTH] }) };
        /// Each window made on this thread, by its salt, held weakly: how
        /// the stack's entries (plain salts) find their window. Written by
        /// a window as it is made and as its last handle drops, never by
        /// its close.
        [Shared("a live index from a window's salt to its handle, held weakly; a stack entry names the salt, which forks")]
        static WINDOW_OF: RefCell<crate::hash::Map<u64, Weak<FocusRoot>>> = RefCell::default();
        /// The thread's own window: what code with no window current runs
        /// in (the reactive core used with no window, a test's top level
        /// before any window's turn). Made once, never closed nor replaced,
        /// so what is scheduled in it and what reads it stay its own
        /// (Opus r16 I2: a stand-in replaced and disposed left readers on
        /// dead signals). Shared: a fork's code with no window reads it.
        /// Made the first time its state is read ([`current_window`]),
        /// never just to schedule or run work in it: work made with no
        /// window current runs with none current ([`entered_window`]), so
        /// the reactive core used alone makes no window's signals.
        [Shared("the thread's own window, made once; its signals are the reactive arena's, which forks")]
        static NOWHERE: Rc<FocusRoot> = FocusRoot::new_detached();
    }

    /// The current window's focus (a clone is a count, not an allocation).
    pub(super) fn current() -> Rc<FocusRoot> {
        current_window()
    }

    /// The window current now: always one, the thread's own when no
    /// window's code runs ([`NOWHERE`]).
    pub(crate) fn current_window() -> Rc<FocusRoot> {
        entered_window().unwrap_or_else(thread_window)
    }

    /// The window a turn made current, if any: `None` is the thread's own
    /// ([`NOWHERE`]), which never closes, so work made then needs no
    /// window to be kept in nor entered to run (and makes none). Never a
    /// closed window: a close strikes it out of the stack ([`forget`]).
    pub(crate) fn entered_window() -> Option<Rc<FocusRoot>> {
        let salt = STACK.try_with(|s| s.get().top()).ok().flatten()?;
        WINDOW_OF
            .try_with(|w| w.try_borrow().ok().and_then(|w| w.get(&salt).and_then(Weak::upgrade)))
            .ok()
            .flatten()
    }

    /// The thread's own window ([`NOWHERE`]).
    pub(crate) fn thread_window() -> Rc<FocusRoot> {
        NOWHERE.with(Rc::clone)
    }

    /// The salt of the window current now: 0, the thread's own, when no
    /// window's code runs.
    pub(super) fn current_salt() -> u64 {
        STACK.try_with(|s| s.get().top()).ok().flatten().unwrap_or(0)
    }

    /// Whether `root` is the window current now.
    pub(crate) fn is_current(root: &Rc<FocusRoot>) -> bool {
        STACK.try_with(|s| s.get().top()).ok().flatten() == Some(root.salt)
    }

    /// `root`, made: the stack's entries can name it.
    pub(super) fn made(root: &Rc<FocusRoot>) {
        let made = WINDOW_OF.try_with(|w| {
            w.try_borrow_mut()
                .map(|mut w| {
                    // Those whose last handle went are let go as more are
                    // made: the index holds about the live ones.
                    if w.len() == w.capacity() {
                        w.retain(|_, r| r.strong_count() > 0);
                    }
                    w.insert(root.salt, Rc::downgrade(root))
                })
                .ok()
        });
        drop(made);
    }

    /// The window salted `salt` is gone (its last handle dropped).
    pub(super) fn unmade(salt: u64) {
        let gone = WINDOW_OF.try_with(|w| w.try_borrow_mut().ok().and_then(|mut w| w.remove(&salt)));
        drop(gone);
        crate::profile::wire::window_gone(salt);
    }

    /// The field profile follows the window current now (ADR-0051, class
    /// 16): what a turn gathers is its window's. Told at each change of
    /// the stack's top.
    fn told_profile(stack: &Stack) {
        crate::profile::wire::window(stack.top().unwrap_or(0));
    }

    /// Push `entry`: the guard that pops it.
    fn push(entry: Entry) -> Entered {
        let index = STACK.with(|s| {
            let mut stack = s.get();
            let index = stack.len;
            #[expect(
                clippy::panic,
                reason = "turns nested past the bound are runaway recursion, an engine fault"
            )]
            let Some(slot) = stack.at.get_mut(index) else {
                panic!("gui: turns of windows nested deeper than {DEPTH}, one inside another");
            };
            *slot = entry;
            stack.len = index.saturating_add(1);
            s.set(stack);
            told_profile(&stack);
            index
        });
        Entered { index }
    }

    /// Make `root` the current window while its code runs, until the
    /// guard drops ([`Entered`]): pushed on the stack, popped then, on
    /// return or unwind, whatever it entered from. Only the engine's turn
    /// and the work a window scheduled enter one (`_leave`). A closed
    /// window is never entered: what would run in it does not
    /// (`engine::turn`), so this is its stack's guard, never its door.
    pub(crate) fn enter_window(root: &Rc<FocusRoot>, _leave: &crate::engine::Entering) -> Entered {
        debug_assert!(!root.is_closed(), "gui: a closed window entered");
        push(Entry::Window(root.salt))
    }

    /// Make the thread's own window current while code from outside any
    /// turn runs, until the guard drops: a turn that names no window
    /// (ADR-0015, the thread-window rule). Makes no window's signals.
    pub(crate) fn enter_thread(_leave: &crate::engine::Entering) -> Entered {
        push(Entry::Thread)
    }

    /// A window's code running (`enter_window`, `enter_thread`): its
    /// place on the stack. Dropped, on return or unwind, the stack is cut
    /// back to below it: it restores no window it saved, so none it named
    /// can come back once closed.
    #[must_use = "the window is current while this lives"]
    pub struct Entered {
        index: usize,
    }

    impl Drop for Entered {
        fn drop(&mut self) {
            let index = self.index;
            STACK
                .try_with(|s| {
                    let mut stack = s.get();
                    stack.len = stack.len.min(index);
                    s.set(stack);
                    told_profile(&stack);
                })
                .ok();
        }
    }

    /// `root` closes: struck out of every place on the stack, so no guard
    /// popping down to it makes it current again (Opus r17 I1).
    pub(super) fn forget(root: &FocusRoot) {
        let salt = root.salt;
        STACK
            .try_with(|s| {
                let mut stack = s.get();
                let len = stack.len;
                for e in stack.at.iter_mut().take(len) {
                    if *e == Entry::Window(salt) {
                        *e = Entry::Gone;
                    }
                }
                s.set(stack);
                told_profile(&stack);
            })
            .ok();
    }
}

pub use cx::Entered;
use cx::current;
pub(crate) use cx::{enter_thread, enter_window, entered_window, in_closed_window, in_thread_window, is_current};

crate::engine::engine_local! {
    /// Each window's focus to hand on and focusable nodes, by its salt.
    /// Logged, not behind the window's `Rc`: the registry puts a pointer
    /// back, not what it points to, so state a fork writes lives where the
    /// rollback undoes it (ADR-0028, rule 4).
    [Fork(log)] static WINDOW_FOCUS: RefCell<crate::engine::ForkMap<u64, WindowFocus>> = RefCell::default();
    /// Windows gone while [`WINDOW_FOCUS`] was borrowed: their entries,
    /// taken out at its next use ([`sweep_gone`]), so none is left behind.
    /// Bounded: one entry per window dropped during a single borrow (a key
    /// per window, so a window counts once), all of them emptied by the
    /// next use, which every focus read or write is.
    [Fork(log)] static GONE: RefCell<crate::engine::ForkMap<u64, ()>> = RefCell::default();
}

/// One window's focus: which of its nodes holds it and whether its ring
/// shows (signals, which the reactive arena forks), and its salt, which
/// names its focus to hand on and its focusable nodes (`WINDOW_FOCUS`).
/// Each window has its own, so laying one out or moving focus in it leaves
/// another's as it was.
pub struct FocusRoot {
    /// Mixed into its node-derived ids ([`FocusHandle::for_node`]), so the
    /// same node id in two windows is two nodes.
    salt: u64,
    /// Which node holds focus: a selector (D230), so a node asking whether
    /// it is the focused one re-runs only when its answer flips. Written
    /// only by [`set_focus`], in the commit that writes `visible`.
    focused: OwnedSelector<FocusId>,
    /// Whether the input modality was [`Modality::Keyboard`] when focus last
    /// moved, which is when `focus-visible` shows: written only by
    /// [`set_focus`], from [`MODALITY`], so the two never disagree.
    visible: Owned<bool>,
    /// What the platform says of this window: each window's own, so a
    /// second window's input or resize leaves this one's as it was.
    window: WindowSignals,
    /// Its end as its last `Rc` goes ([`WindowEnd`]).
    _ending: crate::engine::Ends<WindowEnd>,
}

/// Where a window is in its life (ADR-0015, the window state machine):
///
/// ```text
/// Open ──Pipeline::close──▶ Closing ──its close turn settled──▶ Closed
///  (runs turns)           (one turn: the fixed point)          (no record)
/// ```
///
/// Closed is the record's absence ([`WINDOW_WORK`]): nothing names a
/// closed window's state, and a check's close removes the record in the
/// check's world alone.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Life {
    /// It runs turns, and owns what is made in it.
    #[default]
    Open,
    /// Its close turn runs: what is made in it still goes to it, and the
    /// close takes it too ([`FocusRoot::settle_close`]).
    Closing,
}

/// How many rounds a close takes before work that keeps making work in a
/// closing window is a fault of the close, not a hang.
pub(crate) const CLOSE_ROUNDS: usize = 64;

/// What a window owns of the work made in it, by its salt ([`WINDOW_WORK`]):
/// present while it is open or closing, gone once it closed (its work was
/// ended by its close, and what names it never runs: `engine::Here`). Not
/// behind the window's `Rc`: logged, so what a fork writes there its
/// rollback undoes (ADR-0028, rule 4).
#[derive(Clone, Default)]
struct WindowWork {
    /// The pipeline owns speech. A turn resolves its queue through this window's entry.
    speech: std::rc::Weak<std::cell::RefCell<crate::access::Speech>>,
    /// Where it is in its life ([`Life`]).
    life: Life,
    /// The effects made in it that no scope owns (made at a turn's top,
    /// a setup's own): disposed as it closes, in its own turn
    /// ([`FocusRoot::dispose_effects`]). Those disposed before are let go
    /// as more are made.
    effects: Vec<crate::reactive::Effect>,
    /// The engine's live obligations made in it ([`WindowOwned`]): each
    /// ended, once, as it closes, whatever still holds them (ADR-0034,
    /// S4). Held weakly: one already gone is let go as more are made.
    owned: Vec<std::rc::Weak<dyn WindowOwned>>,
    /// Glide requests that a presented commit has not acknowledged.
    glide_requests: crate::scroll::GlideRequests,
    /// Coalesce placement, input and list edits until post-layout feedback.
    scroll_work: crate::hash::Set<crate::ScrollHandle>,
}

// A logged value (ADR-0034 S7, audited): `&WindowWork` changes nothing.
crate::engine::fork_value_audited!(WindowWork);
impl crate::engine::parts_seal::Sealed for WindowWork {}
impl crate::engine::Parts for WindowWork {
    /// Each effect handle and each weak obligation on its own box (S9).
    /// Every field named (the drain lint).
    fn parts(self, out: &mut Vec<Box<dyn std::any::Any>>) {
        let Self {
            life,
            effects,
            owned,
            speech,
            glide_requests,
            scroll_work,
        } = self;
        speech.parts(out);
        for e in effects {
            crate::engine::whole(e, out);
        }
        for o in owned {
            crate::engine::whole(o, out);
        }
        crate::engine::whole(life, out);
        crate::engine::whole(glide_requests, out);
        crate::engine::whole(scroll_work, out);
    }
}
impl crate::engine::sealed::Sealed for WindowWork {}
impl crate::engine::ForkClone for WindowWork {
    /// Copy the short work lists and pending glide requests on a fork's
    /// first write to the entry.
    fn fork_clone(&self) -> Self {
        self.clone()
    }
}

crate::engine::engine_local! {
    /// Each open window's work ([`WindowWork`]), by its salt.
    [Fork(log)] static WINDOW_WORK: RefCell<crate::engine::ForkMap<u64, WindowWork>> = RefCell::default();
}

/// The windows' work and focus as the live registry holds them, by
/// window in the order they were made (salts rise), with no id: what V2
/// compares between two engines (review r18, decision 6).
#[cfg(test)]
pub(crate) fn registry_summary() -> String {
    let mut work: Vec<(u64, String)> = WINDOW_WORK.with_borrow(|w| {
        w.iter()
            .map(|(salt, w)| {
                let owned = w.owned.iter().filter(|o| o.strong_count() > 0).count();
                (*salt, format!("{:?} effects {} owned {owned}", w.life, w.effects.len()))
            })
            .collect()
    });
    work.sort_unstable_by_key(|(salt, _)| *salt);
    let mut focus: Vec<(u64, bool)> =
        WINDOW_FOCUS.with_borrow(|f| f.iter().map(|(salt, f)| (*salt, f.hand_on.is_some())).collect());
    focus.sort_unstable_by_key(|(salt, _)| *salt);
    format!(
        "work {:?} hand_on {:?}",
        work.into_iter().map(|(_, w)| w).collect::<Vec<_>>(),
        focus.into_iter().map(|(_, h)| h).collect::<Vec<_>>()
    )
}

/// Connect a live pipeline's queue to the window that owns it.
pub(crate) fn attach_speech(speech: &Rc<std::cell::RefCell<crate::access::Speech>>) {
    if !crate::engine::forking() {
        window_work(window_id().get(), |w| w.speech = Rc::downgrade(speech));
    }
}

/// Resolve the queue only in the live world.
pub(crate) fn speech_queue() -> Option<Rc<std::cell::RefCell<crate::access::Speech>>> {
    if crate::engine::forking() {
        return None;
    }
    let salt = window_id().get();
    WINDOW_WORK.with_borrow(|windows| windows.get(&salt)?.speech.upgrade())
}

/// Write window `salt`'s work, if it is open and the table not borrowed.
fn window_work<R>(salt: u64, f: impl FnOnce(&mut WindowWork) -> R) -> Option<R> {
    WINDOW_WORK
        .try_with(|w| w.try_with_mut(|w| w.contains_key(&salt).then(|| f(w.entry_mut(salt)))))
        .ok()
        .flatten()
        .flatten()
}

pub(crate) fn mark_scroll(window: WindowId, handle: crate::ScrollHandle) {
    if window_work(window.get(), |w| w.scroll_work.insert(handle)) == Some(true) {
        // During feedback the current batch has already been taken. A new
        // mark needs a pass even when no tracked layout input changed.
        crate::reactive::LayoutFeedback::requested(window);
    }
}

/// Take a snapshot before calling out. A mark made during feedback belongs
/// to the next pass, even when its handle also occurs later in this batch.
pub(crate) fn scroll_work(drain: bool) -> smallvec::SmallVec<[crate::ScrollHandle; 4]> {
    let salt = window_id().get();
    let pending: smallvec::SmallVec<[_; 4]> = WINDOW_WORK.with_borrow(|windows| {
        windows
            .get(&salt)
            .into_iter()
            .flat_map(|w| w.scroll_work.iter().copied())
            .collect()
    });
    if drain && !pending.is_empty() {
        window_work(salt, |w| w.scroll_work.clear());
    }
    pending
}

pub(crate) fn edit_glide_requests<R>(
    window: WindowId,
    edit: impl FnOnce(&mut crate::scroll::GlideRequests) -> R,
) -> Option<R> {
    window_work(window.get(), |w| edit(&mut w.glide_requests))
}

pub(crate) fn accepts_scroll_writes(window: WindowId) -> bool {
    !in_closed_window()
        && (window.get() == 0
            || WINDOW_WORK.with_borrow(|w| w.get(&window.get()).is_some_and(|entry| entry.life == Life::Open)))
}

/// A live obligation of the engine's that its window ends as it closes
/// (a list's views and their worker): its end is idempotent, as its own
/// owner (a scope, its last live handle) may have ended it first.
pub(crate) trait WindowOwned {
    /// End it (again: nothing).
    fn end_with_window(&self);
}

/// The current window owns `owned` ([`WindowOwned`]): ended as it closes.
/// Whether a window took it: not with no window's code running (the
/// thread's own never closes). In a check, the check's copy of the
/// window's work takes it, gone with the check (review r17, decision 1).
/// Only [`crate::engine::own`] calls it.
pub(crate) fn owned_by_window(owned: std::rc::Weak<dyn WindowOwned>) -> bool {
    let Some(window) = entered_window() else {
        return false;
    };
    window_work(window.salt, |w| {
        if w.owned.len() == w.owned.capacity() {
            w.owned.retain(|o| o.strong_count() > 0);
        }
        w.owned.push(owned);
    })
    .is_some()
}

/// The ambient state of one window that its code reads (tracked) without
/// naming it: where the pointer is over it
/// ([`crate::interact::pointer_position`]), whether it has the keyboard
/// focus ([`crate::interact::window_active`]), its size
/// ([`crate::environment::window_size`]) and whether it can be seen
/// ([`crate::environment::window_visible`]). The current window's
/// ([`window_signals`]). How the user acts ([`Modality`]) and reduced
/// motion are the user's, one for the app.
#[derive(Clone, Copy)]
pub(crate) struct WindowSignals {
    pub(crate) pointer: Owned<Option<(f32, f32)>>,
    pub(crate) active: Owned<bool>,
    pub(crate) size: Owned<Option<(f32, f32)>>,
    pub(crate) visible: Owned<bool>,
    pub(crate) window_buttons: Owned<Option<crate::Bounds>>,
    pub(crate) safe_area: Owned<Option<crate::Edges<f32>>>,
    pub(crate) keyboard: Owned<f32>,
    pub(crate) files: Owned<bool>,
    pub(crate) text_menu: Owned<Option<crate::text_menu::TextMenu>>,
    /// The first and the last text selected in the window's area
    /// ([`crate::SelectionArea`]): a list keeps the rows between them built.
    pub(crate) selected: Owned<Option<(NodePath, NodePath)>>,
}

impl WindowSignals {
    fn new() -> Self {
        Self {
            pointer: Owned::labeled("pointer", None),
            active: Owned::labeled("window active", true),
            size: Owned::labeled("window size", None),
            visible: Owned::labeled("window visible", true),
            window_buttons: Owned::labeled("window buttons", None),
            safe_area: Owned::labeled("safe area", None),
            keyboard: Owned::labeled("keyboard inset", 0.0),
            files: Owned::labeled("files hovering", false),
            text_menu: Owned::labeled("text menu", None),
            selected: Owned::labeled("selected texts", None),
        }
    }

    fn dispose(self) {
        self.pointer.dispose_quietly();
        self.active.dispose_quietly();
        self.size.dispose_quietly();
        self.visible.dispose_quietly();
        self.window_buttons.dispose_quietly();
        self.safe_area.dispose_quietly();
        self.keyboard.dispose_quietly();
        self.files.dispose_quietly();
        self.text_menu.dispose_quietly();
        self.selected.dispose_quietly();
    }
}

/// The current window's ambient signals ([`WindowSignals`]), to read. A
/// closed window's code after its close reads the thread window's.
pub(crate) fn window_signals() -> WindowSignals {
    current().window
}

/// The window an engine write made now lands in (D083): the current one,
/// or none while a closed window's own code runs after its close, where a
/// write is a no-op. Never the thread window's read fallback: that is for
/// reads only.
pub(crate) fn window_to_write() -> Option<Rc<FocusRoot>> {
    match crate::engine::admit() {
        crate::engine::Admission::Run(_) => Some(current()),
        crate::engine::Admission::Refuse => None,
    }
}

/// The ambient signals a write made now lands in ([`window_to_write`]).
pub(crate) fn window_signals_to_write() -> Option<WindowSignals> {
    window_to_write().map(|w| w.window)
}

/// What a focus on a node requested before layout published it carries until
/// it is judged (D335, rule 5). It is a state of the current focus and has no
/// target of its own: the target is the focused node. It is set and ended
/// only where focus is written ([`write_focus`]).
#[derive(Clone)]
struct Unjudged {
    /// The last judged focus (a node accepted at its write, a restore, a
    /// press, Tab, or none) and its scopes. Rule 6 reads this as the node the
    /// request was made from, never the unjudged target, and a refusal goes
    /// back to it. A run of such requests keeps the first one's.
    base: Option<FocusId>,
    base_scopes: ScopeChain,
    /// `here` at the latest request of the run.
    here: ScopeChain,
    /// A locating act came after the latest request: it, not the request,
    /// says where the user is, so `here` is not set when it is judged.
    located: bool,
}

/// A window's focus to hand on once laid out ([`hand_on`]) and its
/// focusable nodes as its last layout left them ([`publish`]).
#[derive(Clone, Default)]
struct WindowFocus {
    /// Written often (each `hand_on`), and small: a check's copy of it is
    /// a bit copy.
    hand_on: Option<HandOn>,
    /// Focus can move and blur within a single callback, before another settle.
    start: Option<NavigationStart>,
    /// The pointer focus scopes of the user's latest act of pointing at or
    /// selecting a node (D332): a press, an assistive-technology focus, or
    /// the node focus last moved to. It says where the user is while no
    /// node holds focus, and which scopes a request may enter. Shared
    /// (O(1) to copy), never a timer.
    here: ScopeChain,
    /// Set while focus rests on a node requested before layout published it
    /// (rule 5, D335): the settle judges it once the node is laid out
    /// ([`guard_unjudged_focus`]). Any write to none, to a laid out node or
    /// a restore ends it.
    unjudged: Option<Unjudged>,
    /// Published whole by each layout ([`publish`]), and large: shared, so
    /// a check's copy of the entry shares the live set (ADR-0034, S7). A
    /// check's layout publishes a set of its own beside it, never copying
    /// the live one; live, the one owner refills its buffers in place.
    focusables: Rc<Focusables>,
}

// A logged value (ADR-0034 S7, audited): `&WindowFocus` changes nothing.
crate::engine::fork_value_audited!(WindowFocus);
impl crate::engine::parts_seal::Sealed for WindowFocus {}
impl crate::engine::Parts for WindowFocus {
    /// The published set, let go of at once if live shares it (S9).
    /// Every field named (the drain lint).
    fn parts(self, out: &mut Vec<Box<dyn std::any::Any>>) {
        let Self {
            hand_on,
            start,
            here,
            unjudged,
            focusables,
        } = self;
        crate::engine::whole(hand_on, out);
        crate::engine::whole(start, out);
        crate::engine::whole(here, out);
        crate::engine::whole(unjudged, out);
        crate::engine::Parts::parts(focusables, out);
    }
}
impl crate::engine::sealed::Sealed for WindowFocus {}
impl crate::engine::ForkClone for WindowFocus {
    /// O(1): the hand-on is copied, the focusable set shared.
    fn fork_clone(&self) -> Self {
        Self {
            hand_on: self.hand_on,
            start: self.start,
            here: self.here.clone(),
            unjudged: self.unjudged.clone(),
            focusables: Rc::clone(&self.focusables),
        }
    }
}

impl FocusRoot {
    /// A window's. Making one switches no window: the caller's stays
    /// current, and this one is current only in its own turns
    /// (`engine::turn`).
    #[must_use]
    pub fn new() -> Rc<Self> {
        // Hashed into the handles of its nodes ([`FocusHandle::for_node`]),
        // which a caller holds: unique as they are.
        let salt = crate::engine::unique_id(&WINDOWS);
        WINDOW_WORK.with_borrow_mut(|w| w.insert(salt, WindowWork::default()));
        let root = Rc::new(Self::with_salt(salt));
        cx::made(&root);
        root
    }
}

impl FocusRoot {
    /// Open → Closing ([`Life`]): whether it was open. Its live owner
    /// begins its close (`Pipeline::close`), then runs one turn of it in
    /// which the close settles ([`Self::settle_close`]) and ends
    /// ([`Self::finish_close`]). Closing again, or from inside its own
    /// close, does nothing.
    pub(crate) fn begin_close(&self) -> bool {
        window_work(self.salt, |w| {
            let open = w.life == Life::Open;
            w.life = Life::Closing;
            open
        })
        .unwrap_or(false)
    }

    /// The close's fixed point, inside its close turn (ADR-0015, the close
    /// order): round after round, every piece of work it owns is taken out
    /// and ended there, in it: its effects disposed (their cleanups run),
    /// its timers, hooks after layout and mailboxes cancelled and dropped,
    /// its obligations ended. What that work makes in it in turn is the
    /// next round's, until a round finds none. `Err` with the rounds run
    /// when work keeps making work past [`CLOSE_ROUNDS`]: a fault of the
    /// close, never a hang.
    pub(crate) fn settle_close(self: &Rc<Self>) -> Result<(), usize> {
        for _ in 0..CLOSE_ROUNDS {
            if !self.close_round() {
                return Ok(());
            }
        }
        Err(CLOSE_ROUNDS)
    }

    /// One round of [`Self::settle_close`]: whether it found any work.
    fn close_round(self: &Rc<Self>) -> bool {
        let (effects, owned) = window_work(self.salt, |w| {
            (std::mem::take(&mut w.effects), std::mem::take(&mut w.owned))
        })
        .unwrap_or_default();
        let mut found = !effects.is_empty() || !owned.is_empty();
        // Each piece ends though one panics: inside the close turn, each
        // panic goes to its arbiter as it is caught.
        let mut all = crate::engine::Gather::new();
        for e in effects {
            all.run(|| e.dispose());
        }
        found |= all.run(|| crate::clock::cancel_window(self)).unwrap_or(0) > 0;
        found |= all.run(|| crate::component::cancel_hooks(self)).unwrap_or(0) > 0;
        found |= all.run(|| crate::mailbox::close_window(self)).unwrap_or(0) > 0;
        for o in owned {
            if let Some(o) = o.upgrade() {
                all.run(|| o.end_with_window());
            }
        }
        all.finish();
        found
    }

    /// Closing → Closed, the last step of its close turn: its record goes
    /// (a debug build panics should a settled close leave work in it), no
    /// place on the window stack names it any more, and its signals end in
    /// the running world. `settled`: whether [`Self::settle_close`] found
    /// none left; one that did not was a fault, already raised, and what it
    /// left belongs to no open window, so never runs.
    pub(crate) fn finish_close(&self, settled: bool) {
        let left = WINDOW_WORK
            .try_with(|w| w.try_with_mut(|w| w.remove(&self.salt)).flatten())
            .ok()
            .flatten();
        if let Some(left) = &left {
            debug_assert!(
                !settled
                    || (left.effects.iter().all(|e| !e.is_alive()) && left.owned.iter().all(|o| o.strong_count() == 0)),
                "gui: a window's record removed while it still holds work"
            );
        }
        drop(left);
        cx::forget(self);
        self.end();
    }

    /// Whether it closed ([`Self::finish_close`]): its record is gone.
    pub(crate) fn is_closed(&self) -> bool {
        // The thread's own (salt 0) never closes, and keeps no work table:
        // what it owns lives as long as the thread.
        self.salt != 0
            && WINDOW_WORK
                .try_with(|w| w.try_with(|w| !w.contains_key(&self.salt)).unwrap_or(false))
                .unwrap_or(true)
    }

    /// It owns `effect`, made in it with no scope to own it: disposed as
    /// it closes ([`Self::settle_close`]; made while it closes, by the
    /// close's next round). A fork's effect goes with it. A closed window
    /// owns nothing: an effect made for one is disposed at once. No code
    /// runs in a closed window (it is struck off the stack), so this is a
    /// guard, not a path: such an effect's cleanups would run where the
    /// caller runs.
    pub(crate) fn own_effect(&self, effect: crate::reactive::Effect) {
        if crate::engine::forking() {
            return;
        }
        let owned = window_work(self.salt, |w| {
            // Those disposed since are let go before the list grows: it
            // holds at most twice the live ones.
            if w.effects.len() == w.effects.capacity() {
                w.effects.retain(crate::reactive::Effect::is_alive);
            }
            w.effects.push(effect);
        });
        if owned.is_none() && self.salt != 0 {
            effect.dispose();
        }
    }

    /// Its signals and entries ended in the running world: an explicit
    /// close a check makes ends the check's copies (review r17, decision 3).
    fn end(&self) {
        let (focused, visible, window, salt) = (self.focused, self.visible, self.window, self.salt);
        end_window(focused, visible, window, salt);
    }
}

/// A window's signals and entries ended, in the running world.
fn end_window(focused: OwnedSelector<FocusId>, visible: Owned<bool>, window: WindowSignals, salt: u64) {
    // The selector's flags and value with it: no reader keeps a flag of a
    // closed window (`current` never names one again).
    focused.dispose_quietly();
    visible.dispose_quietly();
    window.dispose();
    // Its entry goes now, or, the map borrowed (a window dropped while its
    // focus is read), at the map's next use: never left behind. Its work
    // table goes too (a window dropped unclosed): closed, its work never
    // runs.
    let work = WINDOW_WORK
        .try_with(|w| w.try_with_mut(|w| w.remove(&salt)).flatten())
        .ok()
        .flatten();
    drop(work);
    let removed = WINDOW_FOCUS
        .try_with(|w| w.try_with_mut(|w| drop(w.remove(&salt))).is_some())
        .unwrap_or(true);
    if !removed {
        GONE.try_with(|g| g.with_mut(|g| g.insert(salt, ()))).ok();
    }
}

/// A window's end, as its [`FocusRoot`]'s last `Rc` goes: its index entry
/// ([`cx::unmade`]), its signals and its entries, in the world that made it
/// ([`crate::engine::Ends`], ADR-0035). A live window a check drops goes
/// once the check has switched back: released in the check, the rollback
/// would put its entry and its signals back with no window left to release
/// them (ADR-0028; review r18, decision 4).
struct WindowEnd {
    focused: OwnedSelector<FocusId>,
    visible: Owned<bool>,
    window: WindowSignals,
    salt: u64,
}

impl crate::engine::Ending for WindowEnd {
    fn end(self) {
        cx::unmade(self.salt);
        end_window(self.focused, self.visible, self.window, self.salt);
    }
}

/// Take out the entries of windows gone while the map was borrowed.
fn sweep_gone() {
    let gone: Vec<u64> = GONE.with_borrow_mut(|g| {
        if g.is_empty() {
            return Vec::new();
        }
        let keys: Vec<u64> = g.iter().map(|(k, ())| *k).collect();
        for k in &keys {
            g.remove(k);
        }
        keys
    });
    if gone.is_empty() {
        return;
    }
    let removed: Vec<WindowFocus> =
        WINDOW_FOCUS.with_borrow_mut(|w| gone.iter().filter_map(|salt| w.remove(salt)).collect());
    drop(removed);
}

/// What the current window's focus to hand on and focusable nodes are
/// ([`WindowFocus`]), read.
fn window_focus<R>(f: impl FnOnce(Option<&WindowFocus>) -> R) -> R {
    sweep_gone();
    let salt = current().salt;
    WINDOW_FOCUS.with_borrow(|w| f(w.get(&salt)))
}

/// The current window's [`WindowFocus`], written (logged in a fork);
/// `None`, nothing written, where a write lands in no window
/// ([`window_to_write`]).
fn window_focus_mut<R>(f: impl FnOnce(&mut WindowFocus) -> R) -> Option<R> {
    let salt = window_to_write()?.salt;
    sweep_gone();
    Some(WINDOW_FOCUS.with_borrow_mut(|w| f(w.entry_mut(salt))))
}

impl fmt::Debug for FocusRoot {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("FocusRoot")
            .field("salt", &self.salt)
            .finish_non_exhaustive()
    }
}

impl FocusRoot {
    /// The thread's own, for code that runs outside any window.
    fn new_detached() -> Rc<Self> {
        Rc::new(Self::with_salt(0))
    }

    /// Its state, `salt` its id, ending with it ([`WindowEnd`]).
    fn with_salt(salt: u64) -> Self {
        let (focused, visible, window) = (
            OwnedSelector::labeled("focus"),
            Owned::labeled("focus-visible", false),
            WindowSignals::new(),
        );
        Self {
            salt,
            focused,
            visible,
            window,
            _ending: crate::engine::Ends::new(WindowEnd {
                focused,
                visible,
                window,
                salt,
            }),
        }
    }
}

#[derive(Clone, Copy)]
struct HandOn {
    from: FocusId,
    into: crate::access::NodeRef,
    or: Option<FocusId>,
}

/// Focus held by `from`, which the next frame takes out of reach (its node
/// goes inert or away: a carousel's slide leaving the view), goes on to the
/// first Tab stop inside the node `into` names, else to `or`, so it is not
/// lost (reka's carousel `rescueFocus`). Applied as that frame settles,
/// only if `from` still holds focus and no node holds it any more.
pub fn hand_on(from: FocusId, into: crate::access::NodeRef, or: Option<FocusHandle>) {
    let h = HandOn {
        from,
        into,
        or: or.map(FocusHandle::id),
    };
    window_focus_mut(|w| w.hand_on = Some(h));
}

/// Hand focus on as [`hand_on`] asked; whether it moved.
fn take_hand_on(frame: &Frame, stack: &Stack) -> bool {
    // Written only when one is asked for: a frame with none logs nothing.
    if !window_focus(|w| w.is_some_and(|w| w.hand_on.is_some())) {
        return false;
    }
    let Some(h) = window_focus_mut(|w| w.hand_on.take()).flatten() else {
        return false;
    };
    if focused_now() != Some(h.from) || node_of(frame, h.from).is_some() {
        return false;
    }
    let tab_focus = tab_focus();
    let inside = frame
        .ref_index(h.into)
        .and_then(|owner| {
            frame.subtree(owner).find_map(|(i, _)| {
                (!stack.blocked(frame, i) && is_tab_stop(frame, i, &tab_focus, || stack.untabbable(frame, i)))
                    .then_some(i)
            })
        })
        .and_then(|i| focus_at(frame, i));
    let Some(to) = inside.or(h.or.filter(|&id| node_of(frame, id).is_some())) else {
        return false;
    };
    engine_focus(frame, Some(to), FocusMove::Ordinary);
    true
}

/// The identity of one focusable element.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct FocusId(u64);

impl FocusId {
    /// It as an element key: no two ids issued share one, so what it
    /// focuses can be keyed by it among its siblings (a virtual list's
    /// rows).
    #[must_use]
    pub const fn key(self) -> crate::ElementKey {
        self.0
    }
}

/// A focus target that stays the same across frames.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct FocusHandle {
    id: FocusId,
}

impl Default for FocusHandle {
    fn default() -> Self {
        Self::new()
    }
}

impl FocusHandle {
    /// Allocate a distinct handle for a focusable element.
    #[must_use]
    pub fn new() -> Self {
        Self {
            id: FocusId(crate::engine::unique_id(&NEXT)),
        }
    }

    /// The handle of a node focusable by its place, by its id in the tree
    /// of the current window: the same id in another window is another
    /// node.
    #[must_use]
    pub fn for_node(id: crate::geometry::NodeId) -> Self {
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        current().salt.hash(&mut h);
        id.hash(&mut h);
        // The top bit keeps these apart from counted handles.
        Self {
            id: FocusId(h.finish() | (1 << 63)),
        }
    }

    /// Return the identity used to track this handle across frames.
    #[must_use]
    pub fn id(self) -> FocusId {
        self.id
    }

    /// Whether this handle holds focus (reactive: a reader re-runs only
    /// when this answer flips, not on every move of focus).
    #[must_use]
    #[cfg_attr(debug_assertions, track_caller)]
    pub fn is_focused(self) -> bool {
        current().focused.is(&self.id)
    }

    /// Give this handle focus; its ring shows when the user is at the
    /// keyboard ([`modality`]), as a script's `focus()` matches
    /// `:focus-visible` after a key.
    pub fn focus(self) {
        set_focus(Some(self.id), false);
    }

    /// Drop focus if this handle holds it.
    pub fn blur(self) {
        if self.is_focused() {
            set_focus(None, false);
        }
    }
}

/// A window, by identity: the key of state an app keeps per window (one
/// tooltip open in each), never a handle to it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct WindowId(u64);

impl WindowId {
    /// As a number, to key a map (unique on this thread; the thread's own
    /// window's is 0).
    #[must_use]
    pub const fn get(self) -> u64 {
        self.0
    }
}

/// The window whose code runs now (ADR-0015, the window stack): the
/// thread's own when none's does. Not reactive: which window runs code is
/// not state its code reads to change.
#[must_use]
pub fn window_id() -> WindowId {
    WindowId(cx::current_salt())
}

/// The focused element, if any (reactive).
#[must_use]
#[cfg_attr(debug_assertions, track_caller)]
pub fn focused() -> Option<FocusId> {
    current().focused.get()
}

/// Whether the current focus shows its ring: the user was at the keyboard
/// when it moved there (reactive).
#[must_use]
#[cfg_attr(debug_assertions, track_caller)]
pub fn focus_visible() -> bool {
    current().visible.get()
}

/// Move focus to `id`. `by_keyboard`: the keyboard moved it, so the input
/// modality is [`Modality::Keyboard`] from now on; otherwise the modality
/// is left as it is. The ring shows when the modality is `Keyboard`: one
/// fact decides it, whoever moves focus.
pub fn set_focus(id: Option<FocusId>, by_keyboard: bool) {
    write_focus(id, by_keyboard, FocusMove::Ordinary);
}

#[derive(Clone, Copy)]
enum FocusMove {
    Ordinary,
    /// Return to a live focus target held across a layer or a refused request.
    Restore,
}

fn write_focus(id: Option<FocusId>, by_keyboard: bool, movement: FocusMove) {
    // A closed window's own code, after its close, moves no focus
    // (ADR-0038 rule 3, D083): the write lands in no window, the one below
    // it included.
    let Some(root) = window_to_write() else {
        return;
    };
    // Focus asked for a node laid out but not shown does nothing, as
    // `focus()` on an element that is not rendered does nothing in a
    // browser: what holds focus keeps it.
    let from = root.focused.get_untracked();
    // What a request is made from is the last judged focus, never one still
    // waiting to be (rule 5).
    let base = judged_focus(from);
    if let Some(id) = id
        && !may_focus(id, &base.1, movement)
    {
        return;
    }
    // One commit: what reads focus, its ring and the modality sees them
    // change together, never the pair half written (ADR-0015). Part of the
    // turn under way (a handler's), or one of its own.
    crate::engine::in_turn(|t| {
        crate::engine::commit(t, |c| {
            if by_keyboard {
                set_modality(Modality::Keyboard, c);
            }
            let visible = id.is_some() && MODALITY.with(|m| m.get_untracked()) == Modality::Keyboard;
            if let Some(id) = id {
                window_focus_mut(|w| {
                    // Rule 2: focus moved to a node, whoever moved it and
                    // wherever from: the user is where it is now. A node
                    // not yet published leaves `here` for the settle, and
                    // focus on it is unjudged until then (rule 5): an
                    // ordinary request starts or goes on with a run, keeping
                    // the base; anything else, and a laid out node, ends it.
                    let chain = w.focusables.scope_chain(id);
                    w.unjudged = match (&chain, movement) {
                        (None, FocusMove::Ordinary) => Some(Unjudged {
                            base: base.0,
                            base_scopes: base.1.clone(),
                            here: w.here.clone(),
                            located: false,
                        }),
                        _ => None,
                    };
                    if let Some(chain) = chain
                        && w.here != chain
                    {
                        w.here = chain;
                    }
                    if let Some(&(_, node, ..)) = w.focusables.paths.iter().find(|p| p.0 == id) {
                        w.start = Some(NavigationStart::Node(node));
                    }
                });
            } else if window_focus(|w| w.is_some_and(|w| w.unjudged.is_some())) {
                window_focus_mut(|w| w.unjudged = None);
            }
            root.focused.put(id, c);
            root.visible.put(visible, c);
        });
    });
}

/// Whether focus may move to `id` now: it is shown, and (rule 6) an app
/// request into a pointer focus scope comes from a user who is inside it.
/// The request is open when the nearest scope of `id` is none, is above
/// the node holding focus, or is among the scopes of the user's latest act
/// (`here`). Entry goes up to the scopes above a press and never down into
/// a preview nested in them. A node not yet published is checked at the
/// settle ([`guard_unjudged_focus`]). `from`: the scopes of the node it is
/// made from ([`judged_focus`]).
fn may_focus(id: FocusId, from: &ScopeChain, movement: FocusMove) -> bool {
    window_focus(|w| {
        let Some(w) = w else { return true };
        let f = &w.focusables;
        if f.hidden.contains(&id) {
            return false;
        }
        if !matches!(movement, FocusMove::Ordinary) {
            return true;
        }
        let Some(near) = f.scope_chain(id).and_then(|c| c.nearest()) else {
            return true;
        };
        w.here.contains(near) || from.contains(near)
    })
}

/// The focus a request made now is made from, with its scopes: the node
/// holding focus, or, while that is still unjudged, the last judged one.
fn judged_focus(held: Option<FocusId>) -> (Option<FocusId>, ScopeChain) {
    window_focus(|w| {
        w.map(|w| match &w.unjudged {
            Some(u) => (u.base, u.base_scopes.clone()),
            None => (
                held,
                held.and_then(|id| w.focusables.scope_chain(id)).unwrap_or_default(),
            ),
        })
    })
    .unwrap_or((held, ScopeChain::default()))
}

/// The user located a node whose scopes are `chain` (rule 1): a pointer
/// press, or assistive technology's focus action. It is the user's act, so
/// it sets where the user is, and nothing else decides that but the next
/// act or the node focus moves to.
///
/// `at`: the node a press hit that takes no focus. Tab goes on from there,
/// as it does from the node a press focused (rule 7).
pub(crate) fn pointer_entry(chain: ScopeChain, at: Option<NodeId>) {
    if window_focus(|w| w.is_some_and(|w| w.here != chain || w.unjudged.is_some() || at.is_some())) {
        window_focus_mut(|w| {
            if let Some(unjudged) = &mut w.unjudged {
                unjudged.located = true;
            }
            if w.here != chain {
                w.here = chain;
            }
            if let Some(node) = at {
                w.start = Some(NavigationStart::Node(node));
            }
        });
    }
}

/// How the user acts now: one fact of the engine (reka's
/// `useIsUsingKeyboard`). A key press makes it `Keyboard`; a pointer
/// pressing or moving makes it `Pointer`, before any handler of that
/// event runs. Focus the engine moves itself (a layer opening or closing,
/// a trap pulling focus back) shows its ring when it is `Keyboard`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Modality {
    /// A key press established keyboard navigation.
    Keyboard,
    /// Pointer input established the current modality. This is the initial state.
    #[default]
    Pointer,
}

/// A window's focusable nodes as its last layout left them: those it laid
/// out but does not show ([`Frame::shown`]), whose focus asked for is
/// refused, and where each shown one lies (its path), for what asks where
/// focus is before the next layout.
#[derive(Clone, Default)]
struct Focusables {
    /// Physical nodes and parent indices at the last structural epoch.
    tree: Vec<(NodeId, Option<usize>)>,
    tree_at: Vec<usize>,
    hidden: Vec<FocusId>,
    /// Scope regions on the published paths. Before replacing those paths,
    /// remember which scope held the opener, even if input moved focus and
    /// removed the entire region between two settles.
    scopes: Vec<NodeId>,
    prior_scope: Option<(FocusId, NodeId)>,
    /// Each shown one's node, and where its chain starts and ends in
    /// `chains`.
    paths: Vec<(FocusId, NodeId, usize, usize)>,
    /// The first shown target for each handle in the published frame.
    targets: crate::hash::Map<FocusId, usize>,
    /// The pointer focus scopes of each focus target inside one (none for
    /// one outside every scope).
    keyboard_scopes: crate::hash::Map<FocusId, ScopeChain>,
    /// The nodes from each shown one up, through layers, with their last
    /// steps: one buffer, no allocation per node.
    chains: Vec<(NodeId, PathSeg)>,
    /// The frame they were taken from: its epoch and change count.
    of: Option<(u64, usize)>,
}

#[derive(Clone, Copy)]
enum NavigationStart {
    Node(NodeId),
    Gap { parent: NodeId, previous: Option<NodeId> },
}

impl NavigationStart {
    /// Collapse the range when its container or left neighbour disappears.
    /// The previous frame still knows the order of a whole run removed at once.
    fn relocated(self, old: &[(NodeId, Option<usize>)], frame: &Frame) -> Option<Self> {
        let lost = match self {
            Self::Node(id) if frame.index_of(id).is_some() => return Some(self),
            Self::Node(id) => id,
            Self::Gap { parent, previous } => {
                if let Some(p) = frame.index_of(parent) {
                    let Some(left) = previous else { return Some(self) };
                    if frame.index_of(left).and_then(|i| frame.node(i)?.parent) == Some(p) {
                        return Some(self);
                    }
                    left
                } else {
                    parent
                }
            }
        };
        let mut child = old.iter().position(|n| n.0 == lost)?;
        loop {
            let parent = old.get(child)?.1?;
            let id = old.get(parent)?.0;
            if let Some(p) = frame.index_of(id) {
                let surviving = |&(node, owner): &(NodeId, Option<usize>)| {
                    let i = frame.index_of(node)?;
                    (owner == Some(parent) && frame.node(i)?.parent == Some(p)).then_some(i)
                };
                let earlier = old.get(parent..child)?.iter().rev().find_map(surviving);
                let previous = earlier.or_else(|| {
                    let next = old.get(child.saturating_add(1)..)?.iter().find_map(surviving)?;
                    frame.previous_sibling_of(next)
                });
                return Some(Self::Gap {
                    parent: id,
                    previous: previous.and_then(|i| frame.node(i).map(|n| n.id)),
                });
            }
            child = parent;
        }
    }
}

impl Focusables {
    /// The pointer focus scopes of the node focused by `id`, empty outside
    /// every scope; `None` while it is not published (shown) here.
    fn scope_chain(&self, id: FocusId) -> Option<ScopeChain> {
        self.targets
            .contains_key(&id)
            .then(|| self.keyboard_scopes.get(&id).cloned().unwrap_or_default())
    }

    fn scope_of(&self, id: FocusId) -> Option<NodeId> {
        let prior = self.prior_scope.filter(|(held, _)| *held == id);
        if self.scopes.is_empty() && prior.is_none() {
            return None;
        }
        let Some(&(_, _, from, to)) = self.paths.iter().find(|(handle, ..)| *handle == id) else {
            return prior.map(|(_, scope)| scope);
        };
        self.chains
            .get(from..to)?
            .iter()
            .map(|(node, _)| *node)
            .find(|node| self.scopes.contains(node))
    }
}

/// Take the current window's focusable nodes from `frame`, into the
/// buffers kept from the last. Layout calls it as it ends, so what runs
/// after it (a list's watcher, a hook after layout, the focus rules) asks
/// against the frame as it is now. A frame already taken (focus alone
/// moved since) is not read again.
pub(crate) fn publish(frame: &Frame) {
    let key = (frame.epoch(), frame.focus_revision);
    if window_focus(|w| w.is_some_and(|w| w.focusables.of == Some(key))) {
        return;
    }
    let held = focused_now();
    window_focus_mut(|w| {
        let prior_scope = held.and_then(|id| w.focusables.scope_of(id).map(|p| (id, p)));
        if w.focusables.of.is_none_or(|old| old.0 != key.0) {
            w.start = w.start.and_then(|s| s.relocated(&w.focusables.tree, frame));
        }
        // The set's one owner (live, always) refills its buffers; a set
        // shared with live (a check's copy of the entry) is replaced by
        // one of the check's own, never copied (S7).
        if Rc::get_mut(&mut w.focusables).is_none() {
            w.focusables = Rc::new(Focusables::default());
        }
        let Some(f) = Rc::get_mut(&mut w.focusables) else {
            return;
        };
        let new_order = f.of.is_none_or(|old| old.0 != key.0);
        if new_order {
            f.tree.clear();
            f.tree_at.resize(frame.capacity_used(), usize::MAX);
        }
        f.of = Some(key);
        f.prior_scope = prior_scope;
        f.scopes.clear();
        f.hidden.clear();
        f.paths.clear();
        f.targets.clear();
        f.keyboard_scopes.clear();
        f.chains.clear();
        frame.visit_publication(|i, node| {
            if new_order {
                let parent = node
                    .parent
                    .and_then(|p| f.tree_at.get(p).copied())
                    .filter(|&p| p != usize::MAX);
                if let Some(at) = f.tree_at.get_mut(i) {
                    *at = f.tree.len();
                }
                f.tree.push((node.id, parent));
            }
            let Some(b) = frame.behaviour(i) else { return };
            if b.handlers.layer.as_ref().is_some_and(|l| l.scope.is_some()) {
                f.scopes.push(node.id);
            }
            let Some(id) = b.focus.map(FocusHandle::id) else {
                return;
            };
            if frame.shown(i) {
                if *f.targets.entry(id).or_insert(i) == i && b.keyboard_scope.nearest().is_some() {
                    f.keyboard_scopes.insert(id, b.keyboard_scope.clone());
                }
                if held == Some(id) {
                    w.start = Some(NavigationStart::Node(node.id));
                }
                let start = f.chains.len();
                f.chains
                    .extend(frame.above(i).filter_map(|k| frame.node(k).map(|n| (n.id, n.seg))));
                f.paths.push((id, node.id, start, f.chains.len()));
            } else {
                f.hidden.push(id);
            }
        });
    });
}

/// Where the node focused by `id` lies in the current window's last frame,
/// shown: for what keeps it built (a virtual list's row) before the next
/// layout, as focus moves.
pub(crate) fn path_of(id: FocusId) -> Option<NodePath> {
    window_focus(|w| {
        let f = &w?.focusables;
        let &(_, _, from, to) = f.paths.iter().find(|(i, ..)| *i == id)?;
        let mut segs: Vec<PathSeg> = f.chains.get(from..to)?.iter().map(|(_, s)| *s).collect();
        segs.reverse();
        Some(NodePath::new(segs.into()))
    })
}

crate::engine::engine_local! {
    [Shared("a handle made live; the value is the reactive arena's, which forks")] static MODALITY: Owned<Modality> = Owned::labeled("modality", Modality::Pointer);
}

/// How the user acts now (reactive).
#[must_use]
pub fn modality() -> Modality {
    MODALITY.with(|m| m.get())
}

/// Record how the user acts, inside the step `c` of the input that shows
/// it; written only when it changes.
pub(crate) fn set_modality(m: Modality, c: &Commit) {
    MODALITY.with(|s| s.put(m, c));
}

/// Where a focus scope puts focus as its layer opens.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AutoFocus {
    /// Its first node in Tab order; with none, the region itself.
    First,
    /// The region itself (a menu's frame, before an item is highlighted).
    Region,
    /// This node; when it is not there, as [`Self::First`].
    Node(FocusHandle),
    /// Nowhere: focus stays where it is (reka's prevented
    /// `open-auto-focus`), and the owner moves it if it wants.
    Keep,
}

/// What a layer does with focus while it is open (reka's `FocusScope`).
/// Scopes stack in opening order (the layers' order); only the top one acts, so a scope opened
/// above another, trapped or not, pauses it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct FocusScope {
    /// Focus cannot leave: a press, Tab or code moving it out is undone
    /// (to the node inside that had it last).
    pub trapped: bool,
    /// Tab at its last node goes to its first, Shift+Tab the other way;
    /// otherwise a trapped scope stops there and one that is not lets
    /// focus go on past its owner.
    pub cycle: bool,
    /// Where focus moves when the scope opens.
    pub auto_focus: AutoFocus,
    /// As it closes, focus goes back to what held it as it opened, unless
    /// something else has taken focus since.
    pub restore: bool,
    /// Where restoring focus goes first, when it is there: a popover's or a
    /// drawer's trigger (reka's `PopoverContent` and `DrawerContent` focus
    /// their trigger, not what held focus as they opened).
    pub return_to: Option<FocusHandle>,
    /// Its owner is what opened it, a trigger: with nothing else to give
    /// focus back to, the owner's first focusable node takes it, else its
    /// nearest focusable ancestor. Off, nothing holds focus then: what is
    /// focusable in a context menu's area was not chosen.
    pub owner_is_trigger: bool,
}

impl FocusScope {
    /// Not trapped, cycling, focusing its first node, restoring focus.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            trapped: false,
            cycle: true,
            auto_focus: AutoFocus::First,
            restore: true,
            return_to: None,
            owner_is_trigger: true,
        }
    }

    /// Choose whether focus may leave this scope while it is active.
    #[must_use]
    pub const fn trapped(self, trapped: bool) -> Self {
        Self { trapped, ..self }
    }

    /// Choose whether Tab and Shift+Tab wrap at the scope boundaries.
    #[must_use]
    pub const fn cycle(self, cycle: bool) -> Self {
        Self { cycle, ..self }
    }

    /// Set the initial focus target for this scope.
    #[must_use]
    pub const fn auto_focus(self, auto_focus: AutoFocus) -> Self {
        Self { auto_focus, ..self }
    }

    /// Choose whether closing the scope restores focus.
    #[must_use]
    pub const fn restore(self, restore: bool) -> Self {
        Self { restore, ..self }
    }

    /// Choose whether focus with nowhere else to go back to goes to the
    /// scope's owner.
    #[must_use]
    pub const fn owner_is_trigger(self, owner_is_trigger: bool) -> Self {
        Self {
            owner_is_trigger,
            ..self
        }
    }

    /// Give focus back to `to` as it closes, when `to` is there; else as
    /// [`Self::restore`] says.
    #[must_use]
    pub const fn return_to(self, to: FocusHandle) -> Self {
        Self {
            return_to: Some(to),
            ..self
        }
    }
}

impl Default for FocusScope {
    fn default() -> Self {
        Self::new()
    }
}

/// The frame node holding focus `id`: one not shown ([`Frame::shown`])
/// holds none, as one not laid out holds none.
pub(crate) fn node_of(frame: &Frame, id: FocusId) -> Option<usize> {
    // The pair `publish` keys the table by: a scroll-only commit keeps it.
    let frame_version = (frame.epoch(), frame.focus_revision);
    let cached = window_focus(|window| {
        let focusables = &window?.focusables;
        (focusables.of == Some(frame_version)).then(|| focusables.targets.get(&id).copied())
    });
    cached.unwrap_or_else(|| {
        frame
            .entries()
            .find_map(|(i, _)| (frame.shown(i) && focus_at(frame, i) == Some(id)).then_some(i))
    })
}

/// The focus id of node `i`, if it is focusable.
fn focus_at(frame: &Frame, i: usize) -> Option<FocusId> {
    frame.behaviour(i).and_then(|b| b.focus).map(FocusHandle::id)
}

/// The pointer focus scopes of the node focused by `id` in `frame`, empty
/// outside every scope; `None` for a node `frame` does not show, which is
/// not the same as one outside every scope.
fn scope_chain_in(frame: &Frame, id: FocusId) -> Option<ScopeChain> {
    let cached = window_focus(|window| {
        let focusables = &window?.focusables;
        (focusables.of == Some((frame.epoch(), frame.focus_revision))).then(|| focusables.scope_chain(id))
    });
    cached.unwrap_or_else(|| {
        let b = frame.behaviour(node_of(frame, id)?)?;
        Some(b.keyboard_scope.clone())
    })
}

/// Read the active chain once for the entire Tab walk: the scopes of the
/// focused node, or where the user is (`here`) while none holds focus.
fn tab_focus() -> (Option<FocusId>, ScopeChain) {
    let id = focused_now();
    let chain = window_focus(|w| {
        w.map_or_default(|w| match id {
            Some(id) => w.focusables.scope_chain(id).unwrap_or_default(),
            None => w.here.clone(),
        })
    });
    (id, chain)
}

/// The scopes the user is inside now (rules 7 and 8): those of the focused
/// node, or where the latest act put the user while none holds focus.
pub(crate) fn active_scopes() -> ScopeChain {
    tab_focus().1
}

/// Whether node `i` is a Tab stop: focusable, shown, not below a modal
/// layer, and not a focus scope's region (which takes focus as a last
/// resort, as reka's `tabindex="-1"` content does, but is no stop). A node
/// out of Tab order ([`crate::Div::tab_stop`]) is one while it holds focus,
/// so Tab goes on from it.
fn is_tab_stop(
    frame: &Frame,
    i: usize,
    (focused, active): &(Option<FocusId>, ScopeChain),
    untabbable: impl FnOnce() -> bool,
) -> bool {
    let Some(b) = frame.behaviour(i) else {
        return false;
    };
    let focused = *focused;
    b.keyboard_scope.open_to(active)
        && b.focus.is_some_and(|f| Some(f.id()) == focused || b.tab_stop.get())
        && frame.shown(i)
        && !b.handlers.layer.as_ref().is_some_and(|l| l.scope.is_some())
        && (b.focus.is_some_and(|f| Some(f.id()) == focused) || !untabbable())
}

/// Every Tab stop of `frame` in Tab order: the tree's order, each deferred
/// subtree right after its owner's subtree (where it is declared, not at
/// the end of the page as a portal puts it).
pub(crate) fn tab_order(frame: &Frame, stack: &Stack) -> Vec<usize> {
    tab_order_in(frame, stack, stack.floor_layer..frame.layers.len().saturating_add(1))
}

/// A connected set of declaration edges. Its head is the only layer in
/// the set whose outgoing edge may still be a requested invoker.
struct TabGroup {
    parent: usize,
    size: usize,
    head: usize,
    on_path: Option<usize>,
    settled: bool,
}

fn group_root(groups: &mut [TabGroup], mut layer: usize) -> Option<usize> {
    loop {
        crate::interact::visited();
        let parent = groups.get(layer)?.parent;
        if parent == layer {
            return Some(layer);
        }
        let grandparent = groups.get(parent)?.parent;
        groups.get_mut(layer)?.parent = grandparent;
        layer = grandparent;
    }
}

fn join_declarer(groups: &mut [TabGroup], layer: usize, owner: usize) -> Option<()> {
    let a = group_root(groups, layer)?;
    let b = group_root(groups, owner)?;
    let head = groups.get(b)?.head;
    let (big, small) = if groups.get(a)?.size >= groups.get(b)?.size {
        (a, b)
    } else {
        (b, a)
    };
    let size = groups.get(small)?.size;
    groups.get_mut(small)?.parent = big;
    let group = groups.get_mut(big)?;
    group.size = group.size.saturating_add(size);
    group.head = head;
    Some(())
}

/// D138. Walk only active target edges. Contract each permanent declarer
/// edge as it appears, so later cycles can cross an entire fallback chain
/// without walking its layers again. All state belongs to this Tab walk.
fn break_tab_cycles(frame: &Frame, targets: &mut [Option<usize>]) -> Option<()> {
    let layer_of = |node: Option<usize>| node.and_then(|i| frame.node(i)).map_or(0, |n| frame.layer_number(n));
    let owner_layer = |l: usize| Some(layer_of(frame.layers.get(l.checked_sub(1)?)?.owner));
    let mut groups: Vec<_> = (0..targets.len())
        .map(|i| TabGroup {
            parent: i,
            head: i,
            size: 1,
            on_path: None,
            settled: i == 0,
        })
        .collect();
    for (i, name) in targets.iter().enumerate().skip(1) {
        if name.is_none() {
            join_declarer(&mut groups, i, owner_layer(i)?)?;
        }
    }
    let mut path: Vec<usize> = Vec::new();
    for start in 1..targets.len() {
        let mut cursor = start;
        loop {
            let root = group_root(&mut groups, cursor)?;
            let head = groups.get(root)?.head;
            let state = groups.get_mut(head)?;
            if state.settled {
                for i in path.drain(..) {
                    groups.get_mut(i)?.settled = true;
                }
                break;
            }
            if let Some(at) = state.on_path {
                // Only the suffix is cyclic. Keep every request leading into it.
                for i in path.drain(at..) {
                    groups.get_mut(i)?.on_path = None;
                    *targets.get_mut(i)? = None;
                    join_declarer(&mut groups, i, owner_layer(i)?)?;
                }
                cursor = head;
            } else {
                state.on_path = Some(path.len());
                path.push(head);
                cursor = layer_of(*targets.get(head)?);
            }
        }
    }
    Some(())
}

/// Number the declaration forest in preorder. Parents precede children in
/// frame layer order, so two linear passes assign each subtree an interval.
fn declaration_ranges(frame: &Frame) -> Vec<std::ops::Range<usize>> {
    let count = frame.layers.len().saturating_add(1);
    let mut sizes = vec![1usize; count];
    let owner = |l: &crate::layout::Layer| l.owner.and_then(|i| frame.node(i)).map_or(0, |n| frame.layer_number(n));
    for (i, layer) in frame.layers.iter().enumerate().rev() {
        crate::interact::visited();
        let size = sizes.get(i.saturating_add(1)).copied().unwrap_or_default();
        if let Some(parent) = sizes.get_mut(owner(layer)) {
            *parent = parent.saturating_add(size);
        }
    }
    let mut ranges = Vec::with_capacity(count);
    ranges.push(0..count);
    let mut next = Vec::with_capacity(count);
    next.push(1usize);
    for (i, layer) in frame.layers.iter().enumerate() {
        crate::interact::visited();
        let Some(cursor) = next.get_mut(owner(layer)) else {
            break;
        };
        let start = *cursor;
        *cursor = start.saturating_add(sizes.get(i.saturating_add(1)).copied().unwrap_or_default());
        ranges.push(start..*cursor);
        next.push(start.saturating_add(1));
    }
    ranges
}

/// Physical children and deferred roots share one adjacency list per Tab
/// parent. The last slot is the virtual parent of the page and orphan layers.
#[derive(Clone, Copy, Default)]
struct TabLinks {
    first: Option<usize>,
    last: Option<usize>,
    sibling: Option<usize>,
    untabbable: bool,
}

fn attach_tab_child(links: &mut [TabLinks], parent: usize, child: usize, prepend: bool) {
    let Some(group) = links.get_mut(parent) else { return };
    if prepend {
        let sibling = group.first.replace(child);
        group.last.get_or_insert(child);
        if let Some(node) = links.get_mut(child) {
            node.sibling = sibling;
        }
    } else {
        let last = group.last.replace(child);
        group.first.get_or_insert(child);
        if let Some(node) = last.and_then(|last| links.get_mut(last)) {
            node.sibling = Some(child);
        }
    }
}

fn tab_order_in(frame: &Frame, stack: &Stack, live: std::ops::Range<usize>) -> Vec<usize> {
    tab_order_from(frame, stack, live, None, None)
}

fn tab_order_from(
    frame: &Frame,
    stack: &Stack,
    live: std::ops::Range<usize>,
    marker: Option<usize>,
    gap: Option<(usize, Option<usize>)>,
) -> Vec<usize> {
    let mut targets = vec![None];
    let mut ranges = None;
    let mut forward = false;
    for (k, layer) in frame.layers.iter().enumerate() {
        crate::interact::visited();
        let own = k.saturating_add(1);
        let target = layer
            .tab_after
            .and_then(|name| frame.ref_index(name))
            .or_else(|| layer.tab_span.and_then(|id| frame.index_of(id)));
        let invoker = target.filter(|&i| {
            let Some(n) = frame.node(i) else { return false };
            let at = frame.layer_number(n);
            if at < stack.floor_layer || at == own {
                return false;
            }
            if at < own {
                return true;
            }
            let ranges = ranges.get_or_insert_with(|| declaration_ranges(frame));
            !ranges
                .get(own)
                .zip(ranges.get(at))
                .is_some_and(|(ancestor, child)| ancestor.contains(&child.start))
        });
        forward |= invoker
            .and_then(|i| frame.node(i))
            .is_some_and(|n| frame.layer_number(n) > own);
        targets.push(invoker);
    }
    if forward && break_tab_cycles(frame, &mut targets).is_none() {
        eprintln!("gui: inconsistent frame layer links while building Tab order");
        targets.fill(None);
    }

    let page = frame.capacity_used();
    let missing = page.saturating_add(1);
    let mut links = vec![TabLinks::default(); missing.saturating_add(usize::from(gap.is_some()))];
    for (i, node) in frame.entries() {
        crate::interact::visited();
        // Untabbability follows the physical region and ends at layer boundaries.
        let blocked = node.parent.and_then(|p| links.get(p)).is_some_and(|p| p.untabbable)
            || crate::layer::shown_policy(frame, i).is_some_and(|p| p.untabbable);
        if let Some(link) = links.get_mut(i) {
            link.untabbable = blocked;
        }
        if let Some(parent) = node.parent {
            let reversed = frame.behaviour(parent).is_some_and(|b| b.tab_reversed);
            attach_tab_child(&mut links, parent, i, reversed);
        } else if node.layer_root.is_none() {
            attach_tab_child(&mut links, page, i, false);
        }
        // Insert the lost child's position while linking physical children,
        // so reversal and layer reparenting also apply to the gap.
        if let Some((parent, previous)) = gap
            && i == previous.unwrap_or(parent)
        {
            let reversed = frame.behaviour(parent).is_some_and(|b| b.tab_reversed);
            attach_tab_child(&mut links, parent, missing, reversed);
        }
    }
    // Roots follow the physical children of the resolved parent in opening
    // order. Reversing an ancestor therefore moves the entire child subtree.
    for (layer, target) in frame.layers.iter().zip(targets.into_iter().skip(1)) {
        crate::interact::visited();
        attach_tab_child(&mut links, target.or(layer.owner).unwrap_or(page), layer.root, false);
    }
    let mut out = Vec::new();
    let mut pending = Vec::new();
    let mut at = links.get(page).and_then(|l| l.first);
    let tab_focus = tab_focus();
    while let Some(i) = at {
        crate::interact::visited();
        let Some(node) = links.get(i) else { break };
        let in_live_layer = frame.node(i).is_some_and(|n| live.contains(&frame.layer_number(n)));
        if i == missing || in_live_layer && is_tab_stop(frame, i, &tab_focus, || node.untabbable) {
            out.push(i);
        } else if in_live_layer && Some(i) == marker {
            out.push(missing);
        }
        if let Some(child) = node.first {
            pending.extend(node.sibling);
            at = Some(child);
        } else {
            at = node.sibling.or_else(|| pending.pop());
        }
    }
    out
}

/// The focus without subscribing to it.
pub(crate) fn focused_now() -> Option<FocusId> {
    current().focused.get_untracked()
}

/// Move focus to `to` as the engine does: with its ring when the user is
/// at the keyboard, and all of a text field's text selected (reka's
/// `focus(…, { select: true })`).
fn engine_focus(frame: &Frame, to: Option<FocusId>, movement: FocusMove) {
    // One commit: focus and the selection of the field it lands in.
    crate::engine::in_turn(|t| {
        crate::engine::commit(t, |_| {
            write_focus(to, false, movement);
            if let Some(field) = to
                .filter(|&id| focused_now() == Some(id))
                .and_then(|id| node_of(frame, id))
                .and_then(|i| frame.behaviour(i))
                .and_then(|b| b.field)
            {
                field.edit.update(TextEdit::select_all);
            }
        });
    });
}

/// Focus left on a node `frame` (a frame's last pass) does not hold or
/// does not show, which no focus rule moved: nothing holds it, as Chrome's
/// focus fixup gives focus to the body when the focused element goes or
/// stops being rendered. Its id is dropped, so the same handle laid out
/// again later does not take focus back unasked. Whether it was.
pub(crate) fn drop_lost(frame: &Frame) -> bool {
    let lost = focused_now().is_some_and(|id| node_of(frame, id).is_none());
    if lost {
        set_focus(None, false);
    }
    lost
}

/// A scope open in the last settled frame.
struct Open {
    /// Its region's node.
    path: NodeId,
    /// Its owner's node.
    owner: Option<NodeId>,
    /// Opener and its live ancestors. The editable explicit head lives in `scope`.
    to: Vec<FocusId>,
    /// The node inside it that last held focus.
    last_inside: Option<FocusId>,
    scope: FocusScope,
    /// A press outside it, other than a primary press outside a modal
    /// layer, asked it to close in this frame and was answered `Close`:
    /// focus is not given back (reka's `hasInteractedOutside`).
    pressed_outside: bool,
}

impl Open {
    fn targets(&self) -> impl Iterator<Item = FocusId> + '_ {
        let head = self.scope.return_to.map(FocusHandle::id);
        head.into_iter()
            .chain(self.to.iter().copied().filter(move |id| Some(*id) != head))
    }

    fn capture(opener: Option<FocusId>, parent: Option<&Self>, present: impl Fn(FocusId) -> bool) -> Vec<FocusId> {
        // The parent already has distinct targets. Only its overlap with the
        // new opener can repeat. Keep blocked targets for when the modal lifts.
        opener
            .into_iter()
            .chain(
                parent
                    .into_iter()
                    .flat_map(Self::targets)
                    .filter(|id| Some(*id) != opener),
            )
            .filter(|id| present(*id))
            .collect()
    }
}

/// What settling focus did.
#[derive(Default)]
pub(crate) struct Settled {
    /// Focus moved.
    pub(crate) moved: bool,
    /// The layers focus came outside of, to ask to close.
    pub(crate) outside: Vec<Rc<Layer>>,
}

/// The focus manager (ADR-0024): the stack of open focus scopes, kept
/// across frames by their regions' paths, and the rules run on each laid
/// out frame: a scope that closed gives focus back, one that opened takes
/// it, the top trapped one keeps it, and focus that came outside a layer
/// asks it to close.
#[derive(Default)]
pub(crate) struct FocusManager {
    open: Vec<Open>,
    /// Focus as the last settle left it.
    last: Option<FocusId>,
    /// Innermost scope containing `last`, even if both disappear in the next frame.
    last_scope: Option<NodeId>,
    /// Every layer's region path as the last settle saw them: a layer not
    /// among them opened in this frame, and focus its opening moved is no
    /// focus outside it.
    seen: Vec<NodeId>,
    /// The frame (its epoch and change count, which a trim never repeats)
    /// and the focus the last settle left: the rules read nothing else, so
    /// the same again is settled already.
    settled: Option<((u64, usize), Option<FocusId>)>,
}

/// Judge focus that was requested before its node was laid out (rule 5,
/// D335), once layout supplies the node's scopes. The focused node is the
/// target, and it is judged once, as rule 6 judges a request, against the
/// last judged focus before the run of requests (its base) and the entry as
/// of the latest of them. Accepted: the user is where it is (rule 2), unless
/// a press came after. Refused: focus goes back to the base if that is still
/// shown and not below a modal layer, else to none. While the node is not in
/// the frame nothing happens: the frame's `drop_lost` blurs it, which ends
/// the state in [`write_focus`].
fn guard_unjudged_focus(frame: &Frame, stack: &Stack) {
    let Some(unjudged) = window_focus(|w| w.and_then(|w| w.unjudged.clone())) else {
        return;
    };
    let Some(chain) = focused_now().and_then(|id| scope_chain_in(frame, id)) else {
        return;
    };
    window_focus_mut(|w| w.unjudged = None);
    let open = chain
        .nearest()
        .is_none_or(|near| unjudged.here.contains(near) || unjudged.base_scopes.contains(near));
    if open {
        if !unjudged.located {
            pointer_entry(chain, None);
        }
    } else {
        let base = unjudged
            .base
            .filter(|id| node_of(frame, *id).is_some_and(|i| !stack.blocked(frame, i)));
        write_focus(base, false, FocusMove::Restore);
    }
}

impl FocusManager {
    /// Apply the rules to `frame`, whose layers are `stack`. A frame and a
    /// focus already settled cost nothing; otherwise, while no scope opens
    /// or closes, nothing is allocated.
    pub(crate) fn settle(&mut self, frame: &Frame, stack: &Stack) -> Settled {
        let before = focused_now();
        let handed = take_hand_on(frame, stack);
        let key = (frame.epoch(), frame.slot_changes.end());
        if !handed && self.settled == Some((key, before)) {
            return Settled::default();
        }
        // Validate a request made before publication before applying the
        // layer rules. A closing layer can restore a live target inside a
        // pointer focus scope even when the dialog held focus in between.
        guard_unjudged_focus(frame, stack);
        let path = |i: usize| frame.node(i).map(|n| n.id);
        let now = || {
            stack
                .entries
                .iter()
                .filter(|e| e.spec.scope.is_some())
                .filter_map(move |e| Some((e, path(e.node)?)))
        };
        let present = |o: &Open| now().any(|(_, p)| p == o.path);
        let mut opening_focus = focused_now();
        let mut opening_parent = if opening_focus == self.last {
            self.last_scope
        } else {
            window_focus(|w| {
                w?.focusables
                    .prior_scope
                    .filter(|(id, _)| Some(*id) == opening_focus)
                    .map(|(_, p)| p)
            })
            .or_else(|| {
                opening_focus.and_then(|id| node_of(frame, id)).and_then(|i| {
                    stack
                        .entries
                        .iter()
                        .rev()
                        .find(|e| e.spec.scope.is_some() && stack.in_scope(frame, e, i))
                        .and_then(|e| path(e.node))
                })
            })
        };
        let mut closed = false;
        for c in self.open.iter().filter(|o| !present(o)) {
            closed = true;
            if !c.scope.restore || Some(c.path) != opening_parent {
                continue;
            }
            // Focus left on a node that went or is below a modal: it was in
            // the scope, or nowhere a reader can be. Focus moved elsewhere
            // or dropped (a press on nothing focusable) since: kept.
            let f = focused_now();
            let gone = f.is_some_and(|id| node_of(frame, id).is_none_or(|i| stack.blocked(frame, i)));
            if !gone {
                continue;
            }
            if c.pressed_outside {
                // Focus left with it: nothing holds it, as a browser's
                // `<body>` does when focused content is removed.
                set_focus(None, false);
                continue;
            }
            let live = |id: &FocusId| node_of(frame, *id).is_some_and(|i| !stack.blocked(frame, i));
            let to = c.targets().find(live).or_else(|| {
                c.owner
                    .filter(|_| c.scope.owner_is_trigger)
                    .and_then(|o| near_owner(frame, stack, o))
            });
            // Nowhere to give it back to (its opener went with it, or
            // nothing held it and its owner is no trigger): left
            // where it was, gone, for an enclosing trap's rule below to take
            // back inside it, else for the fixup at the end to drop.
            if to.is_some() {
                engine_focus(frame, to, FocusMove::Restore);
            }
        }
        // Opened: bottom first, so the top one's focus wins.
        let mut opened = false;
        for (e, p) in now() {
            if let Some(o) = self.open.iter_mut().find(|o| o.path == p) {
                o.scope = e.spec.scope.unwrap_or_default();
                continue;
            }
            opened = true;
            let scope = e.spec.scope.unwrap_or_default();
            let held = focused_now();
            let inside = held
                .and_then(|id| node_of(frame, id))
                .is_some_and(|i| stack.in_scope(frame, e, i));
            let pre_focused = opening_focus
                .and_then(|id| node_of(frame, id))
                .is_some_and(|i| stack.in_scope(frame, e, i));
            let (opener, parent) = if pre_focused {
                (self.last, self.last_scope)
            } else {
                (opening_focus, opening_parent)
            };
            let inherited = parent.and_then(|parent| self.open.iter().find(|o| o.path == parent));
            let to = Open::capture(opener, inherited, |id| node_of(frame, id).is_some());
            if !inside {
                // A higher layer opening later in this pass has not yet
                // taken focus or imposed its modal floor on the lower one.
                let first = || {
                    let next =
                        now().find(|(other, path)| other.layer > e.layer && !self.open.iter().any(|o| o.path == *path));
                    if let Some((other, _)) = next {
                        let floor = stack.floor_layer.min(e.layer);
                        first_in_range(frame, stack, e, floor..other.layer)
                    } else {
                        first_in(frame, stack, e)
                    }
                };
                let to = match scope.auto_focus {
                    AutoFocus::First => first(),
                    AutoFocus::Region => focus_at(frame, e.node),
                    AutoFocus::Node(h) if node_of(frame, h.id()).is_some() => Some(h.id()),
                    AutoFocus::Node(_) => first(),
                    AutoFocus::Keep => None,
                };
                if to.is_some() {
                    engine_focus(frame, to, FocusMove::Ordinary);
                    opening_focus = focused_now();
                    opening_parent = Some(p);
                }
            }
            self.open.push(Open {
                path: p,
                owner: e.owner.and_then(path),
                to,
                last_inside: None,
                scope,
                pressed_outside: false,
            });
        }
        if closed {
            self.open.retain(present);
        }
        if opened {
            // Kept in the stack's order, bottom first, for the next close.
            self.open
                .sort_by_key(|o| now().position(|(_, p)| p == o.path).unwrap_or(usize::MAX));
        }
        // The top scope, trapped, keeps focus.
        if let Some(top) = stack.top_scope()
            && top.spec.scope.is_some_and(|s| s.trapped)
            && let Some(f) = focused_now()
        {
            let pull = match node_of(frame, f) {
                // The node holding it went away: the region takes it.
                None => Some(focus_at(frame, top.node).or_else(|| first_in(frame, stack, top))),
                Some(i) if !stack.in_scope(frame, top, i) => {
                    let last = path(top.node)
                        .and_then(|p| self.open.iter().find(|o| o.path == p))
                        .and_then(|o| o.last_inside)
                        .filter(|id| node_of(frame, *id).is_some_and(|i| stack.in_scope(frame, top, i)));
                    Some(last.or_else(|| first_in(frame, stack, top)))
                }
                Some(_) => None,
            };
            if let Some(to) = pull {
                engine_focus(frame, to, FocusMove::Ordinary);
            }
        }
        // Focus that came to a node outside a layer asks it to close.
        let f = focused_now();
        let mut outside = Vec::new();
        if f != self.last
            && let Some(i) = f.and_then(|id| node_of(frame, id))
        {
            for e in &stack.entries {
                let opened_now = path(e.node).is_none_or(|p| !self.seen.contains(&p));
                if e.spec.policy.focus_outside && !opened_now && !stack.inside(frame, e, i) {
                    outside.push(Rc::clone(&e.spec));
                }
            }
        }
        self.last_scope = None;
        if let Some(i) = f.and_then(|id| node_of(frame, id)) {
            for (e, p) in now() {
                if stack.in_scope(frame, e, i)
                    && let Some(o) = self.open.iter_mut().find(|o| o.path == p)
                {
                    o.last_inside = f;
                    self.last_scope = Some(p);
                }
            }
        }
        // A press outside that did not close its layer in this frame says
        // nothing about a later close.
        for o in &mut self.open {
            o.pressed_outside = false;
        }
        // Focus left on a node removed or not shown is dropped once the
        // frame's last pass is laid out ([`drop_lost`]), not here: a later
        // pass of this frame may show it again.
        self.last = f;
        self.seen.clear();
        self.seen.extend(stack.entries.iter().filter_map(|e| path(e.node)));
        self.settled = Some((key, f));
        Settled {
            moved: f != before,
            outside,
        }
    }

    /// A press outside the layer whose region is node `i` closed it, and
    /// it is not a primary press outside a modal layer: its scope gives no
    /// focus back as it closes (ADR-0024).
    pub(crate) fn pressed_outside(&mut self, frame: &Frame, i: usize) {
        let Some(p) = frame.node(i).map(|n| n.id) else {
            return;
        };
        if let Some(o) = self.open.iter_mut().find(|o| o.path == p) {
            o.pressed_outside = true;
        }
    }

    /// Where Tab (Shift+Tab when `back`) moves focus in `frame`: through the
    /// top scope's stops, at its ends cycling, stopping (trapped) or going
    /// on past its owner; with no scope, through the whole order, cycling.
    /// `None` leaves focus where it is.
    pub(crate) fn tab(&self, frame: &Frame, stack: &Stack, back: bool) -> Option<FocusId> {
        let current = focused_now().and_then(|id| node_of(frame, id));
        let (marker, gap) = match (current, window_focus(|w| w.and_then(|w| w.start))) {
            (Some(i), _) => (Some(i), None),
            (_, Some(NavigationStart::Node(id))) => (frame.index_of(id), None),
            (_, Some(NavigationStart::Gap { parent, previous })) => (
                None,
                frame
                    .index_of(parent)
                    .map(|p| (p, previous.and_then(|id| frame.index_of(id)))),
            ),
            _ => (None, None),
        };
        let missing = frame.capacity_used().saturating_add(1);
        let order = if current.is_some() || (marker.is_none() && gap.is_none()) {
            tab_order(frame, stack)
        } else {
            tab_order_from(
                frame,
                stack,
                stack.floor_layer..frame.layers.len().saturating_add(1),
                marker,
                gap,
            )
        };
        let current = if order.contains(&missing) {
            Some(missing)
        } else {
            marker
        };
        let top = stack.top_scope();
        let ring: Vec<usize> = match top {
            Some(e) => order
                .iter()
                .copied()
                .filter(|&i| {
                    stack.in_scope(
                        frame,
                        e,
                        if i == missing {
                            marker.or(gap.map(|(p, _)| p)).unwrap_or(i)
                        } else {
                            i
                        },
                    )
                })
                .collect(),
            None => order.clone(),
        };
        let step = |ring: &[usize], at: Option<usize>, wrap: bool| -> Option<usize> {
            let len = ring.len();
            let next = match (at, back) {
                (None, false) => Some(0),
                (None, true) => len.checked_sub(1),
                (Some(p), false) if p.saturating_add(1) < len => Some(p.saturating_add(1)),
                (Some(p), true) if p > 0 => Some(p.saturating_sub(1)),
                (Some(_), false) => wrap.then_some(0),
                (Some(_), true) => wrap.then(|| len.saturating_sub(1)),
            };
            next.and_then(|n| ring.get(n).copied())
        };
        let at = current.and_then(|c| ring.iter().position(|&i| i == c));
        let scope = top.and_then(|e| e.spec.scope).unwrap_or_default();
        let to = match step(&ring, at, scope.cycle || top.is_none()) {
            Some(i) => Some(i),
            None if top.is_some() && !scope.trapped && !scope.cycle => {
                // Past its end, focus goes on in the page's order.
                let at = current.and_then(|c| order.iter().position(|&i| i == c));
                step(&order, at, true)
            }
            None => None,
        };
        to.and_then(|i| focus_at(frame, i))
    }
}

/// The first Tab stop inside `e`; with none, its region.
fn first_in(frame: &Frame, stack: &Stack, e: &Entry) -> Option<FocusId> {
    first_in_range(frame, stack, e, stack.floor_layer..frame.layers.len().saturating_add(1))
}

fn first_in_range(frame: &Frame, stack: &Stack, e: &Entry, live: std::ops::Range<usize>) -> Option<FocusId> {
    tab_order_in(frame, stack, live)
        .into_iter()
        .find(|&i| stack.in_scope(frame, e, i))
        .and_then(|i| focus_at(frame, i))
        .or_else(|| focus_at(frame, e.node))
}

/// Where focus goes back to when what held it is gone: the first focusable
/// node of the owner at `owner` (its trigger), else its nearest focusable
/// ancestor.
fn near_owner(frame: &Frame, stack: &Stack, owner: NodeId) -> Option<FocusId> {
    let o = frame.index_of(owner)?;
    if stack.blocked(frame, o) {
        return None;
    }
    frame
        .subtree(o)
        .find_map(|(i, _)| focus_at(frame, i))
        .or_else(|| frame.ancestors(o).find_map(|i| focus_at(frame, i)))
}

#[cfg(test)]
#[path = "focus_selector_tests.rs"]
mod selector_tests;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tab_builder_visits_scale_with_layers_sharing_a_deep_carrier() {
        use crate::prelude::*;
        use crate::{NodeRef, Positioning, Scenario, deferred, div};
        let mut counts = Vec::new();
        for n in [16, 32, 64] {
            let name = NodeRef::new();
            let trigger = FocusHandle::new();
            let mut s = Scenario::measuring(
                move || {
                    let mut nested = div().node_ref(name).track_focus(trigger);
                    for _ in 0..n {
                        nested = div().child(deferred(Positioning::Fill, nested));
                    }
                    let mut root = div().child(nested);
                    for _ in 0..n {
                        root = root.child(deferred(Positioning::Fill, div()).tab_after(name));
                    }
                    root.into_element()
                },
                200,
                200,
                1.0,
            )
            .expect("scenario");
            s.settle().expect("open");
            let frame = s.last();
            let stack = Stack::of(frame);
            let before = crate::interact::index_visits();
            assert_eq!(tab_order(frame, &stack).len(), 1);
            counts.push(crate::interact::index_visits().saturating_sub(before));
        }
        assert!(counts[0] > 0);
        assert!(counts.windows(2).all(|v| v[1] <= 2 * v[0] + 16), "{counts:?}");
        println!("Tab builder visits at 32/64/128 layers: {counts:?}");
    }

    #[test]
    fn a_chain_of_replacements_keeps_only_the_live_invoker() {
        let trigger = FocusHandle::new();
        let Some(path) = NodeId::from_published(1) else {
            unreachable!()
        };
        let mut old = Open {
            path,
            owner: None,
            scope: FocusScope::new().return_to(trigger),
            to: Vec::new(),
            last_inside: None,
            pressed_outside: false,
        };
        for _ in 0..1200 {
            let departed = FocusHandle::new().id();
            old.to = Open::capture(Some(departed), Some(&old), |id| id == trigger.id());
            old.scope = FocusScope::new();
            assert_eq!(old.to, [trigger.id()]);
        }
    }

    #[test]
    fn two_publishes_before_settle_keep_the_departed_scope_of_the_focused_item() {
        let root = FocusRoot::new();
        let result = crate::engine::turn(&root, |_| {
            let item = FocusHandle::new();
            let region = NodeId::from_published(1)?;
            item.focus();
            window_focus_mut(|w| {
                let f = Rc::make_mut(&mut w.focusables);
                f.scopes.push(region);
                f.paths.push((item.id(), region, 0, 1));
                f.chains.push((region, PathSeg::Index(0)));
            });
            let mut frame = Frame::default();
            for _ in 0..2 {
                frame.changed_order();
                publish(&frame);
                assert_eq!(
                    window_focus(|w| w.and_then(|w| w.focusables.prior_scope)),
                    Some((item.id(), region))
                );
            }
            Some(())
        });
        assert_eq!(result.flatten(), Some(()));
    }

    /// Opus (F1 review 4): a window dropped while its focus map is borrowed
    /// leaves no entry behind: its removal waits for the map's next use.
    #[test]
    fn a_window_dropped_while_its_focus_is_read_leaves_no_entry() {
        let root = FocusRoot::new();
        crate::engine::turn(&root, |_| window_focus_mut(|_| {}));
        let salt = root.salt;
        let other = FocusRoot::new();
        WINDOW_FOCUS.with_borrow(|_read| drop(root));
        assert!(WINDOW_FOCUS.with_borrow(|w| w.contains_key(&salt)), "busy: deferred");
        crate::engine::turn(&other, |_| window_focus(|_| ()));
        assert!(
            !WINDOW_FOCUS.with_borrow(|w| w.contains_key(&salt)),
            "taken out at the next use"
        );
    }

    /// Codex 6 (F1 review 6): the last owner of a live window dropped in a
    /// fork. Released in the fork, the rollback would put its entry and its
    /// signals back with no window left; it is released once the fork has
    /// rolled back, and leaves nothing.
    #[cfg(debug_assertions)]
    #[test]
    fn a_live_window_a_fork_drops_leaves_no_entry_and_no_signal() {
        let root = FocusRoot::new();
        crate::engine::turn(&root, |_| window_focus_mut(|_| {}));
        let (salt, focused, visible) = (root.salt, root.focused, root.visible);
        let other = FocusRoot::new();
        // Another window's turn: the first is no longer current, so the
        // fork drops its last owner.
        crate::engine::turn(&other, |_| ());
        {
            let _cold = crate::engine::ColdFrame::begin();
            drop(root);
        }
        // The release is live work, run by the live loop after the fork.
        crate::engine::run_releases();
        assert!(!WINDOW_FOCUS.with_borrow(|w| w.contains_key(&salt)), "no entry left");
        assert!(!focused.is_alive() && !visible.is_alive(), "no signal left");
        drop(other);
    }

    /// ADR-0034, S4: a check that clones a window's root and faults (the
    /// clone forgotten, as a runaway's set-aside does) leaves the
    /// window's end to its live owner: closed, it leaves no entry and no
    /// signal, though an `Rc` to it lives on.
    #[cfg(debug_assertions)]
    #[test]
    #[expect(clippy::mem_forget, reason = "a runaway's set-aside clone, as the check makes it")]
    fn a_window_a_checks_forgotten_clone_holds_ends_with_its_owner() {
        let root = FocusRoot::new();
        crate::engine::turn(&root, |_| window_focus_mut(|_| {}));
        let (salt, focused, visible) = (root.salt, root.focused, root.visible);
        {
            let _cold = crate::engine::ColdFrame::begin();
            std::mem::forget(Rc::clone(&root));
        }
        assert!(root.begin_close());
        let settled = crate::engine::turn(&root, |_| root.settle_close());
        root.finish_close(settled == Some(Ok(())));
        drop(root);
        assert!(!WINDOW_FOCUS.with_borrow(|w| w.contains_key(&salt)), "no entry left");
        assert!(!focused.is_alive() && !visible.is_alive(), "no signal left");
        assert_eq!(crate::engine::releases_pending(), 0, "nothing left pending");
    }

    /// Codex 4 (F1 review 3): focus to hand on asked live, then asked
    /// again in a fork: after the rollback the live request is the one
    /// kept, as the window's state a fork writes is logged, not behind the
    /// pointer the registry puts back.
    #[cfg(debug_assertions)]
    #[test]
    fn a_hand_on_a_fork_asks_leaves_the_live_one() {
        let root = FocusRoot::new();
        let (live, forked) = (FocusHandle::new(), FocusHandle::new());
        let asked = crate::engine::turn(&root, |_| {
            hand_on(live.id(), crate::access::NodeRef::new(), None);
            {
                let _cold = crate::engine::ColdFrame::begin();
                hand_on(forked.id(), crate::access::NodeRef::new(), None);
            }
            window_focus(|w| w.and_then(|w| w.hand_on).map(|h| h.from))
        })
        .flatten();
        assert_eq!(asked, Some(live.id()), "the live request, kept");
    }

    /// ADR-0034, S7 (the `WindowFocus` split): a check's `hand_on` copies
    /// the small hand-on, sharing the window's published focusable set,
    /// however large: it never copies the live set. The live set is as it
    /// was after the check, and refilled in place live again.
    #[cfg(debug_assertions)]
    #[test]
    fn a_checks_hand_on_shares_the_published_focusables() {
        let root = FocusRoot::new();
        let into = crate::access::NodeRef::new();
        let (live, shared, same) = crate::engine::turn(&root, |_| {
            window_focus_mut(|w| {
                let f = Rc::make_mut(&mut w.focusables);
                f.hidden = (0..100_000).map(FocusId).collect();
            });
            let live = window_focus(|w| w.map(|w| Rc::as_ptr(&w.focusables)));
            let (shared, same) = crate::engine::in_cold_frame(|| {
                hand_on(FocusId(1), into, None);
                window_focus(|w| {
                    let w = w.map(|w| (Rc::as_ptr(&w.focusables), w.hand_on.map(|h| h.from)));
                    (w.map(|w| w.0) == live, w.and_then(|w| w.1) == Some(FocusId(1)))
                })
            });
            (live, shared, same)
        })
        .unwrap_or_default();
        assert!(
            shared && same,
            "the check's entry shares the set and has its own hand-on"
        );
        let _ = crate::engine::turn(&root, |_| {
            let after = window_focus(|w| {
                w.map(|w| {
                    (
                        Rc::as_ptr(&w.focusables),
                        w.focusables.hidden.len(),
                        w.hand_on.is_none(),
                    )
                })
            });
            assert_eq!(after, live.map(|p| (p, 100_000, true)), "live is whole");
            let unique = WINDOW_FOCUS.with_borrow(|m| m.get(&root.salt).map(|w| Rc::strong_count(&w.focusables)));
            assert_eq!(unique, Some(1), "live owns its set alone again: refilled in place");
        });
    }
}
