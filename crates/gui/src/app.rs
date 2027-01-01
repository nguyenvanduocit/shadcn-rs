//! The frame pipeline (build the element tree, lay it out, paint it, route
//! input back) and the two ways to drive it: a live window ([`run`]) and a
//! headless, scripted [`Scenario`] that records every frame to disk.

use std::collections::VecDeque;
use std::fmt;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;
use web_time::{Duration, Instant};

use crate::image::Pixels;

use crate::access;
use crate::clock;
use crate::color::Color;
use crate::component::Root;
use crate::compositor::{Compose, Headless, MainFrame, Presented, Shown};
use crate::convert::u32_to_f32;
use crate::devtools::{Attached, Comments, Taken};
use crate::edit::Preedit;
use crate::element::{Element, IntoElement};
use crate::events::{ImeEvent, Key, KeyEvent, Modifiers, NamedKey};
use crate::gpu::GpuRenderer;
use crate::heap;
use crate::inspect::{self, Footprint, FrameReport, LayoutDiff, Spread, Timings, ms};
use crate::interact::{self, ImeTarget, InputState, Outcome, TypedInto};
use crate::layout::{Frame, LayoutTree};
use crate::mailbox;
use crate::motion::Motion;
use crate::overlay::{CommentView, Overlay, record_comment, record_hud, record_outline, record_overlay};
use crate::paint::Painter;
use crate::profile::wire::Stamp;
use crate::reactive::{self, RenderNode};
use crate::scene::{Held, Scene};
use crate::scroll::ScrollHandle;
use crate::style::Cursor;
use crate::text::{Glyphs, TextSystem};
use crate::window::decoration::{self, Actions};
use crate::window::{self, Chrome, Input, Wake, WindowAction, WindowHandler};

/// What the debug tools do while the app runs.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct DebugTools {
    /// Record signal writes and reads per frame and print every frame that
    /// changed something to stderr.
    pub log: bool,
    /// Start with the overlay shown (F12 toggles it either way).
    pub overlay: bool,
    /// Start with the frame HUD shown: what updated and how long it took,
    /// CPU and memory, the tree and the reactive graph (F10 toggles it
    /// either way).
    pub hud: bool,
    /// Listen for devtools commands on a local socket
    /// ([`crate::devtools::socket_path`]), so `gui::devtools::request` (the docs'
    /// `--attach`) inspects and drives the running app. Setting
    /// `GUI_DEVTOOLS=1` (or a socket path) in the environment does the same.
    pub attach: bool,
}

impl DebugTools {
    gui_api!(
        /// Set [`log`](Self::log).
        log: bool => [const],
        /// Set [`overlay`](Self::overlay).
        overlay: bool => [const],
        /// Set [`hud`](Self::hud).
        hud: bool => [const],
        /// Set [`attach`](Self::attach).
        attach: bool => [const],
    );
}

/// What hover is a function of: where the pointer is (logical, `None`
/// outside the window) and the frame it is worked out in.
type HoverKey = (Option<(f32, f32)>, crate::compositor::Seen);

/// One dispatch in the frame it was routed in (`Pipeline::input_on`):
/// dropped, as the dispatch returns or as a panic unwinds through it, it
/// ends the routing (`InputState::routed`). Unwinding, the move or leave
/// did not finish working hover out, so the frame on screen is put back
/// as for any other input.
struct Routing<'a> {
    pipeline: &'a mut Pipeline,
    hovers: bool,
}

impl Drop for Routing<'_> {
    /// A move or a leave that unwinds may have changed hover part way (its
    /// hover handlers ran, a pointer handler panicked): hover and the key
    /// it was last worked out by (`Pipeline::checked`) change together,
    /// so the key is dropped with the frame put back, and the next check
    /// works hover out afresh in the frame on screen.
    fn drop(&mut self) {
        let unwinding = std::thread::panicking();
        self.pipeline.input_state.routed(self.hovers && !unwinding);
        if self.hovers && unwinding {
            self.pipeline.checked = None;
        }
    }
}

/// Turns a component into frames and routes input back into it.
pub struct Pipeline {
    /// Outputs of the last permitted placement, owned by this window.
    deferred_scroll: Vec<Box<dyn FnOnce()>>,
    /// The effects that wrote last in the frame [`Self::deferred_scroll`] is
    /// from, to name if publishing it changes what is drawn. `None` when that frame
    /// has been reported already.
    deferred_by: Option<reactive::LayoutSites>,
    /// Tests of state outside the layout diff can inspect the actual rebuild.
    #[cfg(all(test, debug_assertions))]
    pub(crate) cold_referee: Option<fn(&Frame, &Frame)>,
    #[cfg(test)]
    left_over: Vec<(LeftOver, Site)>,
    /// Its window's close as it ends (`Closing`): first, so before the
    /// rest of it drops.
    _closing: crate::engine::Ends<Closing>,
    /// The window's focus: made current as the window's code runs.
    focus: std::rc::Rc<crate::focus::FocusRoot>,
    /// The app's instance tree (ADR-0013).
    root: Root,
    /// What layout and paint read outside any render: a change marks the
    /// frame due (`crate::component::take_due`).
    trackers: Trackers,
    text: TextSystem,
    painter: Painter,
    /// What layout did since the last frame report (ADR-0023's phase counters).
    layout_stats: crate::layout::Stats,
    /// What redrawn views lost since the last frame report (ADR-0026).
    losses: crate::component::Losses,
    /// What the renderer that painted the last frame holds.
    held: Held,
    /// Commits sent (ADR-0015): the last one's sequence.
    commits: u64,
    /// The renderer lost what it held (a render panic): the next commit
    /// carries everything (ADR-0015's invariant 7).
    resend: bool,
    /// What a frame is cleared to where the root does not cover it with an
    /// opaque background: white, unless [`RunOptions::background`] says.
    background: Color,
    /// The frame HUD as last painted, drawn over every commit until the next.
    hud: Option<Scene>,
    /// The comment being made on what the window shows, over the rest.
    comment: Option<Scene>,
    input_state: InputState,
    /// The changes of the last frame that changed something.
    diff: LayoutDiff,
    frames: u64,
    causes: Vec<String>,
    size: (f32, f32),
    /// Points of the window's bottom the on-screen keyboard covers: the
    /// tree is laid out above it (the viewport resized, as a browser does),
    /// so the page and every layer keep clear of it with no part of the app
    /// asking.
    keyboard: f32,
    overlay: bool,
    /// A frame is due that only the pipeline knows of (a rehover, a pull
    /// taken in, what routing asked, a composited motion's end, the HUD's
    /// refresh): set where it is asked, the last two before a timer turn
    /// runs (`Self::decide_then_drain`, the live idle). Cleared two ways:
    /// at the start of a drawn frame, and when `Self::idle` hands it to the
    /// loop as `Wake::redraw` (the loop then asks for that frame; the
    /// profile, told already, keeps it due until it is drawn). The profile
    /// hears it at each turn's end (`Self::tell_frame_due`).
    dirty: bool,
    animating: bool,
    /// A signal was written since the frame was laid out.
    stale: bool,
    /// What the frame report's diff read of the frame's changes, and room
    /// to sort it.
    unread: Vec<crate::layout::SlotChange>,
    logged: Vec<(crate::layout::Slot, usize)>,
    /// What layout visited since the last frame report (ADR-0013).
    visits: crate::layout::Visits,
    /// What moves across frames.
    motion: Motion,
    /// The previous layout's root, including any implicit viewport anchor.
    last_layout_root: Option<Element>,
    /// Check each frame against one built cold (`GUI_COLD_CHECK`).
    cold_check: bool,
    /// The scene the cold frame painted, what the live paint must equal.
    cold_scene: Option<crate::scene::Scene>,
    /// Pixel referee requests the cold paint at the same point in the UI
    /// turn as live paint, before stage and measurement callbacks run.
    #[cfg(all(debug_assertions, any(test, feature = "testing")))]
    motion_capture: Option<Result<Option<Scene>, String>>,
    #[cfg(all(debug_assertions, any(test, feature = "testing")))]
    paint_epoch: u64,
    #[cfg(all(debug_assertions, any(test, feature = "testing")))]
    painted_at: u64,
    /// How many checks in a row were skipped (`SKIP_FLOOR`).
    #[cfg(debug_assertions)]
    skips: u32,
    /// The layout tree kept across frames (ADR-0014).
    tree: LayoutTree,
    /// The tree a screen reader holds (ADR-0021).
    access: access::Accessibility,
    speech: Rc<std::cell::RefCell<access::Speech>>,
    /// The devtools' own, to measure updates without touching the window's.
    probe: access::Accessibility,
    /// What input that came before any frame was presented is hit-tested
    /// against, made once per commit (`Self::on_screen`).
    first: Option<(u64, Arc<Presented>)>,
    /// The key of the last time hover was actually worked out: where the
    /// pointer was and the frame it was worked out in (by a move routed,
    /// or the check of a resting pointer, [`Self::converge`]). Hover is a
    /// function of the two; when either differs, it is worked out again.
    checked: Option<HoverKey>,
    /// The number of the last pull of the compositor's scroll taken in
    /// (`Self::take_pulled`): what the next commit's bases hold (I4).
    taken: u64,
    /// The deltas of the pulls handed on and not yet taken in, in the
    /// order handed on: the next turn takes them in first, as part of it
    /// (`Self::turn`); its buffer kept.
    took: Vec<crate::compositor::ScrollDelta>,
    /// Whether what the last turn took in moved anything
    /// (`Self::pulls_moved`).
    pull_moved: bool,
}

/// What layout and paint read outside any node's own phases (a layer's
/// placement, a scroll handle's layout read while placing a layer): no
/// node to mark, so a change lays out and records the whole frame.
struct Trackers {
    /// Their scope, disposed in the pipeline's world as it ends: a live
    /// pipeline a check lets go of has it disposed live, after the switch
    /// (review r18, V2; ADR-0035).
    _scope: crate::engine::Ends<TrackersScope>,
    layout: RenderNode,
    paint: RenderNode,
    /// One of them changed: the next frame is laid out and recorded whole.
    /// The world's that made the pipeline: a check marks none of a live
    /// one's (ADR-0034, S7).
    whole: std::rc::Rc<crate::engine::WorldCell<bool>>,
}

impl Trackers {
    fn new() -> Self {
        let scope = reactive::Scope::detached();
        let whole = std::rc::Rc::new(crate::engine::WorldCell::new("a pipeline's whole-frame mark", false));
        let mark = |w: &std::rc::Rc<crate::engine::WorldCell<bool>>| {
            let w = std::rc::Rc::clone(w);
            move || {
                w.set(true);
                crate::component::frame_due();
            }
        };
        let (layout, paint) = scope.run(|| (RenderNode::new(mark(&whole)), RenderNode::new(mark(&whole))));
        Self {
            _scope: crate::engine::Ends::new(TrackersScope(scope)),
            layout,
            paint,
            whole,
        }
    }
}

/// The trackers' scope (`Trackers`).
struct TrackersScope(reactive::Scope);

impl crate::engine::Ending for TrackersScope {
    fn end(self) {
        if !std::thread::panicking() {
            self.0.dispose();
        }
    }
}

/// An accessibility update that changes nothing: what one that panicked
/// inside another window's turn answers (the next is the whole tree).
fn no_update() -> accesskit::TreeUpdate {
    accesskit::TreeUpdate {
        nodes: Vec::new(),
        tree: None,
        tree_id: accesskit::TreeId::ROOT,
        focus: accesskit::NodeId(0),
    }
}

/// The pipeline is its window's live owner (ADR-0034, S4 and S5): as it
/// ends, its window closes, whoever still holds its `Rc`, in the world that
/// made the pipeline (`crate::engine::Ends`, ADR-0035). A live pipeline a
/// check drops closes live once the check has switched back; never by the
/// explicit close, which acts on the running world (review r18, Codex 1).
/// The close is its first field, so it ends before the rest. It never
/// panics: a panic of the close is said and dropped.
struct Closing {
    window: Rc<crate::focus::FocusRoot>,
    root: Box<dyn FnOnce()>,
}

impl crate::engine::Ending for Closing {
    fn end(self) {
        if let Err(said) = close_window(&self.window, self.root) {
            eprintln!("gui: closing a window, user code panicked: {said}");
        }
    }
}

impl Pipeline {
    pub(crate) fn binding_reads(&self, index: usize) -> Vec<crate::inspect::BindingRead> {
        let path = self.frame().path_of(index);
        if self
            .frame()
            .node(index)
            .is_none_or(|n| self.tree.id_at(&path) != Some(n.id))
        {
            return Vec::new();
        }
        self.tree.binding_reads(&path)
    }

    pub(crate) fn whole_reads(&self) -> Vec<crate::inspect::BindingRead> {
        [("layout", self.trackers.layout), ("paint", self.trackers.paint)]
            .into_iter()
            .flat_map(|(phase, t)| {
                t.inspect_reads()
                    .into_iter()
                    .map(move |(via, signal)| crate::inspect::BindingRead { phase, via, signal })
            })
            .collect()
    }

    /// A pipeline for `component`, the app's root render. With `trace`, the
    /// reactive runtime records what each frame wrote and read.
    pub fn new<E: IntoElement>(component: impl FnOnce() -> E + Clone + 'static, trace: bool) -> Self {
        Self::made(trace, |_| move || component().into_element())
    }

    /// A pipeline whose root render `make` gives, made in the window's
    /// first turn (ADR-0015): the window exists first, so what `make` (an
    /// app's setup) reads and schedules is the window's. A `make` that
    /// panicked inside another window's turn (whose arbiter has the panic)
    /// leaves the window empty.
    pub(crate) fn made<C: FnOnce() -> Element + Clone + 'static>(
        trace: bool,
        make: impl FnOnce(&crate::engine::Turn) -> C,
    ) -> Self {
        if trace {
            reactive::start_trace();
        }
        let focus = crate::focus::FocusRoot::new();
        let speech = Rc::default();
        let root = match crate::engine::turn(&focus, |turn| {
            crate::focus::attach_speech(&speech);
            make(turn)
        }) {
            Some(component) => Root::of_pipeline(component),
            None => Root::of_pipeline(|| Element::Empty),
        };
        Self {
            #[cfg(test)]
            left_over: Vec::new(),
            deferred_scroll: Vec::new(),
            deferred_by: None,
            #[cfg(all(test, debug_assertions))]
            cold_referee: None,
            _closing: crate::engine::Ends::new(Closing {
                window: Rc::clone(&focus),
                root: Box::new(root.closer()),
            }),
            focus,
            root,
            trackers: Trackers::new(),
            text: TextSystem::new(),
            painter: Painter::default(),
            layout_stats: crate::layout::Stats::default(),
            losses: crate::component::Losses::default(),
            held: Held::default(),
            commits: 0,
            resend: false,
            background: Color::WHITE,
            hud: None,
            comment: None,
            input_state: InputState::default(),
            diff: LayoutDiff::default(),
            frames: 0,
            causes: Vec::new(),
            size: (0.0, 0.0),
            keyboard: 0.0,
            overlay: false,
            dirty: false,
            animating: false,
            stale: false,
            unread: Vec::new(),
            logged: Vec::new(),
            visits: crate::layout::Visits::default(),
            motion: Motion::default(),
            last_layout_root: None,
            // A debug build's check: a release build has none to run.
            cold_check: cold_check_asked(),
            cold_scene: None,
            #[cfg(all(debug_assertions, any(test, feature = "testing")))]
            motion_capture: None,
            #[cfg(all(debug_assertions, any(test, feature = "testing")))]
            paint_epoch: 0,
            #[cfg(all(debug_assertions, any(test, feature = "testing")))]
            painted_at: 0,
            #[cfg(debug_assertions)]
            skips: 0,
            tree: LayoutTree::new(),
            access: access::Accessibility::default(),
            speech,
            probe: access::Accessibility::default(),
            first: None,
            checked: None,
            taken: 0,
            took: Vec::new(),
            pull_moved: false,
        }
    }

    /// Run `work` as one turn of this window (ADR-0015, the turn rule,
    /// `engine::turn`): the window current, one dispatch whose arbiter
    /// keeps the first panic of the user code it reaches, and what the
    /// compositor scrolled that was handed on before it taken in first, as
    /// part of it (`Self::take_pulled`). Every entry from outside goes
    /// through here: input, a frame, mail, timers, the devtools, an
    /// accessibility update, a caller's act. What `work` answered; `None`
    /// when it panicked inside another window's turn, whose arbiter has the
    /// panic (the outermost turn unwinds with the first panic instead).
    pub(crate) fn turn<R>(&mut self, work: impl FnOnce(&mut Self) -> R) -> Option<R> {
        self.turn_with(|p, _| work(p))
    }

    /// `Self::turn`, its work handed the turn's leave
    /// ([`crate::engine::Turn`]): for the engine steps that take one (a
    /// write of the window's own signals the platform told).
    ///
    /// A closed window runs no turn (ADR-0015, the window state machine):
    /// `work` is dropped unrun, where the caller runs, and `None` answers.
    /// Using a closed pipeline is a caller's bug, so a debug build panics
    /// then, once `work` is gone.
    pub(crate) fn turn_with<R>(&mut self, work: impl FnOnce(&mut Self, &crate::engine::Turn) -> R) -> Option<R> {
        let window = Rc::clone(&self.focus);
        if window.is_closed() {
            drop(work);
            debug_assert!(false, "gui: a turn of a closed window: its pipeline was closed");
            return None;
        }
        crate::engine::turn(&window, |t| {
            self.pull_moved = false;
            self.take_in_pulls();
            let out = work(self, t);
            self.tell_frame_due();
            out
        })
    }

    /// The one place the profile hears of a frame only the pipeline knows
    /// is due (D337, issue 943): at the end of each of its turns, before
    /// the turn is resolved (`profile::wire::turn_end`), from the two
    /// levels that say so, `dirty` (a rehover, a pull taken in, a press at
    /// a held scroll edge, a refresh, what routing asked: a frame is due
    /// until one is drawn) and `animating` (the last frame asked for the
    /// next: a motion the UI runs). What marks an instance tells the
    /// profile itself (`component`). Nothing is read while the profile is
    /// off.
    fn tell_frame_due(&self) {
        if self.dirty || self.animating {
            crate::profile::wire::frame_requested();
        }
    }

    /// Close its window (ADR-0015, the window state machine): Open →
    /// Closing → Closed, in ONE turn of it, so every piece of user code its
    /// close runs (and every drop of what it scheduled) runs in it, its
    /// panics ordered by that turn's arbiter:
    ///
    /// 1. the root unmounts: every instance's cleanups and unmount hooks;
    /// 2. the close settles: round after round, the effects it owns are
    ///    disposed (their cleanups run) and its timers, hooks after layout,
    ///    mailboxes and obligations cancelled and dropped, until a round
    ///    finds none (what a cleanup makes in it is the next round's); past
    ///    `focus::CLOSE_ROUNDS` it is a fault of the close, raised there;
    /// 3. Closed: its record goes, no place on the window stack names it
    ///    any more, and its signals end.
    ///
    /// Then the release queue is drained while the engine is reachable.
    /// Closing again, or from inside its own close, does nothing.
    ///
    /// # Errors
    ///
    /// What the first panic of its close turn said, whether it closes at
    /// the top or inside another window's turn. Nested, that panic also
    /// goes to the outer turn's arbiter, once, in its place in time: the
    /// outer turn goes on with it unless one of its own came first.
    pub fn close(&mut self) -> Result<(), String> {
        let root = &self.root;
        close_window(&self.focus, || root.close())
    }

    /// Its window, whose turns its work runs in (`Self::turn`).
    pub(crate) fn window(&self) -> Rc<crate::focus::FocusRoot> {
        Rc::clone(&self.focus)
    }
}

/// The close turn of `window` ([`Pipeline::close`]), in the running world:
/// `close_root` unmounts its root first. Shared by the explicit close and
/// the live close a drop queues ([`Pipeline`]'s `Drop`).
fn close_window(window: &Rc<crate::focus::FocusRoot>, close_root: impl FnOnce()) -> Result<(), String> {
    {
        if !window.begin_close() {
            return Ok(());
        }
        let ran = crate::engine::turn_own(window, |_| {
            let settled = crate::engine::contained(|| {
                close_root();
                window.settle_close()
            });
            // Closed whatever happened above, inside this turn.
            access::Speech::close();
            window.finish_close(matches!(settled, Some(Ok(()))));
            // A close that never settles is a fault of the close: handed
            // to this turn's arbiter, which answers it as the close's own.
            if let Some(Err(rounds)) = settled {
                crate::engine::raise(Box::new(format!(
                    "gui: a window's close did not settle in {rounds} rounds: its work kept making work in it"
                )));
            }
        });
        // Its turn refused (closed since it began closing: nothing to do)
        // or ended: closed either way.
        if !window.is_closed() {
            window.finish_close(false);
        }
        crate::engine::shutdown();
        match ran {
            Ok(()) | Err(None) => Ok(()),
            Err(Some(p)) => {
                let said = crate::engine::said_of(&p.payload);
                if crate::engine::dispatching() {
                    p.report();
                } else {
                    crate::engine::drop_quietly(p.payload);
                }
                Err(said)
            }
        }
    }
}

impl Pipeline {
    /// Hand on what the compositor scrolled that the render thread handed
    /// on with an input or a main frame (ADR-0033), for the turn that
    /// handles that input or builds that frame to take in first
    /// (`Self::turn`): the pull and the work it rides with are one turn,
    /// so the user code taking it in reaches (a layer asked whether a
    /// scroll dismisses it) is that turn's, and a panic there drops none of
    /// it. What was scrolled of a mount the container at its key is no
    /// longer (removed, or another mounted there since) is not taken in, as
    /// cc applies a pulled delta only to the element it was pulled for.
    /// Whether anything is to be taken in; a frame follows then.
    pub(crate) fn take_pulled(&mut self, pulled: &crate::compositor::Pulled) -> bool {
        self.taken = self.taken.max(pulled.take);
        if pulled.is_empty() {
            return false;
        }
        let painter = &self.painter;
        let before = self.took.len();
        self.took.extend(
            pulled
                .deltas
                .iter()
                .filter(|d| painter.scroll_instance(d.key, d.owner) == Some(d.instance))
                .copied(),
        );
        self.took.len() > before
    }

    /// Take in the pulls handed on (`Self::take_pulled`), inside a turn:
    /// each container's offset moves by them, added to where the UI holds
    /// it, once and in the order handed on.
    fn take_in_pulls(&mut self) {
        if self.took.is_empty() {
            return;
        }
        let moved = self.input_state.take_scroll(self.tree.frame(), &self.took);
        self.took.clear();
        self.dirty |= moved;
        self.pull_moved |= moved;
    }

    /// Whether the pulls the last turn took in moved anything.
    pub(crate) fn pulls_moved(&mut self) -> bool {
        std::mem::take(&mut self.pull_moved)
    }

    /// Go on with the wheel gesture the compositor latched to a container
    /// (ADR-0033): the UI's latch takes it on, so the rest of the gesture,
    /// which the UI scrolls while input goes straight to it, stays there.
    pub(crate) fn take_gesture(&mut self, gesture: crate::compositor::HandedGesture) {
        self.input_state.take_gesture(self.tree.frame(), gesture);
    }

    /// Hand the wheel gesture under way back to the compositor as input
    /// comes through it again (ADR-0033): one side latches it at a time.
    pub(crate) fn hand_gesture(&mut self) -> Option<crate::compositor::HandedGesture> {
        self.input_state.hand_gesture(self.tree.frame())
    }

    /// The wheel gesture the UI latched, by identity (the single-owner
    /// rule's check, `Self::hand_gesture`).
    #[cfg(test)]
    pub(crate) fn holds_gesture(&self) -> Option<u64> {
        self.input_state.holds_gesture()
    }

    /// What moves: set reduced motion or hold loops on it.
    pub fn motion(&mut self) -> &mut Motion {
        &mut self.motion
    }

    /// The last frame.
    #[must_use]
    pub fn frame(&self) -> &Frame {
        self.tree.frame()
    }

    /// The last frame, for a test to make stale.
    #[cfg(all(test, debug_assertions))]
    pub(crate) fn frame_mut(&mut self) -> &mut Frame {
        self.tree.frame_mut()
    }

    /// Run `f` (typically signal writes) and name it as the cause of the next frame.
    /// One turn (`Self::turn`).
    pub fn act(&mut self, cause: impl Into<String>, f: impl FnOnce()) {
        self.causes.push(cause.into());
        self.turn(|p| p.tree.frame_for_callbacks().with_current(f));
    }

    /// What `f` reads in this window: its focus, size, visibility and the
    /// rest of its ambient state ([`crate::focus::focused`] and the like),
    /// untracked, in one turn of it. Code outside any turn reads the
    /// thread's own window, never the last one a turn ran in (ADR-0015,
    /// the thread-window rule), so a test asks its window by name. `None`
    /// once the window closed (a debug build panics then, as
    /// [`Self::act`] does).
    pub fn read<R>(&mut self, f: impl FnOnce() -> R) -> Option<R> {
        self.turn(|p| p.tree.frame_for_callbacks().with_current(|| crate::untracked(f)))
    }

    /// The window gains (`true`) or loses the keyboard focus: what reads
    /// it ([`crate::interact::window_active`]) and the carets, which show
    /// and blink only in the active window, follow at the next frame.
    pub(crate) fn set_window_active(&mut self, active: bool) {
        self.turn_with(|p, t| p.window_active_in(t, active));
    }

    /// `Self::set_window_active`, in the turn `t`.
    fn window_active_in(&mut self, t: &crate::engine::Turn, active: bool) {
        self.painter.set_window_active(active);
        crate::interact::set_window_active(t, active);
    }

    /// What the tree is laid out in: the window above the on-screen keyboard.
    fn viewport(&self) -> (f32, f32) {
        (self.size.0, (self.size.1 - self.keyboard).max(0.0))
    }

    /// What the platform told of this window's decorations, in the turn `t`,
    /// live and replayed alike: its activity, the system's dark mode, its
    /// buttons, and what the system and the on-screen keyboard cover of it.
    fn put_chrome(&mut self, t: &crate::engine::Turn, chrome: &Chrome) {
        use crate::convert::u32_to_f32 as f;
        self.window_active_in(t, chrome.active);
        crate::environment::put_dark_mode(t, chrome.dark);
        let buttons = chrome.window_buttons.map(|[x, y, width, height]| crate::Bounds {
            x: f(x),
            y: f(y),
            width: f(width),
            height: f(height),
        });
        crate::environment::put_window_buttons(t, buttons);
        let keyboard = f(chrome.keyboard);
        let safe = chrome.safe_area.map(|[top, right, bottom, left]| crate::Edges {
            top: f(top),
            right: f(right),
            bottom: (f(bottom) - keyboard).max(0.0),
            left: f(left),
        });
        // Layers are placed inside it, whatever reads it.
        self.dirty |= crate::untracked(crate::environment::safe_area) != safe;
        crate::environment::put_safe_area(t, safe);
        crate::environment::put_keyboard_inset(t, keyboard);
        if keyboard != self.keyboard {
            self.keyboard = keyboard;
            self.dirty = true;
        }
    }

    /// The page's on-screen keyboard covers `height` logical pixels of this window: one turn of it, as
    /// `Self::told_size`. The page draws nothing else over a canvas.
    #[cfg(target_arch = "wasm32")]
    pub(crate) fn told_keyboard(&mut self, height: f32) {
        if height == self.keyboard {
            return;
        }
        self.turn_with(|p, t| {
            crate::environment::put_keyboard_inset(t, height);
            p.keyboard = height;
            p.dirty = true;
        });
    }

    /// The platform told this window is `size` logical pixels: one turn of
    /// it (ADR-0015), live and replayed alike.
    pub(crate) fn told_size(&mut self, size: (f32, f32)) {
        self.turn_with(|_, t| crate::environment::put_window_size(t, size));
    }

    /// The platform told this window can (or cannot) be seen: one turn of
    /// it, as `Self::told_size`.
    pub(crate) fn told_visible(&mut self, visible: bool) {
        self.turn_with(|_, t| crate::environment::put_window_visible(t, visible));
    }

    /// The speech recognizer says `heard` of number `id`
    /// ([`crate::speech`]): one turn of this window, as `Self::told_size`,
    /// so an effect that panics at a session's end does not keep the end
    /// from the app.
    pub(crate) fn told_speech(&mut self, id: u64, heard: crate::speech::Heard) {
        self.turn_with(|_, _| crate::speech::told(id, heard));
    }

    /// Toggle the debug overlay for this pipeline.
    pub fn toggle_overlay(&mut self) {
        self.overlay = !self.overlay;
    }

    /// Cursor selected for the current pointer target.
    #[must_use]
    pub fn cursor(&self) -> Cursor {
        self.input_state.cursor(self.tree.frame())
    }

    /// What a screen reader must be told of the last frame, laid out at
    /// `scale`: what changed since the last update, or the whole tree after
    /// [`Self::access_reset`] (ADR-0021).
    /// One turn (`Self::turn`): the bound text it reads is user code.
    pub fn access_update(&mut self, scale: f32, title: &str) -> accesskit::TreeUpdate {
        self.turn(|p| p.access_update_in(scale, title)).unwrap_or_else(|| {
            // It panicked inside another window's turn: what was sent is
            // not known, so the next update is the whole tree.
            self.access.reset();
            no_update()
        })
    }

    /// [`Self::access_update`], inside its turn.
    fn access_update_in(&mut self, scale: f32, title: &str) -> accesskit::TreeUpdate {
        self.access.admit_next_announcement(&mut self.speech.borrow_mut());
        let frame = self.tree.frame();
        let update = reactive::in_phase(reactive::Phase::Access, false, || {
            self.access
                .update(frame, crate::focus::focused(), scale, title, &mut self.text)
        });
        if self.cold_check {
            let d = crate::layout::check_without_walk_count(|| {
                let mut cold = access::Accessibility::default();
                cold.check_delivery_of(&self.access);
                let _ = cold.update(frame, crate::focus::focused(), scale, title, &mut self.text);
                self.access.differs_from(&cold)
            });
            assert!(
                d.is_none(),
                "the incremental accessibility tree of frame {} differs from a cold one: {}",
                self.frames,
                d.unwrap_or_default()
            );
        }
        update
    }

    /// The screen reader connected again or went away: the next update is the whole tree.
    pub fn access_reset(&mut self) {
        self.access.reset();
    }

    fn next_speech_delta(&mut self) -> Option<accesskit::TreeUpdate> {
        if !self.speech.borrow().pending() {
            return None;
        }
        self.turn(|p| {
            p.access.admit_next_announcement(&mut p.speech.borrow_mut());
            p.access.speech_delta()
        })
        .flatten()
    }

    /// The number of the last commit made ([`Presented::commit`] once shown).
    pub(crate) fn committed(&self) -> u64 {
        self.commits
    }

    /// Whether the last frame asked for another: motion plays.
    pub(crate) fn animating(&self) -> bool {
        self.animating
    }

    /// The input state between frames, for tests to look into.
    #[cfg(test)]
    pub(crate) fn input_state(&self) -> &InputState {
        &self.input_state
    }

    /// The text field handles layout holds claimed.
    #[cfg(test)]
    pub(crate) fn field_claims(&self) -> usize {
        self.tree.field_claims()
    }

    /// What layout and input keep for text fields, for tests to see it
    /// stays bounded.
    #[cfg(test)]
    pub(crate) fn field_bookkeeping(&self) -> usize {
        self.tree
            .field_bookkeeping()
            .saturating_add(self.input_state.field_bookkeeping())
    }

    /// What the last accessibility update cost.
    #[must_use]
    pub fn access_stats(&self) -> access::AccessStats {
        self.access.stats()
    }

    /// Bring the devtools' probe tree (never the window's) up to the last
    /// frame, from nothing when `full`; what it cost.
    /// One turn (`Self::turn`), as [`Self::access_update`] is; a probe that
    /// panicked inside another window's turn measures nothing.
    pub(crate) fn access_probe(&mut self, full: bool) -> (accesskit::TreeUpdate, access::AccessStats) {
        let probed = self.turn(|p| {
            if full {
                p.probe.reset();
            }
            p.probe
                .update(p.tree.frame(), crate::focus::focused(), 1.0, "window", &mut p.text)
        });
        let update = probed.unwrap_or_else(|| {
            self.probe.reset();
            no_update()
        });
        (update, self.probe.stats())
    }

    /// The whole tree a screen reader would be given for the last frame.
    /// One turn (`Self::turn`).
    pub fn access_tree(&mut self, scale: f32, title: &str) -> accesskit::TreeUpdate {
        let tree = |p: &mut Self| access::tree(p.tree.frame(), crate::focus::focused(), scale, title, &mut p.text);
        self.turn(tree).unwrap_or_else(no_update)
    }

    /// Where an input method may type in the last frame, if anywhere. One
    /// turn (`Self::turn`): the field it asks is laid out by user code.
    pub fn ime_target(&mut self) -> Option<ImeTarget> {
        self.turn(|p| p.input_state.ime_target(p.tree.frame(), &mut p.text))
            .flatten()
    }

    /// What a phone's keyboard types into, for it to read, with the number of
    /// the last thing typed that is in it; `None` where it is as last told
    /// ([`gui_display::typing`]).
    pub fn typed_into(&mut self) -> Option<TypedInto> {
        self.turn(|p| p.input_state.typed_into(p.tree.frame())).flatten()
    }

    /// The UI has handled all that was typed up to `number`.
    pub(crate) fn typed(&mut self, number: u64) {
        self.input_state.typed(number);
    }

    /// What the system's magnifier shows as a finger selects, after the last
    /// frame ([`crate::interact::Loupe`]).
    pub fn loupe(&mut self) -> Option<crate::interact::Loupe> {
        self.turn(|p| p.input_state.loupe(p.tree.frame(), &mut p.text))
            .flatten()
    }

    /// Route `input`, which arrived while `presented` was on screen, to
    /// what it shows (ADR-0015): a node the compositor has scrolled or moved
    /// since its commit is hit where the screen showed it. The screen is
    /// known to show `presented` from now on, until a frame or an input
    /// says otherwise, so the frames after compare against what the input
    /// saw.
    ///
    /// What the compositor scrolled that rides with `input` is taken in
    /// before it, in its turn (`Self::take_pulled`, ADR-0033), so its
    /// handlers see every wheel the render thread took before it, and none
    /// after.
    ///
    /// Input from a frame no longer kept (`Shown::Gone`) cannot know
    /// what it was over: it is never taken for a hit on nothing (a press
    /// there would dismiss what opened since). A press, a wheel or a touch
    /// that starts is dropped; a move only has hover worked out again in
    /// the frame on screen; what is not over anything (a key, a release
    /// that ends a press captured where it began) goes on.
    ///
    /// One turn (`Self::turn`): a handler or an effect that panics stops
    /// nothing else of it, and its panic goes on once the input is fully
    /// routed, the key hover was worked out by kept too (the routing it
    /// wraps, `Self::input_on`, is part of it).
    pub fn input_shown(&mut self, input: Input, presented: &Shown) -> Outcome {
        self.turn(|p| p.dispatch_shown(input, presented)).unwrap_or_default()
    }

    /// [`Self::input_shown`], inside its turn.
    fn dispatch_shown(&mut self, input: Input, presented: &Shown) -> Outcome {
        if let Shown::Gone(_) = presented {
            let positional = match &input {
                Input::MouseDown { .. } | Input::ButtonDown { .. } | Input::Wheel { .. } | Input::WheelAt { .. } => {
                    true
                }
                Input::Touch(t) => t.phase == crate::events::TouchPhase::Started,
                // Where the pointer went is kept: hover is worked out there,
                // in the frame on screen, at the next check.
                Input::PointerMoved { x, y } => {
                    self.input_state.pointer_at(*x, *y);
                    true
                }
                _ => false,
            };
            if positional {
                return Outcome::default();
            }
        }
        // A move or a leave works hover out, where it puts the pointer, in
        // the frame it came under; nothing else does (a key, a modifier).
        let hovers = matches!(input, Input::PointerMoved { .. } | Input::PointerLeft);
        let shown = self.on_screen(presented);
        let out = self.input_on(input, shown);
        if hovers {
            self.checked = Some(self.hover_key(presented));
        }
        out
    }

    /// Route `input` through `on`, what is on screen as
    /// `Self::on_screen` gave it, for this dispatch alone
    /// (`InputState::route_in`): hover and the cursor go on reading the
    /// frame they were last worked out in, unless `input` is a move or a
    /// leave, which works hover out in `on`. The frame on screen is put
    /// back however the dispatch ends, a handler's panic unwinding through
    /// it included (`Routing`): what an app catches leaves hover and the
    /// cursor where they were.
    ///
    /// The routing primitive every path of input takes (the platform's, a
    /// scenario's, the devtools'), so it is a turn (`Self::turn`,
    /// ADR-0015): no path reaches a handler outside one.
    pub(crate) fn input_on(&mut self, input: Input, on: Arc<Presented>) -> Outcome {
        self.turn(|p| {
            let hovers = matches!(input, Input::PointerMoved { .. } | Input::PointerLeft);
            // A handler it reaches is an op, for this input (ADR-0051 §3.2).
            let _field = crate::profile::wire::input(input_kind(&input));
            p.input_state.route_in(on);
            let routing = Routing { pipeline: p, hovers };
            let out = routing.pipeline.route(input);
            // What routing asked a frame for (a hover boundary, a press:
            // the engine's own state, no signal written) is due until one
            // is drawn, for the turn's end to tell (`Self::tell_frame_due`).
            routing.pipeline.dirty |= out.redraw;
            out
        })
        .unwrap_or_default()
    }

    /// The key hover is worked out by while `shown` is on screen.
    fn hover_key(&self, shown: &Shown) -> HoverKey {
        (self.input_state.pointer(), shown.seen())
    }

    /// What input is hit-tested against while `presented` is on screen:
    /// the frame presented; before any was, the scene this pipeline last
    /// committed, no layer drawn ([`Presented::of`], as the render thread
    /// routes a wheel then, keyed by the same commit: one rule for every
    /// kind of input), made once per commit; a frame no longer kept,
    /// nothing (never a hit: [`Self::input_shown`] drops what would be).
    pub(crate) fn on_screen(&mut self, presented: &Shown) -> Arc<Presented> {
        match presented {
            Shown::Frame(p) => Arc::clone(p),
            Shown::BeforeFirst => {
                if let Some((commit, first)) = &self.first
                    && *commit == self.commits
                {
                    return Arc::clone(first);
                }
                let first = Arc::new(Presented::of_layout(self.painter.scene(), self.commits));
                self.first = Some((self.commits, Arc::clone(&first)));
                first
            }
            Shown::Gone(frame) => Arc::new(Presented {
                frame: *frame,
                ..Presented::default()
            }),
        }
    }

    /// Hover follows the pointer and the frame on screen `shown` (the
    /// presentation timeline as of now, `Compose::shown_and_next`): it is
    /// a function of the two, worked out again only when either differs
    /// from the last time it was (a pointer moved where no frame kept could
    /// route it, an input routed in an older frame, the frame before this
    /// one), as the boxes under the pointer show in `shown`, with no input.
    /// Called whenever the UI is idle and at the vblank from which a frame
    /// entered changes what is under the pointer, so it converges on what
    /// the screen shows rather than on what layout committed or a message
    /// said. Whether a frame must follow. One turn, as an input is
    /// (`Self::turn`).
    pub fn converge(&mut self, shown: &Shown) -> bool {
        self.turn(|p| p.rehover_shown(shown)).unwrap_or_default()
    }

    pub(crate) fn hover_changed(&self, shown: &Shown) -> bool {
        !matches!(shown, Shown::Gone(_)) && self.checked != Some(self.hover_key(shown))
    }

    /// [`Self::converge`], inside its turn.
    fn rehover_shown(&mut self, shown: &Shown) -> bool {
        let key = self.hover_key(shown);
        if matches!(shown, Shown::Gone(_)) || self.checked == Some(key) {
            return false;
        }
        self.checked = Some(key);
        #[cfg(feature = "testing")]
        crate::testing::phase::mark("rehover");
        let on = self.on_screen(shown);
        #[cfg(feature = "testing")]
        crate::testing::phase::mark("rehover_show");
        let frame = self.tree.frame_for_callbacks();
        let redraw = frame
            .with_current(|| self.input_state.rehover_presented(frame, &mut self.text, on))
            .redraw;
        self.dirty |= redraw;
        redraw
    }

    /// Route `input` to the last frame's nodes where the screen is known
    /// to show them.
    fn route(&mut self, input: Input) -> Outcome {
        let frame = self.tree.frame_for_callbacks();
        if let Some(outcome) = frame.with_current(|| self.input_state.cancel_held_scroll(frame, &input)) {
            self.dirty = true;
            return outcome;
        }
        self.refresh();
        let (f, t) = (self.tree.frame_for_callbacks(), &mut self.text);
        let mut out = match input {
            Input::PointerMoved { x, y } => f.with_current(|| self.input_state.pointer_moved(f, t, x, y)),
            Input::PointerLeft => f.with_current(|| self.input_state.pointer_left(f)),
            Input::Blur => self.route_blur(),
            Input::MouseDown { x, y } => f.with_current(|| self.input_state.mouse_down(f, t, x, y)),
            Input::MouseUp { x, y } => f.with_current(|| self.input_state.mouse_released(f, t, x, y)),
            Input::ButtonDown { x, y, button } => f.with_current(|| self.input_state.button_down(f, t, x, y, button)),
            Input::Wheel { dx, dy } => {
                // A scroll moves every box under it: the next input (the
                // next wheel step included) reaches them where they are now.
                let out = f.with_current(|| self.input_state.wheel(f, dx, dy));
                self.stale |= out.redraw;
                out
            }
            Input::WheelAt { step, dx, dy, target } => {
                let out = f.with_current(|| self.input_state.wheel_at(f, step, (dx, dy), target));
                self.stale |= out.redraw;
                out
            }
            Input::Key(ev) => self.route_key(&ev),
            Input::KeyUp(ev) => {
                if self.input_state.release_key(&ev.key) {
                    self.route_key_up(ev.key, ev.modifiers)
                } else {
                    Outcome::default()
                }
            }
            Input::Touch(ev) => f.with_current(|| self.input_state.touch(f, t, &ev)),
            Input::Ime(ev) => f.with_current(|| self.input_state.ime(f, &ev)),
            Input::Act(request) => f.with_current(|| self.input_state.act(f, t, &request)),
            Input::Modifiers(m) => {
                self.input_state.set_modifiers(m);
                Outcome::default()
            }
            Input::FilesHovered(on) => {
                crate::environment::set_files_hovering(on);
                Outcome {
                    redraw: true,
                    ..Outcome::default()
                }
            }
            Input::FilesDropped { x, y, paths } => {
                crate::environment::set_files_hovering(false);
                f.with_current(|| self.input_state.drop_files(f, x, y, paths))
            }
        };
        while let Some(action) = out.label_click.take() {
            out.redraw |= self.refresh();
            let frame = self.tree.frame_for_callbacks();
            let step = frame.with_current(|| self.input_state.advance_label(frame, action));
            out.redraw |= step.redraw;
            out.label_click = step.label_click;
            if let Some(cause) = step.handled_by
                && let Some(own) = out.handled_by.replace(cause)
            {
                self.causes.push(own);
            }
        }
        if let Some(cause) = &out.handled_by {
            self.causes.push(cause.clone());
        }
        if crate::component::take_due() {
            self.stale = true;
            out.redraw = true;
        }
        out
    }

    fn route_key(&mut self, ev: &KeyEvent) -> Outcome {
        let frame = self.tree.frame_for_callbacks();
        let target = match frame.with_current(|| self.input_state.begin_key(frame, ev)) {
            Ok(target) => target,
            Err(handled) => return handled,
        };
        let refreshed = target.handler_ran && self.refresh();
        let frame = self.tree.frame_for_callbacks();
        let mut out = frame.with_current(|| self.input_state.finish_key(frame, &mut self.text, ev, target));
        out.redraw |= refreshed;
        out
    }

    fn route_blur(&mut self) -> Outcome {
        let held = self.input_state.take_held_keys();
        let modifiers = self.input_state.modifiers();
        let mut out = Outcome::default();
        for key in held {
            out = out.merge(self.route_key_up(key, modifiers));
        }
        let frame = self.tree.frame_for_callbacks();
        out.merge(frame.with_current(|| self.input_state.blur(frame)))
    }

    fn route_key_up(&mut self, key: Key, modifiers: Modifiers) -> Outcome {
        let ev = KeyEvent {
            key,
            text: None,
            modifiers,
            repeat: false,
        };
        let mut focused = self.input_state.key_up_path(self.tree.frame(), false);
        let mut out = self.bubble_key_up(&ev, &mut focused);
        if out.handled_by.is_none() {
            let mut floor = self.input_state.key_up_path(self.tree.frame(), true);
            floor.retain(|(_, id)| !focused.iter().any(|(_, seen)| seen == id));
            out = out.merge(self.bubble_key_up(&ev, &mut floor));
        }
        out
    }

    fn bubble_key_up(&mut self, ev: &KeyEvent, path: &mut interact::KeyPath) -> Outcome {
        let mut out = Outcome::default();
        let mut remaining = path.as_mut_slice();
        while let Some(((at, _), rest)) = remaining.split_first_mut() {
            let frame = self.tree.frame_for_callbacks();
            if let Some(i) = *at
                && let Some(step) = frame.with_current(|| self.input_state.key_up_at(frame, ev, i))
            {
                out = out.merge(step);
                if self.refresh() {
                    out.redraw = true;
                    interact::repair_key_path(self.tree.frame(), rest);
                }
                if out.handled_by.is_some() {
                    break;
                }
            }
            remaining = rest;
        }
        out
    }

    /// Lay the frame out again when what it is built from changed since it
    /// was laid out, so the next input reaches what the screen holds now (a
    /// list the last click closed is gone, a scrolled list has moved), as a
    /// browser's DOM has changed before its next event arrives. Nothing is
    /// painted: the frame due next paints it.
    ///
    /// The frame is stale until it is laid out: a layout that unwinds
    /// leaves it stale, for the next input to lay out before it is routed,
    /// and one whose root a panic left poisoned (down, empty, for the rest
    /// of the turn it failed in, [`Root::resolve`]) leaves it stale too, so
    /// the next turn mounts the tree again before its input is routed.
    fn refresh(&mut self) -> bool {
        self.stale |= crate::component::take_due();
        if !self.stale {
            return false;
        }
        self.dirty = true;
        self.input_state.sync_focus(&self.tree);
        reactive::begin_frame();
        // What a refresh inside an input mounts is no handler's (ADR-0051).
        let _field = crate::profile::wire::no_input();
        self.lay_out();
        self.stale = self.root.is_poisoned();
        true
    }

    /// Build the component and lay it out at the window's size, again while
    /// scroll handles' hooks or what moves change it; the frame and the time
    /// spent building and laying out.
    ///
    /// User code a layout reaches outside the gate (a binding, a bound
    /// text, a drawing's `make`) that panics in a turn holds what it last
    /// gave (ADR-0015, the turn rule), and the pass goes on. What still
    /// unwinds here (outside a turn, any panic; in one, the engine's own)
    /// is as a resolve that unwinds ([`Root::resolve`]): its panic goes to
    /// the arbiter, the root is torn down, and the frame is laid out again
    /// over what the root gives for the rest of that turn, nothing, so the
    /// tree the pass left half done is replaced by an empty one, whole, and
    /// the turn's input is routed into it; the tree mounts again at the
    /// next turn's refresh (the root poisoned keeps the frame stale). Should
    /// that pass panic too, the frame stays as the arbiter found it, stale.
    fn lay_out(&mut self) -> Timings {
        self.input_state.begin_layout();
        let timings = self.lay_out_or_down();
        self.losses.settle();
        timings
    }

    /// [`Self::lay_out`]: once, or again over a root torn down.
    fn lay_out_or_down(&mut self) -> Timings {
        match crate::engine::attempt(|| self.lay_out_once()) {
            Ok(timings) => {
                #[cfg(debug_assertions)]
                self.tree.judge_identity(self.last_layout_root.as_ref());
                timings
            }
            Err(failed) => {
                self.root.failed(failed);
                match crate::engine::attempt(|| self.lay_out_once()) {
                    Ok(timings) => {
                        #[cfg(debug_assertions)]
                        self.tree.judge_identity(self.last_layout_root.as_ref());
                        timings
                    }
                    Err(failed) => {
                        self.root.failed(failed);
                        Timings::default()
                    }
                }
            }
        }
    }

    /// `Self::lay_out`, once.
    fn lay_out_once(&mut self) -> Timings {
        let mut timings = Timings::default();
        #[cfg(test)]
        {
            self.left_over.clear();
            self.tree.over_alignment_rebuilds = 0;
            self.tree.over_alignment_round_fault = None;
        }
        if !self.deferred_scroll.is_empty() {
            let deferred = std::mem::take(&mut self.deferred_scroll);
            let by = self.deferred_by.take();
            // Known only now: whether what the frame before held changes
            // anything it drew.
            let changes = crate::component::makes_due(|| {
                self.tree.frame_for_callbacks().with_current(|| {
                    let feedback = reactive::LayoutFeedback::begin(reactive::Round::Open, false);
                    crate::batch(|| {
                        for publish in deferred {
                            publish();
                        }
                    });
                    // The upcoming placement already incorporates these writes.
                    let _ = feedback.finish();
                });
            });
            if let Some(by) = by.filter(|_| changes) {
                for &site in &by {
                    self.report_left(LeftOver::Output, Some(site));
                }
                if by.is_empty() {
                    self.report_left(LeftOver::Output, None);
                }
            }
        }
        let mut again = self.pass_aligned(&mut timings, 0);
        let mut writers = reactive::LayoutSites::new();
        // What a scroll handle's hook changes after layout (an offset, a spacer
        // below the content), a node that starts leaving and a height that
        // was measured show in this frame, not the next.
        for pass in 1..=LIST_PASSES {
            let round = if pass < LAYOUT_PASSES {
                reactive::Round::Open
            } else if pass < LIST_PASSES {
                reactive::Round::Lists
            } else {
                reactive::Round::Last
            };
            #[cfg(test)]
            if self.tree.rebuild_over {
                // The deferred-widening variant leaves the partial frame
                // in place until the next presentation.
                return timings;
            }
            // The pass found focus elsewhere than it was built over (the
            // focused node moved in its render): its flags are of where
            // focus was, and one more pass, over where it is, settles them.
            // Asked before settling, which takes where it is in.
            #[cfg(feature = "testing")]
            crate::testing::phase::mark("focus_settled");
            let moved = !self.tree.focus_settled(self.input_state.state());
            // Post-flush: scroll handles' hooks, `on_mounted`.
            // And the layers' focus rules, on the frame just laid out
            // (ADR-0024); settling takes in where focus is now.
            // A leaving row the pass found offstage ends its exit (D046 §4):
            // torn down in the next pass, so in this frame.
            let frame = self.tree.frame_for_callbacks();
            #[cfg(feature = "testing")]
            crate::testing::phase::mark("hook_scroll");
            let (hooks, requested, over, cut) = frame.with_current(|| {
                let feedback = reactive::LayoutFeedback::begin(round, !self.deferred_scroll.is_empty());
                let scrolled = after_layout(frame);
                let requested = feedback.has_request();
                let over = round != reactive::Round::Open && !feedback.list_round();
                if round != reactive::Round::Open {
                    // In the order laid out: a later round's outputs win.
                    self.deferred_scroll.extend(feedback.take_deferred());
                }
                let cut = feedback.take_cut();
                let wrote = feedback.finish();
                if pass.saturating_add(1) >= LAYOUT_PASSES {
                    // The last effects that got a pass for what they wrote.
                    writers.extend(wrote);
                }
                if round != reactive::Round::Open {
                    // What else is due waits for the next frame, whether
                    // or not a list goes on.
                    return (true, requested, over, cut);
                }
                // Ordinary writes count through the layout and structure
                // marks they actually produced, never the writer log.
                let scrolled = scrolled || requested;
                #[cfg(feature = "testing")]
                crate::testing::phase::mark("hook_post");
                let posted = crate::component::run_post();
                #[cfg(feature = "testing")]
                crate::testing::phase::mark("hook_settle");
                let settled = self.input_state.settle(&self.tree, &mut self.text);
                #[cfg(feature = "testing")]
                crate::testing::phase::mark("hook_exits");
                (
                    scrolled | posted | settled | crate::component::end_hidden_exits(),
                    requested,
                    over,
                    cut,
                )
            });
            #[cfg(feature = "testing")]
            crate::testing::phase::mark("take_due");
            let due = crate::component::take_due();
            let busy = hooks | again | moved | due;
            // The frame's last pass: focus left on a node it does not show
            // goes, and what shows focus is laid out once more.
            #[cfg(feature = "testing")]
            crate::testing::phase::mark("drop_lost");
            let lost = !busy && crate::focus::drop_lost(self.tree.frame());
            #[cfg(feature = "testing")]
            crate::testing::phase::mark("hooks");
            if !busy && !lost {
                return timings;
            }
            if lost {
                self.input_state.sync_focus(&self.tree);
            }
            if over {
                // A request such as revealing a child can survive the cap
                // with no geometry change and hence no deferred publication.
                if requested || !self.deferred_scroll.is_empty() {
                    crate::component::frame_due();
                }
                self.report_unsettled(&cut, requested, due, writers);
                break;
            }
            // Only what the last layout leaves counts.
            let _ = reactive::LayoutFeedback::take_unsettled();
            again = self.pass_aligned(&mut timings, pass);
        }
        // Out of passes: the last one's lost focus goes all the same, and
        // where focus is now is what the next frame is built over.
        let lost = crate::focus::drop_lost(self.tree.frame());
        if lost || !self.tree.focus_settled(self.input_state.state()) {
            self.input_state.sync_focus(&self.tree);
        }
        timings
    }

    /// Report what a frame that ran out of passes leaves undone, if anything
    /// (D559): the lists cut, a request nobody took, the sizes written after
    /// the last layout that read them. Whether a held output matters shows
    /// as it is published: `writers` are kept to name then.
    fn report_unsettled(&mut self, cut: &[Site], requested: bool, due: bool, mut writers: reactive::LayoutSites) {
        let sizes = reactive::LayoutFeedback::take_unsettled();
        let sizes = if due { sizes.as_slice() } else { &[] };
        for &of in cut {
            self.report_left(LeftOver::List, of);
        }
        for &site in sizes {
            self.report_left(LeftOver::Size, Some(site));
        }
        if requested && cut.is_empty() {
            self.report_left(LeftOver::Request, None);
        }
        writers.sort_unstable();
        writers.dedup();
        let reported = requested || !cut.is_empty() || !sizes.is_empty();
        self.deferred_by = (!reported).then_some(writers);
    }

    fn report_left(&mut self, what: LeftOver, site: Site) {
        let (reason, text) = what.words();
        match site {
            Some(site) => eprintln!("gui: a frame ran out of layout passes: {text}, at {site}"),
            None => eprintln!("gui: a frame ran out of layout passes: {text}"),
        }
        crate::field::layout_feedback(reason, site);
        #[cfg(test)]
        self.left_over.push((what, site));
    }

    /// A measured Over layer can need two more builds before the regular
    /// post-layout hooks run. Each layer reserves its own builds and layers
    /// that extend in the same pass share the ensuing build.
    fn pass_aligned(&mut self, timings: &mut Timings, pass: usize) -> bool {
        loop {
            self.tree.rebuild_over = false;
            let again = self.pass(timings, pass);
            if !self.tree.rebuild_over {
                return again;
            }
            #[cfg(test)]
            if self.tree.faults.over == Some(crate::layout::OverFault::DefersRebuild) {
                return again;
            }
            #[cfg(test)]
            {
                self.tree.over_alignment_rebuilds = self.tree.over_alignment_rebuilds.saturating_add(1);
            }
        }
    }

    /// Build and lay out once (pass `pass` of the frame), adding the time
    /// it took to `timings`; whether what moves needs another pass.
    fn pass(&mut self, timings: &mut Timings, pass: usize) -> bool {
        // Phases are timed on the span clock: one clock for a record's every time (issue 925).
        let t0 = Stamp::now();
        // Control nodes' leaving rows (ADR-0026, "Leaving"): whether exits
        // play this frame, and the nodes whose exits ended by now commit
        // in this resolve, so the frame an exit ends in shows it gone.
        crate::component::publish_exits_play(self.motion.exits_play());
        crate::component::end_exits_due(clock::frame_nanos());
        drop(crate::component::take_replaced());
        let (root, leaving) = reactive::in_phase(reactive::Phase::Render, false, || self.root.resolve_leaving());
        let replaced = crate::component::take_replaced();
        // What the instances that left hold captured gets its cancel while
        // they are alive, in the frame that last held their nodes. Freeze
        // them for layout, then dispose in tree order once Motion has
        // determined their final stages. Rows that just started an exit
        // also release their captures.
        let froze = crate::component::exits_froze();
        if !leaving.is_empty() || froze {
            let frame = self.tree.frame_for_callbacks();
            // What a redrawn view held is read while it still holds it.
            self.losses
                .note(replaced, frame, |picked| self.input_state.drags_in(picked));
            frame.with_current(|| {
                self.input_state
                    .release_owned(frame, &|o| leaving.holds(o) || (froze && reactive::is_frozen(o)));
            });
        }
        leaving.freeze();
        let t1 = Stamp::now();
        self.motion.begin();
        if self.trackers.whole.replace(false) {
            self.tree.invalidate_all();
        }
        let (size, state, motion, text, tree) = (
            self.viewport(),
            self.input_state.state(),
            &mut self.motion,
            &mut self.text,
            &mut self.tree,
        );
        // A pass after which another may run takes writes to what it read
        // (a scroll handle's layout, a measured box) as Chrome's
        // ResizeObserver loop does; the last one may not, nor one that only
        // a list may follow.
        let settles = pass.saturating_add(1) < LAYOUT_PASSES;
        let layout = self.trackers.layout;
        crate::profile::wire::settle_binding();
        let repeated = reactive::in_phase(reactive::Phase::Layout, settles, || {
            // Both layouts read under the frame's layout tracker, the repeat
            // too: what either reads outside a node's own phases lays the
            // next frame out when it changes.
            layout.track(|| {
                tree.layout(&root, size.0, size.1, state, motion, text);
                // What the renders built the scroll containers' children
                // from is taken in by their owners now (untracked: their
                // writes, not their reads), this pass the last or not; one
                // that puts its container elsewhere (an anchor whose row
                // moved) is placed so within this pass: what is painted has
                // the offset its rows are built for.
                // The layout's counts are per layout: the first's are kept
                // before the repeat starts its own, and the frame reports
                // both.
                #[cfg(feature = "testing")]
                crate::testing::phase::mark("built");
                if !tree.rebuild_over && reactive::untracked(|| take_built(tree.frame())) {
                    let first = (tree.stats(), tree.visits());
                    tree.layout(&root, size.0, size.1, state, motion, text);
                    Some(first)
                } else {
                    None
                }
            })
        });
        for (stats, visits) in repeated.into_iter().chain([(tree.stats(), tree.visits())]) {
            text.add_shaped(stats.work);
            self.layout_stats.add(stats);
            self.visits.add(visits);
        }
        let again = self.motion.finish(self.last_layout_root.as_ref());
        reactive::in_phase(reactive::Phase::Render, false, || {
            leaving.end_with_stages(self.motion.reached())
        });
        // Scroll containers mounted and unmounted, as laid out: what the
        // compositor scrolled is taken in by the mount it moved alone.
        #[cfg(feature = "testing")]
        crate::testing::phase::mark("mount");
        crate::layout::publication_step(|| self.painter.mount_scrollers(self.tree.frame()));
        self.last_layout_root = Some(self.tree.laid_out_root(&root).clone());
        #[cfg(feature = "testing")]
        crate::testing::phase::mark("hooks");
        timings.build = timings.build.saturating_add(t1.since(t0));
        timings.layout = timings.layout.saturating_add(t1.elapsed());
        again
    }

    /// Run the main frame `begin` grants (ADR-0015): take in the scroll the
    /// compositor did, build, lay out and record one frame `size` physical
    /// pixels at `scale` for the time it is presented, and commit what
    /// changed since the last commit to `target`, the overlays with it.
    ///
    /// What the frame did is written into `report`, over the last frame's,
    /// its buffers kept: with the commit the renderer gave back and the
    /// displays it let go of, a frame that changes what one before changed
    /// (a hover) allocates nothing on this thread, report included.
    ///
    /// One turn (`Self::turn`), as an input is: the user code a frame
    /// reaches (a render, a hook after layout, a measured box, a long press
    /// come due, a layer asked as focus leaves it, an effect) that panics
    /// stops nothing else of the frame, which is laid out, painted and
    /// committed whole before the first panic goes on.
    pub fn draw_with(
        &mut self,
        target: &mut dyn Compose,
        begin: MainFrame,
        size: (u32, u32),
        scale: f32,
        report: &mut FrameReport,
    ) {
        self.turn(|p| {
            p.draw_frame(target, begin, size, scale, report);
            #[cfg(feature = "testing")]
            crate::testing::phase::mark("converge");
            p.converge(&target.presented());
        });
        #[cfg(feature = "testing")]
        crate::testing::phase::mark(crate::testing::phase::OUTSIDE);
    }

    /// [`Self::draw_with`], inside its turn.
    fn draw_frame(
        &mut self,
        target: &mut dyn Compose,
        begin: MainFrame,
        size: (u32, u32),
        scale: f32,
        report: &mut FrameReport,
    ) {
        // This frame is the one `dirty` asked for: what asks again from
        // here (a pull taken in below, a rehover after it) is the next's.
        self.dirty = false;
        // The profile's clock reads, only while it is on (D300).
        let profiling = crate::profile::wire::is_on();
        let grant_ns = if profiling { crate::profile::wire::real_ns() } else { 0 };
        let logical = (u32_to_f32(size.0) / scale, u32_to_f32(size.1) / scale);
        if logical != self.size {
            if self.frames > 0 {
                self.causes.push(format!("resize {:.0}x{:.0}", logical.0, logical.1));
                crate::profile::wire::caused(crate::profile::CauseKind::Resize);
            }
            self.size = logical;
        }
        let heap_before = heap::now();
        let thread_before = heap::thread();
        clock::begin_frame(begin.present_at);
        reactive::begin_frame();
        // What the compositor scrolled, pulled as it granted the frame
        // (ADR-0033), after what was handed on before it (taken in as the
        // turn began), and how far each container moving may go.
        self.take_pulled(&begin.taken);
        self.take_in_pulls();
        let took = self.pulls_moved();
        if self.input_state.reach(self.tree.frame(), &begin.scroll) || took {
            self.causes.push("compositor scroll".to_owned());
            crate::profile::wire::caused(crate::profile::CauseKind::Scroll);
        }
        // A drag held past a text field's edge scrolls it on.
        if self.input_state.autoscroll(self.tree.frame(), &mut self.text) {
            self.causes.push("autoscroll".to_owned());
            crate::profile::wire::caused(crate::profile::CauseKind::Scroll);
        }
        // What a finger scrolled glides on.
        if self.input_state.glide(self.tree.frame()) {
            self.causes.push("glide".to_owned());
            crate::profile::wire::caused(crate::profile::CauseKind::Scroll);
        }
        self.input_state.sync_focus(&self.tree);
        self.input_state.set_scale(scale);
        self.input_state
            .set_safe_area(crate::untracked(crate::environment::safe_area).unwrap_or_default());
        self.stale = false;
        #[cfg(feature = "testing")]
        crate::testing::phase::mark("layout");
        let timings = self.lay_out();
        #[cfg(feature = "testing")]
        crate::testing::phase::mark("record");
        // What the frame allocated before paint records it: the input
        // state taken in, the bindings run, the tree laid out.
        let built = heap::thread();

        let t2 = Stamp::now();
        // Commit what changed since the last commit, with the glyph tables
        // it needs (all of them to a renderer that has none yet), into the
        // commit the renderer last gave back.
        let clear = self.background;
        let full = self.commits == 0 || std::mem::take(&mut self.resend);
        let mut commit = target.spare().unwrap_or_default();
        // The reach's and the pull's buffers go back with the commit, for
        // the next grant.
        commit.reach = begin.scroll;
        commit.reach.clear();
        commit.pulled = begin.taken.deltas;
        commit.pulled.clear();
        self.painter.hold_caret(self.input_state.holds_caret());
        let (painter, text, frame, paint) = (
            &mut self.painter,
            &mut self.text,
            self.tree.frame(),
            self.trackers.paint,
        );
        crate::profile::wire::settle_binding();
        let ((), recorded) = heap::measure(|| {
            reactive::in_phase(reactive::Phase::Paint, false, || {
                let background = crate::paint::window_background(frame, size, scale, clear);
                paint.track(|| {
                    crate::layout::publication_step(|| {
                        painter.record(frame, text, size, scale, background, full, &mut commit);
                    });
                });
            });
        });
        #[cfg(feature = "testing")]
        crate::testing::phase::mark("tail");
        let shaped = self.text.take_shaped();
        #[cfg(all(debug_assertions, any(test, feature = "testing")))]
        {
            self.paint_epoch = crate::testing::ui_epoch();
            self.painted_at = clock::frame_nanos();
        }
        // The cold frame is built once the live one is painted: every face
        // and variation the live paint uses is interned first, under the
        // ids a never-checked frame gives them, and the cold scene names
        // them alike; those only the check uses are its own and go with it
        // ([`TextSystem::exit_cold`]). Its time is not the paint's.
        let checked = if self.cold_check {
            let at = Stamp::now();
            crate::layout::check_without_walk_count(|| self.check_cold(size, scale));
            at.elapsed()
        } else {
            std::time::Duration::ZERO
        };
        #[cfg(all(debug_assertions, any(test, feature = "testing")))]
        if self.motion_capture.is_some() {
            self.motion_capture = Some(
                if self.motion.settles_at().is_some() || !self.painter.scene().compositing.moving.is_empty() {
                    Ok(None)
                } else if self.cold_check {
                    Ok(self.cold_scene.clone())
                } else {
                    match self.check_frame(size, scale) {
                        crate::engine::CheckReport::Ok => self
                            .cold_scene
                            .take()
                            .map(Some)
                            .ok_or_else(|| "missing cold scene".to_owned()),
                        crate::engine::CheckReport::Skipped(_) | crate::engine::CheckReport::Cancelled => Ok(None),
                        other => Err(format!("{other:?}")),
                    }
                },
            );
        }
        // The live paint against what the cold frame painted from its own
        // layout: a stale box or misplaced text in the live frame shows.
        if let Some(cold) = self.cold_scene.take() {
            // By content: the cold frame's data sources are allocations of
            // its own (a `Bytes` made afresh holds the same bytes).
            let d = crate::layout::check_without_walk_count(|| {
                crate::chunk::comparing_content(|| {
                    crate::paint::scene_differs(self.tree.frame(), self.painter.scene(), &cold)
                })
            });
            assert!(
                d.is_none(),
                "incremental paint of frame {} differs from a cold one: {}",
                self.frames.saturating_add(1),
                d.unwrap_or_default()
            );
        }
        self.animating = clock::take_frame_request();
        clock::end_frame();

        self.layout_diff(&mut report.diff);
        if !report.diff.is_empty() || !self.causes.is_empty() {
            self.diff.clone_from(&report.diff);
        }
        // The causes gathered go to the report; its last ones' buffer
        // gathers the next frame's.
        std::mem::swap(&mut report.causes, &mut self.causes);
        self.causes.clear();
        self.frames = self.frames.saturating_add(1);

        self.commits = self.commits.saturating_add(1);
        commit.sequence = self.commits;
        commit.answers = begin.sequence;
        // Its bases hold every pull taken in so far (I4).
        commit.taken = self.taken;
        commit.at = begin.present_at;
        commit.full = full;
        commit.reduced_motion = crate::untracked(crate::environment::reduced_motion);
        let shown = match target.presented() {
            Shown::Frame(frame) => frame.commit,
            Shown::BeforeFirst | Shown::Gone(_) => 0,
        };
        let frame = self.tree.frame();
        crate::focus::edit_glide_requests(crate::focus::window_id(), |requests| {
            requests.retain(|id, (handle, sent)| {
                if sent.is_some_and(|sequence| sequence <= shown) {
                    return false;
                }
                let Some((generation, to)) = handle.glide_request(*id) else {
                    return false;
                };
                let Some(i) = frame.index_of(*id) else { return false };
                let key = crate::compositor::NodeKey::of(*id);
                let owner = crate::interact::owner_of(frame, i);
                let Some(instance) = self.painter.scroll_instance(key, owner) else {
                    return false;
                };
                commit.glides.push(crate::compositor::GlideRequest {
                    instance,
                    generation,
                    to,
                });
                sent.get_or_insert(commit.sequence);
                true
            });
        });
        commit
            .reader_scrolled
            .extend(self.input_state.take_reader_scrolled().filter_map(|id| {
                let i = frame.index_of(id)?;
                let key = crate::compositor::NodeKey::of(id);
                self.painter.scroll_instance(key, crate::interact::owner_of(frame, i))
            }));
        commit.glyphs = self.text.glyph_update(full);
        let overlay = self.overlays(size, scale);
        let tc = profiling.then(Stamp::now);
        let ((), committed) = heap::measure(|| target.commit(commit, overlay));
        #[cfg(feature = "testing")]
        crate::testing::phase::mark("report");
        let t3 = Stamp::now();
        let vsync = target.waited();
        let commit_took = tc.map_or(Duration::ZERO, |tc| t3.since(tc).saturating_sub(vsync));
        self.text.end_frame();
        let drawn = target.drawn();
        self.held = target.held();
        report.number = self.frames;
        #[cfg(feature = "testing")]
        crate::testing::phase::mark("report_trace");
        report.reactive = reactive::take_trace();
        report.setups = crate::component::take_setups();
        report.bindings = crate::component::take_bindings();
        report.shaped = shaped;
        report.timings = Timings {
            paint: t3.since(t2).saturating_sub(vsync).saturating_sub(checked),
            ..timings
        };
        #[cfg(feature = "testing")]
        crate::testing::phase::mark("report_stats");
        report.layout = std::mem::take(&mut self.layout_stats);
        report.visits = std::mem::take(&mut self.visits);
        report.paint = self.painter.stats();
        report.painted.clear();
        report.painted.extend_from_slice(self.painter.painted());
        #[cfg(feature = "testing")]
        crate::testing::phase::mark("report_late");
        report.late = reactive::take_late_writes();
        // Bounded where they are kept (64); none on stderr (ADR-0026).
        report.duplicate_keys = crate::component::take_duplicate_keys();
        report.lost_state = self.losses.take();
        report.drawn = drawn;
        let thread = heap::thread()
            .zip(thread_before)
            .map(|(after, before)| after.since(before));
        if profiling {
            self.end_profile(report, commit_took, checked, grant_ns, thread);
        } else {
            report.record = crate::profile::Frame::default();
        }
        #[cfg(feature = "testing")]
        crate::testing::phase::mark("footprint");
        let mut footprint = self.footprint();
        #[cfg(feature = "testing")]
        crate::testing::phase::mark("report");
        footprint.built = built.zip(thread_before).map(|(after, before)| after.since(before));
        footprint.recorded = recorded;
        footprint.committed = committed;
        // The whole frame, its report written.
        footprint.thread = heap::thread()
            .zip(thread_before)
            .map(|(after, before)| after.since(before));
        footprint.heap = heap::now().zip(heap_before).map(|(after, before)| after.since(before));
        report.footprint = footprint;
    }

    /// End the frame's profile (ADR-0051 §3.5, §4): its record filled from
    /// what `report` holds and the profile gathered, into `report.record`
    /// and the pool. `thread` is what the frame allocated so far.
    fn end_profile(
        &self,
        report: &mut FrameReport,
        commit: Duration,
        forgiven: Duration,
        grant_ns: u64,
        thread: Option<heap::ThreadHeap>,
    ) {
        use crate::profile::record::Count;
        let ns = |d: Duration| u64::try_from(d.as_nanos()).unwrap_or(u64::MAX);
        let mut end = crate::profile::wire::FrameEnd {
            salt: crate::focus::window_id().get(),
            frame: self.frames,
            commit: self.commits,
            grant_ns,
            build_ns: ns(report.timings.build),
            layout_ns: ns(report.timings.layout),
            paint_ns: ns(report.timings.paint.saturating_sub(commit)),
            commit_ns: ns(commit),
            forgiven_ns: ns(forgiven),
            ..Default::default()
        };
        let (l, v, p) = (&report.layout, &report.visits, &report.paint);
        for (c, n) in [
            (Count::LayoutAsks, l.calls),
            (Count::LayoutRan, l.misses),
            (Count::Placements, l.placements),
            (Count::Measures, l.measures),
            (Count::VisitsResolved, v.resolved),
            (Count::VisitsWalked, v.walked),
            (Count::VisitsPlaced, v.placed),
            (Count::Shaped, report.shaped),
        ] {
            end.set(c, n);
        }
        for (c, n) in [
            (Count::Chunks, p.chunks),
            (Count::ChunksRecorded, p.recorded),
            (Count::ChunksRelaid, p.relaid),
            (Count::ChunksRepainted, p.repainted),
            (Count::ChunksMoved, p.moved),
            (Count::ChunksVisited, p.visited),
            (Count::Nodes, self.tree.frame().len()),
            (Count::DuplicateKeys, report.duplicate_keys.len()),
            (Count::LateWrites, report.late.len()),
        ] {
            end.set_len(c, n);
        }
        if let Some(t) = thread {
            end.set(Count::Allocations, t.allocations);
            end.set(Count::AllocatedBytes, t.allocated);
        }
        crate::profile::wire::end_frame(&end, &mut report.record);
    }

    /// Report how the frame's live entries changed since it was last painted.
    fn layout_diff(&mut self, diff: &mut LayoutDiff) {
        diff.clear();
        self.tree.take_slot_report(&mut self.unread);
        let frame = self.tree.frame();
        inspect::reported_slots(frame, &self.unread, &mut self.logged, &mut diff.changes);
        diff.nodes = frame.len();
    }

    /// The report of a frame the compositor drew alone (canvas raster going
    /// on), `took` long, numbered among the UI's.
    pub(crate) fn compositor_report(&mut self, target: &dyn Compose, took: std::time::Duration) -> FrameReport {
        self.frames = self.frames.saturating_add(1);
        let drawn = target.drawn();
        self.held = target.held();
        FrameReport {
            number: self.frames,
            causes: vec!["compositor frame".to_owned()],
            reactive: crate::reactive::ReactiveTrace::default(),
            setups: Vec::new(),
            bindings: 0,
            shaped: 0,
            timings: Timings {
                paint: took,
                ..Timings::default()
            },
            diff: LayoutDiff::default(),
            footprint: self.footprint(),
            layout: crate::inspect::LayoutStats::default(),
            visits: crate::layout::Visits::default(),
            paint: crate::inspect::PaintStats::default(),
            painted: Vec::new(),
            late: Vec::new(),
            duplicate_keys: Vec::new(),
            lost_state: Vec::new(),
            drawn,
            // No UI frame: nothing of the UI's to profile (FIELD-PRESENT's).
            record: crate::profile::Frame::default(),
        }
    }

    /// Panic unless `frame` equals the frame every instance rendered again
    /// gives (ADR-0013: incremental equals cold): the debug build's check,
    /// failing on what `Self::check_frame` reports. A cold build that
    /// panicked raises its panic (as a string, ADR-0034 S3).
    #[cfg(debug_assertions)]
    #[expect(
        clippy::panic,
        reason = "a frame that differs from a cold one fails the debug build's check"
    )]
    fn check_cold(&mut self, size: (u32, u32), scale: f32) {
        use crate::engine::{CheckReport, Mismatch};
        let report = self.check_frame(size, scale);
        // A checker that only skips checks nothing: past the floor of
        // skips in a row, it fails as a mismatch does (ADR-0015, rule 6;
        // a hold is never a reason to skip).
        self.skips = match &report {
            CheckReport::Skipped(_) => self.skips.saturating_add(1),
            _ => 0,
        };
        if let CheckReport::Skipped(why) = &report
            && self.skips > SKIP_FLOOR
        {
            panic!("the cold check skipped {} frames in a row, the last: {why}", self.skips);
        }
        match report {
            CheckReport::Ok | CheckReport::Skipped(_) | CheckReport::Cancelled => {}
            // Raised through the panic hook, so the test prints it: the
            // cold build's own panic may never have passed it (the
            // structural referee says its words with `resume_unwind`).
            CheckReport::Mismatch(Mismatch::Panicked(said)) => panic!("{said}"),
            CheckReport::Mismatch(Mismatch::Wrote(wrote)) => {
                panic!("a cold frame wrote live state, which a render, a getter or a binding must not: {wrote}")
            }
            CheckReport::Mismatch(Mismatch::Layout(d)) => panic!(
                "incremental frame {} differs from a cold one:\n{d}",
                self.frames.saturating_add(1)
            ),
            CheckReport::Faulted(fault) => panic!("{fault}"),
        }
    }

    /// Check this frame (ADR-0034, S10): build it cold, in a check, and
    /// compare. Motion runs on a copy. The cold frame lays its text out
    /// from fresh caches and paints its own scene, kept as what the live
    /// paint must equal. The answer is closed ([`crate::engine::CheckReport`]).
    #[cfg(debug_assertions)]
    fn check_frame(&mut self, size: (u32, u32), scale: f32) -> crate::engine::CheckReport {
        self.check_frame_at(size, scale, None)
    }

    #[cfg(debug_assertions)]
    fn check_frame_at(&mut self, size: (u32, u32), scale: f32, pose_at: Option<u64>) -> crate::engine::CheckReport {
        self.rebuild_for_check(size, scale, pose_at, None)
    }

    #[cfg(debug_assertions)]
    fn rebuild_for_check(
        &mut self,
        size: (u32, u32),
        scale: f32,
        pose_at: Option<u64>,
        trial: Option<&mut StyleTrial>,
    ) -> crate::engine::CheckReport {
        use crate::engine::{CheckReport, Mismatch};
        // One transaction from tree to paint: what the cold frame does is
        // its own, thrown away once it is compared. A fork that reached a
        // site that cannot answer inside one is dropped (ADR-0028): this
        // sample is skipped.
        // The fork is scoped by the closure; the verdict is read once it has
        // dropped what it made (a drop may doom it), and a result not kept
        // is dropped inside it. A build that panicked keeps its panic,
        // raised before any of a drop: a dropped sample raises it, never
        // skipped with it.
        let clear = self.background;
        let (motion, size_now, input, text, tree, painter) = (
            &self.motion,
            self.viewport(),
            &self.input_state,
            &mut self.text,
            &self.tree,
            &mut self.painter,
        );
        let root = &self.root;
        let built = crate::engine::attempt(|| {
            root.check(|frame| {
                let live_text = text.enter_cold();
                let built = crate::engine::attempt(|| {
                    // Cancellation points between the phases, as inside
                    // them (each instance rendered, each piece of text
                    // shaped): a cancelled check unwinds at the next one
                    // and reports `Cancelled` (ADR-0028, ADR-0034 S10).
                    let mut motion = motion.clone();
                    #[cfg(any(test, feature = "testing"))]
                    if let Some(at) = pose_at {
                        motion.referee_at = Some(at);
                        clock::begin_frame(at);
                    }
                    let root = frame.resolve();
                    crate::engine::cancel_point();
                    motion.begin();
                    let cold = crate::layout::layout_trial(
                        &root,
                        size_now,
                        input.state(),
                        &mut motion,
                        text,
                        Some(tree),
                        trial.as_ref().and_then(|t| t.style.clone()),
                    );
                    crate::engine::cancel_point();
                    let background = crate::paint::window_background(&cold, size, scale, clear);
                    let scene = painter.cold(&cold, text, size, scale, background);
                    crate::engine::cancel_point();
                    let live = tree.frame();
                    #[cfg(test)]
                    if let Some(compare) = self.cold_referee {
                        compare(live, &cold);
                    }
                    (
                        inspect::cold_diff(live, &cold),
                        live.len() == cold.len(),
                        live.walk().zip(cold.walk()).position(|(a, b)| a.span != b.span),
                        tree.layer_policy_mismatch(&cold),
                        frame.wrote(),
                        scene,
                        trial.as_ref().map(|_| text.glyphs()),
                    )
                });
                text.exit_cold(live_text);
                built.unwrap_or_else(|failed| failed.go_on())
            })
        });
        // What the check let go of the live world is released now, live,
        // after the switch and before the next input, however the check
        // ended (ADR-0034, S5, S10): nothing waits on a later drain point.
        // The check's own panic or fault wins over a release's failure.
        let released = crate::engine::released();
        let built = match built {
            Ok(Ok(built)) => built,
            Ok(Err(report)) => {
                if let Some(r) = released {
                    let said = r.downcast_ref::<String>().map_or("", String::as_str);
                    eprintln!("gui: a release failed after a check that did not stand: {said}");
                }
                return report;
            }
            Err(failed) => {
                if let Some(r) = released {
                    let said = r.downcast_ref::<String>().map_or("", String::as_str);
                    eprintln!("gui: a release failed after a check that panicked: {said}");
                }
                failed.go_on();
            }
        };
        if let Some(p) = released {
            crate::engine::go_on(p);
        }
        let (d, same, span, policy, wrote, scene, glyphs) = built;
        if !wrote.is_empty() {
            return CheckReport::Mismatch(Mismatch::Wrote(wrote.join(", ")));
        }
        if let (Some(trial), Some(glyphs)) = (trial, glyphs) {
            trial.output = Some((scene, glyphs, format!("{d} · {:?}", d.changes)));
            return CheckReport::Ok;
        }
        if pose_at.is_none() && !(d.is_empty() && same) {
            return CheckReport::Mismatch(Mismatch::Layout(d.to_string()));
        }
        if let Some(index) = span.filter(|_| pose_at.is_none()) {
            return CheckReport::Mismatch(Mismatch::Layout(format!("span fragments differ at node {index}")));
        }
        if let Some(id) = policy.filter(|_| pose_at.is_none()) {
            return CheckReport::Mismatch(Mismatch::Layout(format!("layer policy differs at {id:?}")));
        }
        self.cold_scene = Some(scene);
        CheckReport::Ok
    }

    #[cfg(not(debug_assertions))]
    fn check_cold(&mut self, _: (u32, u32), _: f32) {}

    /// Read the user's text settings again; whether they changed (the
    /// renderer then rasterizes its glyphs anew).
    pub fn reload_text_settings(&mut self) -> bool {
        let before = self.text.generation();
        self.text.reload_settings();
        before != self.text.generation()
    }

    /// The changes of the last frame that changed something.
    pub(crate) fn last_diff(&self) -> &LayoutDiff {
        &self.diff
    }

    /// What the pipeline holds now, the heap as it stands.
    #[must_use]
    pub fn footprint(&self) -> Footprint {
        let Held {
            glyphs,
            icons,
            images,
            paths,
            layers,
            chunks,
        } = self.held;
        Footprint {
            nodes: self.tree.frame().len(),
            shaped: self.text.footprint(),
            glyphs,
            icons,
            images,
            paths,
            layers,
            chunks,
            graph: reactive::graph(),
            heap: heap::now(),
            thread: None,
            built: None,
            recorded: None,
            committed: None,
        }
    }

    /// What each part of the pipeline holds (ADR-0023's memory report by
    /// owner), heap owners first, then what the GPU holds.
    #[must_use]
    pub fn owners(&self) -> Vec<inspect::Owner> {
        use inspect::{Owner, bytes_of};
        let (chunks, chunk_bytes) = self.painter.held();
        let h = self.held;
        vec![
            Owner::heap(
                "frame",
                self.tree.frame().len(),
                "nodes",
                self.tree.frame().slot_bytes(),
            ),
            Owner::heap(
                "layout tree",
                self.tree.len(),
                "nodes",
                bytes_of::<crate::layout::Node>(self.tree.len()),
            ),
            Owner::heap("paint", chunks, "chunks", chunk_bytes),
            Owner::heap("reactive", reactive::graph().signals, "signals", reactive::held_bytes()),
            Owner::heap("text", self.text.footprint(), "paragraphs", 0),
            Owner::gpu("glyph atlas", h.glyphs, "glyphs"),
            Owner::gpu("icon atlas", h.icons, "icons"),
            Owner::gpu("images", h.images, "images"),
            Owner::gpu("paths", h.paths, "paths"),
            Owner::gpu("layers", h.layers, "layers"),
            Owner::gpu("chunk buffers", h.chunks, "chunks"),
        ]
    }

    /// The overlay for the last frame, `size` physical pixels at `scale`.
    fn overlay_scene(&mut self, size: (u32, u32), scale: f32) -> Scene {
        let hovered = self
            .input_state
            .pointer()
            .and_then(|(x, y)| interact::hit_presented(self.tree.frame(), self.input_state.presented(), x, y))
            .and_then(|i| self.tree.frame().node(i));
        let overlay = Overlay {
            frame: self.tree.frame(),
            diff: &self.diff,
            painted: self.painter.painted(),
            hovered,
        };
        record_overlay(size, scale, &mut self.text, &overlay)
    }

    /// What is drawn over the frame: the debug overlay when shown, the HUD
    /// as last painted over it, and over both the comment being made.
    fn overlays(&mut self, size: (u32, u32), scale: f32) -> Option<Scene> {
        let debug = self.overlay.then(|| self.overlay_scene(size, scale));
        merge(merge(debug, self.hud.as_ref()), self.comment.as_ref())
    }

    /// Draw `view` over the next frame and every one after it until told
    /// otherwise; where its box is. It goes with the frame's commit, which
    /// takes the faces its text needs to the renderer.
    fn record_comment(&mut self, view: Option<&CommentView>) -> Option<crate::Bounds> {
        let (size, scale) = (self.painter.scene().size, self.painter.scene().scale);
        let (scene, area) = view
            .map(|v| record_comment(size, scale, &mut self.text, v))
            .map_or((None, None), |(s, a)| (Some(s), a));
        self.comment = scene;
        area
    }

    /// The last frame read back from `target` with `node` outlined.
    fn capture_outlined(&mut self, target: &mut dyn Compose, node: crate::Bounds) -> Option<Pixels> {
        let (size, scale) = (self.painter.scene().size, self.painter.scene().scale);
        target.capture(Some(record_outline(size, scale, node)))
    }

    /// Paint `lines` as the frame HUD over the last frame and every one
    /// after it until the next HUD.
    /// The renderer starts afresh (its thread panicked and was rebuilt,
    /// ADR-0015's invariant 7): the next frame commits the whole scene and
    /// every glyph table, not what changed.
    pub fn recommit(&mut self) {
        self.resend = true;
        self.dirty = true;
    }

    fn render_hud(&mut self, target: &mut dyn Compose, lines: &[String], times: &[Duration]) {
        let (size, scale) = (self.painter.scene().size, self.painter.scene().scale);
        self.hud = Some(record_hud(size, scale, &mut self.text, lines, times));
        let overlay = self.overlays(size, scale);
        self.send_glyphs(target);
        target.overlay(overlay);
    }

    /// Send `target` what the text recorded since the last commit needs, for
    /// what is drawn over the frame with no commit. A commit of everything,
    /// when one is due, brings it all.
    fn send_glyphs(&mut self, target: &mut dyn Compose) {
        if self.commits == 0 || self.resend {
            return;
        }
        let update = self.text.glyph_update(false);
        if !update.is_empty() {
            target.glyphs(update);
        }
    }

    /// The last frame read back from `target`, the overlay over it when asked.
    fn capture(&mut self, target: &mut dyn Compose, overlay: bool) -> Option<Pixels> {
        let (size, scale) = (self.painter.scene().size, self.painter.scene().scale);
        let over = overlay.then(|| self.overlay_scene(size, scale));
        self.send_glyphs(target);
        target.capture(over)
    }

    /// Deliver the value the mailbox at `at` was sent, where the one queue
    /// hands it on among the input (mail comes no other way to a window:
    /// ADR-0033); whether a frame is due.
    fn mail(&mut self, at: mailbox::Address) -> bool {
        let (got, changed) = self.mail_waiting(at, Duration::ZERO);
        got.got() || changed
    }

    /// The last sender of the mailbox at `at` went (`mailbox::let_go`):
    /// one turn, as what it lets go of (its handler and what it captured)
    /// is user code's.
    pub(crate) fn mail_ended(&mut self, at: mailbox::Address) -> bool {
        if !mailbox::end_can_release(at) {
            return mailbox::let_go(at);
        }
        self.turn(|_| mailbox::let_go(at));
        let changed = crate::component::take_due();
        self.stale |= changed;
        changed
    }

    /// `Self::mail`, waiting up to `wait` for the value (a replay's
    /// sender may not have sent it yet).
    /// One turn (`Self::turn`): the handlers are user code (each runs in
    /// the window its mailbox was made in).
    fn mail_waiting(&mut self, at: mailbox::Address, wait: Duration) -> (mailbox::Delivery, bool) {
        let got = self.turn(|_| mailbox::deliver_one(at, wait)).unwrap_or_default();
        let changed = crate::component::take_due();
        self.stale |= changed;
        (got, changed)
    }

    /// Run due timers within the window's turn and collect their writes.
    pub(crate) fn drain_timers(&mut self) -> bool {
        self.decide_then_drain().0
    }

    /// Every reason to draw that needs no turn is decided before the timer
    /// turn runs (TIMER-SPAN-REDRAW D1; class 26, one judgement): a motion
    /// the compositor runs alone whose end is past on the clock's sample,
    /// the one due timers are judged by (in the live loop the instant its
    /// turn was sampled at: no clock read of its own), makes a frame due
    /// (`dirty`), so the turn's end tells the profile the answer
    /// [`Self::idle`] gives the loop. Then the timers run. Returns what
    /// they did, and the motion's end, if one runs: (past, nanos).
    fn decide_then_drain(&mut self) -> (bool, Option<(bool, u64)>) {
        let settled = self.motion.wake_at().map(|at| (at <= clock::current_nanos(), at));
        if settled.is_some_and(|(due, _)| due) && !decides_late() {
            self.dirty = true;
        }
        let timers = self
            .turn(|p| {
                let timers = clock::run_due_timers();
                p.speech.borrow_mut().idle();
                timers
            })
            .unwrap_or_default();
        let changed = crate::component::take_due();
        self.stale |= changed;
        (timers || changed, settled)
    }

    /// Run due timers and say whether a frame is due.
    ///
    /// A motion the compositor runs alone that ended (the UI lays out its
    /// end) is in `dirty` before the timers ran ([`Self::decide_then_drain`]);
    /// one still running wakes the loop at its end, in real time (a
    /// script's clock is no time to wait for).
    pub(crate) fn idle(&mut self) -> Wake {
        let (changed, settled) = self.decide_then_drain();
        #[cfg(test)]
        if decides_late() && settled.is_some_and(|(due, _)| due) {
            // The broken variant: decided after the turn, as before D1.
            self.dirty = true;
        }
        Wake {
            redraw: changed || std::mem::take(&mut self.dirty),
            animating: self.animating,
            next_timer: clock::next_deadline()
                .into_iter()
                .chain(
                    settled
                        .filter(|&(due, _)| !due && !clock::scripted())
                        .map(|(_, at)| clock::instant_of(at)),
                )
                .min(),
        }
    }
}

impl FrameReport {
    /// Whether this frame had a cause or changed the layout; a frame that did
    /// neither is a plain repaint.
    #[must_use]
    pub fn changed(&self) -> bool {
        !self.causes.is_empty() || !self.diff.is_empty()
    }
}

/// How many checks in a row a pipeline may skip before its check fails
/// (the coverage floor, ADR-0015 rule 6): a skip is for a frame that
/// reached a site no check can answer, never for a hold, so a run of them
/// this long is a checker that checks nothing.
#[cfg(debug_assertions)]
const SKIP_FLOOR: u32 = 32;

/// Whether every frame is checked against one built cold (ADR-0013): a
/// debug build run with `GUI_COLD_CHECK` set to `1` or `true` (`0`, empty
/// or anything else leaves it off). The one reading of the variable: the
/// layout, the compositor, the GPU plan and the stress `--cold` run ask here.
#[must_use]
pub fn cold_check_asked() -> bool {
    cfg!(debug_assertions) && std::env::var_os("GUI_COLD_CHECK").is_some_and(|v| v == "1" || v == "true")
}

/// How many times one frame may be resolved and laid out while post-flush
/// hooks (scroll handles', `on_mounted`), renders they dirty or
/// what moves keep changing it.
const LAYOUT_PASSES: usize = 4;

/// A frame goes past [`LAYOUT_PASSES`], up to this many, only while a list
/// still wants another window or offset, which the list's layout step alone
/// says ([`reactive::LayoutFeedback::ask_round`]). From `LAYOUT_PASSES` on,
/// what a list or a scroll handle publishes is held for the next frame, so
/// an effect that writes never earns a round there.
const LIST_PASSES: usize = 8;

/// Where what a frame leaves undone comes from in the app's code, if known.
type Site = Option<&'static std::panic::Location<'static>>;

/// Work a frame leaves undone when its layout passes are used up (D559).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum LeftOver {
    /// A list wants another window or offset than the one drawn.
    List,
    /// A size was written after the last layout that read it.
    Size,
    /// A scroll container still has a child to bring into view.
    Request,
    /// What a list or a scroller tells its readers is drawn a frame late.
    Output,
}

impl LeftOver {
    /// The word a field record has for it, and the sentence on stderr.
    fn words(self) -> (&'static str, &'static str) {
        match self {
            Self::List => ("list-window", "a list still wants other rows or another offset"),
            Self::Size => ("late-size", "a value was written after the last layout that read it"),
            Self::Request => ("scroll-request", "a scroll request is still open"),
            Self::Output => (
                "late-output",
                "what a list or a scroller tells its readers was drawn one frame late, after a round asked for by an effect",
            ),
        }
    }
}

/// How many animations ending one after another [`Scenario::rest`] waits for.
const REST_STEPS: usize = 8;
/// A display interval of the headless render thread's own frames (120 Hz).
const RASTER_FRAME: f32 = 1.0 / 120.0;
/// Compositor frames [`Scenario::rest`] draws at most to finish canvas raster.
const REST_RASTER_FRAMES: usize = 2400;

/// The kind of cause an input is (ADR-0051 §3.2).
fn input_kind(input: &Input) -> crate::profile::InputKind {
    use crate::profile::InputKind;
    match input {
        Input::PointerMoved { .. } | Input::PointerLeft => InputKind::Hover,
        Input::MouseDown { .. } | Input::MouseUp { .. } | Input::ButtonDown { .. } => InputKind::Pointer,
        Input::Wheel { .. } | Input::WheelAt { .. } => InputKind::Wheel,
        Input::Key(_) | Input::KeyUp(_) | Input::Modifiers(_) => InputKind::Key,
        Input::Touch(_) => InputKind::Touch,
        Input::Ime(_) => InputKind::Text,
        Input::Blur | Input::Act(_) | Input::FilesHovered(_) | Input::FilesDropped { .. } => InputKind::Other,
    }
}

/// Only dirty subscriptions, in the order the frame would have visited
/// them. Missing handles have been detached since the mark.
fn pending_scroll(frame: &Frame, drain: bool) -> smallvec::SmallVec<[(usize, ScrollHandle); 4]> {
    let mut jobs: smallvec::SmallVec<[_; 4]> = crate::focus::scroll_work(drain)
        .into_iter()
        .filter_map(|h| Some((*frame.handle_order.get(&h)?, h)))
        .collect();
    jobs.sort_unstable_by_key(|&(rank, _)| std::cmp::Reverse(rank));
    jobs
}

fn scroll_plan(frame: &Frame, rank: usize) -> Option<&crate::scroll::Built> {
    let index = frame.at_address(*frame.handles.get(rank)?)?;
    frame.behaviour(index)?.scroll_built.as_ref()
}

/// Let the owner apply its plan before a repeat placement, including on
/// the last pass. Feedback still needs to publish the result.
fn take_built(frame: &Frame) -> bool {
    let mut moved = false;
    let mut jobs = pending_scroll(frame, false);
    while let Some((rank, handle)) = jobs.pop() {
        #[cfg(feature = "testing")]
        crate::testing::phase::mark("take_handle");
        moved |= handle.take_built(scroll_plan(frame, rank));
    }
    moved
}

#[cfg(test)]
crate::engine::engine_local! {
    /// A pass can now visit zero handles. Measure both independently.
    [Fork] pub(crate) static FEEDBACK_PASSES: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    [Fork] pub(crate) static HANDLE_VISITS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    /// The broken variant of TIMER-SPAN-REDRAW D1 (tests): a composited
    /// motion's end is decided after the timer turn, not before it.
    [Fresh] static DECIDE_LATE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Break D1 for the referee: [`Pipeline::idle`] decides a composited
/// motion's end after its timer turn, as it did before (tests).
#[cfg(test)]
pub(crate) fn decide_late(late: bool) {
    DECIDE_LATE.with(|d| d.set(late));
}

#[cfg(test)]
fn decides_late() -> bool {
    DECIDE_LATE.with(std::cell::Cell::get)
}

#[cfg(not(test))]
const fn decides_late() -> bool {
    false
}

/// Pending work belongs to the window again if a list step unwinds.
struct ScrollBatch(smallvec::SmallVec<[(usize, ScrollHandle); 4]>);

impl Drop for ScrollBatch {
    fn drop(&mut self) {
        for &(_, h) in &self.0 {
            h.mark_feedback();
        }
    }
}

fn after_layout(frame: &Frame) -> bool {
    #[cfg(test)]
    FEEDBACK_PASSES.with(|c| c.set(c.get().saturating_add(1)));
    let mut batch = ScrollBatch(pending_scroll(frame, true));
    let mut changed = false;
    while let Some(&(rank, handle)) = batch.0.last() {
        #[cfg(test)]
        HANDLE_VISITS.with(|c| c.set(c.get().saturating_add(1)));
        #[cfg(feature = "testing")]
        crate::testing::phase::mark("scroll_handle");
        changed |= handle.after_layout(scroll_plan(frame, rank));
        batch.0.pop();
        #[cfg(feature = "testing")]
        crate::testing::phase::mark("hook_scroll");
    }
    changed
}

/// `scene` with `over` painted over it, as one scene (the overlays paint
/// under the root state, so one over the other is their chunks in order).
fn merge(scene: Option<Scene>, over: Option<&Scene>) -> Option<Scene> {
    match (scene, over) {
        (Some(mut s), Some(o)) => {
            s.chunks.extend(o.chunks.iter().cloned());
            Some(s)
        }
        (s, o) => s.or_else(|| o.cloned()),
    }
}

/// Watches a live window: [`RunOptions::on_frame`] is called on the UI thread with the report of each frame it
/// draws. It gets the report only, no way into the engine, and must return at once: hand the numbers to a thread of
/// your own. One that panics is not called again.
#[derive(Clone)]
pub struct FrameObserver(Arc<dyn Fn(&FrameReport) + Send + Sync>);

impl FrameObserver {
    /// Watch with `observe`.
    #[must_use]
    pub fn new(observe: impl Fn(&FrameReport) + Send + Sync + 'static) -> Self {
        Self(Arc::new(observe))
    }

    /// Tell it of `report`, as the window does; `false` when it panicked. One observer calls another through this.
    pub fn tell(&self, report: &FrameReport) -> bool {
        std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| (self.0)(report))).is_ok()
    }
}

/// A panic inside it is caught where it is called, so [`RunOptions`] stays unwind safe.
impl std::panic::UnwindSafe for FrameObserver {}
impl std::panic::RefUnwindSafe for FrameObserver {}

impl fmt::Debug for FrameObserver {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("FrameObserver")
    }
}

/// Equal when they are clones of one observer.
impl PartialEq for FrameObserver {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

impl Eq for FrameObserver {}

type Exit = Box<dyn FnOnce() + Send>;

/// Told once that the process is about to end: [`RunOptions::on_exit`].
#[derive(Clone)]
pub struct ExitObserver(Arc<std::sync::Mutex<Option<Exit>>>);

impl ExitObserver {
    /// Run `observe` as the process ends.
    #[must_use]
    pub fn new(observe: impl FnOnce() + Send + 'static) -> Self {
        Self(Arc::new(std::sync::Mutex::new(Some(Box::new(observe)))))
    }

    /// Tell it, as the window does: the first call on it or a clone runs it, a later one does nothing. `false` when
    /// it panicked. One observer calls another through this.
    pub fn tell(&self) -> bool {
        let observe = self.0.lock().unwrap_or_else(std::sync::PoisonError::into_inner).take();
        let Some(observe) = observe else { return true };
        crate::engine::attempt(observe)
            .map_err(crate::engine::Failed::dismiss)
            .is_ok()
    }
}

/// A panic inside it is caught where it is called, so [`RunOptions`] stays unwind safe.
impl std::panic::UnwindSafe for ExitObserver {}
impl std::panic::RefUnwindSafe for ExitObserver {}

impl fmt::Debug for ExitObserver {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("ExitObserver")
    }
}

/// Equal when they are clones of one observer.
impl PartialEq for ExitObserver {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

impl Eq for ExitObserver {}

/// How the app runs in its window.
#[derive(Clone, Debug, Default, PartialEq)]
#[non_exhaustive]
pub struct RunOptions {
    /// Debug tools used while this window runs.
    pub debug: DebugTools,
    /// `prefers-reduced-motion: reduce`: transitions and animations take no
    /// time and loops stand still ([`Motion::set_reduced`]).
    pub reduced_motion: bool,
    /// Local field recording, with user content redacted by default.
    pub field: Option<crate::field::FieldConfig>,
    /// Told of each frame a window draws ([`FrameObserver`]).
    pub on_frame: Option<FrameObserver>,
    /// Told of what the user does ([`crate::observe::InputObserver`]).
    pub on_input: Option<crate::observe::InputObserver>,
    /// Told once, on the platform thread, that the process ends without giving control back to the app: the user quit
    /// on macOS (⌘Q, the app menu's Quit) or the system ends the app on iOS, where [`run_until_closed`] does not
    /// return and no destructor on its caller's stack runs; or [`run`] is about to end the process. Not told when
    /// [`run_until_closed`] returns (the app has control again), by [`offscreen`] or by a replay (`GUI_REPLAY`).
    ///
    /// On a quit the app is dropped first, on its UI thread, for at most 1 s; with a field session ([`Self::field`],
    /// which telemetry turns on) for 45 ms, 80 ms with the recorder. Quitting waits for the observer: keep it short.
    /// A quit that comes just as the window closes may end the process without telling it.
    ///
    /// Telemetry saves what it holds here: one set after `Telemetry::attach` replaces telemetry's, one set before is
    /// called by it.
    pub on_exit: Option<ExitObserver>,
    /// Where the UI thread's frame records go (ADR-0051 §4): the UI side
    /// of a [`crate::profile::pool`], attached as the window starts.
    pub profile: Option<crate::profile::Sink>,
    /// What each frame is cleared to where the app's root does not paint an
    /// opaque background; white when unset. A transparent colour leaves those
    /// pixels transparent, for an offscreen app shown in a layered window.
    pub background: Option<Color>,
    /// The app's own handle on this window's devtools
    /// ([`crate::devtools::Local`]), connected as the window starts; the
    /// socket ([`DebugTools::attach`]) is not needed for it.
    pub devtools: Option<crate::devtools::Local>,
}

impl RunOptions {
    /// Set [`devtools`](Self::devtools).
    #[must_use]
    pub fn devtools(mut self, local: crate::devtools::Local) -> Self {
        self.devtools = Some(local);
        self
    }

    gui_api!(
        /// Set [`on_input`](Self::on_input).
        on_input: Option<crate::observe::InputObserver> => [],
        /// Set [`on_frame`](Self::on_frame).
        on_frame: Option<FrameObserver> => [],
        /// Set [`on_exit`](Self::on_exit).
        on_exit: Option<ExitObserver> => [],
        /// Set [`debug`](Self::debug).
        debug: DebugTools => [const],
        /// Set [`reduced_motion`](Self::reduced_motion).
        reduced_motion: bool => [const],
        /// Set [`field`](Self::field).
        field: Option<crate::field::FieldConfig> => [],
        /// Set [`profile`](Self::profile).
        profile: Option<crate::profile::Sink> => [],
        /// Set [`background`](Self::background).
        background: Option<Color> => [],
    );
}

/// The live window: a pipeline plus the debug switches.
struct Live {
    pipeline: Pipeline,
    log: bool,
    hud: bool,
    history: History,
    /// The devtools listening on a socket, when attached.
    attached: Option<Attached>,
    /// The window's decorations, which the root lays out when the window draws them.
    chrome: reactive::Signal<Chrome>,
    /// What they asked of the platform.
    actions: Actions,
    /// The last frame's report, written over by the next.
    report: FrameReport,
    /// Told of each frame drawn, until it panics.
    on_frame: Option<FrameObserver>,
    /// The app's input observer.
    watch: crate::observe::Watch,
}

/// How many frames the HUD's percentile looks back over.
const HISTORY: usize = 120;

/// What the HUD shows across frames: the last frames' times, the last
/// update's cause, and the CPU share.
struct History {
    frames: VecDeque<(Instant, Duration)>,
    /// The last frame that had a cause: its number, causes and signals written.
    update: Option<(u64, String, usize)>,
    cpu: crate::process::CpuMeter,
    /// When the HUD was last painted.
    painted: Instant,
}

impl Default for History {
    fn default() -> Self {
        Self {
            frames: VecDeque::new(),
            update: None,
            cpu: crate::process::CpuMeter::default(),
            painted: Instant::now(),
        }
    }
}

/// How often the HUD paints while nothing else draws a frame.
const HUD_REFRESH: Duration = Duration::from_secs(1);

impl History {
    fn push(&mut self, report: &FrameReport) {
        if self.frames.len() == HISTORY {
            self.frames.pop_front();
        }
        self.frames.push_back((Instant::now(), report.timings.total()));
        if !report.causes.is_empty() {
            self.update = Some((
                report.number,
                short_causes(&report.causes),
                report.reactive.writes.len(),
            ));
        }
    }

    /// The logged frames' times, oldest first: the HUD's graph.
    fn times(&self) -> Vec<Duration> {
        self.frames.iter().map(|&(_, took)| took).collect()
    }

    /// The HUD, read at a glance (the devtools say the rest): how long
    /// frames take; what updated last; CPU and memory; the tree and the graph.
    fn lines(&mut self, report: &FrameReport, components: usize) -> [String; 4] {
        self.painted = Instant::now();
        let t = report.timings;
        let spread = Spread::of(self.frames.iter().map(|&(_, took)| took));
        let second = Duration::from_secs(1);
        let fps = self.frames.iter().filter(|(at, _)| at.elapsed() < second).count();
        let update = match &self.update {
            Some((n, causes, writes)) => format!("update #{n}  {causes}  {writes} writes"),
            None => "update  none yet".to_owned(),
        };
        let usage = crate::process::usage();
        let cpu = self
            .cpu
            .sample()
            .map_or_else(|| "cpu  ?".to_owned(), |p| format!("cpu {p:.0}%"));
        let resident = usage.resident.map_or_else(|| "?".to_owned(), inspect::bytes);
        let heap = heap::now().map_or_else(|| "not counted".to_owned(), |h| inspect::bytes(h.live));
        let f = &report.footprint;
        let g = f.graph;
        [
            format!(
                "F10  frame {}  p95 {}  {fps} fps  b/l/p {}/{}/{}",
                ms(t.total()),
                ms(spread.p95),
                tenths(t.build),
                tenths(t.layout),
                tenths(t.paint)
            ),
            update,
            format!(
                "{cpu}  memory {resident}  heap {heap}  images {}",
                inspect::bytes(u64::try_from(f.raster_bytes()).unwrap_or(u64::MAX))
            ),
            format!(
                "{} nodes  {components} components  {} signals  {} computed  {} effects",
                f.nodes, g.signals, g.computeds, g.effects
            ),
        ]
    }
}

/// Milliseconds to a tenth, unit left out: the HUD's stage times.
fn tenths(d: Duration) -> String {
    format!("{:.1}", d.as_secs_f64() * 1000.0)
}

/// A frame's causes, short enough for the HUD: `click sidebar-menu-button`
/// for `click (38,569) -> 0/0/1 sidebar-menu-button: Div #f5f5f5`.
fn short_causes(causes: &[String]) -> String {
    const MAX: usize = 36;
    let short: Vec<String> = causes
        .iter()
        .map(|c| match c.split_once(" -> ") {
            Some((how, target)) => {
                let verb = how.split_whitespace().next().unwrap_or(how);
                // The target is `PATH DESCRIPTION`: keep the name, or what it is.
                let what = target.split_once(' ').map_or(target, |(_, d)| d);
                let what = what.split_once(':').map_or(what, |(name, _)| name);
                format!("{verb} {what}")
            }
            None => c.clone(),
        })
        .collect();
    let joined = short.join("; ");
    if joined.chars().count() <= MAX {
        return joined;
    }
    joined
        .chars()
        .take(MAX.saturating_sub(1))
        .chain(std::iter::once('…'))
        .collect()
}

impl WindowHandler for Live {
    fn field_report(&self) -> Option<&FrameReport> {
        Some(&self.report)
    }

    fn frame(&mut self, target: &mut dyn Compose, begin: MainFrame, size: (u32, u32), scale: f32) {
        self.frame_with_access(target, begin, size, scale, None);
    }

    fn frame_with_access(
        &mut self,
        target: &mut dyn Compose,
        begin: MainFrame,
        size: (u32, u32),
        scale: f32,
        title: Option<&str>,
    ) -> Option<accesskit::TreeUpdate> {
        let mut drawn = false;
        let update = self
            .pipeline
            .turn(|pipeline| {
                // Live hover follows presentation in the idle turn.
                pipeline.draw_frame(target, begin, size, scale, &mut self.report);
                drawn = true;
                crate::field::stage_frame(&self.report);
                title.map(|title| {
                    let update = pipeline.access_update_in(scale, title);
                    crate::field::stage_access_nodes(update.nodes.len());
                    update
                })
            })
            .flatten();
        let report = &self.report;
        // Outside the turn: the app's observer never runs inside the engine.
        if drawn && self.on_frame.as_ref().is_some_and(|observer| !observer.tell(report)) {
            self.on_frame = None;
        }
        self.history.push(report);
        if self.log && report.changed() {
            eprintln!("{report}\n");
        }
        if let Some(attached) = &mut self.attached {
            let pipeline = &mut self.pipeline;
            attached.drawn(report, &mut |overlay| pipeline.capture(target, overlay));
            attached.comments.drawn(size);
        }
        if self.hud {
            let components = self.pipeline.frame().walk().filter(|n| n.name.is_some()).count();
            let lines = self.history.lines(report, components);
            let times = self.history.times();
            self.pipeline.render_hud(target, &lines, &times);
        } else if self.pipeline.hud.take().is_some() {
            let overlay = self.pipeline.overlays(size, scale);
            self.pipeline.send_glyphs(target);
            target.overlay(overlay);
        }
        update
    }

    fn take_scroll(&mut self, pulled: crate::compositor::Pulled) -> bool {
        self.pipeline.take_pulled(&pulled)
    }

    fn scroll_gesture(&mut self, gesture: crate::observe::ScrollGesture) {
        self.watch.scrolled(self.pipeline.frame(), gesture);
    }

    // Each entry from the platform's loop is a turn of the window
    // (ADR-0015): none reaches the engine's state outside one.
    fn take_gesture(&mut self, gesture: crate::compositor::HandedGesture) {
        self.pipeline.turn(|p| p.take_gesture(gesture));
    }

    fn hand_gesture(&mut self) -> Option<crate::compositor::HandedGesture> {
        self.pipeline.turn(Pipeline::hand_gesture).flatten()
    }

    fn mail(&mut self, at: mailbox::Address) -> bool {
        self.pipeline.mail(at)
    }

    fn mail_ended(&mut self, at: mailbox::Address) -> bool {
        self.pipeline.mail_ended(at)
    }

    fn input(&mut self, input: Input, presented: &Shown) -> bool {
        // While the person at the window comments on it, their input is the
        // comment's (Shift+F12, a window with devtools only).
        if let Some(attached) = &mut self.attached {
            let comments = &mut attached.comments;
            if comments.on() || Comments::toggles(&input) {
                let taken = self
                    .pipeline
                    .turn(|p| {
                        let shown = p.on_screen(presented);
                        comments.input(&input, p.frame(), &shown)
                    })
                    .unwrap_or(Taken::Yes);
                match taken {
                    Taken::No => {}
                    // What it changed is drawn over the frame as the loop idles.
                    Taken::Yes | Taken::Off(None) => return false,
                    Taken::Off(Some(pointer)) => {
                        let out = self.pipeline.input_shown(pointer, presented);
                        return out.redraw || crate::component::take_due();
                    }
                }
            }
            comments.follow(&input);
        }
        if let Input::Key(ev) = &input
            && !ev.repeat
            && ev.is(NamedKey::F12)
        {
            self.pipeline.toggle_overlay();
            return true;
        }
        if let Input::Key(ev) = &input
            && !ev.repeat
            && ev.is(NamedKey::F10)
        {
            self.hud = !self.hud;
            return true;
        }
        let hover = matches!(input, Input::PointerMoved { .. });
        // Before the dispatch: what the input landed on, not what it made of it.
        if self.watch.on() {
            let watch = &mut self.watch;
            let seen = self
                .pipeline
                .turn(|p| {
                    let shown = p.on_screen(presented);
                    watch.read(p.frame(), &shown, &input)
                })
                .unwrap_or_default();
            self.watch.tell_all(seen);
        }
        let out = self.pipeline.input_shown(input, presented);
        if self.log
            && let Some(what) = &out.handled_by
        {
            eprintln!("{what}");
        }
        // The debug overlay's hover redraw (a dev tool) is not told to the
        // profile (TIMER-SPAN-REDRAW r1, NIT kept).
        out.redraw || crate::component::take_due() || (hover && self.pipeline.overlay)
    }

    fn cursor(&self) -> Cursor {
        if self.attached.as_ref().is_some_and(|a| a.comments.on()) {
            return Cursor::Default;
        }
        self.pipeline.cursor()
    }

    fn ime_target(&mut self) -> Option<ImeTarget> {
        if let Some(a) = self.attached.as_ref().filter(|a| a.comments.on()) {
            return a.comments.ime_target();
        }
        self.pipeline.ime_target()
    }

    fn typed(&mut self, number: u64) {
        self.pipeline.typed(number);
    }

    fn typed_into(&mut self) -> Option<TypedInto> {
        self.pipeline.typed_into()
    }

    fn loupe(&mut self) -> Option<crate::interact::Loupe> {
        self.pipeline.loupe()
    }

    fn access_update(&mut self, scale: f32, title: &str) -> accesskit::TreeUpdate {
        self.pipeline.access_update(scale, title)
    }

    fn next_access_delta(&mut self) -> Option<accesskit::TreeUpdate> {
        self.pipeline.next_speech_delta()
    }

    fn access_reset(&mut self) {
        self.pipeline.access_reset();
    }

    fn focused(&mut self) -> bool {
        self.pipeline
            .turn(|pipeline| {
                let changed = pipeline.reload_text_settings();
                crate::field::told(crate::compositor::input_log::Told::Settings(*pipeline.text.settings()));
                changed
            })
            .unwrap_or(true)
    }

    fn double_click_time(&mut self, time: Duration) {
        self.pipeline.input_state.set_double_click_time(time);
    }

    fn resized(&mut self, size: (f32, f32)) {
        self.pipeline.told_size(size);
    }

    fn visible(&mut self, visible: bool) {
        self.pipeline.told_visible(visible);
    }

    fn speech(&mut self, id: u64, heard: crate::speech::Heard) {
        self.pipeline.told_speech(id, heard);
    }

    fn renderer_lost(&mut self) {
        self.pipeline.turn(Pipeline::recommit);
    }

    fn chrome(&mut self, chrome: Chrome) -> bool {
        // One turn of the window: its activity and its decorations, which
        // the root render reads.
        let signal = self.chrome;
        self.pipeline.turn_with(|p, t| {
            p.put_chrome(t, &chrome);
            signal.set(chrome);
        });
        true
    }

    fn window_actions(&mut self) -> Vec<WindowAction> {
        self.actions.with_mut(std::mem::take)
    }

    fn idle(&mut self, target: &mut dyn Compose) -> Wake {
        use crate::compositor::{Seen, input_log};

        // A live app's window: its idle turn pins the instant it records.
        let (_turn, at) = clock::TurnClock::Live.begin();
        let timers_due = clock::timers_due();
        if timers_due {
            crate::field::turn(at);
        }
        // The HUD's CPU and memory move while nothing else does: it paints
        // again once a second (while no motion repaints it). A refresh due
        // is decided before the pipeline runs its timer turn, as every
        // reason to draw is (TIMER-SPAN-REDRAW D1), so that turn's end
        // tells the profile the frame is due.
        let refresh = (self.hud && !self.pipeline.animating).then(|| self.history.painted.checked_add(HUD_REFRESH));
        if refresh.is_some_and(|due| due.is_none_or(|due| due <= at)) {
            self.pipeline.dirty = true;
        }
        let mut wake = self.pipeline.idle();
        // Hover converges on the frame on screen now, and is worked out
        // again at the vblank from which the next frame entered changes
        // what is under the pointer: a timer, not a message, so it holds
        // however late the UI hears of it. Both from one look at the
        // timeline: a frame entering between two would be missed.
        let (now, next) = target.shown_and_next();
        let seen = now.seen();
        let hover = if self.pipeline.hover_changed(&now) && crate::field::hover_ready(seen) {
            if !timers_due {
                crate::field::turn(at);
            }
            let frame = match seen {
                Seen::BeforeFirst => None,
                Seen::Frame(frame) => Some(frame),
            };
            crate::field::record(at, input_log::Line::Observed(input_log::Observation::Hover(frame)));
            self.pipeline.converge(&now)
        } else {
            false
        };
        if hover || crate::component::take_due() {
            wake.redraw = true;
        }
        if let Some(next) = next {
            let next = clock::instant_of(next);
            wake.next_timer = wake.next_timer.into_iter().chain(Some(next)).min();
        }
        if let Some(attached) = &mut self.attached
            && attached.run(&mut crate::devtools::Showing::new(
                &mut self.pipeline,
                &target.presented(),
            ))
        {
            // What a command wrote shows in the frame it waits for.
            self.pipeline.stale |= crate::component::take_due();
            wake.redraw = true;
        }
        // The comment being made: the frame its node was picked on, before
        // the box is drawn over it, then the box.
        if let Some(attached) = &mut self.attached {
            let (pipeline, comments) = (&mut self.pipeline, &mut attached.comments);
            if let Some(node) = comments.wants_shot() {
                comments.shot(pipeline.capture_outlined(target, node));
            }
            if let Some(view) = comments.redraw() {
                let area = pipeline.record_comment(view.as_ref());
                comments.placed(area);
                wake.redraw = true;
            }
        }
        // A `record` samples the frames the compositor presents: the loop
        // wakes to look, and asks for no frame of its own.
        if self.attached.as_ref().is_some_and(crate::devtools::Attached::poll) {
            let at = Instant::now().checked_add(crate::devtools::RECORD_POLL);
            wake.next_timer = wake.next_timer.into_iter().chain(at).min();
        }
        // The HUD's next refresh, if no frame comes before it.
        if !wake.redraw
            && let Some(due) = refresh.flatten()
        {
            wake.next_timer = wake.next_timer.into_iter().chain(Some(due)).min();
        }
        wake
    }
}

impl window::UiHandler for Live {
    fn window(&mut self) -> &mut dyn WindowHandler {
        self
    }

    fn drain_timers(&mut self) -> bool {
        self.pipeline.drain_timers()
    }

    /// `Live` runs only a live window ([`run`], [`offscreen`]), whose loop
    /// passes [`clock::TurnClock::Live`]: its idle turn pins its own instant.
    fn idle(&mut self, target: &mut dyn Compose, _turn_clock: clock::TurnClock) -> Wake {
        WindowHandler::idle(self, target)
    }

    fn inspecting(&self) -> bool {
        self.attached.as_ref().is_some_and(Attached::waits_for_frame)
    }

    fn mail_end_can_run(&self, at: mailbox::Address) -> bool {
        mailbox::end_can_release(at)
    }
}

/// Open a window titled `title` and run the app until it is closed.
///
/// The app runs on its own UI thread (ADR-0015): `setup` runs there first,
/// making what the app holds (its state, what it provides), and returns the
/// app's root render. The main thread runs the platform's window, and a
/// render thread draws.
///
/// F12 toggles the debug overlay and F10 the frame HUD; `options.debug` sets
/// what the debug tools do from the start.
pub fn run<C>(title: &str, setup: impl FnOnce() -> C + Send + 'static, mut options: RunOptions) -> !
where
    C: FnOnce() -> Element + Clone + 'static,
{
    if let Some(log) = std::env::var_os("GUI_REPLAY") {
        crate::field::run_replay(log, setup, options);
    }
    let field = crate::field::FieldConfig::configured(options.field.take());
    let on_exit = options.on_exit.take();
    window::run_field(
        title,
        window::UiStart::App(Box::new(move || live(setup, options))),
        field,
        on_exit,
    )
}

/// [`run`], returning once the window has closed instead of ending the
/// process: the app's UI thread has ended and dropped everything `setup`
/// made, and the render thread has ended. What the caller still owns
/// (a device to return to neutral, a driver handle, a worker to join) is
/// released after this returns, on the caller's thread, which a process
/// exit would skip.
///
/// # Errors
///
/// When the window, its GPU surface or its threads cannot be made, the
/// event loop fails, or the UI or render thread did not end cleanly.
pub fn run_until_closed<C>(
    title: &str,
    setup: impl FnOnce() -> C + Send + 'static,
    mut options: RunOptions,
) -> Result<(), String>
where
    C: FnOnce() -> Element + Clone + 'static,
{
    if let Some(log) = std::env::var_os("GUI_REPLAY") {
        crate::field::run_replay(log, setup, options);
    }
    let field = crate::field::FieldConfig::configured(options.field.take());
    let on_exit = options.on_exit.take();
    window::run_field_until_closed(
        title,
        window::UiStart::App(Box::new(move || live(setup, options))),
        field,
        on_exit,
    )
}

/// [`run_until_closed`] with `hooks` into the native window: opened
/// without activating it, its handle handed to the app, told when typing
/// starts and ends.
///
/// # Errors
///
/// As [`run_until_closed`].
pub fn run_until_closed_with<C>(
    title: &str,
    setup: impl FnOnce() -> C + Send + 'static,
    mut options: RunOptions,
    hooks: window::WindowHooks,
) -> Result<(), String>
where
    C: FnOnce() -> Element + Clone + 'static,
{
    if let Some(log) = std::env::var_os("GUI_REPLAY") {
        crate::field::run_replay(log, setup, options);
    }
    let field = crate::field::FieldConfig::configured(options.field.take());
    let on_exit = options.on_exit.take();
    window::run_field_until_closed_with(
        title,
        window::UiStart::App(Box::new(move || live(setup, options))),
        field,
        on_exit,
        hooks,
    )
}

/// The app as [`run`] runs it, on its UI and render threads with no window
/// (ADR-0015): the render thread draws `size` physical pixels at `scale`
/// every `interval`, and the caller is the platform thread, sending input
/// and reading what was drawn when. What the threading goals are measured on.
///
/// # Errors
///
/// When there is no GPU or a thread cannot start.
pub fn offscreen<C>(
    setup: impl FnOnce() -> C + Send + 'static,
    mut options: RunOptions,
    size: (u32, u32),
    scale: f32,
    interval: Duration,
) -> Result<window::Offscreen, String>
where
    C: FnOnce() -> Element + Clone + 'static,
{
    let field = crate::field::FieldConfig::configured(options.field.take());
    window::Offscreen::start_field(
        window::UiStart::App(Box::new(move || live(setup, options))),
        size,
        scale,
        interval,
        field,
    )
}

/// The window's handler, made on the UI thread: `setup` runs there first.
fn live<C>(setup: impl FnOnce() -> C, options: RunOptions) -> Box<Live>
where
    C: FnOnce() -> Element + Clone + 'static,
{
    let debug = options.debug;
    let attaching = debug.attach || std::env::var_os("GUI_DEVTOOLS").is_some();
    // The window's own decorations, around the app when it draws them.
    let chrome = reactive::Signal::new(Chrome::default());
    let actions = Actions::default();
    let decorations = std::rc::Rc::clone(&actions);
    // The window first, then the app's setup, in the window's first turn
    // (ADR-0015): what the setup reads (the window's size) and schedules
    // (an effect, a timer) is the window's, and a panic of it is the
    // turn's. Reduced motion before it, so what it builds reads it.
    let reduced = options.reduced_motion;
    // Frame records go to the pool from the first frame (ADR-0051 §4).
    if let Some(sink) = options.profile {
        sink.attach();
    }
    // The devtools' reports name the signals each frame wrote and read.
    let mut pipeline = {
        let at = Instant::now();
        let _turn = clock::Turn::at(at);
        crate::field::turn(at);
        Pipeline::made(debug.log || attaching, |t| {
            crate::environment::put_reduced_motion(t, reduced);
            decoration::decorate(chrome, decorations, setup())
        })
    };
    // The devtools' mailbox is the window's, made in its turn: it ends as
    // the window closes.
    let mut attached = attaching.then(|| pipeline.turn(|_| attach()).flatten()).flatten();
    if let Some(local) = &options.devtools {
        let attached = attached.get_or_insert_with(Attached::default);
        attached.comments.tell(local.clone());
        let inbox = std::rc::Rc::clone(&attached.inbox);
        let to_ui = pipeline
            .turn(|_| crate::mailbox::mailbox(move |req: crate::devtools::Request| inbox.borrow_mut().push_back(req)));
        if let Some(to_ui) = to_ui {
            local.connect(to_ui);
        }
    }
    if debug.overlay {
        pipeline.toggle_overlay();
    }
    pipeline.motion().set_reduced(options.reduced_motion);
    if let Some(c) = options.background {
        pipeline.background = c;
    }
    Box::new(Live {
        pipeline,
        log: debug.log,
        hud: debug.hud,
        history: History::default(),
        attached,
        chrome,
        actions,
        report: FrameReport::default(),
        on_frame: options.on_frame,
        watch: crate::observe::Watch::new(options.on_input),
    })
}

#[cfg(any(test, feature = "testing"))]
pub(crate) fn measure_live_frames(frames: usize) -> Option<crate::heap::ThreadHeap> {
    let window = || live(|| || crate::div().into_element(), RunOptions::default());
    let mut measured = window();
    let check = measured.pipeline.cold_check;
    measured.pipeline.cold_check = false;
    #[cfg(debug_assertions)]
    measured.pipeline.tree.referee_follows(false);
    let live_heap = window::measure_live_frames(measured.as_mut(), frames);
    drop(measured);
    // Opening a cold fork snapshots every registered clock cell. The field
    // recorder registers WALL_FROM, so run the checked workload separately.
    if check {
        window::measure_live_frames(window().as_mut(), frames);
    }
    live_heap
}

/// Listen for devtools commands; `None` (and a line on stderr) when the
/// socket cannot be made.
fn attach() -> Option<Attached> {
    let attached = Attached::default();
    let inbox = std::rc::Rc::clone(&attached.inbox);
    let to_ui = crate::mailbox::mailbox(move |req: crate::devtools::Request| inbox.borrow_mut().push_back(req));
    let path = crate::devtools::socket_path();
    match crate::devtools::listen(&path, to_ui) {
        Ok(()) => {
            eprintln!("devtools: listening on {}", path.display());
            Some(attached)
        }
        Err(e) => {
            eprintln!("devtools: cannot listen on {}: {e}", path.display());
            None
        }
    }
}

// ── Scenario ─────────────────────────────────────────────────────────────────

/// Why a scenario step failed.
#[derive(Debug)]
pub enum ScenarioError {
    /// An input or output operation failed during the scenario.
    Io(std::io::Error),
    /// The scenario could not read or write PNG data.
    Png(String),
    /// The pixmap could not be made at this size.
    Size(u32, u32),
    /// No GPU adapter or device to paint on.
    Gpu(String),
    /// Nothing in the last frame shows this exact text.
    TextNotFound(String),
    /// The click reached no handler.
    Unhandled(String),
}

impl fmt::Display for ScenarioError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Gpu(e) => write!(f, "no GPU to paint on: {e}"),
            Self::Io(e) => write!(f, "writing the trace: {e}"),
            Self::Png(e) => write!(f, "encoding a frame: {e}"),
            Self::Size(w, h) => write!(f, "cannot paint a {w}x{h} frame"),
            Self::TextNotFound(t) => write!(f, "no text {t:?} on screen"),
            Self::Unhandled(d) => write!(f, "{d}"),
        }
    }
}

impl std::error::Error for ScenarioError {}

impl From<std::io::Error> for ScenarioError {
    fn from(e: std::io::Error) -> Self {
        Self::Io(e)
    }
}

/// Drives a component without a window and records each frame to a directory:
/// `NN-name.png` (the frame), `NN-name.overlay.png` (with the debug overlay),
/// `NN-name.txt` (the frame report and the layout tree), and `trace.txt`
/// (every report in order); one made by [`Scenario::measuring`] writes
/// nothing. Either keeps the report of every frame it draws ([`Scenario::take_reports`]). The scenario drives the clock from 0 s, so runs
/// are repeatable: time passes, and timers run, only when the script says so
/// ([`Scenario::at`], [`Scenario::wait`]). Each frame shows the state an
/// input leads to, every transition and finite animation already at its end,
/// while [`Scenario::play_motion`] lets them take their time.
pub struct Scenario {
    pipeline: Pipeline,
    /// Where frames are written; `None` measures only.
    dir: Option<PathBuf>,
    /// The window's size in physical pixels.
    size: (u32, u32),
    /// What a scenario that reads no frames back shows: nothing.
    blank: Pixels,
    scale: f32,
    step: u32,
    trace: String,
    reports: Vec<FrameReport>,
    /// The last frame's report, written over by the next.
    report: FrameReport,
    /// The compositor and the GPU, on this thread (ADR-0015): each commit is
    /// applied and drawn as it is made, at its own time, so runs repeat.
    headless: Headless,
    /// Replaying a log: mail is delivered where it took it, not by frames.
    logged_mail: bool,
    field: Option<ReplayWindow>,
    /// The script this scenario drives the clock with: last, so it goes
    /// after what the scenario held, and a thread that ran live runs live
    /// again ([`clock::ScriptHold`]).
    script: Option<clock::ScriptHold>,
}

/// Input the render thread handed on and the UI has not handled yet
/// ([`Scenario::queue`]): with what the compositor scrolled that rides
/// with it, and what was on screen as it came.
#[derive(Debug)]
pub struct Queued {
    pub(crate) input: Input,
    pulled: crate::compositor::Pulled,
    shown: Shown,
}

struct ReplayWindow {
    chrome: reactive::Signal<Chrome>,
    access: bool,
}

#[cfg(debug_assertions)]
struct StyleTrial {
    style: Option<crate::layout::TrialStyle>,
    output: Option<(crate::scene::Scene, crate::text::Glyphs, String)>,
}

impl Scenario {
    /// A scenario rendering `component` in a `width`×`height` logical window
    /// at `scale` into `dir`.
    pub fn new<E: IntoElement>(
        component: impl FnOnce() -> E + Clone + 'static,
        dir: &Path,
        width: u32,
        height: u32,
        scale: f32,
    ) -> Result<Self, ScenarioError> {
        std::fs::create_dir_all(dir)?;
        Self::create(component, Some(dir.to_path_buf()), width, height, scale)
    }

    /// A scenario as [`Self::new`] makes, that writes no files: its frames
    /// are only measured.
    pub fn measuring<E: IntoElement>(
        component: impl FnOnce() -> E + Clone + 'static,
        width: u32,
        height: u32,
        scale: f32,
    ) -> Result<Self, ScenarioError> {
        Self::create(component, None, width, height, scale)
    }

    fn create<E: IntoElement>(
        component: impl FnOnce() -> E + Clone + 'static,
        dir: Option<PathBuf>,
        width: u32,
        height: u32,
        scale: f32,
    ) -> Result<Self, ScenarioError> {
        let (pw, ph) = (
            crate::text::physical(u32_to_f32(width), scale),
            crate::text::physical(u32_to_f32(height), scale),
        );
        let blank = Pixels::new(pw, ph).ok_or(ScenarioError::Size(pw, ph))?;
        let mut pipeline = Pipeline::new(component, true);
        pipeline.motion.set_instant(true);
        let script = clock::script_held(Duration::ZERO);
        let mut scenario = Self::from_pipeline(pipeline, dir, (pw, ph), blank, scale, None)?;
        scenario.script = Some(script);
        Ok(scenario)
    }

    pub(crate) fn field_replay<E: IntoElement, C: FnOnce() -> E + Clone + 'static>(
        setup: impl FnOnce() -> C,
        options: RunOptions,
        size: (u32, u32),
        scale: f32,
    ) -> Result<Self, ScenarioError> {
        let (pw, ph) = size;
        // Replay has no readback. The display dimensions still go to the pipeline.
        let blank = Pixels::new(1, 1).ok_or(ScenarioError::Size(pw, ph))?;
        let chrome = reactive::Signal::new(Chrome::default());
        let mut pipeline = Pipeline::made(options.debug.log, |t| {
            crate::environment::put_reduced_motion(t, options.reduced_motion);
            use crate::field::replay::{WatchPhase, phase};
            phase(WatchPhase::Setup);
            let component = setup();
            phase(WatchPhase::Engine);
            decoration::decorate(chrome, Actions::default(), component)
        });
        pipeline.motion().set_reduced(options.reduced_motion);
        Self::from_pipeline(
            pipeline,
            None,
            size,
            blank,
            scale,
            Some(ReplayWindow { chrome, access: false }),
        )
    }

    fn from_pipeline(
        pipeline: Pipeline,
        dir: Option<PathBuf>,
        (pw, ph): (u32, u32),
        blank: Pixels,
        scale: f32,
        field: Option<ReplayWindow>,
    ) -> Result<Self, ScenarioError> {
        let gpu = GpuRenderer::headless().map_err(|e| ScenarioError::Gpu(e.to_string()))?;
        let read = dir.is_some();
        let headless = Headless::new(gpu, Glyphs::for_os(), read);
        Ok(Self {
            pipeline,
            dir,
            size: (pw, ph),
            blank,
            scale,
            step: 0,
            trace: String::new(),
            reports: Vec::new(),
            report: FrameReport::default(),
            headless,
            logged_mail: false,
            field,
            script: None,
        })
    }

    /// Mail is delivered only where a replayed log took it
    /// (`Self::mail_logged`), from now on: a frame delivers none.
    pub(crate) fn mail_as_logged(&mut self) {
        self.logged_mail = true;
    }

    #[cfg(test)]
    pub(crate) fn mail_as_arrived(&mut self) {
        self.logged_mail = false;
    }

    /// Deliver the value the mailbox at `at` was sent, where the log took
    /// it, waiting up to `wait` for its sender to send it; whether it came.
    pub(crate) fn mail_logged(&mut self, at: mailbox::Address, wait: Duration) -> mailbox::Delivery {
        self.pipeline.mail_waiting(at, wait).0
    }

    pub(crate) fn advance_replay(&mut self, at: Duration, advance: fn(Duration) -> bool) {
        if at >= clock::current_time() {
            self.pipeline.turn(|_| advance(at));
        }
    }

    /// Check every frame from now on against one built cold, panicking where
    /// they differ (ADR-0013: incremental equals cold), as `GUI_COLD_CHECK` does:
    /// its layout, the data chunks it draws and the frames its compositor composes.
    /// A release build has no cold check: this does nothing there.
    pub fn check_cold(&mut self, on: bool) {
        let on = on && cfg!(debug_assertions);
        self.pipeline.cold_check = on;
        #[cfg(debug_assertions)]
        self.pipeline.tree.referee_follows(on);
        self.headless.gpu.check_cold(on);
        self.headless.compositor.check_cold(on);
    }

    /// One check of the frame shown, now, between frames, as a sampled
    /// check takes one (ADR-0034, V5): it panics as the check does. What it
    /// painted is not kept for the next frame to equal.
    #[cfg(all(test, debug_assertions))]
    pub(crate) fn check_now(&mut self) {
        let (size, scale) = (self.size, self.scale);
        self.pipeline.check_cold(size, scale);
        self.pipeline.cold_scene = None;
    }

    /// `Self::check_now`, its closed report given back (ADR-0034, S10).
    #[cfg(all(test, debug_assertions))]
    pub(crate) fn check_report(&mut self) -> crate::engine::CheckReport {
        let (size, scale) = (self.size, self.scale);
        let report = self.pipeline.check_frame(size, scale);
        self.pipeline.cold_scene = None;
        report
    }

    /// `Self::check_report` of a check `cancel` cancels, set from any
    /// thread (as input arriving does, ADR-0028).
    #[cfg(all(test, debug_assertions))]
    pub(crate) fn check_report_cancelled_by(
        &mut self,
        cancel: &crate::engine::CancelFlag,
    ) -> crate::engine::CheckReport {
        crate::engine::cancel_next_check_by(cancel);
        self.check_report()
    }

    /// From now on, transitions and animations take their time on the
    /// scenario's clock, so frames can be taken part way through one.
    pub fn play_motion(&mut self) {
        self.pipeline.motion.set_instant(false);
    }

    /// Back to frames of states: what runs ends now, and what starts after
    /// ends as it starts.
    pub fn still_motion(&mut self) {
        self.pipeline.motion.set_instant(true);
        self.pipeline.act("motion ended", || {});
    }

    /// Set the clock to `seconds` since the scenario began, running the
    /// timers that fall due on the way (an autoplay's advances, a tooltip's
    /// delay) at their own times.
    pub fn at(&mut self, at: impl clock::Moment) {
        let at = at.nanos();
        // While a canvas rasters, the render thread draws on its own at the
        // display's rate: its frames, each with its raster budget, until
        // the time comes or a timer wants the UI.
        while self.headless.raster_pending() {
            let next = clock::shifted(clock::current_nanos(), RASTER_FRAME);
            if next >= at {
                break;
            }
            // One turn: its timers each run in the window that set them.
            let ran = self
                .pipeline
                .turn(|_| clock::advance_to(Duration::from_nanos(next)))
                .unwrap_or_default();
            if ran {
                let seconds = clock::seconds_of(next);
                self.pipeline.act(format!("clock {seconds}s"), || {});
                if self.render().is_err() {
                    break;
                }
            } else {
                self.compositor_frame(next);
            }
        }
        let to = Duration::from_nanos(at);
        let seconds = clock::seconds_of(at);
        self.pipeline.act(format!("clock {seconds}s"), || {
            clock::advance_to(to);
        });
    }

    /// A frame the render thread draws without the UI, at `at`, logged.
    pub(crate) fn compositor_frame(&mut self, at: u64) {
        let t0 = web_time::Instant::now();
        self.headless.draw(at);
        let took = t0.elapsed();
        let report = self.pipeline.compositor_report(&self.headless, took);
        self.reports.push(report);
    }

    #[cfg(test)]
    pub(crate) fn compositor_needs_ui(&self) -> bool {
        self.headless.compositor.scrolled()
    }

    /// Draw compositor frames a display interval apart until no canvas
    /// rasters (at most 20 s of them): what the screen shows once the
    /// tiles are done.
    pub fn finish_raster(&mut self) {
        for _ in 0..REST_RASTER_FRAMES {
            if !self.headless.raster_pending() {
                break;
            }
            let next = clock::shifted(clock::current_nanos(), RASTER_FRAME);
            self.pipeline.turn(|_| clock::advance_to(Duration::from_nanos(next)));
            self.compositor_frame(next);
        }
    }

    /// Let `time` pass, as [`Self::at`] does.
    pub fn wait(&mut self, time: Duration) {
        self.at(clock::frame_nanos().saturating_add(clock::Moment::nanos(time)));
    }

    /// Bring the page to rest, as a still of it in a browser is taken: the
    /// timers pending now that fall due within `limit` run, then every
    /// transition, finite animation and exit plays to its end, while loops
    /// hold their first frame. Nothing is written.
    pub fn rest(&mut self, limit: Duration) -> Result<(), ScenarioError> {
        let end = clock::frame_nanos().saturating_add(clock::Moment::nanos(limit));
        self.pipeline.motion.hold_loops(true);
        self.settle()?;
        if let Some(due) = clock::last_due_by(Duration::from_nanos(end)) {
            self.at(due);
            self.settle()?;
        }
        // Canvas tiles finish as the render thread would draw them.
        self.finish_raster();
        // An animation that ends may set another off (a toast's exit after its stay).
        for _ in 0..REST_STEPS {
            match self.pipeline.motion.settles_at() {
                Some(t) if t <= end => {
                    // Just past the end, so the last frame is the rest pose.
                    self.at(t.saturating_add(1_000_000));
                    self.settle()?;
                }
                _ => break,
            }
        }
        Ok(())
    }

    fn render(&mut self) -> Result<FrameReport, ScenarioError> {
        self.render_granted(|_| {})
    }

    /// A frame whose main frame is granted, then `between` runs (wheels
    /// the render thread takes while the UI builds), then the UI answers.
    fn render_granted(&mut self, between: impl FnOnce(&mut Self)) -> Result<FrameReport, ScenarioError> {
        self.render_inline(clock::current_nanos(), between)
    }

    fn render_inline(
        &mut self,
        present_at: u64,
        between: impl FnOnce(&mut Self),
    ) -> Result<FrameReport, ScenarioError> {
        let report = self.render_for(present_at, between)?;
        // Synthetic field schedules have no presentation observations.
        if self.field.is_some() {
            self.pipeline.converge(&self.headless.shown());
        }
        Ok(report)
    }

    /// A frame granted for `present_at` (nanoseconds on the frame clock),
    /// `between` run before the UI answers it.
    fn render_for(&mut self, present_at: u64, between: impl FnOnce(&mut Self)) -> Result<FrameReport, ScenarioError> {
        // What other threads sent before this frame is in it, delivered in
        // one turn, as the platform's is; a replay delivers it where the
        // log took it instead.
        #[cfg(feature = "testing")]
        crate::testing::phase::mark("mail");
        if !self.logged_mail {
            self.pipeline.turn(|_| {
                let delivered = mailbox::deliver();
                #[cfg(all(debug_assertions, any(test, feature = "testing")))]
                if delivered {
                    crate::testing::ui_written();
                }
                delivered
            });
        }
        if self.field.as_ref().is_some_and(|w| w.access) {
            while self.pipeline.next_speech_delta().is_some() {}
        }
        #[cfg(feature = "testing")]
        crate::testing::phase::mark("begin");
        let begin = self.headless.begin(present_at);
        if self.field.is_some() {
            crate::field::begin_frame();
        }
        between(self);
        #[cfg(feature = "testing")]
        crate::testing::phase::mark("pre");
        if let Some(field) = &self.field {
            let (headless, size, scale, report) = (&mut self.headless, self.size, self.scale, &mut self.report);
            let nodes = self
                .pipeline
                .turn(|pipeline| {
                    use crate::field::replay::{WatchPhase, phase};
                    let previous = (report.number == 0).then(|| phase(WatchPhase::Setup));
                    pipeline.draw_frame(headless, begin, size, scale, report);
                    if let Some(previous) = previous {
                        phase(previous);
                    }
                    crate::field::stage_frame(report);
                    if field.access {
                        let nodes = pipeline.access_update_in(scale, "").nodes.len();
                        crate::field::stage_access_nodes(nodes);
                        nodes
                    } else {
                        0
                    }
                })
                .unwrap_or_default();
            crate::field::finish_frame(nodes, Some(report));
        } else {
            self.pipeline
                .draw_with(&mut self.headless, begin, self.size, self.scale, &mut self.report);
            self.reports.push(self.report.clone());
        }
        Ok(self.report.clone())
    }

    /// A frame granted, `between` run before the UI answers it (ADR-0032:
    /// input on both sides of a grant's cut).
    #[cfg(any(test, feature = "testing"))]
    #[doc(hidden)]
    pub fn frame_granted(&mut self, between: impl FnOnce(&mut Self)) -> Result<FrameReport, ScenarioError> {
        self.render_granted(between)
    }

    /// A synthetic frame granted for `present_at` on the frame clock.
    pub(crate) fn frame_for(&mut self, present_at: u64) -> Result<FrameReport, ScenarioError> {
        self.render_inline(present_at, |_| {})
    }

    pub(crate) fn frame_for_input(
        &mut self,
        present_at: u64,
        input: impl FnOnce(&mut Self),
    ) -> Result<FrameReport, ScenarioError> {
        self.render_for(present_at, input)
    }

    /// A frame whose commit the render thread drops (a delta after a panic,
    /// ADR-0032 I4), the UI told to send the whole scene next.
    #[cfg(test)]
    pub(crate) fn frame_aborted(&mut self) -> Result<FrameReport, ScenarioError> {
        self.headless.abort_next = true;
        let report = self.render();
        self.pipeline.recommit();
        report
    }

    /// Render a frame and write its files under `name`.
    pub fn frame(&mut self, name: &str) -> Result<FrameReport, ScenarioError> {
        self.step = self.step.saturating_add(1);
        let report = self.render()?;
        let Some(dir) = self.dir.clone() else {
            return Ok(report);
        };
        let stem = format!("{:02}-{}", self.step, slug(name));
        save(self.pixmap(), &dir.join(format!("{stem}.png")))?;
        let overlay = self.shot(true)?;
        save(&overlay, &dir.join(format!("{stem}.overlay.png")))?;
        let tree = inspect::dump(&self.pipeline.frame().snapshot());
        std::fs::write(
            dir.join(format!("{stem}.txt")),
            format!("{report}\n\nlayout tree\n{tree}"),
        )?;
        self.trace.push_str(&format!("── {stem}\n{report}\n\n"));
        std::fs::write(dir.join("trace.txt"), &self.trace)?;
        Ok(report)
    }

    #[cfg(test)]
    pub(crate) fn left_over(&self) -> &[(LeftOver, Site)] {
        &self.pipeline.left_over
    }

    #[cfg(test)]
    pub(crate) fn over_alignment_rebuilds(&self) -> u8 {
        self.pipeline.tree.over_alignment_rebuilds
    }

    #[cfg(test)]
    pub(crate) fn over_alignment_round_fault(&self) -> Option<crate::geometry::NodeId> {
        self.pipeline.tree.over_alignment_round_fault
    }

    #[cfg(test)]
    pub(crate) fn set_over_fault(&mut self, fault: Option<crate::layout::OverFault>) {
        if self.pipeline.tree.faults.over != fault {
            self.pipeline.tree.faults.over = fault;
            self.pipeline.tree.invalidate_all();
        }
    }

    pub(crate) fn observe_damage(&mut self, enabled: bool) {
        self.headless.gpu.observed_damage = enabled.then(Vec::new);
    }

    pub(crate) fn observed_damage(&self) -> &[[i32; 4]] {
        self.headless.gpu.observed_damage.as_deref().unwrap_or_default()
    }

    pub(crate) fn style_trial(
        &mut self,
        style: Option<crate::layout::TrialStyle>,
    ) -> Result<(crate::scene::Scene, crate::text::Glyphs, String), String> {
        #[cfg(debug_assertions)]
        {
            let mut trial = StyleTrial { style, output: None };
            let report = self
                .pipeline
                .rebuild_for_check(self.size, self.scale, None, Some(&mut trial));
            trial.output.ok_or_else(|| format!("trial unavailable: {report:?}"))
        }
        #[cfg(not(debug_assertions))]
        {
            drop(style);
            Err("style trials require a debug build".into())
        }
    }

    pub(crate) fn verify_layout(&mut self) -> Result<String, String> {
        #[cfg(debug_assertions)]
        {
            match self.pipeline.check_frame(self.size, self.scale) {
                crate::engine::CheckReport::Ok => Ok("cold frame matched live layout".into()),
                other => Err(format!("cold frame unverified: {other:?}")),
            }
        }
        #[cfg(not(debug_assertions))]
        Err("cold layout checks require a debug build".into())
    }

    pub(crate) fn projected(&self) -> &crate::scene::Scene {
        self.headless.compositor.projected_scene()
    }

    pub(crate) fn retained_pixels(&self) -> Option<Pixels> {
        self.headless.gpu.read_canvas()
    }

    pub(crate) fn replay_glyphs(&mut self) -> crate::text::Glyphs {
        self.headless.compositor.glyphs().for_replay()
    }

    /// The last composed canvas, without an overlay or CPU readback.
    /// Consume before advancing the scenario. The renderer reuses this
    /// texture. Returns None before drawing or for an oversized canvas.
    #[must_use]
    pub fn canvas_texture(&self) -> Option<&wgpu::Texture> {
        self.headless.gpu.canvas_texture()
    }

    /// The last frame read back from the GPU, the overlay over it when `overlay`.
    pub fn shot(&mut self, overlay: bool) -> Result<Pixels, ScenarioError> {
        self.pipeline
            .capture(&mut self.headless, overlay)
            .ok_or_else(|| ScenarioError::Gpu("the frame could not be read back".to_owned()))
    }

    /// Deadline of the most recently laid out finite motion, on the scenario clock.
    #[cfg(any(test, feature = "testing"))]
    #[must_use]
    pub fn motion_deadline(&self) -> Option<u64> {
        self.pipeline.motion.settles_at()
    }

    /// Advance one scripted display tick and compare the retained screen with
    /// the UI paint. Between UI wakes also sample the previous commit at this
    /// tick, before the new UI commit can repair a stale compositor frame.
    #[cfg(all(debug_assertions, any(test, feature = "testing")))]
    pub fn check_motion_tick(&mut self, check: &mut crate::testing::MotionCheck, at: u64) -> Result<(), String> {
        use crate::scene::Renderer;
        let epoch = self.pipeline.paint_epoch;
        let last_at = self.pipeline.painted_at;
        let caret_changed =
            self.pipeline.painter.visible_caret_at(last_at) != self.pipeline.painter.visible_caret_at(at);
        let pending = crate::testing::ui_epoch() != epoch;
        let nodes: Vec<_> = self.last().walk().map(|n| n.id).collect();
        let ui_samples: Vec<_> = self
            .last()
            .entries()
            .filter(|(_, n)| self.pipeline.motion.ui_sampled(n.id, last_at))
            .map(|(i, n)| (i, n.clone()))
            .collect();
        let paint_changed = ui_samples
            .iter()
            .any(|(_, n)| self.pipeline.motion.paint_changes(n.id, last_at, at));
        // Sample paint/layout runs against the previous UI inputs before
        // advancing timers. The fork uses only the declared interpolation.
        let ui_declaration = if !ui_samples.is_empty()
            || caret_changed
            || (pending && !self.headless.compositor.committed().compositing.moving.is_empty())
        {
            let saved = self.pipeline.cold_scene.take();
            let report = self.pipeline.check_frame_at(self.size, self.scale, Some(at));
            let pose = std::mem::replace(&mut self.pipeline.cold_scene, saved);
            match report {
                crate::engine::CheckReport::Ok => pose,
                crate::engine::CheckReport::Skipped(_) | crate::engine::CheckReport::Cancelled => None,
                other => return Err(format!("motion declaration fork: {other:?}")),
            }
        } else {
            None
        };
        let base = self.headless.compositor.committed();
        let viewport_kept = base.size == self.size && base.scale == self.scale;
        let mut declaration =
            (!base.compositing.moving.is_empty()).then(|| crate::compositor::declared_scene(base, at));
        self.compositor_frame(at);
        let projected = self.headless.gpu.read_canvas().ok_or("missing compositor canvas")?;
        let expected = declaration
            .as_ref()
            .map(|scene| {
                self.headless
                    .gpu
                    .capture(scene, None, self.headless.compositor.glyphs())
                    .ok_or("declared pose capture")
            })
            .transpose()?;
        if let Some(pose) = &expected {
            check.compare(at, "declared-projection", &projected, pose)?;
        }
        if let Some(scene) = &declaration
            && !check.properties(scene, self.headless.compositor.projected_scene())
        {
            return Err(check.failure(at, "declared-properties", &projected, expected.as_ref()));
        }
        if let Some(scene) = declaration.as_mut() {
            crate::testing::check_backdrops(
                scene,
                |s| self.headless.gpu.capture(s, None, self.headless.compositor.glyphs()),
                |blend| check.compare(at, "backdrop-pop", &projected, blend),
            )?;
        }
        self.at(at);
        self.pipeline.motion_capture = Some(Err("no UI paint".to_owned()));
        let settled = self.settle();
        let cold = self.pipeline.motion_capture.take();
        settled.map_err(|e| e.to_string())?;
        let shown = self.headless.gpu.read_canvas().ok_or("missing UI canvas")?;
        let scene = crate::compositor::resolve_layout_scene(self.pipeline.painter.scene());
        let ui = self
            .headless
            .gpu
            .capture(&scene, None, self.headless.compositor.glyphs())
            .ok_or("UI capture")?;
        let resting = self.pipeline.motion.settles_at().is_none()
            && scene.compositing.moving.is_empty()
            && !self.pipeline.animating;
        let structure_kept = nodes.iter().copied().eq(self.last().walk().map(|n| n.id));
        let ui_pose_changed = paint_changed || ui_samples.iter().any(|(i, old)| self.last().node(*i) != Some(old));
        let same =
            viewport_kept && structure_kept && epoch == self.pipeline.paint_epoch && !ui_pose_changed && !caret_changed;
        if same {
            check.compare(at, "previous-commit-ui", &projected, &shown)?;
        }
        let cold = cold
            .ok_or("missing frame request")?
            .map_err(|e| format!("{}: {e}", check.failure(at, "cold-rebuild", &shown, None)))?;
        let cold = cold
            .as_ref()
            .map(|s| {
                self.headless
                    .gpu
                    .capture(
                        &crate::compositor::resolve_layout_scene(s),
                        None,
                        self.headless.compositor.glyphs(),
                    )
                    .ok_or("cold capture")
            })
            .transpose()?;
        let ui_expected = ui_declaration
            .as_ref()
            .map(|s| {
                self.headless
                    .gpu
                    .capture(s, None, self.headless.compositor.glyphs())
                    .ok_or("declared UI pose")
            })
            .transpose()?;
        // A pending write at this very commit time can retarget the UI's
        // runs. There has been no elapsed time to sample the old runs
        // against this new state. Its paint anchors the next interval.
        let pose = if viewport_kept && structure_kept && !(at == last_at && pending) {
            ui_expected
                .as_ref()
                .or_else(|| expected.as_ref().filter(|_| !pending && !ui_pose_changed))
        } else {
            None
        };
        check.frame(at, &shown, &ui, cold.as_ref().filter(|_| resting), pose).map_err(|why| {
            format!("{why} (prior input pending {pending}, same UI state {same}, structure retained {structure_kept}, paint track advanced {paint_changed}, UI pose changed {ui_pose_changed}, compositor tracks {}, UI tracks {})", declaration.as_ref().map_or(0, |s| s.compositing.moving.len()), ui_samples.len())
        })
    }

    /// The render thread's side, run headless: frames composed at its own
    /// times without the UI, as a window's are between main frames.
    pub fn compositor(&mut self) -> &mut crate::compositor::Compositor {
        &mut self.headless.compositor
    }

    /// The scene last committed by the UI, and the compositor under it (tests).
    pub(crate) fn parts(&mut self) -> (&Scene, &mut Headless) {
        (self.pipeline.painter.scene(), &mut self.headless)
    }

    /// The pipeline under the scenario, for the devtools.
    pub(crate) fn pipeline(&self) -> &Pipeline {
        &self.pipeline
    }

    /// The pipeline under the scenario, for the devtools.
    pub(crate) fn pipeline_mut(&mut self) -> &mut Pipeline {
        &mut self.pipeline
    }

    /// Make the window `width`×`height` logical pixels; the next frame lays
    /// out at that size.
    pub fn resize(&mut self, width: u32, height: u32) -> Result<(), ScenarioError> {
        let (pw, ph) = (
            crate::text::physical(u32_to_f32(width), self.scale),
            crate::text::physical(u32_to_f32(height), self.scale),
        );
        self.blank = Pixels::new(pw, ph).ok_or(ScenarioError::Size(pw, ph))?;
        self.size = (pw, ph);
        // The window's code sees the new size as a live window's does (`environment::window_size`).
        let window = Rc::clone(&self.pipeline.focus);
        let logical = (u32_to_f32(width), u32_to_f32(height));
        crate::engine::turn(&window, |t| crate::environment::put_window_size(t, logical));
        Ok(())
    }

    /// What the system draws over the window, in logical pixels from each
    /// edge, as a phone's status bar, notch and home indicator, and the
    /// on-screen keyboard's height: the window's code sees them as a live
    /// window's (`environment::safe_area`, `environment::keyboard_inset`),
    /// the bottom inset less the keyboard. Resize the window to what the
    /// keyboard leaves of it as well: a live window is laid out above it.
    pub fn insets(&mut self, edges: Option<crate::Edges<f32>>, keyboard: f32) {
        let window = Rc::clone(&self.pipeline.focus);
        let edges = edges.map(|e| crate::Edges {
            bottom: (e.bottom - keyboard).max(0.0),
            ..e
        });
        self.pipeline.dirty = true;
        crate::engine::turn(&window, |t| {
            crate::environment::put_safe_area(t, edges);
            crate::environment::put_keyboard_inset(t, keyboard);
        });
    }

    /// What the app asked of the system's speech recognizer since the last
    /// call, oldest first ([`crate::speech`]): a scenario has no recognizer
    /// and opens no microphone, so the test answers with [`Self::speech`].
    pub fn speech_asks(&mut self) -> Vec<crate::speech::Ask> {
        crate::speech::take_pending()
    }

    /// The speech recognizer says `heard` of the session or check numbered
    /// `id`, as [`Self::speech_asks`] gave it.
    pub fn speech(&mut self, id: u64, heard: crate::speech::Heard) {
        self.pipeline.told_speech(id, heard);
    }

    /// Take what the platform told of its window as the live UI takes it
    /// (`window::ui_loop`, ADR-0033): a replayed log's size and scale (the
    /// next frame lays out at them), focus, visibility and decorations.
    pub(crate) fn told(&mut self, told: &crate::compositor::input_log::Told) -> Result<(), ScenarioError> {
        // What the platform says of this window is its own: one turn of it.
        let window = Rc::clone(&self.pipeline.focus);
        crate::engine::turn(&window, |t| self.take_told(t, told)).unwrap_or(Ok(()))
    }

    /// `Self::told`, inside its turn `t`.
    fn take_told(
        &mut self,
        t: &crate::engine::Turn,
        told: &crate::compositor::input_log::Told,
    ) -> Result<(), ScenarioError> {
        use crate::compositor::input_log::Told;
        match told {
            Told::Resized { size, scale } => {
                let (pw, ph) = *size;
                // A window of no size (minimized, Codex r12 5c) is one as
                // live takes it: its size kept, no pixels to read back.
                if self.field.is_none() && pw > 0 && ph > 0 {
                    self.blank = Pixels::new(pw, ph).ok_or(ScenarioError::Size(pw, ph))?;
                }
                self.size = (pw, ph);
                self.scale = *scale;
                if *scale > 0.0 {
                    let logical = |p: u32| u32_to_f32(p) / *scale;
                    crate::environment::put_window_size(t, (logical(pw), logical(ph)));
                }
            }
            Told::Focused if self.field.is_none() => {
                self.pipeline.reload_text_settings();
            }
            Told::Settings(settings) => self.pipeline.text.apply_settings(*settings),
            Told::DoubleClickTime(time) => self.set_double_click_time(*time),
            Told::Visible(v) => crate::environment::put_window_visible(t, *v),
            Told::Chrome(c) => {
                self.pipeline.put_chrome(t, c);
                if let Some(field) = &self.field {
                    field.chrome.set(c.clone());
                }
            }
            Told::Access(on) => {
                if let Some(field) = &mut self.field {
                    field.access = *on;
                    self.pipeline.access_reset();
                    if *on {
                        self.pipeline.access_update_in(self.scale, "");
                    }
                }
            }
            Told::Lost => self.pipeline.recommit(),
            Told::Speech { id, heard } => crate::speech::told(*id, heard.clone()),
            // A press the platform gave the window server: the UI got
            // nothing then, and a replay sends it nothing now.
            Told::Focused
            | Told::Quit
            | Told::Paste { .. }
            | Told::PasteImage(_)
            | Told::PasteFiles(_)
            | Told::WindowDrag { .. }
            | Told::Typed(_) => {}
        }
        Ok(())
    }

    /// The report of every frame drawn since the last call, in order; the
    /// scenario keeps none after it.
    pub fn take_reports(&mut self) -> Vec<FrameReport> {
        std::mem::take(&mut self.reports)
    }

    /// What the scenario's pipeline holds now.
    #[must_use]
    pub fn footprint(&self) -> Footprint {
        self.pipeline.footprint()
    }

    /// What each part of the scenario's pipeline holds now (the memory
    /// report by owner).
    #[must_use]
    pub fn owners(&self) -> Vec<inspect::Owner> {
        self.pipeline.owners()
    }

    /// Render without writing files (to settle hover after an input).
    pub fn settle(&mut self) -> Result<(), ScenarioError> {
        self.render().map(|_| ())
    }

    /// Run `f` and name it as the cause of the next frame.
    pub fn act(&mut self, cause: impl Into<String>, f: impl FnOnce()) {
        self.pipeline.act(cause, f);
    }

    /// What `f` reads in this window ([`Pipeline::read`]).
    ///
    /// # Panics
    /// When the window was closed.
    #[expect(clippy::expect_used, reason = "a scenario's window is open while the scenario lives")]
    pub fn read<R>(&mut self, f: impl FnOnce() -> R) -> R {
        self.pipeline
            .read(f)
            .expect("gui: a scenario read after its window closed")
    }

    /// The last frame.
    #[must_use]
    pub fn last(&self) -> &Frame {
        self.pipeline.frame()
    }

    /// The cursor the window shows now ([`Pipeline::cursor`]).
    #[must_use]
    pub fn cursor(&self) -> Cursor {
        self.pipeline.cursor()
    }

    /// Where an input method may type now ([`Pipeline::ime_target`]).
    pub fn ime_target(&mut self) -> Option<ImeTarget> {
        self.pipeline.ime_target()
    }

    /// What a phone's keyboard types into, if it changed since the last call
    /// ([`Pipeline::typed_into`]).
    pub fn typed_into(&mut self) -> Option<TypedInto> {
        self.pipeline.ime_target();
        self.pipeline.typed_into()
    }

    /// What the system's magnifier shows now ([`Pipeline::loupe`]).
    pub fn loupe(&mut self) -> Option<crate::interact::Loupe> {
        self.pipeline.loupe()
    }

    /// The layers open, bottom first, by the path of each one's node in
    /// the last frame.
    #[must_use]
    pub fn open_layers(&self) -> Vec<String> {
        let frame = self.pipeline.frame();
        self.pipeline
            .input_state
            .layer_nodes()
            .filter(|&i| frame.node(i).is_some())
            .map(|i| format!("{:?}", frame.path_of(i)))
            .collect()
    }

    /// Scroll on the render thread alone, as the platform's wheel at
    /// `point` would at `at`, and draw the frame a second later, the
    /// scroll's motion done (the UI not asked).
    #[cfg(test)]
    pub(crate) fn compositor_wheel(&mut self, point: (f32, f32), delta: (f32, f32), at: f32) -> bool {
        let scrolled = self.headless.wheel(point, delta, at);
        // The second passes for the UI too: what it draws next shows after.
        let later = clock::nanos_of(at + 1.0).max(clock::current_nanos());
        self.pipeline
            .turn(|_| clock::advance_to(std::time::Duration::from_nanos(later)));
        self.headless.draw(later);
        self.pipeline.converge(&self.headless.shown());
        scrolled
    }

    /// The last frame's pixels, at the scenario's scale.
    #[must_use]
    pub fn pixmap(&self) -> &Pixels {
        self.headless.pixels().unwrap_or(&self.blank)
    }

    /// What the last frame drawn showed: the scroll the compositor did
    /// since the UI's last commit included.
    #[must_use]
    pub fn presented(&self) -> std::sync::Arc<Presented> {
        match self.headless.shown() {
            Shown::Frame(p) => p,
            Shown::BeforeFirst | Shown::Gone(_) => self.headless.compositor.presented(),
        }
    }

    /// What the screen shows: the frame presented last, or nothing yet.
    #[must_use]
    pub fn shown(&self) -> Shown {
        self.headless.shown()
    }

    /// Route `input` as the window does: hit-tested through what is on
    /// screen (a touch, a key, any input a helper below does not send),
    /// after every wheel sent before it ([`Self::queue`] and
    /// [`Self::handle`] at once).
    pub fn send(&mut self, input: Input) -> Outcome {
        let queued = self.queue(input);
        self.handle(queued)
    }

    /// Send `input` as the platform thread does, through the render thread,
    /// which hands it on now with what the compositor scrolled since the
    /// last hand-off (ADR-0033), for the UI to handle later
    /// ([`Self::handle`]): wheels turned meanwhile scroll after it,
    /// whenever the UI gets to it, as a stalled UI's queued input does.
    pub fn queue(&mut self, input: Input) -> Queued {
        Queued {
            input,
            pulled: self.headless.pull(),
            shown: self.headless.shown(),
        }
    }

    /// Handle input handed on before ([`Self::queue`]): what the compositor
    /// scrolled that rides with it is taken in first.
    pub fn handle(&mut self, queued: Queued) -> Outcome {
        self.pipeline.take_pulled(&queued.pulled);
        let mut out = self.pipeline.input_shown(queued.input, &queued.shown);
        out.redraw |= self.pipeline.pulls_moved();
        #[cfg(all(debug_assertions, any(test, feature = "testing")))]
        if out.redraw {
            crate::testing::ui_written();
        }
        out
    }

    /// [`Self::send`], routed in `shown` (the frame a recorded log says it
    /// was routed in) rather than in what shows now.
    pub(crate) fn send_shown(&mut self, input: Input, shown: Shown) -> Outcome {
        let pulled = self.headless.pull();
        self.handle(Queued { input, pulled, shown })
    }

    /// Take in, as the UI does with a drag move it holds, what the
    /// compositor scrolled since the last hand-off: whether it moved.
    pub(crate) fn take_pull(&mut self) -> bool {
        let pulled = self.headless.pull();
        self.pipeline.take_pulled(&pulled);
        self.pipeline.turn(Pipeline::pulls_moved).unwrap_or_default()
    }

    /// Physical pixels per logical pixel.
    #[must_use]
    pub fn scale(&self) -> f32 {
        self.scale
    }

    /// The window gains (`true`) or loses the keyboard focus, as the
    /// platform's focus event says ([`crate::interact::window_active`]).
    pub fn set_window_active(&mut self, active: bool) {
        self.pipeline.set_window_active(active);
    }

    /// Whether the phone was to tick, as a finger's selection changed, since
    /// this was last asked.
    pub fn take_haptic(&mut self) -> bool {
        // A closed window asks for none.
        self.pipeline.read(crate::haptic::take_pending).unwrap_or(false)
    }

    /// What the system was asked to do with selected text since this was last
    /// asked.
    pub fn take_services(&mut self) -> Vec<crate::services::Asked> {
        // A closed window asks for none.
        self.pipeline.read(crate::services::take_pending).unwrap_or_default()
    }

    /// The user set how soon a press follows the last to be a double click,
    /// as the platform tells it; [`crate::gesture::MULTI_CLICK`] until then.
    pub fn set_double_click_time(&mut self, time: Duration) {
        self.pipeline.input_state.set_double_click_time(time);
    }

    /// Move the pointer to `(x, y)`.
    pub fn hover(&mut self, x: f32, y: f32) {
        self.send(Input::PointerMoved { x, y });
    }

    /// Move the pointer out of the window.
    pub fn leave(&mut self) {
        self.send(Input::PointerLeft);
    }

    /// Press and release the primary button at `(x, y)`.
    pub fn click(&mut self, x: f32, y: f32) -> Outcome {
        self.send(Input::PointerMoved { x, y });
        self.send(Input::MouseDown { x, y });
        self.send(Input::MouseUp { x, y })
    }

    /// Click at `(x, y)` while the given modifiers are held.
    pub fn click_with(&mut self, x: f32, y: f32, modifiers: Modifiers) -> Outcome {
        self.with_modifiers(modifiers, |s| s.click(x, y))
    }

    fn with_modifiers<R: Default>(&mut self, modifiers: Modifiers, drive: impl FnOnce(&mut Self) -> R) -> R {
        let previous = self.pipeline.input_state.modifiers();
        self.restoring_modifiers(previous, |s| {
            s.send(Input::Modifiers(modifiers));
            drive(s)
        })
    }

    fn restoring_modifiers<R: Default>(&mut self, previous: Modifiers, drive: impl FnOnce(&mut Self) -> R) -> R {
        // Keep the restore in the turn even when a handler panics.
        crate::engine::in_turn(|_| {
            let out = crate::engine::attempt(|| drive(self)).unwrap_or_else(|failed| {
                failed.report();
                R::default()
            });
            self.send(Input::Modifiers(previous));
            out
        })
        .unwrap_or_default()
    }

    /// Press at `from`, move to `to` and release.
    pub fn drag(&mut self, from: (f32, f32), to: (f32, f32)) {
        self.send(Input::PointerMoved { x: from.0, y: from.1 });
        self.send(Input::MouseDown { x: from.0, y: from.1 });
        self.send(Input::PointerMoved { x: to.0, y: to.1 });
        self.send(Input::MouseUp { x: to.0, y: to.1 });
    }

    /// Press the secondary (right) button at `(x, y)`.
    pub fn secondary_click(&mut self, x: f32, y: f32) -> Outcome {
        self.press_button(x, y, crate::layer::PointerButton::Secondary)
    }

    /// Press `button` (not the primary: see [`Self::click`]) at `(x, y)`.
    pub fn press_button(&mut self, x: f32, y: f32, button: crate::layer::PointerButton) -> Outcome {
        self.send(Input::PointerMoved { x, y });
        self.send(Input::ButtonDown { x, y, button })
    }

    /// Turn the wheel at the pointer by `dy` pixels, as the platform's
    /// wheel does (ADR-0015): the compositor scrolls and draws a frame
    /// without the UI, which takes the scroll in with its next frame.
    /// Whether anything scrolled.
    pub fn wheel(&mut self, dy: f32) -> bool {
        match self.wheel_on_render_thread(dy) {
            crate::compositor::Dispatched::Ui(input) => {
                // Handed on as input is (ADR-0033).
                self.send(input).redraw
            }
            crate::compositor::Dispatched::Scrolled => {
                // Presented: hover converges on it, as the window's UI
                // does when idle.
                self.converge_on_screen();
                true
            }
            crate::compositor::Dispatched::Nothing => false,
        }
    }

    /// The render thread's half of [`Self::wheel`]: the wheel dispatched
    /// at the pointer in the frame shown and, when the compositor scrolled,
    /// its frame drawn and presented, the UI not asked. A wheel it hands to
    /// the UI is returned unsent. For measures that count the two halves
    /// apart (HIT-MEASURE).
    #[cfg(feature = "testing")]
    #[doc(hidden)]
    pub fn wheel_composited(&mut self, dy: f32) -> crate::compositor::Dispatched {
        self.wheel_on_render_thread(dy)
    }

    /// The UI's half of [`Self::wheel`] after a compositor scroll: hover
    /// converges on the frame on screen, as the window's UI does when idle.
    /// Whether a frame must follow.
    #[cfg(feature = "testing")]
    #[doc(hidden)]
    pub fn converge(&mut self) -> bool {
        self.converge_on_screen()
    }

    fn wheel_on_render_thread(&mut self, dy: f32) -> crate::compositor::Dispatched {
        let at = self.pipeline.input_state.pointer().unwrap_or_default();
        let now = clock::current_nanos();
        // As the render thread takes it, in the frame shown: over a wheel
        // handler it hands it to the UI.
        let seen = self.headless.shown().seen();
        let w = crate::compositor::WheelInput {
            point: at,
            delta: (0.0, dy),
            time: now,
            precise: false,
            phase: crate::compositor::WheelPhase::None,
            seen,
        };
        let dispatched = self.headless.compositor.dispatch_wheel(w);
        if dispatched == crate::compositor::Dispatched::Scrolled {
            self.headless.draw(now);
        }
        dispatched
    }

    fn converge_on_screen(&mut self) -> bool {
        self.pipeline.converge(&self.headless.shown())
    }

    /// Turn the wheel while the given modifiers are held.
    pub fn wheel_with(&mut self, dy: f32, modifiers: Modifiers) -> bool {
        self.with_modifiers(modifiers, |s| s.wheel(dy))
    }

    /// The centre of the first node showing exactly `text`, or of the first
    /// line of a link span showing it.
    pub fn locate(&self, text: &str) -> Result<(f32, f32), ScenarioError> {
        let frame = self.pipeline.frame();
        frame
            .span_bounds(text)
            .or_else(|| {
                let node = inspect::find_text_in(frame.walk(), text)?;
                let i = frame.index_of(node.id)?;
                Some(frame.window_rect(i, node.bounds(inspect::OUTSIDE)))
            })
            .map(|b| (b.x + b.width / 2.0, b.y + b.height / 2.0))
            .ok_or_else(|| ScenarioError::TextNotFound(text.to_owned()))
    }

    /// Click the centre of the first node (or link span) showing exactly `text`; fails when it
    /// is not on screen or no handler takes the press or the click (a select opens on the
    /// press, so its click lands on the list it opened).
    pub fn click_text(&mut self, text: &str) -> Result<(), ScenarioError> {
        let (x, y) = self.locate(text)?;
        self.send(Input::PointerMoved { x, y });
        let down = self.send(Input::MouseDown { x, y });
        let up = self.send(Input::MouseUp { x, y });
        if down.handled_by.is_some() || up.handled_by.is_some() {
            Ok(())
        } else {
            Err(ScenarioError::Unhandled(format!(
                "click on {text:?} reached no handler"
            )))
        }
    }

    /// Type `s` as key presses.
    pub fn type_text(&mut self, s: &str) {
        for c in s.chars() {
            let text = c.to_string();
            self.send(Input::Key(KeyEvent {
                key: Key::Character(text.as_str().into()),
                text: Some(text),
                modifiers: Modifiers::default(),
                repeat: false,
            }));
        }
    }

    /// Compose `text` in the focused input as an input method does (a Telex
    /// syllable before it is done), its caret at the end.
    pub fn compose(&mut self, text: &str) -> Outcome {
        self.send(Input::Ime(ImeEvent::Preedit(Preedit {
            text: text.to_owned(),
            cursor: Some((text.len(), text.len())),
        })))
    }

    /// End a composition by typing `text`, as an input method commits it.
    pub fn commit(&mut self, text: &str) -> Outcome {
        self.send(Input::Ime(ImeEvent::Commit(text.to_owned())))
    }

    /// Press a named key with `modifiers`.
    pub fn press(&mut self, key: NamedKey, modifiers: Modifiers) {
        let previous = self.pipeline.input_state.modifiers();
        if let Err(failed) = crate::engine::attempt(|| {
            self.send(Input::Key(KeyEvent {
                key: Key::Named(key),
                text: None,
                modifiers,
                repeat: false,
            }));
        }) {
            self.restoring_modifiers(previous, |_| failed.report());
        }
    }

    /// Release a named key with the modifiers currently held.
    pub fn key_up(&mut self, key: NamedKey) {
        self.send(Input::KeyUp(KeyEvent {
            key: Key::Named(key),
            text: None,
            modifiers: self.pipeline.input_state.modifiers(),
            repeat: false,
        }));
    }

    /// Press a named key, repeat it once per scripted frame interval for
    /// `frames` intervals, then release it. The release and modifier restore
    /// also run when a handler unwinds.
    pub fn hold(&mut self, key: NamedKey, frames: u32) {
        let modifiers = self.pipeline.input_state.modifiers();
        let held = crate::engine::attempt(|| {
            self.press(key, modifiers);
            for _ in 0..frames {
                self.at(clock::shifted(clock::current_nanos(), RASTER_FRAME));
                self.send(Input::Key(KeyEvent {
                    key: Key::Named(key),
                    text: None,
                    modifiers: self.pipeline.input_state.modifiers(),
                    repeat: true,
                }));
            }
        });
        self.restoring_modifiers(modifiers, |s| {
            // Record the first panic before a release handler can fail too.
            if let Err(failed) = held {
                failed.report();
            }
            s.key_up(key);
        });
    }

    /// Press the character key `c` with `modifiers` (a shortcut such as ⌘K);
    /// it carries its text, as the window's key events do.
    pub fn shortcut(&mut self, c: char, modifiers: Modifiers) {
        let text = c.to_string();
        self.send(Input::Key(KeyEvent {
            key: Key::Character(text.as_str().into()),
            text: Some(text),
            modifiers,
            repeat: false,
        }));
    }
}

fn save(pixmap: &Pixels, path: &Path) -> Result<(), ScenarioError> {
    pixmap.save_png(path).map_err(|e| ScenarioError::Png(e.to_string()))
}

fn slug(name: &str) -> String {
    name.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() {
                c.to_ascii_lowercase()
            } else {
                '-'
            }
        })
        .collect()
}

/// Render `view` once into `path` at `width`×`height` logical pixels and
/// `scale` device pixels to one.
pub fn snapshot(view: impl IntoElement, path: &Path, width: u32, height: u32, scale: f32) -> Result<(), ScenarioError> {
    let element = view.into_element();
    let mut pipeline = Pipeline::new(move || element, false);
    // Scripted for the snapshot alone: a live thread runs live after it.
    let _script = clock::script_held(Duration::ZERO);
    let size = |v: u32| crate::text::physical(crate::convert::u32_to_f32(v), scale);
    let (pw, ph) = (size(width), size(height));
    let gpu = GpuRenderer::headless().map_err(|e| ScenarioError::Gpu(e.to_string()))?;
    let mut headless = Headless::new(gpu, Glyphs::for_os(), true);
    let begin = headless.begin(0);
    pipeline.draw_with(&mut headless, begin, (pw, ph), scale, &mut FrameReport::default());
    let pixels = headless
        .pixels()
        .ok_or_else(|| ScenarioError::Gpu("the frame could not be read back".to_owned()))?;
    save(pixels, path)
}

#[cfg(test)]
#[path = "testing/input_events.rs"]
mod input_events;

#[cfg(test)]
mod tests {
    #[test]
    fn field_detect_feedback_startup_frame_two_ignores_previous_draw() {
        use crate::profile::record::Count;
        let mut pipeline = super::Pipeline::new(crate::div, true);
        pipeline
            .turn(|pipeline| {
                let mut report = super::FrameReport::default();
                pipeline.frames = 2;
                pipeline.commits = 2;
                report.drawn.encoded = 173;
                report.drawn.uploaded = 52_100;
                pipeline.end_profile(&mut report, Default::default(), Default::default(), 0, None);
                let record = report.record.record;
                assert_eq!(record.frame, 2);
                assert_eq!(
                    (record.count(Count::Encoded), record.count(Count::UploadedBytes)),
                    (0, 0)
                );
                assert_eq!(record.detectors, 0);
            })
            .unwrap();
    }

    /// Issue 427: a cold build's panic that never passed the panic hook
    /// (the structural referee raises its words with `resume_unwind`, as
    /// this one does) fails the check through the hook, so a failing
    /// `GUI_COLD_CHECK` test prints what the referee said. The hook here
    /// notes what it heard (the words are this test's own), and hands on.
    #[cfg(debug_assertions)]
    #[test]
    fn a_cold_builds_quiet_panic_fails_the_check_through_the_panic_hook() {
        use std::panic::{AssertUnwindSafe, catch_unwind, resume_unwind};

        use crate::element::IntoElement;
        static HEARD: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());
        static HOOK: std::sync::Once = std::sync::Once::new();
        HOOK.call_once(|| {
            let previous = std::panic::take_hook();
            std::panic::set_hook(Box::new(move |info| {
                let p = info.payload();
                let said = p
                    .downcast_ref::<&str>()
                    .map(|s| (*s).to_owned())
                    .or_else(|| p.downcast_ref::<String>().cloned())
                    .unwrap_or_default();
                if said.contains("only the cold build says this") {
                    HEARD
                        .lock()
                        .unwrap_or_else(std::sync::PoisonError::into_inner)
                        .push(said);
                }
                previous(info);
            }));
        });
        let mut s = super::Scenario::measuring(
            || {
                crate::div()
                    .width(|| {
                        if crate::engine::forking() {
                            resume_unwind(Box::new(String::from("only the cold build says this")));
                        }
                        10.0
                    })
                    .height(10.0)
                    .into_element()
            },
            100,
            100,
            1.0,
        )
        .expect("a scenario");
        s.check_cold(true);
        let failed = catch_unwind(AssertUnwindSafe(|| s.frame("first")));
        assert!(failed.is_err(), "the cold build's panic fails the check");
        let heard = HEARD.lock().unwrap_or_else(std::sync::PoisonError::into_inner).clone();
        assert!(!heard.is_empty(), "the panic hook heard the cold build's words");
    }

    #[test]
    fn announcement_burst_drains_without_a_frame_and_withdrawal_leaves_idle() {
        use crate::access::{Live, announce};

        let mut p = super::Pipeline::new(crate::div, false);
        p.access_update(1.0, "");
        crate::clock::script_fresh(std::time::Duration::ZERO);
        let handles = p
            .read(|| (0..30).map(|_| announce("message", Live::Polite)).collect::<Vec<_>>())
            .unwrap();
        assert!(!p.idle().redraw);
        assert!(p.idle().next_timer.is_some());
        for _ in &handles {
            assert!(p.next_speech_delta().is_some());
            assert_eq!(p.access_stats().visited, 0);
        }
        assert!(p.next_speech_delta().is_none());
        drop(handles);
        assert!(p.next_speech_delta().is_some());
        let quiet = p.idle();
        assert!(!quiet.redraw && !quiet.animating && quiet.next_timer.is_none());
    }

    /// Observers are opt-in: off, a steady frame does not reach them; on, they are told of each frame and add no
    /// allocation to it (TELEMETRY, D234).
    #[test]
    fn frame_and_input_observers_add_no_allocation_to_a_steady_frame() {
        use std::sync::atomic::{AtomicUsize, Ordering};
        const FRAMES: usize = 400;
        // The UI thread's allocations over `FRAMES` steady frames of a window made with `options`, after a warm-up.
        let measure = |options: RunOptions| {
            let mut handler = live(|| || crate::div().into_element(), options);
            window::measure_live_frames(handler.as_mut(), FRAMES);
            crate::heap::allocations(|| window::measure_live_frames(handler.as_mut(), FRAMES)).1
        };
        // The thread's first window pays once for what its engine state keeps (the cold check's most of all).
        measure(RunOptions::default());
        let off = measure(RunOptions::default());
        let told = Arc::new(AtomicUsize::new(0));
        let counted = Arc::clone(&told);
        let on = RunOptions::default()
            .on_frame(Some(FrameObserver::new(move |_| {
                counted.fetch_add(1, Ordering::Relaxed);
            })))
            .on_input(Some(crate::observe::InputObserver::new(|_| {})));
        let with_observers = measure(on);
        assert!(told.load(Ordering::Relaxed) >= 2 * FRAMES, "each frame is told");
        assert_eq!(with_observers, off, "observers add no allocation to a steady frame");
        // The count catches one allocation a frame: an observer that makes one.
        let allocating = RunOptions::default().on_frame(Some(FrameObserver::new(|report| {
            std::hint::black_box(vec![report.bindings]);
        })));
        let broken = measure(allocating);
        println!(
            "UI-thread allocations over {FRAMES} steady frames: off {off}, on {with_observers}, allocating {broken}"
        );
        assert!(broken >= off + u64::try_from(FRAMES).expect("a count"));
    }

    /// An observer that panics is dropped, and the window draws on.
    #[test]
    fn a_frame_observer_that_panics_is_not_told_again() {
        use std::sync::atomic::{AtomicUsize, Ordering};
        let told = Arc::new(AtomicUsize::new(0));
        let counted = Arc::clone(&told);
        let options = RunOptions::default().on_frame(Some(FrameObserver::new(move |_| {
            counted.fetch_add(1, Ordering::Relaxed);
            panic!("an observer's bug");
        })));
        let mut handler = live(|| || crate::div().into_element(), options);
        window::measure_live_frames(handler.as_mut(), 8);
        assert_eq!(told.load(Ordering::Relaxed), 1);
    }
    use super::*;
    use crate::element::{div, text};
    use crate::geometry::Bounds;
    use crate::prelude::*;
    use crate::scene::Item;
    use crate::styled::Styled;
    use crate::{Role, Signal};

    #[test]
    fn gui_span_keyboard_activation_reports_a_panic_and_keeps_dispatching() -> Result<(), ScenarioError> {
        let calls = std::rc::Rc::new(std::cell::Cell::new(0));
        let seen = calls.clone();
        let mut s = Scenario::measuring(
            move || {
                text("Go to ")
                    .span(crate::span("link").on_click(move |_| {
                        seen.set(seen.get() + 1);
                        assert_ne!(seen.get(), 1, "span handler panic");
                    }))
                    .into_element()
            },
            200,
            100,
            1.0,
        )?;
        s.settle()?;
        s.press(NamedKey::Tab, Modifiers::default());
        let panic = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            s.press(NamedKey::Enter, Modifiers::default());
        }));
        assert!(panic.is_err());
        s.press(NamedKey::Enter, Modifiers::default());
        assert_eq!(calls.get(), 2);
        Ok(())
    }

    #[test]
    fn gui_span_keyed_focus_survives_rewrap_and_reorder_then_clears_on_removal() -> Result<(), ScenarioError> {
        let step = crate::reactive::Signal::new(0);
        let accent = Signal::new(Color::BLACK);
        let clicks = std::rc::Rc::new(std::cell::Cell::new(0));
        let seen = clicks.clone();
        let mut s = Scenario::measuring(
            move || {
                let seen = seen.clone();
                crate::text_spans(move || {
                    let seen = seen.clone();
                    let link = crate::span("the first link has words that wrap")
                        .key(1)
                        .on_click(move |_| {
                            seen.set(seen.get() + 1);
                        });
                    let other = crate::span("other link").key(2).on_click(|_| {});
                    match step.get() {
                        0 => vec![link, crate::span(" "), other],
                        1 => vec![other, crate::span(" "), link],
                        _ => vec![other],
                    }
                })
                .text_color(move || accent.get())
                .into_element()
            },
            300,
            150,
            1.0,
        )?;
        s.settle()?;
        s.press(NamedKey::Tab, Modifiers::default());
        s.resize(110, 150)?;
        s.act("reorder", || step.set(1));
        s.settle()?;
        let new_color = Color::hex(0x0003_66d6);
        s.act("change the paragraph colour", || accent.set(new_color));
        let repaint = s.frame("focused link repaints")?;
        assert_eq!(repaint.layout.misses, 0);
        let link = s.last().walk().find(|n| n.seg == crate::geometry::PathSeg::SpanKey(1));
        assert_eq!(link.and_then(|n| n.look.ring.map(|r| r.color)), Some(new_color));
        s.press(NamedKey::Enter, Modifiers::default());
        assert_eq!(clicks.get(), 1);
        s.act("remove", || step.set(2));
        s.settle()?;
        s.press(NamedKey::Enter, Modifiers::default());
        assert_eq!(clicks.get(), 1);
        Ok(())
    }

    #[test]
    fn gui_span_rewrap_moves_hover_and_allows_the_hover_handler_to_replace_the_paragraph() -> Result<(), ScenarioError>
    {
        let removed = Signal::new(false);
        let remove_on_enter = Signal::new(false);
        let visits = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
        let seen = visits.clone();
        let mut s = Scenario::measuring(
            move || {
                let seen = seen.clone();
                crate::text_spans(move || {
                    if removed.get() {
                        return vec![crate::span("replacement")];
                    }
                    let seen = seen.clone();
                    vec![
                        crate::span("prefix words before "),
                        crate::span("acting span over several words").key(2).acts(|a| {
                            a.on_hover(move |hot| {
                                seen.borrow_mut().push(hot);
                                if hot && remove_on_enter.get() {
                                    removed.set(true);
                                }
                            })
                        }),
                    ]
                })
            },
            450,
            200,
            1.0,
        )?;
        s.settle()?;
        let (x, y) = s.locate("acting span over several words")?;
        s.hover(x, y);
        assert_eq!(&*visits.borrow(), &[true]);
        s.resize(140, 200)?;
        s.settle()?;
        assert_eq!(&*visits.borrow(), &[true, false]);
        s.act("remove on the next hover", || remove_on_enter.set(true));
        let (x, y) = s.locate("acting span over several words")?;
        s.hover(x, y);
        s.settle()?;
        assert!(s.locate("acting span over several words").is_err());
        assert!(s.locate("replacement").is_ok());
        assert_eq!(&*visits.borrow(), &[true, false, true]);
        Ok(())
    }

    #[test]
    fn gui_span_fragment_hit_and_popup_anchor_share_the_wrapped_geometry() -> Result<(), ScenarioError> {
        let clicked = std::rc::Rc::new(std::cell::Cell::new(0));
        let count = clicked.clone();
        let mut s = Scenario::measuring(
            move || {
                text("before words ")
                    .width(137.0)
                    .span(crate::span("link wraps onto many lines here").acts(|a| {
                        a.on_click(move |_| count.set(count.get() + 1)).child(crate::deferred(
                            crate::Positioning::Anchored {
                                side: crate::Side::Bottom,
                                align: crate::SideAlign::Start,
                                offset: 0.0,
                                match_width: false,
                                fit_height: false,
                            },
                            div().size(12.0),
                        ))
                    }))
                    .span(" after")
            },
            220,
            230,
            1.0,
        )?;
        s.settle()?;
        let (i, span) = s
            .last()
            .entries()
            .find(|(_, n)| n.span.is_some())
            .expect("the acting span");
        let fragments = &span.span.as_ref().expect("fragments").fragments;
        assert!(fragments.len() > 1);
        let bounds = span.bounds(crate::inspect::OUTSIDE);
        assert!(
            s.last()
                .layers
                .iter()
                .any(|layer| layer.owner == Some(i) && layer.anchor == Some(bounds))
        );
        let gap = fragments
            .iter()
            .find_map(|f| {
                let y = f.y + f.height / 2.0;
                [0.5, bounds.width - 0.5]
                    .into_iter()
                    .find(|&x| !fragments.iter().any(|f| f.contains(x, y)))
                    .map(|x| (x + bounds.x, y + bounds.y))
            })
            .expect("a point inside the union between fragment edges");
        assert_ne!(crate::interact::hit(s.last(), gap.0, gap.1), Some(i));
        let presented = s.presented();
        let key = crate::compositor::NodeKey::of(span.id);
        let hit = |p| crate::clip::hit_in(p, gap, |_| true).map(|h| h.key);
        assert_ne!(hit(&presented), Some(key));
        let mut broken = (*presented).clone();
        broken.texts = broken
            .texts
            .iter()
            .filter(|&(_, text)| !matches!(&**text, crate::compositor::ShownText::Fragments(_)))
            .cloned()
            .collect();
        assert_eq!(hit(&broken), Some(key), "the union-only hit predicate accepts the gap");
        s.click(gap.0, gap.1);
        assert_eq!(clicked.get(), 0);
        s.click_text("link wraps onto many lines here")?;
        assert_eq!(clicked.get(), 1);
        Ok(())
    }

    #[test]
    fn gui_span_r2_hover_text_reaches_platform() -> Result<(), ScenarioError> {
        let mut s = Scenario::measuring(
            || {
                text("before ")
                    .span(crate::span("hover sentence").acts(|a| a.on_hover(|_| {})))
                    .span(" after")
            },
            300,
            150,
            1.0,
        )?;
        s.settle()?;
        assert_eq!(platform_paragraph_text(&mut s), "before hover sentence after");
        Ok(())
    }

    fn platform_paragraph_text(s: &mut Scenario) -> String {
        use accesskit_consumer::{NodeRef, Tree, common_filter};
        fn append(node: NodeRef<'_>, out: &mut String) {
            let mut children = node.filtered_children(&common_filter).peekable();
            if children.peek().is_none() {
                out.extend(node.value().or_else(|| node.label()));
            }
            for child in children {
                append(child, out);
            }
        }
        let update = s.pipeline_mut().access_tree(1.0, "spans");
        let id = update
            .nodes
            .iter()
            .find(|(_, n)| n.role() == Role::Paragraph)
            .expect("paragraph")
            .0;
        let tree = Tree::new(update, true);
        let paragraph = tree
            .state()
            .node_by_tree_local_id(id, accesskit::TreeId::ROOT)
            .expect("paragraph");
        let mut out = String::new();
        append(paragraph, &mut out);
        out
    }

    #[test]
    fn gui_span_r2_tab_follows_text_around_an_atomic_inline() -> Result<(), ScenarioError> {
        let [first, atomic, last] = std::array::from_fn(|_| crate::FocusHandle::new());
        let mut s = Scenario::measuring(
            move || {
                text("")
                    .span(crate::span("first ").acts(|a| a.track_focus(first)))
                    .child(div().track_focus(atomic).child(text("atomic")))
                    .span(crate::span(" last").acts(|a| a.track_focus(last)))
            },
            300,
            150,
            1.0,
        )?;
        s.settle()?;
        for target in [first, atomic, last] {
            s.press(NamedKey::Tab, Modifiers::default());
            s.settle()?;
            assert!(s.read(|| target.is_focused()), "Tab follows the paragraph's text order");
        }
        Ok(())
    }

    #[test]
    fn gui_span_r2_seeded_mixed_paragraph_matches_text_order() {
        use crate::geometry::PathSeg;
        use crate::testing::{Rng, run_seeded};
        run_seeded(4, &[], |seed| {
            let reset = crate::FocusHandle::new();
            let handles: [crate::FocusHandle; 6] = std::array::from_fn(|_| crate::FocusHandle::new());
            let order = Signal::new(vec![0_u64, 1, 2, 3, 4, 5]);
            let word = |id| format!("word {id}. ");
            let handle = move |id| {
                *handles
                    .get(usize::try_from(id).expect("small key"))
                    .expect("focus handle")
            };
            let mut s = Scenario::measuring(
                move || {
                    div()
                        .child(div().track_focus(reset).height(12.0))
                        .child(crate::component::redraw(
                            move || order.get(),
                            move |keys| {
                                keys.iter()
                                    .fold(
                                        text("Before ")
                                            .span(crate::span("prefix. ").acts(|a| a.key(9).on_hover(|_| {}))),
                                        |paragraph, &id| match id % 3 {
                                            0 => paragraph.span(
                                                crate::span(word(id))
                                                    .acts(|a| a.key(id).track_focus(handle(id)).on_click(|_| {})),
                                            ),
                                            1 => paragraph.span(
                                                crate::span(word(id))
                                                    .acts(|a| a.key(id).aria_label("hover").on_hover(|_| {})),
                                            ),
                                            _ => paragraph
                                                .child(div().key(id).track_focus(handle(id)).child(text(word(id)))),
                                        },
                                    )
                                    .span("After")
                            },
                        ))
                },
                175,
                260,
                1.0,
            )
            .expect("scenario");
            let mut rng = Rng::new(seed);
            let mut keys = order.get();
            for step in 0..20 {
                let id = rng.below(6);
                if let Some(at) = keys.iter().position(|&k| k == id) {
                    if rng.chance(0.5) {
                        keys.swap(0, at);
                    } else {
                        keys.remove(at);
                    }
                } else {
                    keys.insert(0, id);
                }
                s.act("edit mixed inlines", || order.set(keys.clone()));
                s.settle().expect("paragraph resolves");
                let expected: String = std::iter::once("Before prefix. ".to_owned())
                    .chain(keys.iter().copied().map(word))
                    .chain(std::iter::once("After".to_owned()))
                    .collect();
                assert_eq!(platform_paragraph_text(&mut s), expected, "seed {seed}, step {step}");
                let frame = s.last();
                let parent = frame
                    .entries()
                    .find_map(|(i, n)| n.acting_text.then_some(i))
                    .expect("acting paragraph");
                let in_paint_order = frame.children(parent).map(|(_, n)| n.seg);
                assert!(
                    in_paint_order.eq(std::iter::once(PathSeg::SpanKey(9)).chain(keys.iter().map(|&id| {
                        if id % 3 == 2 {
                            PathSeg::Key(id)
                        } else {
                            PathSeg::SpanKey(id)
                        }
                    })))
                );
                s.act("start before paragraph", || reset.focus());
                for &id in keys.iter().filter(|&&id| id % 3 != 1) {
                    s.press(NamedKey::Tab, Modifiers::default());
                    s.settle().expect("tab");
                    assert!(s.read(|| handle(id).is_focused()), "seed {seed}, step {step}, key {id}");
                }
            }
        });
    }

    #[test]
    fn gui_span_accessibility_interleaves_runs_and_keeps_link_id_after_rewrap() -> Result<(), ScenarioError> {
        let mut s = Scenario::measuring(
            || {
                text("before ")
                    .span(
                        crate::span("named link with words")
                            .key(7)
                            .acts(|a| a.aria_label(|| Some("Source 2: title".to_owned())).on_click(|_| {})),
                    )
                    .span(" after")
            },
            300,
            200,
            1.0,
        )?;
        s.settle()?;
        let full = s.pipeline_mut().access_update(1.0, "spans");
        let (_, paragraph) = full
            .nodes
            .iter()
            .find(|(_, n)| n.role() == Role::Paragraph)
            .expect("paragraph");
        assert!(paragraph.value().is_none());
        let children: Vec<_> = paragraph
            .children()
            .iter()
            .map(|id| &full.nodes.iter().find(|(found, _)| found == id).expect("child").1)
            .collect();
        assert_eq!(children.len(), 3);
        assert_eq!(children[0].value(), Some("before "));
        assert_eq!(children[1].label(), Some("Source 2: title"));
        assert_eq!(children[2].value(), Some(" after"));
        let link = paragraph.children()[1];
        s.resize(105, 200)?;
        s.settle()?;
        let update = s.pipeline_mut().access_update(1.0, "spans");
        assert!(
            update
                .nodes
                .iter()
                .any(|(id, n)| *id == link && n.label() == Some("Source 2: title"))
        );
        assert!(!update.nodes.iter().any(|(_, n)| n.value() == Some("before ")));
        Ok(())
    }

    #[test]
    fn gui_span_layer_mounts_once_across_rebinds() -> Result<(), ScenarioError> {
        use crate::component::{each, show};
        use crate::{FocusHandle, NodeRef, Positioning, Side, SideAlign, component, deferred, span, text_spans};
        use std::cell::Cell;

        let items = Signal::new(vec![(1_u64, 0), (2, 0), (3, 0)]);
        let spans = Signal::new(vec![1, 2, 3]);
        let revision = Signal::new(0);
        let open = Signal::new(false);
        let placement = Signal::new(None);
        let paragraph = NodeRef::new();
        let card = NodeRef::new();
        let trigger = FocusHandle::new();
        let next = FocusHandle::new();
        let card_focus = FocusHandle::new();
        let counts = Rc::new(Cell::new((0, 0)));
        let mounts = counts.clone();
        let mut s = Scenario::measuring(
            move || {
                let mounts = mounts.clone();
                div()
                    .child(
                        text_spans(move || {
                            let token = if revision.get() % 2 == 0 { "Claim" } else { "Case" };
                            spans.with(|keys| {
                                keys.iter()
                                    .map(|&key| {
                                        span(format!(" {token} {key} has enough words to wrap. ")).acts(|a| {
                                            let a = a.key(key).on_click(|_| {});
                                            if key == 2 {
                                                a.track_focus(trigger)
                                            } else if key == 3 {
                                                a.track_focus(next)
                                            } else {
                                                a
                                            }
                                        })
                                    })
                                    .collect()
                            })
                        })
                        .node_ref(paragraph),
                    )
                    .child(each(
                        move || items.get(),
                        |item| item.0,
                        move |row| {
                            let key = row.key();
                            let mounts = mounts.clone();
                            show(
                                move || key == 2 && open.get(),
                                move || {
                                    let mounts = mounts.clone();
                                    deferred(
                                        Positioning::Anchored {
                                            side: Side::Bottom,
                                            align: SideAlign::Start,
                                            offset: 0.0,
                                            match_width: false,
                                            fit_height: false,
                                        },
                                        component(move || {
                                            let (setups, unmounts) = mounts.get();
                                            mounts.set((setups + 1, unmounts));
                                            let counts = mounts.clone();
                                            crate::on_unmounted(move || {
                                                let (setups, unmounts) = counts.get();
                                                counts.set((setups, unmounts + 1));
                                            });
                                            div()
                                                .node_ref(card)
                                                .track_focus(card_focus)
                                                .role(Role::Button)
                                                .aria_label("evidence layer")
                                                .child(crate::text_bound(move || format!("Evidence {}", row.item().1)))
                                        }),
                                    )
                                    .placement(placement)
                                    .anchor_span(paragraph, key)
                                },
                            )
                        },
                    ))
            },
            214,
            300,
            1.0,
        )?;
        s.settle()?;
        s.act("open keyed layer", || open.set(true));
        s.settle()?;
        let assert_anchor = |s: &Scenario| {
            let frame = s.last();
            let (at, span) = frame
                .entries()
                .find(|(_, n)| n.seg == crate::geometry::PathSeg::SpanKey(2))
                .expect("anchored span");
            assert_eq!(
                frame.layers[0].anchor,
                Some(frame.window_rect(at, span.bounds(crate::inspect::OUTSIDE)))
            );
        };
        assert_anchor(&s);
        let card_index = s.last().ref_index(card).expect("layer shown");
        let card_id = s.last().node(card_index).expect("layer root").id;
        for step in 1..=10 {
            s.act("rebind same spans and update evidence", || {
                revision.set(step);
                items.set(vec![(1, 0), (2, step), (3, 0)]);
            });
            s.settle()?;
            assert_anchor(&s);
        }
        assert!(s.locate("Evidence 10").is_ok());
        s.act("insert before and move the keyed span", || spans.set(vec![4, 3, 1, 2]));
        s.settle()?;
        assert_anchor(&s);
        s.act("restore reading order", || spans.set(vec![1, 2, 3]));
        s.resize(150, 300)?;
        s.settle()?;
        assert_anchor(&s);
        assert_eq!(s.last().index_of(card_id), s.last().ref_index(card));
        assert_eq!(counts.get(), (1, 0));

        s.act("focus invoker", || trigger.focus());
        s.press(NamedKey::Tab, Modifiers::default());
        s.settle()?;
        assert!(s.read(|| card_focus.is_focused()));
        let bounds = s
            .last()
            .node(s.last().ref_index(card).expect("focused card"))
            .expect("card box")
            .bounds(crate::inspect::OUTSIDE);
        let point = (bounds.x + bounds.width / 2.0, bounds.y + bounds.height / 2.0);
        s.act("remove span while its layer holds focus", || spans.set(vec![1, 7, 3]));
        s.settle()?;
        assert!(s.last().layers.is_empty());
        assert!(s.last().ref_index(card).is_none());
        assert!(s.read(|| placement.get()).is_none());
        assert!(!s.read(|| card_focus.is_focused()));
        assert!(s.locate("Evidence 10").is_err());
        assert_ne!(
            crate::clip::hit_in(&s.presented(), point, |_| true).map(|hit| hit.key),
            Some(crate::compositor::NodeKey::of(card_id)),
        );
        assert!(
            !s.pipeline_mut()
                .access_update(1.0, "spans")
                .nodes
                .iter()
                .any(|(_, node)| node.label() == Some("evidence layer"))
        );
        assert_eq!(counts.get(), (1, 0));

        s.act("return anchor", || spans.set(vec![1, 2, 3]));
        s.settle()?;
        assert_anchor(&s);
        assert_eq!(counts.get(), (1, 0));
        let duplicates = s.pipeline.tree.duplicates();
        s.act("introduce a second span with the anchored key", || {
            spans.set(vec![1, 2, 2, 3])
        });
        s.settle()?;
        assert!(s.pipeline.tree.duplicates() > duplicates);
        assert_anchor(&s);
        s.act("dispose the row", || items.set(vec![(1, 0), (3, 0)]));
        s.settle()?;
        assert_eq!(counts.get(), (1, 1));
        Ok(())
    }

    #[test]
    fn gui_span_layer_part_can_anchor_to_an_earlier_owned_layer() -> Result<(), ScenarioError> {
        let report = Signal::new(None);
        let key = Signal::new(45);
        let mut s = Scenario::measuring(
            move || {
                div()
                    .child(crate::deferred(
                        crate::Positioning::At { x: 70.0, y: 55.0 },
                        div().size(20.0).child(div().size(12.0).key(45)).child(crate::deferred(
                            crate::Positioning::At { x: 90.0, y: 76.0 },
                            div().size(10.0).key(46),
                        )),
                    ))
                    .child(crate::component::dynamic_view(
                        move || key.get(),
                        move |&part| {
                            crate::deferred(
                                crate::Positioning::Anchored {
                                    side: crate::Side::Bottom,
                                    align: crate::SideAlign::Start,
                                    offset: 0.0,
                                    match_width: false,
                                    fit_height: false,
                                },
                                div().size(12.0),
                            )
                            .anchor_part(part)
                            .placement(report)
                        },
                    ))
            },
            220,
            200,
            1.0,
        )?;
        s.settle()?;
        let anchor = s
            .read(|| report.get())
            .expect("placed against the earlier layer")
            .anchor;
        assert_eq!(
            (anchor.x, anchor.y, anchor.width, anchor.height),
            (70.0, 55.0, 12.0, 12.0)
        );
        s.act("anchor to the nested layer, now earlier in the stack", || key.set(46));
        s.settle()?;
        let anchor = s.read(|| report.get()).expect("placed against the nested layer").anchor;
        assert_eq!(
            (anchor.x, anchor.y, anchor.width, anchor.height),
            (90.0, 76.0, 10.0, 10.0)
        );
        Ok(())
    }

    #[test]
    fn gui_span_layer_dropped_as_declarer_hides_clears_placement() -> Result<(), ScenarioError> {
        let paragraph = crate::NodeRef::new();
        let report = Signal::new(None);
        let shown = Signal::new(true);
        let open = Signal::new(true);
        let mounted = Signal::new(true);
        let mut s = Scenario::measuring(
            move || {
                div().child(crate::component::show(
                    move || mounted.get(),
                    move || {
                        div()
                            .display(move || {
                                if shown.get() {
                                    crate::Display::Block
                                } else {
                                    crate::Display::None
                                }
                            })
                            .child(
                                crate::text_spans(|| vec![crate::span("reference").key(1).on_click(|_| {})])
                                    .node_ref(paragraph),
                            )
                            .child(crate::component::show(
                                move || open.get(),
                                move || test_span_layer(paragraph, 1, div().size(12.0)).placement(report),
                            ))
                    },
                ))
            },
            220,
            200,
            1.0,
        )?;
        s.settle()?;
        assert!(s.read(|| report.get()).is_some());
        s.act("hide the declarer and close its layer", || {
            shown.set(false);
            open.set(false);
        });
        s.settle()?;
        assert!(s.last().layers.is_empty());
        assert_eq!(s.read(|| report.get()), None);
        s.act("restore the declarer and its layer", || {
            shown.set(true);
            open.set(true);
        });
        s.settle()?;
        assert!(s.read(|| report.get()).is_some());
        s.act("remove the declarer with its layer", || mounted.set(false));
        s.settle()?;
        assert!(s.last().layers.is_empty());
        assert_eq!(s.read(|| report.get()), None);
        Ok(())
    }

    #[test]
    fn gui_span_layer_steady_pass_does_not_walk_anchor_nodes() {
        use crate::layout::{LayoutTree, UiState, walk_visits};
        let mut motion = crate::Motion::default();
        let mut text_system = crate::text::TextSystem::new();
        let mut visits = [0; 2];
        for (count, show) in visits.iter_mut().zip([false, true]) {
            let paragraph = crate::NodeRef::new();
            let mut root = div().child(
                crate::text_spans(|| {
                    vec![
                        crate::span("one").key(1).on_click(|_| {}),
                        crate::span("two").key(2).on_click(|_| {}),
                    ]
                })
                .node_ref(paragraph),
            );
            if show {
                root = root.child(test_span_layer(paragraph, 2, div().size(12.0)));
            }
            let root = root.into_element();
            let mut tree = LayoutTree::new();
            let state = UiState::default();
            tree.layout(&root, 220.0, 200.0, &state, &mut motion, &mut text_system);
            let before = walk_visits();
            tree.layout(&root, 220.0, 200.0, &state, &mut motion, &mut text_system);
            *count = walk_visits() - before;
        }
        assert_eq!(visits, [0, 0]);
    }

    #[test]
    fn gui_span_layer_cached_anchor_tracks_scroll_projection() -> Result<(), ScenarioError> {
        let paragraph = crate::NodeRef::new();
        let report = Signal::new(None);
        let scroll = crate::ScrollHandle::new();
        let mut s = Scenario::measuring(
            move || {
                div()
                    .child(
                        div()
                            .size(120.0)
                            .overflow_y(crate::style::Overflow::Scroll)
                            .track_scroll(&scroll)
                            .child(div().height(48.0))
                            .child(
                                crate::text_spans(|| vec![crate::span("reference").key(1).on_click(|_| {})])
                                    .node_ref(paragraph),
                            )
                            .child(div().height(200.0)),
                    )
                    .child(test_span_layer(paragraph, 1, div().size(12.0)).placement(report))
            },
            240,
            220,
            1.0,
        )?;
        s.settle()?;
        let before = s.read(|| report.get()).expect("initial placement").anchor;
        s.act("move the committed scroll projection", || scroll.scroll_to((0.0, 24.0)));
        let moved = s.frame("scroll changes the anchor")?;
        let after = s.read(|| report.get()).expect("scrolled placement").anchor;
        assert_eq!(after, before.translated(0.0, -24.0));
        assert!(moved.visits.span_anchor_visits > 0);
        assert_eq!(s.frame("stable scroll projection")?.visits.span_anchor_visits, 0);
        Ok(())
    }

    #[test]
    fn gui_span_layer_explicit_tab_target_wins() -> Result<(), ScenarioError> {
        let paragraph = crate::NodeRef::new();
        let override_ref = crate::NodeRef::new();
        let invoker = crate::FocusHandle::new();
        let other = crate::FocusHandle::new();
        let card = crate::FocusHandle::new();
        let mut s = Scenario::measuring(
            move || {
                div()
                    .child(
                        crate::text_spans(move || {
                            vec![crate::span("reference").acts(|a| a.key(1).track_focus(invoker))]
                        })
                        .node_ref(paragraph),
                    )
                    .child(div().size(20.0).node_ref(override_ref).track_focus(other))
                    .child(test_span_layer(paragraph, 1, div().size(20.0).track_focus(card)).tab_after(override_ref))
            },
            230,
            200,
            1.0,
        )?;
        s.settle()?;
        s.act("start at the span", || invoker.focus());
        s.press(NamedKey::Tab, Modifiers::default());
        s.settle()?;
        assert!(s.read(|| other.is_focused()));
        s.press(NamedKey::Tab, Modifiers::default());
        s.settle()?;
        assert!(s.read(|| card.is_focused()));
        Ok(())
    }

    #[test]
    fn gui_span_layer_panics_keep_the_paragraph_and_other_card() -> Result<(), ScenarioError> {
        let fail_binding = Signal::new(false);
        let attempt = Signal::new(0);
        let paragraph = crate::NodeRef::new();
        let mut s = Scenario::measuring(
            move || {
                div()
                    .child(
                        crate::text_spans(move || {
                            assert!(!fail_binding.get(), "paragraph binding");
                            vec![crate::span("retained reference").key(2).on_click(|_| {})]
                        })
                        .node_ref(paragraph),
                    )
                    .child(test_span_layer(paragraph, 2, text("surviving evidence")))
                    .child(crate::component::dynamic_view(
                        move || attempt.get(),
                        move |&step| {
                            if step == 0 {
                                return Element::Empty;
                            }
                            test_span_layer(
                                paragraph,
                                2,
                                crate::component(move || {
                                    assert!(step != 1, "card setup");
                                    text("recovered evidence")
                                }),
                            )
                            .into_element()
                        },
                    ))
            },
            230,
            200,
            1.0,
        )?;
        s.settle()?;
        let anchor = s.last().layers[0].anchor;
        s.act("panic in another card's setup", || attempt.set(1));
        assert!(std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| s.settle())).is_err());
        assert_eq!(s.last().layers[0].anchor, anchor);
        s.act("retry the card", || attempt.set(2));
        s.settle()?;
        assert!(s.locate("recovered evidence").is_ok());
        s.act("panic in the paragraph binding", || fail_binding.set(true));
        assert!(std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| s.settle())).is_err());
        assert_eq!(s.last().layers[0].anchor, anchor);
        assert!(s.locate("surviving evidence").is_ok());
        s.act("repair the binding", || fail_binding.set(false));
        s.settle()?;
        assert!(s.last().layers.iter().all(|layer| layer.anchor == anchor));
        Ok(())
    }

    fn test_span_layer(paragraph: crate::NodeRef, key: crate::ElementKey, child: impl IntoElement) -> crate::Deferred {
        crate::deferred(
            crate::Positioning::Anchored {
                side: crate::Side::Bottom,
                align: crate::SideAlign::Start,
                offset: 0.0,
                match_width: false,
                fit_height: false,
            },
            child,
        )
        .anchor_span(paragraph, key)
    }

    #[test]
    fn gui_span_layer_reentry_removes_its_span_in_the_same_frame() -> Result<(), ScenarioError> {
        use std::cell::Cell;
        let paragraph = crate::NodeRef::new();
        let active = Signal::new(false);
        let drops = Rc::new(Cell::new(0));
        let count = drops.clone();
        let mut s = Scenario::measuring(
            move || {
                let count = count.clone();
                div()
                    .child(
                        crate::text_spans(move || {
                            if active.get() {
                                vec![crate::span("transient reference").key(1).on_click(|_| {})]
                            } else {
                                Vec::new()
                            }
                        })
                        .node_ref(paragraph),
                    )
                    .child(crate::component::show(
                        move || active.get(),
                        move || {
                            let count = count.clone();
                            test_span_layer(
                                paragraph,
                                1,
                                crate::component(move || {
                                    let count = count.clone();
                                    crate::on_unmounted(move || count.set(count.get() + 1));
                                    crate::reactive::Effect::new(move || active.set(false));
                                    text("transient evidence")
                                }),
                            )
                        },
                    ))
            },
            250,
            200,
            1.0,
        )?;
        s.settle()?;
        s.act("show then let the setup's effect change the claims", || {
            active.set(true)
        });
        s.frame("commit the reentrant setup")?;
        assert!(s.last().layers.is_empty());
        s.settle()?;
        assert_eq!(drops.get(), 1);
        assert!(s.locate("transient evidence").is_err());
        Ok(())
    }

    #[test]
    fn gui_span_layer_nested_owners_withdraw_on_anchor_loss_and_hidden_branches() -> Result<(), ScenarioError> {
        let outer = crate::NodeRef::new();
        let inner = crate::NodeRef::new();
        let exists = Signal::new(true);
        let hidden = Signal::new(false);
        let outer_placement = Signal::new(None);
        let inner_placement = Signal::new(None);
        let mut s = Scenario::measuring(
            move || {
                div()
                    .child(
                        div()
                            .display(move || {
                                if hidden.get() {
                                    crate::Display::None
                                } else {
                                    crate::Display::Block
                                }
                            })
                            .child(
                                crate::text_spans(move || {
                                    vec![
                                        crate::span("outer reference")
                                            .key(if exists.get() { 1 } else { 3 })
                                            .on_click(|_| {}),
                                    ]
                                })
                                .node_ref(outer),
                            )
                            .child(
                                test_span_layer(
                                    outer,
                                    1,
                                    crate::component(move || {
                                        div()
                                            .child(
                                                crate::text_spans(|| {
                                                    vec![crate::span("inner reference").key(2).on_click(|_| {})]
                                                })
                                                .node_ref(inner),
                                            )
                                            .child(
                                                test_span_layer(inner, 2, text("nested evidence"))
                                                    .placement(inner_placement),
                                            )
                                    }),
                                )
                                .placement(outer_placement),
                            ),
                    )
                    // The key exists, but only through another layer's edge.
                    .child(test_span_layer(inner, 2, text("out of flow invoker")))
            },
            260,
            220,
            1.0,
        )?;
        s.settle()?;
        assert!(s.locate("nested evidence").is_ok());
        assert!(s.locate("out of flow invoker").is_err());
        for (remove, hide) in [(true, false), (false, true)] {
            s.act("withdraw the owning subtree", || {
                exists.set(!remove);
                hidden.set(hide);
            });
            s.settle()?;
            assert!(s.last().layers.is_empty());
            assert!(s.read(|| outer_placement.get()).is_none());
            assert!(s.read(|| inner_placement.get()).is_none());
            s.act("show the owning subtree again", || {
                exists.set(true);
                hidden.set(false);
            });
            s.settle()?;
            assert!(s.locate("nested evidence").is_ok());
        }
        Ok(())
    }

    #[test]
    fn gui_span_layer_resamples_motion_when_its_anchor_returns() -> Result<(), ScenarioError> {
        let paragraph = crate::NodeRef::new();
        let layer = crate::NodeRef::new();
        let present = Signal::new(true);
        let mut s = Scenario::measuring(
            move || {
                div()
                    .child(
                        crate::text_spans(move || {
                            vec![
                                crate::span("reference")
                                    .key(if present.get() { 1 } else { 2 })
                                    .on_click(|_| {}),
                            ]
                        })
                        .node_ref(paragraph),
                    )
                    .child(test_span_layer(
                        paragraph,
                        1,
                        div()
                            .size(20.0)
                            .node_ref(layer)
                            .duration_ms(200.0)
                            .animation(crate::Animation::enter().zoom(0.5).after_mount(true)),
                    ))
            },
            230,
            200,
            1.0,
        )?;
        s.play_motion();
        s.frame("enter")?;
        s.wait(Duration::from_millis(250));
        s.frame("finish entering")?;
        s.act("lose the anchor", || present.set(false));
        s.frame("withdraw")?;
        s.act("bring back the anchor", || present.set(true));
        s.frame("enter again")?;
        let frame = s.last();
        let root = frame
            .node(frame.ref_index(layer).expect("visible layer"))
            .expect("layer root");
        assert!(
            root.moving.is_some(),
            "the restored layer restarted its entry animation"
        );
        Ok(())
    }

    #[test]
    fn gui_span_layer_lost_anchor_ends_exit_and_discards_late_answers() -> Result<(), ScenarioError> {
        use std::cell::{Cell, RefCell};
        let paragraph = crate::NodeRef::new();
        let present = Signal::new(true);
        let open = Signal::new(true);
        let owner_alive = Signal::new(true);
        let sender = Rc::new(RefCell::new(None));
        let channel = sender.clone();
        let deliveries = Rc::new(Cell::new(0));
        let delivered = deliveries.clone();
        let unmounts = Rc::new(Cell::new(0));
        let ended = unmounts.clone();
        let mut s = Scenario::measuring(
            move || {
                let channel = channel.clone();
                let delivered = delivered.clone();
                let ended = ended.clone();
                div().child(crate::component::show(
                    move || owner_alive.get(),
                    move || {
                        let channel = channel.clone();
                        let delivered = delivered.clone();
                        let ended = ended.clone();
                        div()
                            .child(
                                crate::text_spans(move || {
                                    if present.get() {
                                        vec![crate::span("reference").key(1).on_click(|_| {})]
                                    } else {
                                        Vec::new()
                                    }
                                })
                                .node_ref(paragraph),
                            )
                            .child(crate::component::show(
                                move || open.get(),
                                move || {
                                    let channel = channel.clone();
                                    let delivered = delivered.clone();
                                    let ended = ended.clone();
                                    test_span_layer(
                                        paragraph,
                                        1,
                                        crate::component(move || {
                                            let delivered = delivered.clone();
                                            *channel.borrow_mut() = Some(crate::mailbox::mailbox(move |()| {
                                                delivered.set(delivered.get() + 1);
                                            }));
                                            crate::on_unmounted(move || ended.set(ended.get() + 1));
                                            div()
                                                .duration_ms(200.0)
                                                .exit_animation(crate::Animation::exit().fade(0.0))
                                                .child(text("evidence during exit"))
                                        }),
                                    )
                                },
                            ))
                    },
                ))
            },
            200,
            160,
            1.0,
        )?;
        s.play_motion();
        s.settle()?;
        s.act("start the card exit", || open.set(false));
        s.settle()?;
        assert!(s.locate("evidence during exit").is_ok());
        s.act("remove the anchor during the exit", || present.set(false));
        s.settle()?;
        assert!(s.locate("evidence during exit").is_err());
        s.wait(Duration::from_millis(250));
        s.settle()?;
        assert_eq!(unmounts.get(), 1);
        assert!(sender.borrow().as_ref().expect("card sender").send(()).is_err());
        assert_eq!(deliveries.get(), 0);
        s.act("mount the paragraph and its layer", || {
            present.set(true);
            open.set(true);
        });
        s.settle()?;
        assert!(s.locate("evidence during exit").is_ok());
        s.act("dispose the paragraph's owner", || owner_alive.set(false));
        s.wait(Duration::from_millis(250));
        s.settle()?;
        assert!(s.last().layers.is_empty());
        assert_eq!(unmounts.get(), 2);
        Ok(())
    }

    #[test]
    fn gui_span_layer_belongs_to_its_virtual_row() -> Result<(), ScenarioError> {
        let list = crate::list::ListState::new(26.0);
        let paragraph = crate::NodeRef::new();
        let mut s = Scenario::measuring(
            move || {
                div().child(
                    crate::list::virtual_each(
                        &list,
                        || 1_000,
                        |i| i,
                        move |row| {
                            if row.key() == 0 {
                                div()
                                    .height(26.0)
                                    .child(
                                        crate::text_spans(|| vec![crate::span("row zero").key(1).on_click(|_| {})])
                                            .node_ref(paragraph),
                                    )
                                    .child(test_span_layer(paragraph, 1, text("row zero evidence")))
                            } else {
                                div().height(26.0).child(text(format!("row {}", row.key())))
                            }
                        },
                    )
                    .height(120.0),
                )
            },
            230,
            200,
            1.0,
        )?;
        s.settle()?;
        assert_eq!(s.last().layers.len(), 1);
        s.act("scroll past the prefetched window", || list.scroll_to_row(200));
        s.settle()?;
        assert!(s.last().ref_index(paragraph).is_none());
        assert!(s.last().layers.is_empty());
        Ok(())
    }

    #[test]
    fn gui_span_bound_layer_with_unexpanded_component_signals_a_fault() -> Result<(), ScenarioError> {
        let invalid = Signal::new(false);
        let setups = Rc::new(std::cell::Cell::new(0));
        let count = setups.clone();
        let mut s = Scenario::measuring(
            move || {
                let count = count.clone();
                crate::text_spans(move || {
                    if !invalid.get() {
                        return vec![crate::span("last good paragraph")];
                    }
                    let count = count.clone();
                    vec![crate::span("invalid preview").acts(|a| {
                        a.child(crate::deferred(
                            crate::Positioning::At { x: 10.0, y: 20.0 },
                            div().child(crate::component(move || {
                                count.set(count.get() + 1);
                                text("popup component")
                            })),
                        ))
                    })]
                })
            },
            200,
            150,
            1.0,
        )?;
        s.settle()?;
        s.act("add a component inside the binding", || invalid.set(true));
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| s.settle()));
        assert_eq!(setups.get(), 0, "the binding must never mount the component");
        let failure = result.expect_err("a component in a bound span layer must never disappear silently");
        assert!(failure.downcast_ref::<String>().is_some_and(|why| {
            why.contains("component in a bound span layer") && why.contains("Deferred::anchor_span (D279)")
        }));
        assert!(s.locate("last good paragraph").is_ok());
        Ok(())
    }

    #[test]
    fn gui_span_static_layer_expands_its_component_and_keeps_atomic_inlines() -> Result<(), ScenarioError> {
        let mut s = Scenario::measuring(
            || {
                text("first ")
                    .span(crate::span("preview").acts(|a| {
                        a.key(1).child(crate::deferred(
                            crate::Positioning::At { x: 10.0, y: 60.0 },
                            crate::component::dynamic_view(|| true, |_| text("popup component")),
                        ))
                    }))
                    .child(div().key(1).child(text("atomic child")))
            },
            230,
            150,
            1.0,
        )?;
        s.settle()?;
        let (x, y) = s.locate("popup component")?;
        assert!(x >= 10.0 && y >= 60.0);
        assert!(s.locate("atomic child").is_ok());
        let link = s.last().walk().find(|n| n.span.is_some()).expect("acting node");
        assert_eq!(link.seg, crate::geometry::PathSeg::SpanKey(1));
        Ok(())
    }

    /// A compositor whose frames show later, as the render thread's: the
    /// commit is drawn and presented, but the screen shows `shows` until
    /// the test says the frame is up.
    struct Later<'a> {
        inner: &'a mut Headless,
        shows: Shown,
    }

    impl Compose for Later<'_> {
        fn commit(&mut self, commit: Box<crate::compositor::Commit>, overlay: Option<Scene>) {
            self.inner.commit(commit, overlay);
        }
        fn spare(&mut self) -> Option<Box<crate::compositor::Commit>> {
            Compose::spare(self.inner)
        }
        fn glyphs(&mut self, update: crate::text::GlyphUpdate) {
            Compose::glyphs(self.inner, update);
        }
        fn overlay(&mut self, overlay: Option<Scene>) {
            Compose::overlay(self.inner, overlay);
        }
        fn held(&self) -> Held {
            Compose::held(self.inner)
        }
        fn drawn(&self) -> crate::scene::Drawn {
            Compose::drawn(self.inner)
        }
        fn capture(&mut self, overlay: Option<Scene>) -> Option<Pixels> {
            Compose::capture(self.inner, overlay)
        }
        fn presented(&self) -> Shown {
            self.shows.clone()
        }
        fn begin(&mut self, at: u64) -> MainFrame {
            self.inner.begin(at)
        }
    }

    /// B laid out under a resting pointer where A was: nothing changes
    /// while the frame before still shows (the commit is not on screen),
    /// and once B's frame presents, B is hovered and A left, with no
    /// input: hover follows what the screen shows, checked when it
    /// changes, not when layout committed.
    #[test]
    fn a_box_moved_under_a_resting_pointer_is_hovered_once_its_frame_presents() {
        let swapped = crate::reactive::Signal::new(false);
        let log = std::rc::Rc::new(std::cell::RefCell::new(Vec::<String>::new()));
        let mut s = Scenario::measuring(two_boxes(swapped, &log), 400, 100, 1.0).expect("a scenario");
        s.frame("first").expect("a frame");
        s.send(Input::PointerMoved { x: 50.0, y: 20.0 });
        assert_eq!(std::mem::take(&mut *log.borrow_mut()), ["A true"]);
        s.act("swap", || swapped.set(true));
        // Committed and drawn; the screen still shows the frame before.
        let shows = s.headless.shown();
        let mut later = Later {
            inner: &mut s.headless,
            shows,
        };
        let begin = later.begin(clock::current_nanos());
        s.pipeline.draw_with(&mut later, begin, s.size, s.scale, &mut s.report);
        assert!(
            log.borrow().is_empty(),
            "B's frame is not on screen yet: {:?}",
            log.borrow()
        );
        // It presents, and nothing else comes: idle converges on it.
        let now = s.headless.shown();
        s.pipeline.converge(&now);
        let mut seen = std::mem::take(&mut *log.borrow_mut());
        seen.sort();
        assert_eq!(seen, ["A false", "B true"], "hover follows the frame on screen");
    }

    #[test]
    fn live_setup_reads_one_elapsed_time_without_telemetry() {
        assert!(!crate::field::enabled());
        let mut samples = None;
        let _handler = live(
            || {
                let before = clock::current_nanos();
                std::thread::sleep(Duration::from_millis(5));
                samples = Some((before, clock::current_nanos()));
                || div().into_element()
            },
            RunOptions::default(),
        );
        let (before, after) = samples.expect("live setup ran");
        assert_eq!(before, after, "setup uses its turn's elapsed time");
    }

    #[test]
    fn live_hover_converges_in_idle_without_telemetry() {
        assert!(!crate::field::enabled());
        let swapped = crate::reactive::Signal::new(false);
        let log = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
        let mut handler = live(|| two_boxes(swapped, &log), RunOptions::default());
        let gpu = GpuRenderer::headless().expect("a renderer");
        let mut target = Headless::new(gpu, Glyphs::for_os(), false);
        let size = (400, 100);
        handler.resized((400.0, 100.0));

        let begin = target.begin(0_u64);
        handler.frame(&mut target, begin, size, 1.0);
        handler.input(Input::PointerMoved { x: 50.0, y: 20.0 }, &target.shown());
        assert_eq!(std::mem::take(&mut *log.borrow_mut()), ["A true"]);

        swapped.set(true);
        // Make the new presentation available before the live frame call
        // returns, so the frame's own convergence would see it.
        let begin = target.begin(1_u64);
        handler.frame(&mut target, begin, size, 1.0);
        assert!(log.borrow().is_empty(), "frame converged hover: {:?}", log.borrow());

        handler.idle(&mut target);
        let mut seen = std::mem::take(&mut *log.borrow_mut());
        seen.sort();
        assert_eq!(seen, ["A false", "B true"]);
    }

    /// Boxes A and B side by side, 100 by 40, A on the left until
    /// `swapped`; each writes its hover into `log`.
    fn two_boxes(
        swapped: crate::reactive::Signal<bool>,
        log: &std::rc::Rc<std::cell::RefCell<Vec<String>>>,
    ) -> impl Fn() -> Element + Clone + 'static {
        let into = std::rc::Rc::clone(log);
        move || {
            let boxed = |who: &'static str, was_left: bool| {
                let log = std::rc::Rc::clone(&into);
                div()
                    .key(u64::from(who.as_bytes()[0]))
                    .position(Position::Absolute)
                    .left(move || if swapped.get() == was_left { 200.0 } else { 0.0 })
                    .top(0.0)
                    .width(100.0)
                    .height(40.0)
                    .on_hover(move |on| log.borrow_mut().push(format!("{who} {on}")))
            };
            div()
                .size(pct(100.0))
                .child(boxed("A", true))
                .child(boxed("B", false))
                .into_element()
        }
    }

    /// B's frame is on screen and hover followed it; then a move made
    /// while A's frame showed comes late, and is routed in A (A hovered
    /// again). With no more input, hover converges back on B, the frame
    /// on screen: an input routed in an older frame has hover worked out
    /// again in the newest.
    #[test]
    fn a_move_from_an_older_frame_leaves_hover_on_the_frame_on_screen() {
        let swapped = crate::reactive::Signal::new(false);
        let log = std::rc::Rc::new(std::cell::RefCell::new(Vec::<String>::new()));
        let mut s = Scenario::measuring(two_boxes(swapped, &log), 400, 100, 1.0).expect("a scenario");
        s.frame("first").expect("a frame");
        s.send(Input::PointerMoved { x: 50.0, y: 20.0 });
        let a = s.headless.shown();
        s.act("swap", || swapped.set(true));
        s.frame("swapped").expect("a frame");
        log.borrow_mut().clear();
        s.pipeline.input_shown(Input::PointerMoved { x: 50.0, y: 20.0 }, &a);
        let mut seen = std::mem::take(&mut *log.borrow_mut());
        seen.sort();
        assert_eq!(seen, ["A true", "B false"], "routed in the frame it came under");
        let now = s.headless.shown();
        assert!(s.pipeline.converge(&now), "worked out again in the frame on screen");
        let mut seen = std::mem::take(&mut *log.borrow_mut());
        seen.sort();
        assert_eq!(seen, ["A false", "B true"], "hover follows the frame on screen");
    }

    /// Codex r7 2: B shows, and a move made while A showed is routed late
    /// in A (A hovered); then a modifier key stamped with B is routed. It
    /// works out no hover, so hover is not taken as worked out in B: idle
    /// still converges on B.
    #[test]
    fn a_modifier_stamped_with_the_frame_on_screen_leaves_hover_to_converge() {
        let swapped = crate::reactive::Signal::new(false);
        let log = std::rc::Rc::new(std::cell::RefCell::new(Vec::<String>::new()));
        let mut s = Scenario::measuring(two_boxes(swapped, &log), 400, 100, 1.0).expect("a scenario");
        s.frame("first").expect("a frame");
        s.send(Input::PointerMoved { x: 50.0, y: 20.0 });
        let a = s.headless.shown();
        s.act("swap", || swapped.set(true));
        s.frame("swapped").expect("a frame");
        s.pipeline.input_shown(Input::PointerMoved { x: 50.0, y: 20.0 }, &a);
        log.borrow_mut().clear();
        let b = s.headless.shown();
        let shift = crate::events::Modifiers {
            shift: true,
            ..crate::events::Modifiers::default()
        };
        s.pipeline.input_shown(Input::Modifiers(shift), &b);
        assert!(log.borrow().is_empty(), "a modifier moves no hover");
        s.pipeline.converge(&b);
        let mut seen = std::mem::take(&mut *log.borrow_mut());
        seen.sort();
        assert_eq!(seen, ["A false", "B true"], "hover converges on B all the same");
    }

    /// Codex r7 3, Opus r7 nit 1: the pointer moves from over A to over B
    /// under a frame no longer kept: the move is routed nowhere, but where
    /// it went is kept, and hover is worked out there in the frame on
    /// screen, not where the pointer was before.
    #[test]
    fn a_move_from_a_frame_gone_is_hovered_where_it_went() {
        let swapped = crate::reactive::Signal::new(false);
        let log = std::rc::Rc::new(std::cell::RefCell::new(Vec::<String>::new()));
        let mut s = Scenario::measuring(two_boxes(swapped, &log), 400, 100, 1.0).expect("a scenario");
        s.frame("first").expect("a frame");
        s.send(Input::PointerMoved { x: 50.0, y: 20.0 });
        assert_eq!(std::mem::take(&mut *log.borrow_mut()), ["A true"]);
        let out = s
            .pipeline
            .input_shown(Input::PointerMoved { x: 250.0, y: 20.0 }, &Shown::Gone(1));
        assert!(log.borrow().is_empty() && !out.redraw, "routed nowhere");
        let now = s.headless.shown();
        s.pipeline.converge(&now);
        let mut seen = std::mem::take(&mut *log.borrow_mut());
        seen.sort();
        assert_eq!(seen, ["A false", "B true"], "hovered where the pointer went");
    }

    /// A press made under a frame no longer kept is dropped, not taken for
    /// a press on nothing: a popup that opened since stays open.
    /// (Retention: [`crate::compositor::RETAIN`].)
    #[test]
    fn a_press_from_a_frame_no_longer_kept_does_not_dismiss_what_opened_since() {
        let asked = std::rc::Rc::new(std::cell::Cell::new(0_u32));
        let a = std::rc::Rc::clone(&asked);
        let tree = move || {
            let a = std::rc::Rc::clone(&a);
            // The popup opens from a small trigger in the corner.
            let trigger = div().width(20.0).height(20.0).child(crate::element::deferred(
                crate::element::Positioning::At { x: 200.0, y: 10.0 },
                div()
                    .layer(crate::layer::Layer::new().on_dismiss(move |_| {
                        a.set(a.get() + 1);
                        crate::Dismiss::Close
                    }))
                    .width(100.0)
                    .height(50.0),
            ));
            div().size(pct(100.0)).child(trigger).into_element()
        };
        let mut s = Scenario::measuring(tree, 400, 100, 1.0).expect("a scenario");
        s.frame("open").expect("a frame");
        let press = Input::MouseDown { x: 100.0, y: 80.0 };
        let out = s.pipeline.input_shown(press.clone(), &Shown::Gone(1));
        assert_eq!(asked.get(), 0, "a press from a frame gone dismisses nothing");
        assert!(!out.redraw, "it is dropped");
        // The same press made under the frame on screen does dismiss it.
        let shown = s.headless.shown();
        s.pipeline.input_shown(press, &shown);
        assert_eq!(asked.get(), 1, "a press outside it in the frame shown asks it to close");
    }

    /// What a cold check forks is what it writes, over every Fork piece of
    /// engine state together (copies and undo entries, one counter): the
    /// same beside another window of a hundred interactive nodes or ten
    /// thousand.
    #[test]
    fn the_first_cold_check_on_a_thread_takes_no_signal_id_from_the_live_frames() {
        use std::hash::{BuildHasher, BuildHasherDefault, DefaultHasher};
        let next_id = |check: bool| {
            std::thread::spawn(move || {
                let n = crate::reactive::Signal::new(0_u32);
                let mut s = Scenario::measuring(
                    move || {
                        div()
                            .interaction(crate::interact::Interaction::new())
                            .child(crate::text_bound(move || n.get().to_string()))
                            .into_element()
                    },
                    100,
                    50,
                    1.0,
                )
                .expect("a scenario");
                s.check_cold(check);
                s.frame("first").expect("a frame");
                s.act("tick", || n.set(1));
                s.frame("second").expect("a frame");
                assert!(s.locate("1").is_ok());
                let next = crate::reactive::Signal::new(0_u8);
                BuildHasherDefault::<DefaultHasher>::default().hash_one(next)
            })
            .join()
            .expect("the thread ends")
        };
        assert_eq!(next_id(true), next_id(false), "the same id with the check as without");
    }

    #[cfg(debug_assertions)]
    #[test]
    fn a_cold_check_forks_what_it_writes_beside_any_other_window() {
        let work = |other: usize| {
            let mut big = Scenario::measuring(
                move || {
                    div()
                        .children((0..other).map(|i| {
                            div()
                                .size(1.0)
                                .interaction(crate::interact::Interaction::new())
                                .key(u64::try_from(i).unwrap())
                                .into_element()
                        }))
                        .into_element()
                },
                200,
                100,
                1.0,
            )
            .expect("a scenario");
            big.frame("big").expect("a frame");
            let n = crate::reactive::Signal::new(0_u32);
            let mut small = Scenario::measuring(
                move || {
                    div()
                        .interaction(crate::interact::Interaction::new())
                        .child(crate::text_bound(move || n.get().to_string()))
                        .into_element()
                },
                100,
                50,
                1.0,
            )
            .expect("a scenario");
            small.frame("first").expect("a frame");
            small.check_cold(true);
            // One checked frame first: what the thread registers as it
            // first checks (a piece first used by the check) is not the
            // work measured.
            small.act("warm", || n.set(2));
            small.frame("warm").expect("a frame");
            small.act("tick", || n.set(1));
            let before = crate::engine::fork_work_done();
            small.frame("checked").expect("a frame");
            let done = crate::engine::fork_work_done() - before;
            assert!(small.locate("1").is_ok());
            drop((small, big));
            done
        };
        let (few, many) = (work(100), work(10_000));
        assert!(few > 0, "the check forks what it writes");
        assert_eq!(few, many, "the same work however large the other window");
    }

    /// Opus nit (F1 review 9): a cold build that panics in a fork that is
    /// also dropped (it reached a site that cannot answer in one) raises
    /// its panic; the dropped sample does not skip it with the panic.
    #[test]
    #[cfg(debug_assertions)]
    fn a_dropped_cold_check_keeps_its_build_panic() {
        let mut s = Scenario::measuring(
            || {
                div()
                    .width(|| {
                        if crate::engine::forking() {
                            crate::engine::drop_fork("a test site");
                            std::panic::panic_any("the cold build fails");
                        }
                        10.0
                    })
                    .height(10.0)
            },
            100,
            50,
            1.0,
        )
        .expect("a scenario");
        s.check_cold(true);
        let caught = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| s.frame("first").map(|_| ())));
        let said = caught.expect_err("the build's panic is raised");
        // As a string: a check's payloads are (ADR-0034, S3).
        assert_eq!(
            said.downcast_ref::<String>().map(String::as_str),
            Some("the cold build fails")
        );
    }

    /// K4GREEN: the identity referee is the cold check's work, so it follows
    /// the window's check, whatever `GUI_COLD_CHECK` asked as the tree was
    /// made: a measuring test's measured pass (check off) pays nothing for
    /// it, and its cold pass (check on) is refereed. It failed under
    /// `GUI_COLD_CHECK=1` (the referee kept, 5,276 bytes a hover in
    /// `interaction`'s steady frames) and plain (none made on).
    #[test]
    #[cfg(debug_assertions)]
    fn the_identity_referee_follows_the_cold_check() {
        let n = crate::reactive::Signal::new(0_u32);
        let mut s = Scenario::measuring(
            move || {
                div()
                    .size(10.0)
                    .child(crate::text_bound(move || n.get().to_string()))
                    .into_element()
            },
            100,
            50,
            1.0,
        )
        .expect("a scenario");
        s.check_cold(false);
        assert!(
            s.pipeline.tree.referee.is_none(),
            "a window not checked keeps no referee"
        );
        s.settle().expect("a frame");
        s.check_cold(true);
        assert!(s.pipeline.tree.referee.is_some(), "a checked window is refereed");
        n.set(1);
        s.settle().expect("a frame");
        assert!(
            s.pipeline.tree.referee.as_ref().is_some_and(|r| r.frames > 0),
            "it judges the frames laid out since"
        );
        s.check_cold(false);
        assert!(s.pipeline.tree.referee.is_none(), "turned off, it goes");
    }

    /// ADR-0015 rule 12: a checker that only ever skips checks nothing, so
    /// past `SKIP_FLOOR` skips in a row it fails as a mismatch does; one
    /// skip among checked frames passes.
    #[test]
    #[cfg(debug_assertions)]
    fn a_cold_check_that_only_skips_fails() {
        let always = Rc::new(std::cell::Cell::new(true));
        let a = Rc::clone(&always);
        let n = crate::reactive::Signal::new(0_u32);
        let mut s = Scenario::measuring(
            move || {
                div()
                    .width(move || {
                        if crate::engine::forking() && a.get() {
                            crate::engine::drop_fork("a test site");
                        }
                        10.0 + f32::from(u16::try_from(n.get()).unwrap_or(0))
                    })
                    .height(10.0)
            },
            100,
            50,
            1.0,
        )
        .expect("a scenario");
        s.check_cold(true);
        // Skipped now and then: checked between, never failed.
        for i in 0..(2 * SKIP_FLOOR) {
            always.set(i % 2 == 0);
            s.act("n", || n.set(i));
            s.frame("sometimes").expect("a frame");
        }
        always.set(true);
        let caught = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            for i in 0..=SKIP_FLOOR + 1 {
                s.act("n", || n.set(1000 + i));
                drop(s.frame("always"));
            }
        }));
        let said = caught.expect_err("a checker that only skips fails");
        let said = said
            .downcast_ref::<String>()
            .cloned()
            .or_else(|| said.downcast_ref::<&str>().map(|s| (*s).to_owned()))
            .unwrap_or_default();
        assert!(said.contains("skipped"), "{said}");
    }

    /// A stale content box the layout check cannot see (the border box is
    /// the same) moves the text the live paint draws; the paint check finds
    /// it, as it compares with what the cold frame painted from its own
    /// layout, not the live layout painted again.
    #[test]
    #[cfg(debug_assertions)]
    fn a_stale_content_box_fails_the_paint_check() {
        let mut s = Scenario::measuring(
            || div().size(pct(100.0)).padding(8.0).child(text("moved")).into_element(),
            200,
            100,
            1.0,
        )
        .expect("a scenario");
        s.check_cold(true);
        s.frame("first").expect("a frame");
        let frame = s.pipeline_mut().frame_mut();
        let index = frame
            .entries()
            .find_map(|(i, n)| matches!(n.content, crate::layout::Content::Text { .. }).then_some(i))
            .expect("the text node");
        let (node, _) = frame.entry_mut(index).expect("live text entry");
        node.move_content(5.0);
        // Paint records the whole frame again, the stale box with it.
        frame.slot_changes.reset();
        let caught = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| s.frame("stale").map(|_| ())));
        let said = caught.expect_err("the paint check fails");
        let said = said
            .downcast_ref::<String>()
            .cloned()
            .or_else(|| said.downcast_ref::<&str>().map(ToString::to_string))
            .unwrap_or_default();
        assert!(
            said.contains("incremental paint"),
            "the paint check, not the layout one: {said}"
        );
    }

    #[test]
    fn group_layers_are_given_back_once_no_group_paints() {
        let show = crate::reactive::Signal::new(true);
        let shown = show;
        let mut s = Scenario::measuring(
            move || {
                let groups = crate::component::show(
                    move || shown.get(),
                    || {
                        // A faded box inside a faded box, each over what it
                        // holds: two layers at once.
                        div()
                            .opacity(0.5)
                            .background(Color::BLACK)
                            .child(div().opacity(0.5).background(Color::WHITE).child(text("nested")))
                    },
                );
                div().size(pct(100.0)).child(groups).into_element()
            },
            200,
            100,
            1.0,
        )
        .expect("a scenario");
        s.frame("groups").expect("a frame");
        assert_eq!(s.footprint().layers.count, 2, "two groups paint at once");
        s.frame("again").expect("a frame");
        assert_eq!(s.footprint().layers.count, 2, "kept while they paint");
        s.act("hide", || show.set(false));
        s.frame("gone").expect("a frame");
        assert_eq!(s.footprint().layers.count, 0, "given back once no group paints");
    }

    /// ADR-0020: edges snap to device pixels only under translation; inside
    /// a scaled group they keep their fractions, so a zoom moves them smoothly.
    #[test]
    fn only_untransformed_boxes_snap_to_device_pixels() {
        let box_at = || {
            div()
                .margin_left(41.2)
                .margin_top(18.4)
                .width(20.2)
                .height(8.0)
                .background(Color::BLACK)
        };
        let mut s = Scenario::measuring(
            move || {
                div()
                    .size(pct(100.0))
                    .child(box_at())
                    .child(div().scale(1.37).child(box_at()))
                    .into_element()
            },
            200,
            100,
            1.0,
        )
        .expect("a scenario");
        s.frame("one").expect("a frame");
        let rects = |items: &[Item]| -> Vec<Bounds> {
            items
                .iter()
                .filter_map(|i| match i {
                    Item::Rect { bounds, .. } | Item::RoundedRect { bounds, .. } => Some(*bounds),
                    _ => None,
                })
                .collect()
        };
        let scene = s.pipeline.painter.scene();
        let under = |scaled: bool| -> Vec<Item> {
            scene
                .chunks
                .iter()
                .filter(|c| (c.state.effect != 0) == scaled)
                .flat_map(|c| c.display.items.iter().cloned())
                .collect()
        };
        let flat = rects(&under(false));
        assert!(
            flat.iter().all(|b| b.x.fract() == 0.0 && b.right().fract() == 0.0),
            "snapped: {flat:?}"
        );
        let inside = rects(&under(true));
        assert!(
            inside.iter().any(|b| b.x.fract() != 0.0),
            "fractional under a scale: {inside:?}"
        );
    }

    #[test]
    fn the_hud_names_the_last_update_in_short() {
        assert_eq!(
            short_causes(&["click (38,569) -> 0/0/1 sidebar-menu-button: Div #f5f5f5".to_owned()]),
            "click sidebar-menu-button"
        );
        assert_eq!(short_causes(&["resize 800x600".to_owned()]), "resize 800x600");
    }

    #[test]
    fn the_hud_is_four_lines_that_fit_a_small_window() {
        let mut s = Scenario::measuring(
            || div().size(pct(100.0)).child(text("hello")).into_element(),
            480,
            320,
            1.0,
        )
        .expect("a scenario");
        let report = s.frame("one").expect("a frame");
        let mut history = History::default();
        history.push(&report);
        let lines = history.lines(&report, 0);
        for line in &lines {
            assert!(line.chars().count() <= 64, "{line:?} is too long for the HUD");
        }
        if let Some(path) = std::env::var_os("GUI_HUD_PNG") {
            let scene = s.pipeline.painter.scene();
            let hud = record_hud(scene.size, scene.scale, &mut s.pipeline.text, &lines, &history.times());
            let pixmap = s.headless.capture(Some(&hud)).expect("read back");
            pixmap.save_png(path).expect("written");
        }
    }

    /// A pass writes boxes in place, then a later pass of the same frame
    /// (a post-layout hook's) rebuilds the frame over them: the frame
    /// report's diff still compares them with what was painted, the box they
    /// had then and that one was repainted.
    #[test]
    fn the_frame_report_diff_sees_writes_in_place_a_later_rebuild_covers() {
        use crate::inspect::Change;
        let (run, more) = (crate::reactive::Signal::new(false), crate::reactive::Signal::new(false));
        let mut s = Scenario::measuring(
            move || {
                crate::Effect::new(move || {
                    if run.get() && !more.get_untracked() {
                        crate::component::after_layout(move || more.set(true));
                    }
                });
                div()
                    .child(
                        div()
                            .named("grown")
                            .width(move || if run.get() { 30.0 } else { 20.0 })
                            .height(5.0),
                    )
                    .child(
                        div()
                            .named("painted")
                            .size(5.0)
                            .background(move || if run.get() { Color::BLACK } else { Color::WHITE }),
                    )
                    .child(crate::component::show(
                        move || more.get(),
                        || div().named("added").size(5.0),
                    ))
                    .into_element()
            },
            200,
            100,
            1.0,
        )
        .expect("a scenario");
        s.frame("still").expect("a frame");
        let was = |name: &str| {
            s.pipeline
                .frame()
                .walk()
                .find(|n| n.name == Some(name))
                .map(|n| n.bounds(crate::inspect::OUTSIDE))
                .expect("a node")
        };
        let (grown, painted) = (was("grown"), was("painted"));
        let epoch = s.pipeline.frame().epoch();
        s.act("run", || run.set(true));
        s.frame("run").expect("a frame");
        assert_ne!(s.pipeline.frame().epoch(), epoch, "a later pass rebuilt the frame");
        let diff = s.pipeline.last_diff();
        let of = |name: &str| {
            let mut found = diff.changes.iter().filter(|c| c.what.to_string().starts_with(name));
            let c = found.next().map(|c| c.change.clone());
            assert!(found.next().is_none(), "{name} once");
            c
        };
        assert!(
            matches!(of("grown"), Some(Change::Updated { before, after, .. })
                if before == grown && after.width == 30.0),
            "{diff}"
        );
        assert!(
            matches!(of("painted"), Some(Change::Updated { before, after, repainted: true })
                if before == painted && after == painted),
            "{diff}"
        );
        assert!(matches!(of("added"), Some(Change::Added { .. })), "{diff}");
        assert_eq!(diff.changes.len(), 3, "{diff}");
    }

    /// One frame's passes may log more than the change log keeps, a trim
    /// dropping what the frame report had not read: its diff still holds
    /// every node that changed, as a comparison of the frames does.
    #[test]
    fn the_frame_report_diff_is_whole_when_a_frame_logs_more_than_the_log_keeps() {
        let (run, step) = (crate::reactive::Signal::new(false), crate::reactive::Signal::new(0_u16));
        let mut s = Scenario::measuring(
            move || {
                // Each pass moves every box again (a post hook writes the
                // step), up to the passes a frame takes.
                crate::Effect::new(move || {
                    if run.get() {
                        let n = step.get();
                        crate::component::after_layout(move || step.set(n + 1));
                    }
                });
                div()
                    .children((0..100).map(|_| {
                        div()
                            .width(move || 10.0 + f32::from(step.get()))
                            .height(2.0)
                            .child(div().width(pct(100.0)).height(1.0))
                    }))
                    .into_element()
            },
            400,
            300,
            1.0,
        )
        .expect("a scenario");
        s.frame("still").expect("a frame");
        let was = s.pipeline.frame().walk().cloned().collect::<Vec<_>>();
        let epoch = s.pipeline.frame().epoch();
        let end = s.pipeline.frame().slot_changes.end();
        s.act("run", || run.set(true));
        s.frame("run").expect("a frame");
        let frame = s.pipeline.frame();
        assert_eq!(frame.epoch(), epoch, "written in place");
        assert!(
            frame.slot_changes.discarded() > end,
            "a trim dropped entries the frame report had not read"
        );
        let whole = crate::inspect::diff(&was, &frame.snapshot());
        assert!(whole.changes.len() >= 200, "every box and its child moved");
        let key = |d: &LayoutDiff| {
            let mut k: Vec<String> = d.changes.iter().map(|c| format!("{} {:?}", c.id, c.change)).collect();
            k.sort();
            k
        };
        // What was written in place shows as repainted; the boxes alone
        // are compared.
        let boxes = |d: &LayoutDiff| -> Vec<String> {
            key(d)
                .into_iter()
                .map(|k| k.replace("repainted: true", "repainted: false"))
                .collect()
        };
        assert_eq!(boxes(s.pipeline.last_diff()), boxes(&whole));
    }

    /// The debug overlay's labels are in a face the page never draws, so the
    /// first screenshot with it brings the face, and the text a later frame
    /// lays out in another face is still drawn in its own.
    #[test]
    fn the_first_screenshot_with_the_overlay_has_readable_labels() -> Result<(), ScenarioError> {
        let hovered = |overlay: bool| -> Result<(Pixels, Pixels), ScenarioError> {
            let more = crate::reactive::Signal::labeled("more", false);
            let mut s = Scenario::measuring(
                move || {
                    crate::div()
                        .size(pct(100.0))
                        .padding(24.0)
                        .background(crate::Color::WHITE)
                        .child(crate::element::text("Order total"))
                        .child(crate::element::text_bound(move || {
                            if more.get() {
                                "đơn hàng 注文".to_owned()
                            } else {
                                String::new()
                            }
                        }))
                        .into_element()
                },
                480,
                240,
                2.0,
            )?;
            s.settle()?;
            s.hover(40.0, 34.0);
            s.settle()?;
            let first = s.shot(overlay)?;
            more.set(true);
            s.settle()?;
            Ok((first, s.shot(false)?))
        };
        let (labelled, after) = hovered(true)?;
        let label = |p: &Pixels| p.data().chunks(4).filter(|c| *c == [0xcd, 0xd6, 0xf4, 0xff]).count();
        assert!(
            label(&labelled) > 50,
            "{} pixels in the labels' colour",
            label(&labelled)
        );
        assert_eq!(after.data(), hovered(false)?.1.data(), "the page's text after it");
        Ok(())
    }

    /// The box a comment is typed in is drawn over the frame, beside the node
    /// it is about and inside the window, and leaves nothing behind.
    #[test]
    fn a_comment_is_typed_beside_its_node_and_inside_the_window() -> Result<(), ScenarioError> {
        let mut s = Scenario::measuring(
            || {
                crate::div()
                    .size(pct(100.0))
                    .padding(24.0)
                    .background(crate::Color::WHITE)
                    .child(crate::element::text("Order total"))
                    .into_element()
            },
            480,
            240,
            2.0,
        )?;
        s.settle()?;
        let plain = s.shot(false)?;
        let mut over = |node: crate::Bounds, typed: Option<&str>| -> Result<_, ScenarioError> {
            let view = CommentView {
                sent: 1,
                node: Some((node, "@0/0 Text \"Order total\"".to_owned())),
                typed: typed.map(str::to_owned),
            };
            let area = s.pipeline.record_comment(Some(&view));
            s.pipeline.act("comment", || {});
            s.settle()?;
            let scene = s.pipeline.overlays((960, 480), 2.0);
            Ok((area, Compose::capture(&mut s.headless, scene).expect("the frame")))
        };
        let node = |y| crate::Bounds {
            x: 24.0,
            y,
            width: 432.0,
            height: 24.0,
        };
        let (none, _) = over(node(24.0), None)?;
        assert_eq!(none, None, "no box until a node is picked");
        let (below, shot) = over(
            node(24.0),
            Some("make this bolder, đậm hơn một chút so với các dòng bên dưới"),
        )?;
        let below = below.expect("a box");
        assert!(below.y >= 48.0 && below.height > 50.0, "below it, two lines: {below}");
        assert_ne!(shot.data(), plain.data());
        // The keys are said in a face the page itself never draws.
        let bright = |y: u32| {
            (0..700)
                .filter(|&x| shot.pixel(x, y).is_some_and(|p| p[0] > 150))
                .count()
        };
        assert!((440..475).map(bright).sum::<usize>() > 200, "the help is readable");
        let (above, _) = over(node(200.0), Some("x"))?;
        let above = above.expect("a box");
        assert!(
            above.bottom() <= 200.0 && above.y >= 0.0,
            "above it at the end: {above}"
        );
        s.pipeline.record_comment(None);
        assert!(
            s.pipeline.overlays((960, 480), 2.0).is_none(),
            "nothing left over the frame"
        );
        Ok(())
    }
}
