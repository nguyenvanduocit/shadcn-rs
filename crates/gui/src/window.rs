//! The native window on three threads (ADR-0015).
//!
//! - The **platform thread** (the main thread, as winit and AccessKit want)
//!   runs the event loop, the accessibility adapter, the input method and
//!   the cursor. It stamps each event with when it arrived and what was on
//!   screen then (`Presented`), and forwards it: the wheel to the render
//!   thread, everything else to the UI thread. It never runs component
//!   code, layout or GPU work.
//! - The **UI thread** owns the reactive runtime (thread-local, `!Send`),
//!   the components, layout, paint recording, hit testing and the
//!   accessibility tree. It runs a frame when the render thread grants one
//!   and commits what changed.
//! - The **render thread** ([`crate::compositor`]) owns the GPU, the
//!   committed scene and the atlases, scrolls and moves what it can by
//!   itself, and draws at the display's rate.
//!
//! Positions handed on are logical pixels; the surface is physical.
//!
//! Where the compositor leaves the window's decorations to the client
//! (Wayland without server-side decorations), the window draws its own
//! ([`decoration`]): the platform thread finds that out and carries out
//! what they ask, the UI thread lays them out and hit-tests the edges.

pub mod decoration;

pub use decoration::{Chrome, Edge, WindowAction};
pub use winit::raw_window_handle::RawWindowHandle;

use std::cell::RefCell;
use std::collections::VecDeque;
use std::rc::Rc;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender, TryRecvError};
use std::sync::{Arc, Mutex, PoisonError};
use web_time::{Duration, Instant};

use gui_display::speech;
use winit::application::ApplicationHandler;
use winit::dpi::{LogicalPosition, LogicalSize};
use winit::event::{DeviceId, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop, EventLoopProxy};
use winit::keyboard::{NativeKeyCode, PhysicalKey};
use winit::raw_window_handle::HasWindowHandle;
use winit::window::{CursorIcon, Window, WindowAttributes, WindowId};

use crate::clock;
use crate::compositor::input_log::{self, Recorder, Routed, Router, Told as Said};
use crate::compositor::resize;
use crate::compositor::thread::{Feedback, Forwarding, FrameCallbacks, FrameStat, FromRender, Pace, ToRender};
use crate::compositor::{Commit, Compose, MainFrame, Pulled, Seen, Shown};
use crate::convert::{f64_to_f32, u32_to_f32};
use crate::events::{ImeEvent, KeyEvent, Modifiers, TouchEvent};
use crate::gpu::GpuRenderer;
use crate::image::Pixels;
use crate::interact::{ImeTarget, Loupe, TypedInto};
use crate::priority::{self, Applied, ThreadType};
use crate::scene::{Drawn, Held, Scene};
use crate::services::Service;
use crate::style::Cursor;
use crate::text::GlyphUpdate;
#[cfg(not(target_arch = "wasm32"))]
use crate::{
    compositor::{Compositor, thread::RenderThread},
    text::Glyphs,
};

/// Input the window passes to its [`WindowHandler`], in logical pixels.
#[derive(Clone, Debug, PartialEq)]
pub enum Input {
    /// The pointer moved to a position in window coordinates.
    PointerMoved {
        /// Horizontal position from the left edge in logical pixels.
        x: f32,
        /// Vertical position from the top edge in logical pixels.
        y: f32,
    },
    /// The pointer left the window and no longer designates a hovered node.
    PointerLeft,
    /// The window lost keyboard focus. Held keys release in press order,
    /// then the window cancels its pointer captures.
    Blur,
    /// The primary pointer button was pressed at this position.
    MouseDown {
        /// Horizontal position from the left edge in logical pixels.
        x: f32,
        /// Vertical position from the top edge in logical pixels.
        y: f32,
    },
    /// The primary pointer button was released at this position.
    MouseUp {
        /// Horizontal position from the left edge in logical pixels.
        x: f32,
        /// Vertical position from the top edge in logical pixels.
        y: f32,
    },
    /// A button other than the primary went down: the secondary (right)
    /// one, the middle one, or another (back, forward). Only a press counts;
    /// their releases do nothing in `gui`.
    ButtonDown {
        /// Horizontal position from the left edge in logical pixels.
        x: f32,
        /// Vertical position from the top edge in logical pixels.
        y: f32,
        /// Which non-primary button was pressed.
        button: crate::layer::PointerButton,
    },
    /// Scroll by this many pixels (positive moves the content up / left)
    /// on the UI thread: the devtools' wheel. The platform's wheel scrolls
    /// on the render thread ([`crate::compositor`]).
    Wheel {
        /// Horizontal scroll distance in logical pixels. Positive moves content left.
        dx: f32,
        /// Vertical scroll distance in logical pixels. Positive moves content up.
        dy: f32,
    },
    /// The platform's wheel at `(x, y)`, which the render thread hands on
    /// (it is over a wheel handler): routed from where it was, under the
    /// frame it came under, whatever the mouse did since.
    WheelAt {
        /// Where and when, and its place in its gesture: the UI latches
        /// a gesture as the compositor does.
        step: crate::compositor::WheelStep,
        /// Horizontal scroll distance in logical pixels. Positive moves content left.
        dx: f32,
        /// Vertical scroll distance in logical pixels. Positive moves content up.
        dy: f32,
        /// The node it was over in that frame, which it goes to while it
        /// is there.
        target: Option<crate::compositor::HitTarget>,
    },
    /// Deliver a key press (including auto-repeat) to the focused target.
    Key(KeyEvent),
    /// Release a held key through the focused path and then the layer floor.
    KeyUp(KeyEvent),
    /// A finger or a pen touched, moved, lifted or was taken away.
    Touch(TouchEvent),
    /// An input method composed or committed text.
    Ime(ImeEvent),
    /// Assistive technology asked a node to act (press, focus, set its value).
    Act(accesskit::ActionRequest),
    /// Replace the set of held keyboard modifiers.
    Modifiers(Modifiers),
    /// Files another app drags came over the window (`true`), or left it
    /// or were dropped (`false`).
    FilesHovered(bool),
    /// Files another app dragged were dropped at this position, all in one
    /// drop: to the nearest [`crate::Div::on_drop_files`] under it.
    FilesDropped {
        /// Horizontal position from the left edge in logical pixels.
        x: f32,
        /// Vertical position from the top edge in logical pixels.
        y: f32,
        /// The files' paths, in the order the platform told them.
        paths: Vec<std::path::PathBuf>,
    },
}

impl Input {
    /// The platform's wheel, sent the UI while the compositor cannot
    /// scroll ([`Forwarding`], ADR-0033): where it was, its kind and its
    /// place in its gesture kept, as the render thread would have handed
    /// it on; the UI routes it from what is at its point.
    pub(crate) fn diverted_wheel(
        point: (f32, f32),
        delta: (f32, f32),
        at: Instant,
        precise: bool,
        phase: crate::compositor::WheelPhase,
    ) -> Self {
        Self::WheelAt {
            step: crate::compositor::WheelStep {
                point,
                time: clock::nanos(at),
                precise,
                phase,
                gesture: None,
            },
            dx: delta.0,
            dy: delta.1,
            target: None,
        }
    }
}

/// When the UI should run its next frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct Wake {
    /// Request a frame to redraw the window.
    pub redraw: bool,
    /// Run the next frame too: something the UI lays out moves.
    pub animating: bool,
    /// Earliest timer deadline at which the UI needs another turn.
    pub next_timer: Option<Instant>,
}

/// What runs on the UI thread.
pub trait WindowHandler {
    /// Run the frame `begin` grants, `size` physical pixels at `scale`
    /// (physical pixels per logical pixel), and commit it to `target`.
    fn frame(&mut self, target: &mut dyn Compose, begin: MainFrame, size: (u32, u32), scale: f32);
    #[doc(hidden)]
    fn frame_with_access(
        &mut self,
        target: &mut dyn Compose,
        begin: MainFrame,
        size: (u32, u32),
        scale: f32,
        title: Option<&str>,
    ) -> Option<accesskit::TreeUpdate> {
        self.frame(target, begin, size, scale);
        title.map(|title| self.access_update(scale, title))
    }
    /// The report of the main frame just built, when available.
    #[doc(hidden)]
    fn field_report(&self) -> Option<&crate::inspect::FrameReport> {
        None
    }
    /// Take in what the compositor scrolled that the render thread handed
    /// on with the input or frame it rides with (ADR-0033): before that
    /// input is handled. Return `true` when a frame must follow.
    fn take_scroll(&mut self, pulled: Pulled) -> bool;
    /// Go on with the wheel gesture the compositor latched to a container,
    /// handed on as input stops going through it (ADR-0033): the rest of
    /// that gesture, which the UI scrolls, stays on that container.
    fn take_gesture(&mut self, gesture: crate::compositor::HandedGesture);
    /// Hand the wheel gesture under way back as input comes through the
    /// compositor again (ADR-0033): one side latches a gesture at a time.
    /// The handler latches none it hands, unless it keeps it (`.1`).
    fn hand_gesture(&mut self) -> Option<crate::compositor::HandedGesture> {
        None
    }
    /// React to `input`, which arrived while `presented` was on screen.
    /// Return `true` when a frame must follow.
    fn input(&mut self, input: Input, presented: &Shown) -> bool;
    /// A scroll gesture ended, its last frame shown (ADR-0051 §7): one
    /// unit, for an input observer.
    fn scroll_gesture(&mut self, _gesture: crate::observe::ScrollGesture) {}
    /// Deliver the one value another thread sent the mailbox at `at`,
    /// here in the input's order (ADR-0033). Return `true` when a frame
    /// must follow.
    fn mail(&mut self, at: crate::mailbox::Address) -> bool {
        crate::mailbox::deliver_one(at, std::time::Duration::ZERO).got()
    }
    /// The final mailbox sender went. Release the handler when all values
    /// have been delivered. Return `true` when a frame must follow.
    fn mail_ended(&mut self, at: crate::mailbox::Address) -> bool {
        crate::mailbox::let_go(at)
    }
    /// The cursor to show where the pointer is.
    fn cursor(&self) -> Cursor;
    /// Where an input method may type, after the last frame; `None` turns
    /// the input method off.
    fn ime_target(&mut self) -> Option<ImeTarget>;
    /// All that a phone's keyboard typed up to `number` was handled.
    fn typed(&mut self, _number: u64) {}
    /// The text a phone's keyboard types into, after the last frame; `None`
    /// where it is as it was last told.
    fn typed_into(&mut self) -> Option<TypedInto> {
        None
    }
    /// What the system's magnifier shows as a finger selects text, after the
    /// last frame; `None` while none does.
    fn loupe(&mut self) -> Option<Loupe> {
        None
    }
    /// What a screen reader must be told of the last frame, at `scale`:
    /// what changed since the last update, the whole tree after a reset.
    fn access_update(&mut self, scale: f32, title: &str) -> accesskit::TreeUpdate;

    /// Another access delta is ready, independently of rendering.
    fn next_access_delta(&mut self) -> Option<accesskit::TreeUpdate> {
        None
    }
    /// The screen reader connected again or went away: the next update is
    /// the whole tree.
    fn access_reset(&mut self);
    /// Run due work and say when to run the next frame. `target` is where
    /// frames go (the devtools read frames back through it).
    fn idle(&mut self, target: &mut dyn Compose) -> Wake;
    /// The window took focus again: settings the user may have changed
    /// meanwhile (text smoothing) are read again. Whether to redraw.
    fn focused(&mut self) -> bool;
    /// The platform told how soon a press follows the last to be a double
    /// click, as the user set it.
    fn double_click_time(&mut self, _time: std::time::Duration) {}
    /// The platform told the window is `size` logical pixels: written, in
    /// a turn of the window (ADR-0015), to what reads its size. A handler
    /// with no window signals (a test's) takes nothing.
    fn resized(&mut self, _size: (f32, f32)) {}
    /// The platform told the window can (or cannot) be seen, as
    /// [`Self::resized`].
    fn visible(&mut self, _visible: bool) {}
    /// The speech recognizer says `heard` of a session or a check, as
    /// [`Self::resized`].
    fn speech(&mut self, _id: u64, _heard: crate::speech::Heard) {}
    /// The render thread was rebuilt and holds nothing (ADR-0015's
    /// invariant 7): the next frame must commit everything.
    fn renderer_lost(&mut self);
    /// The window's decorations changed: whether it draws its own, and the
    /// state they show ([`decoration::decorate`] lays them out). Whether to redraw.
    fn chrome(&mut self, chrome: Chrome) -> bool;
    /// What the window's own decorations asked of the platform since the
    /// last call (a move, a resize, maximize, close), oldest first.
    fn window_actions(&mut self) -> Vec<WindowAction>;
}

/// The UI loop can open the app's pipeline for timers before dispatching a message.
pub(crate) trait UiHandler {
    fn window(&mut self) -> &mut dyn WindowHandler;
    fn drain_timers(&mut self) -> bool {
        clock::run_due_timers()
    }

    /// An idle turn, on the clock the loop's caller chose ([`clock::TurnClock`]).
    fn idle(&mut self, target: &mut dyn Compose, turn_clock: clock::TurnClock) -> Wake {
        let (_turn, _) = turn_clock.begin();
        self.window().idle(target)
    }

    fn mail_end_can_run(&self, _at: crate::mailbox::Address) -> bool {
        true
    }

    /// Whether a devtools request waits for a frame (ADR-0056): told to the
    /// render thread, which draws a hidden window's frames offscreen
    /// meanwhile.
    fn inspecting(&self) -> bool {
        false
    }
}

impl UiHandler for Box<dyn WindowHandler> {
    fn window(&mut self) -> &mut dyn WindowHandler {
        self.as_mut()
    }
}

#[cfg(test)]
impl UiHandler for &mut dyn WindowHandler {
    fn window(&mut self) -> &mut dyn WindowHandler {
        *self
    }
}

pub(crate) enum UiStart {
    App(Box<dyn FnOnce() -> Box<dyn UiHandler> + Send>),
    Custom(Box<dyn FnOnce() -> Box<dyn WindowHandler> + Send>),
}

impl UiStart {
    fn start(self) -> Box<dyn UiHandler> {
        match self {
            Self::App(start) => start(),
            Self::Custom(start) => {
                let at = Instant::now();
                let _turn = clock::Turn::at(at);
                crate::field::turn(at);
                Box::new(start())
            }
        }
    }
}

/// What the UI thread is told.
pub(crate) enum ToUi {
    /// An event, when it arrived (for a drag's resampling alone), what the
    /// compositor scrolled that rides with it (ADR-0033: the render thread
    /// hands every input on; straight from the platform, nothing), and
    /// what was on screen then.
    #[cfg(test)]
    Input(Input, Instant, Pulled, Seen),
    /// Its number among the render thread's inputs
    /// ([`FromRender::Input`]), and whether its handling must acknowledge diversion.
    RoutedInput(Input, Instant, Pulled, Seen, Option<input_log::Event>, u32, bool),
    /// What the platform told of its window, in one order with the input
    /// (ADR-0033), and what the compositor scrolled that rides with it.
    Told(input_log::Told, Pulled, Option<input_log::StampedEvent>),
    Render(FromRender),
    Frame(MainFrame, Option<Instant>),
    /// The mailbox at this address has a value, in one order with the
    /// input (ADR-0033), and what the compositor scrolled that rides with it.
    Mail(crate::mailbox::Address, Pulled, Option<Instant>),
    /// The final sender went, after the mailbox's value notifications.
    MailEnded(crate::mailbox::Address, Option<Instant>),
    SlowInput(Duration),
    /// How an open the platform was handed ([`ToPlatform::OpenUrl`]) went.
    Opened(u64, crate::open::Opened),
    /// What a chooser the platform was handed ([`ToPlatform::Pick`]) gave.
    Picked(u64, crate::pick::Picked),
    Record(Instant, input_log::Line),
    RecordEvent(input_log::StampedEvent),
    /// The app stops (an offscreen window dropped, a test's end).
    Quit,
}

// The carried recovery stamp grows both enums from 264 to 280 bytes on macOS arm64 (D303).
#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
const _: () = {
    assert!(std::mem::size_of::<ToUi>() == 280);
    assert!(std::mem::size_of::<FromRender>() == 280);
};

/// What the UI thread tells the platform thread.
#[derive(Debug)]
pub(crate) enum ToPlatform {
    Cursor(CursorIcon),
    /// The window's own decorations ask the platform to move, resize,
    /// maximize or close the window.
    Window(WindowAction),
    /// The render thread could not go on, and why: said, and the app's
    /// exit marked failed; the window stays, the UI taking its input
    /// straight (ADR-0033), until it is closed.
    RenderFailed(String),
    Ime(Option<ImeTarget>),
    Access(Box<accesskit::TreeUpdate>),
    /// Open this URL with the system's handler for it (iOS opens URLs from
    /// the main thread only; [`crate::open`]); how it went comes back as
    /// [`ToUi::Opened`] under the id.
    OpenUrl(u64, String),
    /// Show the system's file chooser ([`crate::pick`]), from the main
    /// thread as AppKit and UIKit ask; what it gave comes back as
    /// [`ToUi::Picked`] under the id.
    Pick(u64, crate::pick::Ask),
    /// Ask the system's speech recognizer ([`crate::speech`]); what it says
    /// comes back as [`Said::Speech`] under the ask's number.
    Speech(crate::speech::Ask),
    /// Play the tick of a selection that changed ([`crate::haptic`]).
    SelectionHaptic,
    /// Have the system look a selected text up, or share it.
    Service(crate::services::Asked),
    /// Show the system's magnifier there, or put it away.
    Loupe(Option<Loupe>),
    /// A phone's keyboard types into this text now, told before the
    /// [`Self::Ime`] that brings the keyboard up.
    TypedInto(TypedInto),
}

/// What reaches the event loop from elsewhere: the accessibility adapter,
/// or the UI thread.
#[derive(Debug)]
pub(crate) enum UserEvent {
    Access(accesskit_winit::Event),
    Ui(ToPlatform),
    /// The displays have something to take in (ADR-0029): an output came,
    /// went or changed, or a vsync source is to be started or stopped.
    Display,
    /// The window's scroll tap took an event ([`gui_display::tap_scrolls`]):
    /// a wake, should no other event take it in first.
    Scrolled,
    /// A renewed surface can have Metal layers the platform has not pinned yet.
    SurfaceRemade,
    /// Present a drawable that main took too late for the resize transaction.
    #[cfg(any(target_os = "macos", windows))]
    PresentLateResize,
    /// The render thread retired a lost Metal surface. AppKit creates its replacement.
    #[cfg(target_os = "macos")]
    MakeSurface,
    /// The application became active (`true`) or stopped being active
    /// ([`gui_display::watch_activity`]).
    Activity(bool),
    /// The on-screen keyboard moved to this frame on the screen
    /// ([`gui_display::watch_keyboard`]).
    Keyboard(gui_display::KeyboardFrame),
    /// The on-screen keyboard typed this, the thing of this number
    /// ([`gui_display::typing`]).
    Typed(u64, Vec<gui_display::typing::Typed>),
    /// A callback of the speech recognizer said this, to be judged on this
    /// thread ([`speech::Recognizer::step`]).
    Speech(speech::Step),
    /// The user asked the running app to reopen, a click on its Dock icon
    /// ([`gui_display::on_reopen`]): a hidden window shows again.
    Reopen,
    /// A double click on a part of the window marked to move it: the
    /// title-bar action is queued now, a turn of the loop after the press,
    /// and runs once winit's handler has returned
    /// (`gui_display::title_bar_double_click`).
    #[cfg(target_os = "macos")]
    TitleBarDoubleClick,
}

impl From<accesskit_winit::Event> for UserEvent {
    fn from(event: accesskit_winit::Event) -> Self {
        Self::Access(event)
    }
}

/// The UI thread's way to the render thread: each commit is sent behind
/// its `Arc`s, never waited for.
pub(crate) struct RenderLink {
    tx: Sender<ToRender>,
    feedback: Feedback,
    presented: Arc<crate::compositor::OnScreen>,
    /// The last commit the render thread applied and sent back.
    spare: Option<Box<Commit>>,
    /// Each input as the UI takes it to handle, and how long after it was
    /// stamped (an offscreen run's measure, [`Offscreen::take_input_latencies`]).
    latency: Option<InputLatencies>,
}

/// Inputs and how long each took from its stamp to the UI taking it.
type InputLatencies = Arc<Mutex<Vec<(Input, Duration)>>>;

impl Compose for RenderLink {
    fn commit(&mut self, commit: Box<Commit>, overlay: Option<Scene>) {
        // Past the render thread's end (ADR-0033, [`FromRender::Failed`])
        // nothing takes it and no spare comes back: it is the next frame's
        // spare, so no frame makes its commit afresh (issue 15).
        if let Err(mpsc::SendError(ToRender::Commit(commit, _))) = self.tx.send(ToRender::Commit(commit, overlay)) {
            self.spare = Some(commit);
        }
    }

    fn spare(&mut self) -> Option<Box<Commit>> {
        self.spare.take()
    }

    fn glyphs(&mut self, update: GlyphUpdate) {
        self.tx.send(ToRender::Glyphs(update)).ok();
    }

    fn overlay(&mut self, overlay: Option<Scene>) {
        self.tx.send(ToRender::Overlay(overlay)).ok();
    }

    fn held(&self) -> Held {
        self.feedback.held
    }

    fn drawn(&self) -> Drawn {
        self.feedback.drawn
    }

    fn capture(&mut self, overlay: Option<Scene>) -> Option<Pixels> {
        // The devtools' screenshot: the one time the UI waits for the render thread.
        let (tx, rx) = mpsc::channel();
        self.tx.send(ToRender::Capture(overlay, tx)).ok()?;
        rx.recv_timeout(Duration::from_secs(5)).ok().flatten()
    }

    fn presented(&self) -> Shown {
        self.presented.now()
    }

    fn shown_and_next(&self) -> (Shown, Option<u64>) {
        self.presented.sample(clock::nanos(Instant::now()))
    }

    fn begin(&mut self, at: u64) -> MainFrame {
        MainFrame::at(at)
    }
}

/// What the render thread hands on, as the UI handles it: input with what
/// rides with it, alike whether it came through the render thread or, while
/// that cannot serve, straight from the platform ([`Forwarding`]).
fn as_handled(msg: ToUi) -> ToUi {
    match msg {
        ToUi::Render(FromRender::Begin(token)) => ToUi::Frame(token, None),
        ToUi::Render(FromRender::Grant(token, at)) => ToUi::Frame(token, Some(at)),
        ToUi::Render(FromRender::Input {
            input,
            at,
            sent: _,
            shown,
            pulled,
            event,
            seq,
            recovery,
        }) => ToUi::RoutedInput(input, at, pulled, shown, event, seq, recovery),
        ToUi::Render(FromRender::Told { told, pulled, record }) => ToUi::Told(told, pulled, record),
        ToUi::Render(FromRender::Mail {
            at,
            rung: crate::mailbox::Rung::Ended,
            stamp,
            ..
        }) => ToUi::MailEnded(at, stamp),
        ToUi::Render(FromRender::Mail { at, pulled, stamp, .. }) => ToUi::Mail(at, pulled, stamp),
        #[cfg(test)]
        ToUi::Input(input, at, pulled, shown) => ToUi::RoutedInput(input, at, pulled, shown, None, 0, false),
        other => other,
    }
}

fn start_ui_turn(
    handler: &mut dyn UiHandler,
    wants: &mut bool,
    turn_clock: clock::TurnClock,
) -> (clock::Turn, Instant) {
    // The instant the turn reads is the one its log line records.
    let (turn, at) = turn_clock.begin();
    crate::field::turn(at);
    if clock::timers_due() {
        *wants |= handler.drain_timers();
    }
    (turn, at)
}

fn held_work_turn(
    handler: &mut dyn UiHandler,
    wants: &mut bool,
    pending: Option<HeldMove>,
    pulled_scroll: bool,
    turn_clock: clock::TurnClock,
) -> Option<(clock::Turn, Instant)> {
    (pending.is_some() || pulled_scroll).then(|| start_ui_turn(handler, wants, turn_clock))
}

fn quit_turn(handler: &mut dyn UiHandler, wants: &mut bool, turn_clock: clock::TurnClock) -> clock::Turn {
    let (turn, at) = start_ui_turn(handler, wants, turn_clock);
    crate::field::record(at, input_log::Line::Event(input_log::Event::Told(Said::Quit)));
    turn
}

/// Pointer moves while a button is held, resampled at each frame (ADR-0015,
/// Android's `InputConsumer` and Chromium's `linear_resampling`): the drag
/// sees one move a frame, where the pointer was 5 ms before the frame is
/// presented, interpolated between the samples around that time or
/// extrapolated at most `min(8 ms, half the last gap)`; samples closer than
/// 2 ms are not extrapolated from. Clicks and keys are never resampled.
#[derive(Clone, Debug, Default)]
pub struct PointerResampler {
    /// (nanoseconds on the frame clock, x, y), oldest first.
    samples: smallvec::SmallVec<[(u64, f32, f32); 16]>,
    /// A sample came since the last frame took one.
    fresh: bool,
}

/// How far before the present time a drag is sampled, seconds.
const RESAMPLE_LATENCY: f32 = 0.005;
const RESAMPLE_MAX_PREDICTION: f32 = 0.008;

impl PointerResampler {
    /// The pointer was at `(x, y)` at `at` on the frame clock.
    pub fn push(&mut self, at: impl crate::clock::Moment, x: f32, y: f32) {
        if self.samples.len() == self.samples.inline_size() {
            self.samples.remove(0);
        }
        self.samples.push((at.nanos(), x, y));
        self.fresh = true;
    }

    /// Whether a move waits for a frame.
    #[must_use]
    pub fn holds(&self) -> bool {
        self.fresh
    }

    /// Where the pointer is for a frame presented at `present_at`, when it
    /// moved since the last frame; the samples before the one used are dropped.
    pub fn sample(&mut self, present_at: impl crate::clock::Moment) -> Option<(f32, f32)> {
        use crate::clock::span;
        if !std::mem::take(&mut self.fresh) {
            return None;
        }
        let t = crate::clock::shifted(present_at.nanos(), -RESAMPLE_LATENCY);
        let &(t1, x1, y1) = self.samples.last()?;
        let at = if t <= t1 {
            match self
                .samples
                .windows(2)
                .find(|w| matches!(w, [a, b] if a.0 <= t && t <= b.0))
            {
                Some([(ta, xa, ya), (tb, xb, yb)]) => {
                    let k = if tb > ta { span(*ta, t) / span(*ta, *tb) } else { 1.0 };
                    (xa + (xb - xa) * k, ya + (yb - ya) * k)
                }
                // Earlier than every sample: the earliest.
                _ => self.samples.first().map_or((x1, y1), |&(_, x, y)| (x, y)),
            }
        } else {
            let sample = self.samples.len().checked_sub(2).and_then(|i| self.samples.get(i));
            // Its speed over the last two samples ([`clock::rate`]: none
            // when they are closer than input is sampled).
            match sample.and_then(|&(t0, x0, y0)| Some((t0, clock::rate((x1 - x0, y1 - y0), t0, t1)?))) {
                Some((t0, v)) => {
                    let ahead = span(t1, t).min(RESAMPLE_MAX_PREDICTION).min(span(t0, t1) / 2.0);
                    (x1 + v.0 * ahead, y1 + v.1 * ahead)
                }
                None => (x1, y1),
            }
        };
        // Keep the two last samples to interpolate and extrapolate from.
        let keep = self.samples.len().saturating_sub(2);
        self.samples.drain(..keep);
        Some(at)
    }

    /// The last raw position, and forget the samples (the button went up).
    pub fn flush(&mut self) -> Option<(f32, f32)> {
        let last = self.samples.last().filter(|_| self.fresh).map(|&(_, x, y)| (x, y));
        self.samples.clear();
        self.fresh = false;
        last
    }
}

/// The moves of a held button waiting for a frame ([`PointerResampler`]),
/// with what the screen showed as they came: a move lands where that
/// frame showed each node. Moves are merged only under one frame shown:
/// one that comes under another sends those waiting first, each under its
/// own; and any input that is not such a move sends them before it
/// ([`Self::flush`]), so nothing overtakes them (a leave is never followed
/// by a move from before it).
///
/// What the compositor scrolled that rides with a move held is taken in
/// as the move comes, after what was sent before it: the move sent later
/// stands for the last one held, which came after it (ADR-0033).
#[derive(Default)]
pub(crate) struct HeldMoves {
    resampler: PointerResampler,
    /// What was on screen as the moves waiting came.
    shown: Option<Seen>,
}

/// A move to send, and what was on screen as it came.
pub(crate) type HeldMove = ((f32, f32), Seen);

impl HeldMoves {
    /// The pointer was at `(x, y)` at `at` (nanoseconds on the frame
    /// clock, the moves' one source), with `shown` on screen; the move
    /// waiting under another frame shown, to send first.
    pub(crate) fn push(&mut self, at: u64, x: f32, y: f32, shown: Seen) -> Option<HeldMove> {
        let other = self.shown.is_some_and(|s| s != shown);
        let first = if other { self.flush() } else { None };
        self.resampler.push(at, x, y);
        self.shown = Some(shown);
        first
    }

    /// The move for a frame presented at `present_at`, when one waits.
    pub(crate) fn sample(&mut self, present_at: u64) -> Option<HeldMove> {
        let at = self.resampler.sample(present_at)?;
        Some((at, self.shown?))
    }

    /// The last move waiting, now, and nothing waits after.
    pub(crate) fn flush(&mut self) -> Option<HeldMove> {
        let at = self.resampler.flush()?;
        Some((at, self.shown?))
    }
}

/// Whether `event` is a press of the primary button, the one press that
/// may move the window ([`Platform::drags_window`]).
fn starts_primary_press(event: &input_log::Event) -> bool {
    matches!(
        event,
        input_log::Event::Primary(true) | input_log::Event::ButtonDown(crate::layer::PointerButton::Primary)
    )
}

/// Note where `input` puts the pointer on the timeline, as the platform
/// sends it: the render thread looks there whether a frame it shows
/// changes what lies under it ([`crate::compositor::OnScreen::point`]).
fn track_pointer(presented: &crate::compositor::OnScreen, input: &Input) {
    match input {
        Input::PointerMoved { x, y }
        | Input::MouseDown { x, y }
        | Input::MouseUp { x, y }
        | Input::ButtonDown { x, y, .. } => presented.point(Some((*x, *y))),
        Input::PointerLeft => presented.point(None),
        _ => {}
    }
}

/// The UI's own frame clock, past the render thread's last recovery
/// ([`FromRender::Failed`], ADR-0033): no frame is granted any more, so
/// nothing the UI does waits for a grant. A frame it wants runs on its own
/// tick, one display interval after the last, as granted ones did: the
/// moves of a held button are resampled there, and what input changed
/// (a wheel's scroll, a key's edit) is laid out and committed there.
struct OwnFrames {
    /// The display's interval, as the last grant gave it.
    interval: Duration,
    /// When the last of its frames ran.
    last: Option<Instant>,
    /// When the frame it wants runs.
    due: Option<Instant>,
}

impl OwnFrames {
    /// A frame is wanted: it runs a display interval after the last one,
    /// and at once when none ran for as long.
    fn ask(&mut self, now: Instant) {
        let next = self.last.and_then(|l| l.checked_add(self.interval)).unwrap_or(now);
        self.due = Some(next.max(now));
    }

    /// Whether a frame is due by `now`.
    fn is_due(&self, now: Instant) -> bool {
        self.due.is_some_and(|due| due <= now)
    }

    /// The frame due by `now`, if one is: a token for a frame shown an
    /// interval on, as a grant predicts its present time.
    fn begin(&mut self, now: Instant) -> Option<MainFrame> {
        if !self.is_due(now) {
            return None;
        }
        self.due = None;
        self.last = Some(now);
        let mut token = MainFrame::at(clock::nanos(now.checked_add(self.interval).unwrap_or(now)));
        token.interval = self.interval;
        Some(token)
    }
}

/// The UI thread's loop: run frames when granted (past the render thread's
/// last recovery, on its own tick, [`OwnFrames`]), input as it arrives,
/// timers and mail when due, and say what the platform must show. Its turns
/// read `turn_clock`: a live window's pin the instants they record.
fn run_turns(
    handler: &mut dyn UiHandler,
    rx: &Receiver<ToUi>,
    link: &mut RenderLink,
    platform: &dyn Fn(ToPlatform),
    title: &str,
    turn_clock: clock::TurnClock,
) -> clock::Turn {
    let mut size = (0_u32, 0_u32);
    let mut scale = 1.0_f32;
    let mut wants = false;
    let mut asked = false;
    // What the render thread was last told of devtools waiting (ADR-0056).
    let mut inspect_told = false;
    let mut access = false;
    let pressed = std::cell::Cell::new(false);
    let mut held = HeldMoves::default();
    // The UI's latch is on its way back from the render thread
    // ([`FromRender::Returned`]), and the input held until it is.
    let mut returning = false;
    let mut held_back: std::collections::VecDeque<ToUi> = std::collections::VecDeque::new();
    // The display's interval, as the last grant gave it, and the UI's own
    // frame clock once the render thread gave up.
    let mut interval = Duration::from_micros(16_667);
    let mut own: Option<OwnFrames> = None;
    // Past it, what was queued as its own frame came due, taken out of the
    // channel to go before that frame, as a grant's place in the queue
    // would put it; what comes meanwhile goes after (issues 19, 20).
    let mut ahead: VecDeque<ToUi> = VecDeque::new();
    let mut placed = false;
    let mut cursor = None;
    // Input carries the number of the frame it came under; it is looked
    // up on the timeline only as it is handled, so nothing waiting in the
    // queue holds a frame.
    let timeline = Arc::clone(&link.presented);
    let held_input = std::cell::Cell::new((0, 0));
    let send_move = |handler: &mut dyn WindowHandler, ((x, y), seen): HeldMove| {
        let (seq, at) = held_input.get();
        let _routed = crate::observe::routing(seq, at);
        handler.input(Input::PointerMoved { x, y }, &timeline.resolve(seen))
    };
    let mut chrome = Chrome::default();
    // The resize edge under the pointer, which shows its own cursor.
    let mut edge = None;
    // Where the input method was last told it may type.
    let mut ime: Option<Option<ImeTarget>> = None;
    // What the magnifier was last told to show.
    let mut loupe: Option<Loupe> = None;
    // Hand on what the decorations asked, and show the cursor (the edge's,
    // or what the app shows there) and the input method's area: each a
    // value of the frame on screen (ADR-0015, one reader of what was
    // shown), so each follows it wherever it changed — a frame built, an
    // input, or a frame the compositor alone made coming on screen as the
    // handler idled — and is told only when it differs.
    let follow = |handler: &mut dyn WindowHandler,
                  edge: Option<Edge>,
                  cursor: &mut Option<CursorIcon>,
                  ime: &mut Option<Option<ImeTarget>>,
                  loupe: &mut Option<Loupe>| {
        for action in handler.window_actions() {
            platform(ToPlatform::Window(action));
        }
        for (id, url) in crate::open::take_pending() {
            platform(ToPlatform::OpenUrl(id, url));
        }
        for (id, ask) in crate::pick::take_pending() {
            platform(ToPlatform::Pick(id, ask));
        }
        for ask in crate::speech::take_pending() {
            platform(ToPlatform::Speech(ask));
        }
        for asked in crate::services::take_pending() {
            // The system has the pointer then, and keeps its release.
            if asked.service == Service::Drag {
                pressed.set(false);
            }
            platform(ToPlatform::Service(asked));
        }
        if crate::haptic::take_pending() {
            platform(ToPlatform::SelectionHaptic);
        }
        let c = edge.map_or_else(|| cursor_icon(handler.cursor()), Edge::cursor);
        if *cursor != Some(c) {
            *cursor = Some(c);
            platform(ToPlatform::Cursor(c));
        }
        let target = handler.ime_target();
        // Only iOS's keyboard reads what it types into.
        if cfg!(target_os = "ios")
            && let Some(into) = handler.typed_into()
        {
            platform(ToPlatform::TypedInto(into));
        }
        if ime.as_ref() != Some(&target) {
            *ime = Some(target);
            platform(ToPlatform::Ime(target));
        }
        let magnified = handler.loupe();
        if *loupe != magnified {
            *loupe = magnified;
            platform(ToPlatform::Loupe(magnified));
        }
    };
    loop {
        let wake = handler.idle(link, turn_clock);
        // Told before the frame it asks for, so a hidden window draws it
        // offscreen (ADR-0056).
        let inspecting = handler.inspecting();
        if inspecting != inspect_told {
            link.tx.send(ToRender::Inspect(inspecting)).ok();
            inspect_told = inspecting;
        }
        let window = handler.window();
        while access && let Some(update) = window.next_access_delta() {
            platform(ToPlatform::Access(Box::new(update)));
        }
        // Hover converged on the frame on screen as the handler idled (a
        // timer at a frame's vblank, a frame entered): the cursor follows
        // it with no input, as Blink's fake mouse move updates hover and
        // the cursor after layout (`local_frame_view.cc:2146-2150`).
        follow(window, edge, &mut cursor, &mut ime, &mut loupe);
        wants |= wake.redraw || wake.animating;
        if wants && !asked && size.0 > 0 && size.1 > 0 {
            match &mut own {
                Some(own) => own.ask(Instant::now()),
                None => {
                    link.tx.send(ToRender::NeedsFrame).ok();
                }
            }
            asked = true;
        }
        // The one queue, in the order the render thread handed things on
        // (ADR-0033); what was held for the UI's latch first, once back;
        // past the render thread's last recovery, its own frame when due,
        // ordered with the queue as a grant is: after what is queued
        // already, so a frame longer than an interval that asks for the
        // next does not keep the input waiting (Opus and Codex r16), and
        // before what comes after it fell due, so a flood of input does
        // not keep the frame waiting until it stops (issues 19, 20).
        let msg = if !returning && let Some(m) = held_back.pop_front() {
            m
        } else if let Some(m) = ahead.pop_front() {
            m
        } else if let Some(o) = own.as_mut()
            && o.is_due(Instant::now())
        {
            if std::mem::take(&mut placed) {
                match o.begin(Instant::now()) {
                    Some(token) => ToUi::Render(FromRender::Begin(token)),
                    None => continue,
                }
            } else {
                // The frame's place: behind what is queued now.
                let gone = loop {
                    match rx.try_recv() {
                        Ok(m) => ahead.push_back(m),
                        Err(TryRecvError::Empty) => break false,
                        Err(TryRecvError::Disconnected) => break true,
                    }
                };
                if gone && ahead.is_empty() {
                    return quit_turn(handler, &mut wants, turn_clock);
                }
                placed = true;
                continue;
            }
        } else {
            let due = own.as_ref().and_then(|o| o.due);
            match wake.next_timer.into_iter().chain(due).min() {
                Some(at) => match rx.recv_timeout(at.saturating_duration_since(Instant::now())) {
                    Ok(m) => m,
                    Err(RecvTimeoutError::Timeout) => continue,
                    Err(RecvTimeoutError::Disconnected) => return quit_turn(handler, &mut wants, turn_clock),
                },
                None => match rx.recv() {
                    Ok(m) => m,
                    Err(_) => return quit_turn(handler, &mut wants, turn_clock),
                },
            }
        };
        let msg = as_handled(msg);
        // While its latch is on its way back, input waits for it.
        if returning
            && matches!(
                &msg,
                ToUi::RoutedInput(..)
                    | ToUi::Told(..)
                    | ToUi::Mail(..)
                    | ToUi::MailEnded(..)
                    | ToUi::Opened(..)
                    | ToUi::Picked(..)
                    | ToUi::Render(FromRender::Wheel { .. })
            )
        {
            held_back.push_back(msg);
            continue;
        }
        match msg {
            ToUi::RoutedInput(input, at, pulled, presented, event, seq, recovery) => {
                if recovery {
                    link.tx
                        .send(ToRender::HandledRecovery(crate::observe::PresentInput {
                            kind: crate::observe::InputKind::intake(&input),
                            input_seq: seq,
                            arrival_ns: clock::nanos(at),
                        }))
                        .ok();
                }
                if let Some(l) = &link.latency {
                    l.lock()
                        .unwrap_or_else(PoisonError::into_inner)
                        .push((input.clone(), at.elapsed()));
                }
                if let Input::PointerMoved { x, y } = input
                    && pressed.get()
                {
                    // A drag: one move a frame, resampled, under the frame
                    // it came under.
                    let first = held.push(clock::nanos(at), x, y, presented);
                    let _turn = held_work_turn(handler, &mut wants, first, !pulled.is_empty(), turn_clock);
                    let handler = handler.window();
                    if let Some(event) = event {
                        crate::field::record_event(input_log::StampedEvent {
                            at,
                            seen: presented,
                            event,
                        });
                    }
                    if let Some(first) = first {
                        send_move(handler, first);
                    }
                    held_input.set((seq, clock::nanos(at)));
                    handler.take_scroll(pulled);
                    // The move waits for a frame.
                    wants = true;
                    continue;
                }
                let _turn = start_ui_turn(handler, &mut wants, turn_clock);
                let handler = handler.window();
                if let Some(event) = event {
                    crate::field::record_event(input_log::StampedEvent {
                        at,
                        seen: presented,
                        event,
                    });
                }
                // Anything else goes after the moves held before it, and
                // after what the wheels before it scrolled.
                if let Some(last) = held.flush() {
                    wants |= send_move(handler, last);
                }
                wants |= handler.take_scroll(pulled);
                let logical = (u32_to_f32(size.0) / scale, u32_to_f32(size.1) / scale);
                match input {
                    Input::PointerMoved { x, y } => edge = decoration::edge_at(&chrome, logical, x, y),
                    Input::PointerLeft => edge = None,
                    Input::MouseDown { x, y } => {
                        // An edge of a window that draws its own frame resizes
                        // it, before anything in the app sees the press.
                        if let Some(e) = decoration::edge_at(&chrome, logical, x, y) {
                            platform(ToPlatform::Window(WindowAction::Resize(e)));
                            continue;
                        }
                        pressed.set(true);
                    }
                    // The press ends, released or cancelled (the moves it
                    // resampled went first).
                    Input::MouseUp { .. } | Input::Blur => pressed.set(false),
                    _ => {}
                }
                // What it is numbered and when it came, for the observer
                // and the field profile (ADR-0051 §4.3).
                let _numbered = crate::observe::routing(seq, clock::nanos(at));
                wants |= handler.input(input, &timeline.resolve(presented));
                follow(handler, edge, &mut cursor, &mut ime, &mut loupe);
            }
            ToUi::Frame(token, stamp) => {
                let (_turn, at) = start_ui_turn(handler, &mut wants, turn_clock);
                let handler = handler.window();
                asked = false;
                wants = false;
                interval = token.interval;
                let field = crate::field::enabled();
                if field {
                    if let Some(stamp) = stamp.or_else(|| own.as_ref().map(|_| at)) {
                        crate::field::record(stamp, input_log::Line::Grant(clock::instant_of(token.present_at)));
                    }
                    crate::field::begin_frame();
                }
                if let Some(due) = held.sample(token.present_at) {
                    send_move(handler, due);
                }
                let update = if field {
                    handler.frame_with_access(link, token, size, scale, access.then_some(title))
                } else {
                    handler.frame(link, token, size, scale);
                    None
                };
                follow(handler, edge, &mut cursor, &mut ime, &mut loupe);
                let mut access_nodes = 0;
                let update = if access && !field {
                    Some(handler.access_update(scale, title))
                } else {
                    update
                };
                if let Some(update) = update {
                    access_nodes = update.nodes.len();
                    platform(ToPlatform::Access(Box::new(update)));
                }
                if field {
                    crate::field::finish_frame(access_nodes, handler.field_report());
                }
            }
            ToUi::Render(FromRender::Wheel {
                input,
                at,
                shown: under,
                pulled,
                event,
                seq,
                ..
            }) => {
                let _turn = start_ui_turn(handler, &mut wants, turn_clock);
                let handler = handler.window();
                if let Some(event) = event {
                    crate::field::record_event(input_log::StampedEvent { at, seen: under, event });
                }
                if let Some(last) = held.flush() {
                    wants |= send_move(handler, last);
                }
                wants |= handler.take_scroll(pulled);
                let _numbered = crate::observe::routing(seq, clock::nanos(at));
                wants |= handler.input(input, &timeline.resolve(under));
                follow(handler, edge, &mut cursor, &mut ime, &mut loupe);
            }
            // A scroll gesture ended, its frames shown: the observer hears
            // of it once (ADR-0051 §7).
            ToUi::Render(FromRender::Gesture(gesture)) => {
                let _turn = start_ui_turn(handler, &mut wants, turn_clock);
                handler.window().scroll_gesture(gesture);
            }
            // What the render thread scrolled, and the gesture it latched,
            // before input goes straight to the UI ([`Forwarding`]): after
            // the moves held before it.
            ToUi::Render(FromRender::Diverted {
                pulled,
                gesture,
                returning: back,
                stamp,
            }) => {
                let last = held.flush();
                let _turn = held_work_turn(handler, &mut wants, last, !pulled.is_empty(), turn_clock);
                if let Some(at) = stamp {
                    crate::field::record(at, input_log::Line::Observed(input_log::Observation::Diverted));
                }
                let handler = handler.window();
                if let Some(last) = last {
                    wants |= send_move(handler, last);
                }
                wants |= handler.take_scroll(pulled);
                if let Some(g) = gesture {
                    handler.take_gesture(g);
                }
                returning |= back;
            }
            // Its own latch, back from the render thread, which the route
            // left before it got there: the input held meanwhile goes on
            // with it, in its order.
            ToUi::Render(FromRender::Returned(gesture)) => {
                if let Some(g) = gesture {
                    handler.window().take_gesture(g);
                }
                returning = false;
            }
            // Input comes through the render thread again, after all the
            // UI took straight: its gesture goes back with the route, and
            // the input that came since waits for it there (ADR-0033).
            ToUi::Render(FromRender::Restored(stamp)) => {
                let last = held.flush();
                let _turn = held_work_turn(handler, &mut wants, last, false, turn_clock);
                if let Some(at) = stamp {
                    crate::field::record(at, input_log::Line::Observed(input_log::Observation::Restored));
                }
                let handler = handler.window();
                if let Some(last) = last {
                    wants |= send_move(handler, last);
                }
                link.tx.send(ToRender::Latch(handler.hand_gesture())).ok();
            }
            // Made input by [`as_handled`].
            ToUi::Render(
                FromRender::Input { .. }
                | FromRender::Told { .. }
                | FromRender::Mail { .. }
                | FromRender::Begin(_)
                | FromRender::Grant(..),
            ) => {}
            #[cfg(test)]
            ToUi::Input(..) => {}
            ToUi::Render(FromRender::Drawn(f)) => link.feedback = *f,
            // Frames entered the timeline: the handler's idle follows it
            // (hover, at each frame's vblank).
            ToUi::Render(FromRender::Presented) => link.presented.look(),
            ToUi::Render(FromRender::Spare(c)) => link.spare = Some(c),
            ToUi::Render(lost @ (FromRender::Lost | FromRender::LostAt(_))) => {
                let _turn = start_ui_turn(handler, &mut wants, turn_clock);
                if let FromRender::LostAt(at) = lost {
                    crate::field::record(at, input_log::Line::Event(input_log::Event::Told(Said::Lost)));
                }
                handler.window().renderer_lost();
                wants = true;
            }
            // The render thread gave up: the UI stays, the one owner of
            // input from now on, taking it straight (ADR-0033, Codex r13
            // 2); the window keeps the last frame it showed. Its latch is
            // its own: none is on its way back any more. No frame is granted
            // any more either: it runs its own ([`OwnFrames`]), the one it
            // asked for and that never comes (moves held for it) first.
            ToUi::Render(FromRender::Failed(why)) => {
                crate::field::fault("render-failed", "renderer", "render");
                returning = false;
                own = Some(OwnFrames {
                    interval,
                    last: None,
                    due: None,
                });
                placed = false;
                // Nothing takes what is sent any more, and nothing is
                // drawn or held: a commit comes back as the next spare at
                // once, not into a channel a render thread still ending
                // may hold, and the feedback no longer says what the last
                // frame it drew did (issue 15).
                link.tx = mpsc::channel().0;
                link.feedback = Feedback::default();
                wants |= std::mem::take(&mut asked);
                platform(ToPlatform::RenderFailed(why));
            }
            // In order with the input around it: the moves held before it
            // go first, then what the compositor scrolled before it.
            ToUi::Told(told, pulled, record) => {
                let (turn, _) = start_ui_turn(handler, &mut wants, turn_clock);
                let handler = handler.window();
                if let Some(record) = record {
                    crate::field::record_event(record);
                }
                if let Some(last) = held.flush() {
                    wants |= send_move(handler, last);
                }
                wants |= handler.take_scroll(pulled);
                match told {
                    Said::Access(true) => {
                        access = true;
                        handler.access_reset();
                        platform(ToPlatform::Access(Box::new(handler.access_update(scale, title))));
                    }
                    Said::Access(false) => {
                        access = false;
                        handler.access_reset();
                    }
                    Said::Focused => wants |= handler.focused(),
                    Said::DoubleClickTime(time) => handler.double_click_time(time),
                    // Each a turn of the window (ADR-0015): the handler's.
                    Said::Visible(visible) => {
                        handler.visible(visible);
                        wants = true;
                    }
                    Said::Resized { size: s, scale: k } => {
                        size = s;
                        scale = k;
                        if k > 0.0 {
                            let logical = |p: u32| f32::from(u16::try_from(p).unwrap_or(u16::MAX)) / k;
                            handler.resized((logical(s.0), logical(s.1)));
                        }
                        wants = true;
                    }
                    Said::Chrome(c) => {
                        wants |= handler.chrome(c.clone());
                        chrome = c;
                    }
                    Said::Lost => {
                        handler.renderer_lost();
                        wants = true;
                    }
                    Said::Typed(number) => handler.typed(number),
                    // What it wrote, and what the app does with the words
                    // or the end, shows in the next frame.
                    Said::Speech { id, heard } => {
                        handler.speech(id, heard);
                        wants = true;
                    }
                    // The press moved the window: the UI holds no press
                    // state for it (class 37), so nothing is done.
                    Said::Settings(_)
                    | Said::Paste { .. }
                    | Said::PasteImage(_)
                    | Said::PasteFiles(_)
                    | Said::WindowDrag { .. } => {}
                    Said::Quit => return turn,
                }
            }
            // In order with the input around it, as told is.
            ToUi::Mail(at, pulled, stamp) => {
                let _turn = start_ui_turn(handler, &mut wants, turn_clock);
                let handler = handler.window();
                if let Some(stamp) = stamp {
                    crate::field::record(
                        stamp,
                        input_log::Line::Observed(input_log::Observation::Mail(at.site, at.nth)),
                    );
                }
                if let Some(last) = held.flush() {
                    wants |= send_move(handler, last);
                }
                wants |= handler.take_scroll(pulled);
                wants |= handler.mail(at);
                follow(handler, edge, &mut cursor, &mut ime, &mut loupe);
            }
            ToUi::MailEnded(at, stamp) => {
                let _turn = handler
                    .mail_end_can_run(at)
                    .then(|| start_ui_turn(handler, &mut wants, turn_clock));
                if let Some(stamp) = stamp {
                    crate::field::record(
                        stamp,
                        input_log::Line::Observed(input_log::Observation::MailEnded(at.site, at.nth)),
                    );
                }
                wants |= handler.window().mail_ended(at);
            }
            ToUi::SlowInput(took) => crate::field::slow_input(took),
            // The caller's answer runs as a turn of its own, in order with
            // the input around it, as mail does.
            ToUi::Opened(id, opened) => {
                let _turn = start_ui_turn(handler, &mut wants, turn_clock);
                let handler = handler.window();
                // The answer can change what shows: a frame follows.
                wants = true;
                if let Some(last) = held.flush() {
                    wants |= send_move(handler, last);
                }
                crate::open::answered(id, opened);
                follow(handler, edge, &mut cursor, &mut ime, &mut loupe);
            }
            // As an open's answer: a turn of its own, in order with the input.
            ToUi::Picked(id, picked) => {
                let _turn = start_ui_turn(handler, &mut wants, turn_clock);
                let handler = handler.window();
                wants = true;
                if let Some(last) = held.flush() {
                    wants |= send_move(handler, last);
                }
                crate::pick::answered(id, picked);
                follow(handler, edge, &mut cursor, &mut ime, &mut loupe);
            }
            ToUi::Record(at, line) => crate::field::record(at, line),
            ToUi::RecordEvent(event) => crate::field::record_event(event),
            ToUi::Quit => return quit_turn(handler, &mut wants, turn_clock),
        }
    }
}

#[cfg(test)]
pub(crate) fn ui_loop(
    mut handler: &mut dyn WindowHandler,
    rx: &Receiver<ToUi>,
    link: &mut RenderLink,
    platform: &dyn Fn(ToPlatform),
    title: &str,
) {
    drop(run_turns(
        &mut handler,
        rx,
        link,
        platform,
        title,
        clock::TurnClock::Live,
    ));
}

/// Run the UI thread's own loop over `messages`, then quit, for `handler`:
/// what it holds and how it stamps what it hands on, with no threads
/// (tests). A Scenario's script drives it, so its turns read the script.
#[cfg(test)]
pub(crate) fn run_ui_loop(mut handler: &mut dyn WindowHandler, messages: Vec<ToUi>) {
    let (to_ui, rx) = mpsc::channel();
    let (tx, _render) = mpsc::channel();
    let mut link = RenderLink {
        tx,
        feedback: Feedback::default(),
        presented: crate::compositor::OnScreen::new(),
        spare: None,
        latency: None,
    };
    for m in messages.into_iter().chain([ToUi::Quit]) {
        to_ui.send(m).ok();
    }
    drop(run_turns(
        &mut handler,
        &rx,
        &mut link,
        &|_| {},
        "test",
        clock::TurnClock::Script,
    ));
}

#[cfg(any(test, feature = "testing"))]
pub(crate) fn measure_live_frames(handler: &mut dyn UiHandler, frames: usize) -> Option<crate::heap::ThreadHeap> {
    let (tx, render) = mpsc::channel();
    let mut link = RenderLink {
        tx,
        feedback: Feedback::default(),
        presented: crate::compositor::OnScreen::new(),
        spare: None,
        latency: None,
    };
    let queued = |frames| {
        let (tx, rx) = mpsc::channel();
        tx.send(ToUi::Told(
            Said::Resized {
                size: (32, 32),
                scale: 1.0,
            },
            Pulled::default(),
            None,
        ))
        .ok();
        for _ in 0..frames {
            tx.send(ToUi::Render(FromRender::Begin(MainFrame::at(clock::current_nanos()))))
                .ok();
        }
        tx.send(ToUi::Quit).ok();
        rx
    };
    let live = clock::TurnClock::Live;
    drop(run_turns(
        handler,
        &queued(160),
        &mut link,
        &|_| {},
        "field probe",
        live,
    ));
    for _ in render.try_iter() {}
    let rx = queued(frames);
    crate::heap::measure(|| drop(run_turns(handler, &rx, &mut link, &|_| {}, "field probe", live))).1
}

/// The threads of an app, and what links them.
struct Threads {
    to_ui: Sender<ToUi>,
    to_render: Sender<ToRender>,
    /// What the device's lost callback wakes the render thread through.
    #[expect(dead_code, reason = "held: the lost callback holds it weakly")]
    waker: Arc<Sender<ToRender>>,
    presented: Arc<crate::compositor::OnScreen>,
    /// How the OS schedules each thread, as each set it when it started.
    priorities: Arc<Mutex<Vec<(&'static str, Applied)>>>,
    /// Where input goes: through the render thread, or straight to the UI
    /// while it cannot serve (ADR-0033).
    forwarding: Arc<Forwarding>,
    /// What the UI's input waited, where it is measured.
    latency: Option<InputLatencies>,
    /// What input waited to be handed on by the render thread, there.
    forwarded: Option<InputLatencies>,
    field: Option<(crate::field::Session, std::thread::JoinHandle<()>)>,
    /// The UI thread, where no field session holds it: joined when the
    /// window closes, so the app is dropped before [`run_until_closed`]
    /// returns.
    ui: Option<std::thread::JoinHandle<()>>,
    /// The render thread, joined after the UI thread.
    render: Option<std::thread::JoinHandle<()>>,
}

impl Threads {
    /// Give normal queued input a short drain window. User callbacks
    /// can outlive shutdown, including in thread-local destructors.
    fn finish_field(&mut self) -> bool {
        let Some((session, ui)) = self.field.take() else {
            return false;
        };
        self.told(Said::Quit, Instant::now(), Seen::BeforeFirst, true);
        let now = Instant::now();
        let ui_deadline = now.checked_add(Duration::from_millis(45)).unwrap_or(now);
        crate::field::wait_until(&ui, ui_deadline);
        let cut = !ui.is_finished();
        self.to_render.send(ToRender::Quit).ok();
        session.finish_before(cut, now.checked_add(Duration::from_millis(80)).unwrap_or(now))
    }

    /// The process ends as the platform thread returns: the UI thread is
    /// asked to end and drop the handler, then the render thread, both
    /// within `limit`. Straight to the UI, so a stuck render thread cannot
    /// hold it back. A field session keeps its own bounded drain
    /// ([`Threads::finish_field`]).
    fn quit_within(&mut self, limit: Duration) {
        if self.field.is_some() {
            self.finish_field();
            return;
        }
        let now = Instant::now();
        let deadline = now.checked_add(limit).unwrap_or(now);
        self.to_ui.send(ToUi::Quit).ok();
        if let Some(ui) = &self.ui {
            crate::field::wait_until(ui, deadline);
        }
        self.to_render.send(ToRender::Quit).ok();
        if let Some(render) = &self.render {
            crate::field::wait_until(render, deadline);
        }
    }

    /// The window has closed: the UI thread ends its loop and drops the
    /// handler (the app and what it owns), then the render thread ends.
    /// Waits for both, for the render thread [`RENDER_END`] at most; `true`
    /// when one of them panicked. A field session
    /// keeps its own bounded drain ([`Threads::finish_field`]).
    fn join(&mut self) -> bool {
        if self.field.is_some() {
            return self.finish_field();
        }
        // A close told the UI to quit in order with the input; this covers
        // an event loop that ended without one (an error), and a UI loop
        // that already returned ignores it.
        self.to_ui.send(ToUi::Quit).ok();
        let mut failed = self.ui.take().is_some_and(|ui| ui.join().is_err());
        self.to_render.send(ToRender::Quit).ok();
        if let Some(render) = self.render.take() {
            let now = Instant::now();
            crate::field::wait_until(&render, now.checked_add(RENDER_END).unwrap_or(now));
            if render.is_finished() {
                failed |= render.join().is_err();
            } else {
                eprintln!("the render thread still ends after {RENDER_END:?}; the close goes on without it");
            }
        }
        failed
    }
    /// Send `input`, which came at `at` with `shown` on screen and was made
    /// of `event`, through the render thread; straight to the UI while it
    /// cannot serve ([`Forwarding`]).
    fn input(&self, input: Input, at: Instant, shown: Seen, event: Option<input_log::Event>) {
        // The hop starts here, the switch's lock included (ADR-0033).
        let sent = Instant::now();
        self.forwarding.send(|route| {
            if route.through {
                self.to_render
                    .send(ToRender::Input {
                        input,
                        at,
                        sent,
                        shown,
                        event,
                    })
                    .ok();
            } else {
                let event = route.handoff(at, event, shown);
                self.to_ui
                    .send(ToUi::RoutedInput(
                        input,
                        at,
                        Pulled::default(),
                        shown,
                        event,
                        self.forwarding.ids.next(),
                        true,
                    ))
                    .ok();
            }
        });
    }

    /// Send what the platform told of its window, which came at `at` with
    /// `shown` on screen, as input is sent: through the render thread, which
    /// takes its own part of it (a size, being seen) and hands the UI's on;
    /// while it cannot serve, its own part to it alone and the rest straight
    /// to the UI, in order with the input.
    fn told(&self, told: Said, at: Instant, shown: Seen, logged: bool) {
        self.told_resizing(told, at, shown, logged, None);
    }

    fn told_resizing(
        &self,
        told: Said,
        at: Instant,
        shown: Seen,
        logged: bool,
        resize: Option<resize::Request>,
    ) -> bool {
        self.forwarding.send(|route| {
            let event = logged.then(|| input_log::Event::Told(told.clone()));
            if route.through {
                let message = ToRender::Told {
                    told,
                    at,
                    shown,
                    event,
                    resize,
                };
                // A dead render thread cannot relay orderly shutdown.
                let sent = self.to_render.send(message);
                let through = sent.is_ok();
                if let Err(mpsc::SendError(ToRender::Told {
                    told: Said::Quit,
                    event,
                    ..
                })) = sent
                {
                    let record =
                        route
                            .handoff(at, event, shown)
                            .map(|event| input_log::StampedEvent { at, seen: shown, event });
                    self.to_ui.send(ToUi::Told(Said::Quit, Pulled::default(), record)).ok();
                }
                through
            } else {
                let record =
                    route
                        .handoff(at, event, shown)
                        .map(|event| input_log::StampedEvent { at, seen: shown, event });
                if let Some(own) = crate::compositor::thread::own_part(&told, resize) {
                    self.to_render.send(own).ok();
                }
                self.to_ui.send(ToUi::Told(told, Pulled::default(), record)).ok();
                false
            }
        })
    }

    /// Send the render thread a wheel; while it cannot serve, the UI
    /// scrolls it, in order with the rest.
    fn wheel(&self, wheel: Wheel, event: Option<input_log::Event>) {
        let sent = Instant::now();
        self.forwarding.send(|route| {
            if route.through {
                self.to_render
                    .send(ToRender::Wheel {
                        point: wheel.point,
                        delta: wheel.delta,
                        at: wheel.at,
                        sent,
                        precise: wheel.precise,
                        phase: wheel.phase,
                        shown: wheel.shown,
                        event,
                    })
                    .ok();
            } else {
                let event = route.handoff(wheel.at, event, wheel.shown);
                route.took_wheel(wheel.precise, wheel.phase);
                let input = Input::diverted_wheel(wheel.point, wheel.delta, wheel.at, wheel.precise, wheel.phase);
                self.to_ui
                    .send(ToUi::RoutedInput(
                        input,
                        wheel.at,
                        Pulled::default(),
                        wheel.shown,
                        event,
                        self.forwarding.ids.next(),
                        true,
                    ))
                    .ok();
            }
        });
    }
}

/// A wheel the platform sends ([`ToRender::Wheel`]).
struct Wheel {
    point: (f32, f32),
    delta: (f32, f32),
    at: Instant,
    precise: bool,
    phase: crate::compositor::WheelPhase,
    shown: Seen,
}

/// The most hops held between two writes ([`write_hops`]): past it a hop
/// is dropped, not held (a writer that stalls costs no memory).
const HOPS_HELD: usize = 1 << 16;

/// Append the hops `hops` holds to `path` each second, one a line (the
/// input's kind and microseconds): taken out under the lock, formatted
/// and written outside it, so the render thread waits on no formatting
/// and no file. It stops with the window: once it alone holds `hops`, it
/// writes what is left and ends.
fn write_hops(path: std::path::PathBuf, hops: InputLatencies) {
    let write = move || {
        let Ok(mut file) = std::fs::File::create(&path) else {
            return;
        };
        let mut taken = Vec::new();
        loop {
            std::thread::sleep(Duration::from_secs(1));
            let last = Arc::strong_count(&hops) == 1;
            std::mem::swap(&mut *hops.lock().unwrap_or_else(PoisonError::into_inner), &mut taken);
            let text: String = taken
                .drain(..)
                .map(|(input, d)| {
                    let kind = format!("{input:?}");
                    let kind = kind.split([' ', '(', '{']).next().unwrap_or("").to_owned();
                    format!("{kind} {}\n", d.as_micros())
                })
                .collect();
            if std::io::Write::write_all(&mut file, text.as_bytes()).is_err() || last {
                return;
            }
        }
    };
    let spawned = std::thread::Builder::new()
        .name("gui input hops".to_owned())
        .spawn(write);
    if let Err(e) = spawned {
        eprintln!("GUI_INPUT_HOPS: {e}");
    }
}

/// Start the render and UI threads: the render thread draws with `gpu`
/// paced by `pace`; the UI thread runs `start`'s handler. `platform` takes
/// what the UI thread tells the platform.
#[derive(Default)]
struct Diagnostics {
    log: Option<Arc<Mutex<Vec<FrameStat>>>>,
    field: Option<crate::field::Session>,
    resize: Option<Arc<resize::Sync>>,
    surface_events: Option<EventLoopProxy<UserEvent>>,
    on_frame: Option<FrameObserver>,
}

#[cfg(target_arch = "wasm32")]
fn spawn(
    gpu: GpuRenderer,
    pace: Pace,
    interval: Duration,
    title: String,
    start: UiStart,
    platform: Box<dyn Fn(ToPlatform) + Send>,
    diagnostics: Diagnostics,
) -> std::io::Result<Threads> {
    drop((gpu, pace, interval, title, start, platform, diagnostics));
    Err(std::io::Error::new(
        std::io::ErrorKind::Unsupported,
        "use gui::web::Browser instead of native threads",
    ))
}

#[cfg(not(target_arch = "wasm32"))]
fn spawn(
    gpu: GpuRenderer,
    pace: Pace,
    interval: Duration,
    title: String,
    start: UiStart,
    platform: Box<dyn Fn(ToPlatform) + Send>,
    diagnostics: Diagnostics,
) -> std::io::Result<Threads> {
    let Diagnostics {
        log,
        field,
        resize,
        surface_events,
        on_frame,
    } = diagnostics;
    let (to_ui, ui_rx) = mpsc::channel::<ToUi>();
    let (to_render, render_rx) = mpsc::channel::<ToRender>();
    let compositor = Compositor::new(Glyphs::for_os());
    let presented = compositor.timeline();
    let forwarding = Forwarding::new();
    let field_sender = field.as_ref().map(|s| s.sender.clone());
    let render_exit = field_sender.as_ref().map(crate::field::Sender::track_thread_exit);
    if field_sender.is_some() {
        forwarding.send(|route| route.record_with(Recorder::field(to_ui.clone())));
    }
    let priorities = Arc::new(Mutex::new(Vec::new()));
    // Measured where frames are logged (offscreen runs).
    let latency = log.is_some().then(InputLatencies::default);
    // And the hop to the UI: from the platform's send to handed on, the
    // render thread's hop alone (ADR-0033); on a window too when
    // `GUI_INPUT_HOPS` names a file (its measure on a real surface),
    // written there each second by a thread of its own. Not from the
    // input's time: an OS's stamp (a tapped scroll's) or a script's comes
    // before the send, and the wait between is not this hop's.
    let hops_file = std::env::var_os("GUI_INPUT_HOPS").filter(|_| log.is_none());
    let held = if hops_file.is_some() { HOPS_HELD } else { usize::MAX };
    let forwarded = (log.is_some() || hops_file.is_some()).then(InputLatencies::default);
    if let (Some(path), Some(hops)) = (hops_file, forwarded.clone()) {
        write_hops(std::path::PathBuf::from(path), hops);
    }
    let hops = forwarded.clone();
    let ui = to_ui.clone();
    let field_on = field.is_some();
    // A device lost while the render thread sleeps on its channel wakes
    // it, to be made again at once. Held weakly: the device does not keep
    // the channel open once the app has let go of it.
    let waker = Arc::new(to_render.clone());
    let wake = Arc::downgrade(&waker);
    let served = wake.clone();
    gpu.wake_on_lost(move || {
        if let Some(tx) = wake.upgrade() {
            tx.send(ToRender::Wake).ok();
        }
    });
    let render = RenderThread::new(
        compositor,
        gpu,
        render_rx,
        Box::new(move |m| {
            if field_on && let FromRender::Input { sent, .. } | FromRender::Wheel { sent, .. } = &m {
                let hop = sent.elapsed();
                if hop > crate::field::HOP_BUDGET {
                    ui.send(ToUi::SlowInput(hop)).ok();
                }
            }
            if let (Some(h), FromRender::Input { input, sent, .. }) = (&hops, &m) {
                let mut h = h.lock().unwrap_or_else(PoisonError::into_inner);
                if h.len() < held {
                    h.push((input.clone(), sent.elapsed()));
                }
            }
            ui.send(ToUi::Render(m)).ok();
        }),
        interval,
        pace,
        log,
    )
    .forwarding(Arc::clone(&forwarding))
    .sync_resize(resize, surface_events)
    .observed_by(on_frame);
    let noted = Arc::clone(&priorities);
    let render_thread = std::thread::Builder::new()
        .name("gui render".to_owned())
        .spawn(move || {
            let _exit = render_exit;
            note(&noted, "render", priority::set_current(ThreadType::Render));
            render.run();
        })?;
    let mut link = RenderLink {
        tx: to_render.clone(),
        feedback: Feedback::default(),
        presented: Arc::clone(&presented),
        spare: None,
        latency: latency.clone(),
    };
    // Mail is input from the outside world: through the one producer, as
    // the platform's input is, logged where it is taken, so the UI takes
    // it in order with the input and a replay where the log has it
    // (ADR-0033, Codex r12 7).
    let (mail, mail_render, mail_route) = (to_ui.clone(), to_render.clone(), Arc::clone(&forwarding));
    let render_quit = to_render.clone();
    let noted = Arc::clone(&priorities);
    // The app's setup and turns run here: an app thread (class 23).
    let ui_thread = crate::port::app_thread(
        std::thread::Builder::new()
            .name("gui ui".to_owned())
            .stack_size(crate::layout::STACK),
        Box::new(move || {
            let _exit = field_sender.as_ref().map(crate::field::Sender::track_thread_exit);
            note(&noted, "ui", priority::set_current(ThreadType::Ui));
            crate::field::enter_ui(field_sender);
            crate::compositor::present::serve(served);
            crate::mailbox::order_sender_ends();
            crate::mailbox::wake_with(Arc::new(move |at, rung| {
                mail_route.send(|route| {
                    if route.through {
                        mail_render.send(ToRender::Mail(at, rung)).ok();
                    } else {
                        let stamp = route.handoff_mail(at, rung);
                        let message = match rung {
                            crate::mailbox::Rung::Sent => ToUi::Mail(at, Pulled::default(), stamp),
                            crate::mailbox::Rung::Ended => ToUi::MailEnded(at, stamp),
                        };
                        mail.send(message).ok();
                    }
                });
            }));
            let mut handler = start.start();
            // A live window: each turn pins the instant it records.
            let _close_turn = run_turns(
                handler.as_mut(),
                &ui_rx,
                &mut link,
                platform.as_ref(),
                &title,
                clock::TurnClock::Live,
            );
            render_quit.send(ToRender::Quit).ok();
            drop(handler);
        }),
    )?;
    let (field, ui) = match field {
        Some(session) => (Some((session, ui_thread)), None),
        None => (None, Some(ui_thread)),
    };
    Ok(Threads {
        to_ui,
        to_render,
        waker,
        presented,
        priorities,
        forwarding,
        latency,
        forwarded,
        render: Some(render_thread),
        ui,
        field,
    })
}

/// Keep what thread `name` was given, for reports.
fn note(to: &Mutex<Vec<(&'static str, Applied)>>, name: &'static str, applied: Applied) {
    to.lock().unwrap_or_else(PoisonError::into_inner).push((name, applied));
}

struct WindowState {
    /// The window's scroll events taken from the OS whole, where it tells
    /// more than winit (macOS): winit then sees none of them. First, so it
    /// is dropped (its monitor removed) before the window is.
    _scrolls: Option<gui_display::ScrollTap>,
    /// The application's activity, told while the window lives.
    _activity: Option<gui_display::AppActivity>,
    _keyboard: Option<gui_display::KeyboardWatch>,
    /// Reopens taken while the window lives, when closing hides it.
    _reopen: Option<gui_display::Reopen>,
    window: Arc<Window>,
    /// Tells the platform's accessibility API what the window shows.
    access: accesskit_winit::Adapter,
    threads: Threads,
    resize: Option<Arc<resize::Sync>>,
    #[cfg(target_os = "macos")]
    resize_layers: Option<gui_display::ResizeLayers>,
    #[cfg(target_os = "macos")]
    resize_present_times: [Duration; 16],
    #[cfg(target_os = "macos")]
    resize_cleanup_times: [Duration; 16],
    size_told: Option<((u32, u32), f32)>,
    visible: bool,
    #[cfg(feature = "testing")]
    live_resize_check: Option<LiveResizeCheck>,
}

impl WindowState {
    #[cfg(target_os = "macos")]
    fn note_resize_present(&mut self, duration: Duration) {
        self.resize_present_times.rotate_left(1);
        if let Some(sample) = self.resize_present_times.last_mut() {
            *sample = duration;
        }
    }

    fn refresh_resize_layers(&mut self) {
        #[cfg(target_os = "macos")]
        {
            self.resize_layers = gui_display::ResizeLayers::resolve(u64::from(self.window.id()));
        }
    }

    fn resize_transaction(&self, enabled: bool) {
        #[cfg(target_os = "macos")]
        if let Some(layers) = &self.resize_layers {
            layers.present_with_transaction(enabled);
        }
        #[cfg(not(target_os = "macos"))]
        let _ = enabled;
    }
}

#[cfg(feature = "testing")]
struct LiveResizeCheck {
    sent: u32,
    observed: u32,
    failed: u32,
    next: Instant,
}

#[cfg(all(target_os = "macos", feature = "testing"))]
fn measure_steady_resize_overhead() {
    std::thread::Builder::new()
        .name("resize overhead".to_owned())
        .spawn(|| {
            const SAMPLES: u32 = 10_000;
            let sync = resize::Sync::new();
            let sample = |run: &mut dyn FnMut()| {
                let start = Instant::now();
                for _ in 0..SAMPLES {
                    run();
                }
                start.elapsed().as_secs_f64() / f64::from(SAMPLES)
            };
            let locked = sample(&mut || {
                std::hint::black_box(sync.surface_available_locked());
            });
            let atomic = sample(&mut || {
                std::hint::black_box(sync.surface_available(None));
            });
            let present = || { std::hint::black_box(()); };
            gui_display::transaction(present);
            let explicit = sample(&mut || resize::present_metal(std::hint::black_box(true), present));
            let direct = sample(&mut || resize::present_metal(std::hint::black_box(false), present));
            eprintln!(
                "steady resize overhead before/after {:.1}/{:.1} ns per step, {:.3}/{:.3} µs per present wrapper (no GPU submission)",
                locked * 1e9, atomic * 1e9, explicit * 1e6, direct * 1e6
            );
        })
        .ok();
}

/// The platform thread's side of the window.
/// Match native releases before the ordered stream records their logical keys.
/// A modifier or layout change can change winit's logical value mid-press.
#[derive(Default)]
pub(crate) struct NativeKeyPairs(crate::hash::Map<(DeviceId, PhysicalKey), crate::events::Key>);

impl NativeKeyPairs {
    pub(crate) fn pair(&mut self, physical: (DeviceId, PhysicalKey), event: &mut input_log::Event) {
        if physical.1 == PhysicalKey::Unidentified(NativeKeyCode::Unidentified) {
            return;
        }
        match event {
            input_log::Event::Key { key, repeat: false, .. } => {
                self.0.entry(physical).or_insert_with(|| key.clone());
            }
            input_log::Event::KeyUp { key } => {
                if let Some(pressed) = self.0.remove(&physical) {
                    *key = pressed;
                }
            }
            _ => {}
        }
    }

    fn clear(&mut self) {
        self.0.clear();
    }
}

/// What [`WindowHooks::on_frame`] is called with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct WindowFrame {
    /// The size the surface is configured to, in physical pixels.
    pub surface: (u32, u32),
    /// The window's size as the render thread last heard it; none before
    /// it heard any.
    pub window: Option<(u32, u32)>,
    /// Whether it was presented; a frame that changed nothing is not.
    pub presented: bool,
    /// Whether it was presented with the UI laid out at the window's size,
    /// not with the last picture held while a new size is laid out.
    pub content: bool,
    /// Asks for a surface texture that gave none, since the GPU device was
    /// last made.
    pub misses: crate::gpu::SurfaceMisses,
}

/// Called with each frame tried for the window.
pub type FrameObserver = Box<dyn FnMut(WindowFrame) + Send>;

/// Ways into the native window for an app that needs more than the window
/// itself gives, such as one that must never take focus from another app.
/// The handle lets the app change the window natively (this crate forbids
/// `unsafe`, so that code lives in the app). Each runs on the platform
/// thread, the one that called [`run_until_closed_with`].
#[derive(Default)]
#[non_exhaustive]
pub struct WindowHooks {
    /// Show the window without activating it, so opening it leaves the
    /// foreground window where it is.
    pub open_inactive: bool,
    /// Called once with the native handle (`HWND` on Windows), before the
    /// window first shows.
    pub on_open: Option<Box<dyn FnOnce(RawWindowHandle)>>,
    /// Called outside any window message whenever the frame on screen
    /// changes whether an input that takes typed keys has focus.
    pub on_typing: Option<Box<dyn FnMut(bool)>>,
    /// Called on the render thread, unlike the others, after each frame
    /// tried for the window: what a window that stays blank did instead of
    /// drawing. It runs in the frame's time, so it only notes.
    pub on_frame: Option<FrameObserver>,
    /// What closing the window does: end the app ([`CloseAction::Exit`],
    /// the default) or hide the window while the app runs on
    /// ([`CloseAction::Hide`]).
    pub close: CloseAction,
    /// How the window's title bar looks: the platform's own
    /// ([`TitleBar::Native`], the default) or the app's content drawn under
    /// it ([`TitleBar::Transparent`], [`TitleBar::Unified`]).
    pub title_bar: TitleBar,
}

impl WindowHooks {
    gui_api!(
        /// Set [`open_inactive`](Self::open_inactive).
        open_inactive: bool => [const],
        /// Set [`on_open`](Self::on_open).
        on_open: Option<Box<dyn FnOnce(RawWindowHandle)>> => [],
        /// Set [`on_typing`](Self::on_typing).
        on_typing: Option<Box<dyn FnMut(bool)>> => [],
        /// Set [`on_frame`](Self::on_frame).
        on_frame: Option<FrameObserver> => [],
        /// Set [`close`](Self::close).
        close: CloseAction => [const],
        /// Set [`title_bar`](Self::title_bar).
        title_bar: TitleBar => [const],
    );
}

/// How the window's title bar looks.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TitleBar {
    /// The platform's title bar, with the window's title, above the app.
    #[default]
    Native,
    /// On macOS the app fills the whole window and the title bar draws
    /// nothing over it but the close, minimize and zoom buttons at the top
    /// left; the title is hidden. The bar is 28 points tall, the buttons
    /// centred in it: the app keeps their corner clear. The app owns the
    /// bar's presses: only nodes marked [`crate::Div::window_drag`] move the
    /// window, and a double click on one follows the system's title-bar
    /// setting (zoom, minimize or nothing); every other press in the bar
    /// reaches the app, so a pane header there takes its own clicks and
    /// drags. An app that marks nothing cannot be moved with the mouse (the
    /// Window menu's Move & Resize and the keyboard still move it). The
    /// close, minimize and zoom buttons stay AppKit's. Elsewhere it is
    /// [`TitleBar::Native`], and `window_drag` marks content the window can
    /// be moved by.
    Transparent,
    /// [`TitleBar::Transparent`] with the bar as tall as a window toolbar's
    /// in macOS's unified style (52 points), the buttons centred in it and
    /// further from the corner, as an app with a toolbar has them: room for
    /// the app's own header beside them. Presses in the bar are the app's,
    /// as under [`TitleBar::Transparent`]: only nodes marked
    /// [`crate::Div::window_drag`] move the window. Elsewhere it is
    /// [`TitleBar::Native`].
    Unified,
}

/// What closing the window (its close button, ⌘W, the client-drawn
/// decorations' close) does.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CloseAction {
    /// The event loop ends and the app with it.
    #[default]
    Exit,
    /// The window is hidden and everything else runs on: the UI and render
    /// threads, signals, timers, mailboxes. A click on the app's Dock icon
    /// (macOS's reopen) shows it again, as a document-less Mac app does;
    /// quitting (⌘Q, the app menu's Quit) still ends the app. Elsewhere
    /// nothing asks to reopen: an app that hides its window there brings it
    /// back by its own means or ends itself.
    Hide,
}

/// How long a quit waits for the app to drop: a UI thread that hangs cannot
/// block it.
const QUIT: Duration = Duration::from_secs(1);

/// How long a closed window waits for its render thread. All that is left to
/// it is to drop the GPU device, and a driver can hang there: NVIDIA's
/// ShadowPlay hook held `vkDestroyDevice` for more than 10 s. The process's
/// end frees what the thread did not.
const RENDER_END: Duration = Duration::from_secs(1);

struct Platform {
    title: String,
    hooks: WindowHooks,
    start: Option<UiStart>,
    state: Option<WindowState>,
    /// The pointer and the modifiers, which input is routed with.
    router: Router,
    key_pairs: NativeKeyPairs,
    /// An input log is recorded (`GUI_RECORD_INPUT`): the render thread
    /// writes it, each event in the order it takes them (ADR-0033), and
    /// each is sent to it with what it routes.
    recording: bool,
    field: Option<crate::field::FieldConfig>,
    /// Told on a quit ([`Platform::exiting`]).
    on_exit: Option<crate::ExitObserver>,
    /// Where the input method was last told it may type.
    ime: Option<ImeTarget>,
    /// The system's magnifier, while a finger selects.
    loupe: Option<gui_display::Loupe>,
    /// The view iOS's keyboard types into, once there was an input.
    typing: Option<gui_display::typing::TextInput>,
    /// The system's speech recognizer, from the app's first ask of it until
    /// the window closes.
    speech: Option<speech::Recognizer>,
    proxy: EventLoopProxy<UserEvent>,
    /// What the adapter last said: whether a screen reader listens.
    listening: bool,
    /// The render thread gave up: the app exits with an error when its
    /// window closes.
    failed: bool,
    /// Why the window never ran: it, its GPU surface or its threads could
    /// not be made.
    error: Option<String>,
    /// The window's decorations as the UI thread was last told.
    chrome: Chrome,
    /// `GUI_DECORATIONS` chose who draws them.
    forced: Option<bool>,
    /// The window is key (winit's focus).
    focused: bool,
    /// The application is active ([`gui_display::app_active`]): with
    /// [`Self::focused`], whether the window has the keyboard focus.
    app_active: bool,
    /// Where the on-screen keyboard is on the screen (`UserEvent::Keyboard`);
    /// what of the window it covers is told with the decorations.
    keyboard: Option<gui_display::KeyboardFrame>,
    /// The OS's displays (ADR-0029), where it reads them: made with the
    /// window, on this thread, which owns them.
    displays: Option<gui_display::Displays>,
    /// What the render thread was last told of the window's display.
    told: Told,
    /// The scroll events the window's tap took, not yet taken in
    /// ([`Platform::take_scrolls`]): each is taken in before the next
    /// event winit hands on, so input keeps the order the OS sent it in.
    tapped: Rc<RefCell<VecDeque<gui_display::Scroll>>>,
    /// The files of a drop told so far: winit tells each file of one drop
    /// on its own, one after another, and the UI takes them as one drop
    /// (like a web `drop` event's `dataTransfer.files`), sent before any
    /// other event and when winit waits ([`Platform::send_drop`]).
    dropping: Vec<std::path::PathBuf>,
    /// Presses that moved the window, read as a title bar's are for a
    /// double click (where the platform gives no click count: macOS gives
    /// one, `gui_display::drag_window`).
    #[cfg(not(target_os = "macos"))]
    title_clicks: decoration::Caption,
}

/// Open a window titled `title` and run the handler `start` makes, on the
/// UI thread, until the window closes. `start` runs there, so everything
/// the app's state holds (signals, components) is made on the thread that
/// owns it. Ends the process when the window closes; [`run_until_closed`]
/// returns instead.
pub fn run(title: &str, start: impl FnOnce() -> Box<dyn WindowHandler> + Send + 'static) -> ! {
    run_field(
        title,
        UiStart::Custom(Box::new(start)),
        crate::field::FieldConfig::configured(None),
        None,
    )
}

/// [`run`], returning once the window has closed: the UI thread has ended
/// and dropped the handler, and the render thread has ended. An app that
/// owns what must be released in order (a device returned to neutral, a
/// driver handle closed) does it after this returns, on the caller's
/// thread, where a process exit would skip every destructor.
///
/// # Errors
///
/// When the event loop, the window, its GPU surface or its threads cannot
/// be made, the event loop fails, or the UI or render thread panicked.
pub fn run_until_closed(
    title: &str,
    start: impl FnOnce() -> Box<dyn WindowHandler> + Send + 'static,
) -> Result<(), String> {
    run_field_until_closed(
        title,
        UiStart::Custom(Box::new(start)),
        crate::field::FieldConfig::configured(None),
        None,
    )
}

/// [`run_until_closed`] with `hooks` into the native window.
///
/// # Errors
///
/// As [`run_until_closed`].
pub fn run_until_closed_with(
    title: &str,
    start: impl FnOnce() -> Box<dyn WindowHandler> + Send + 'static,
    hooks: WindowHooks,
) -> Result<(), String> {
    run_field_until_closed_with(
        title,
        UiStart::Custom(Box::new(start)),
        crate::field::FieldConfig::configured(None),
        None,
        hooks,
    )
}

pub(crate) fn run_field(
    title: &str,
    start: UiStart,
    field: Option<crate::field::FieldConfig>,
    on_exit: Option<crate::ExitObserver>,
) -> ! {
    let result = run_field_until_closed(title, start, field, on_exit.clone());
    if let Some(observer) = on_exit {
        observer.tell();
    }
    match result {
        Ok(()) => std::process::exit(0),
        Err(e) => {
            eprintln!("{e}");
            std::process::exit(1);
        }
    }
}

pub(crate) fn run_field_until_closed(
    title: &str,
    start: UiStart,
    field: Option<crate::field::FieldConfig>,
    on_exit: Option<crate::ExitObserver>,
) -> Result<(), String> {
    run_field_until_closed_with(title, start, field, on_exit, WindowHooks::default())
}

pub(crate) fn run_field_until_closed_with(
    title: &str,
    start: UiStart,
    field: Option<crate::field::FieldConfig>,
    on_exit: Option<crate::ExitObserver>,
    hooks: WindowHooks,
) -> Result<(), String> {
    let event_loop = EventLoop::<UserEvent>::with_user_event()
        .build()
        .map_err(|e| format!("failed to create event loop: {e}"))?;
    let mut platform = Platform {
        title: title.to_owned(),
        hooks,
        start: Some(start),
        state: None,
        router: Router::default(),
        key_pairs: NativeKeyPairs::default(),
        recording: false,
        field,
        on_exit,
        ime: None,
        loupe: None,
        typing: None,
        speech: None,
        proxy: event_loop.create_proxy(),
        listening: false,
        failed: false,
        error: None,
        chrome: Chrome::default(),
        forced: forced_decorations(),
        focused: true,
        app_active: true,
        keyboard: None,
        displays: None,
        told: Told::default(),
        tapped: Rc::default(),
        dropping: Vec::new(),
        #[cfg(not(target_os = "macos"))]
        title_clicks: decoration::Caption::default(),
    };
    event_loop.set_control_flow(ControlFlow::Wait);
    // The platform thread stamps input and feeds the render thread
    // (Chromium's browser UI thread). On macOS the main thread is already
    // user-interactive.
    let applied = priority::set_current(ThreadType::Platform);
    if applied.degraded {
        eprintln!("platform thread: {applied}");
    }
    let result = event_loop.run_app(&mut platform);
    // Off the screen at once: the threads are waited for below, and one that
    // takes seconds to end would leave a dead window up all that time. On
    // Windows winit first maximizes a maximized window again, which shows and
    // activates it, so that one stays; an app that wants it gone hides it
    // natively, and a window hidden so is left alone.
    if let Some(state) = &platform.state
        && state.window.is_visible() != Some(false)
        && !(cfg!(windows) && state.window.is_maximized())
    {
        state.window.set_visible(false);
    }
    // The threads end before the window goes: the render thread draws into
    // its surface until then.
    let threads_failed = platform.state.as_mut().is_some_and(|state| state.threads.join());
    drop(platform.state.take());
    if let Some(e) = platform.error.take() {
        return Err(e);
    }
    result.map_err(|e| format!("event loop error: {e}"))?;
    if threads_failed {
        return Err("the UI or render thread did not end cleanly".to_owned());
    }
    if platform.failed {
        return Err("the render thread gave up".to_owned());
    }
    Ok(())
}

/// Who draws the decorations as `GUI_DECORATIONS` asks: `client` has the
/// window draw its own on any platform (to see them off Wayland; where the
/// platform cannot resize from an edge, the edge does nothing), `server`
/// never. Unset, the window draws them where the compositor leaves them to it.
fn forced_decorations() -> Option<bool> {
    match std::env::var("GUI_DECORATIONS").ok()?.as_str() {
        "client" => Some(true),
        "server" => Some(false),
        _ => None,
    }
}

/// Whether the compositor left the decorations to the client: on Wayland,
/// winit asks for server-side decorations (xdg-decoration) and, refused or
/// without the protocol, puts a frame of its own around the surface, which
/// makes the outer size larger than the inner.
fn compositor_left_decorations(window: &Window) -> bool {
    is_wayland(window) && window.is_decorated() && window.outer_size() != window.inner_size()
}

fn cursor_icon(c: Cursor) -> CursorIcon {
    match c {
        Cursor::Default => CursorIcon::Default,
        Cursor::Pointer => CursorIcon::Pointer,
        Cursor::Text => CursorIcon::Text,
        Cursor::NotAllowed => CursorIcon::NotAllowed,
        Cursor::Grab => CursorIcon::Grab,
        Cursor::ResizeColumn => CursorIcon::ColResize,
        Cursor::ResizeRow => CursorIcon::RowResize,
        Cursor::ResizeEastWest => CursorIcon::EwResize,
        Cursor::ResizeNorthSouth => CursorIcon::NsResize,
        Cursor::ResizeEast => CursorIcon::EResize,
        Cursor::ResizeWest => CursorIcon::WResize,
        Cursor::ResizeNorth => CursorIcon::NResize,
        Cursor::ResizeSouth => CursorIcon::SResize,
        Cursor::ResizeNorthEast => CursorIcon::NeResize,
        Cursor::ResizeNorthWest => CursorIcon::NwResize,
        Cursor::ResizeSouthEast => CursorIcon::SeResize,
        Cursor::ResizeSouthWest => CursorIcon::SwResize,
        Cursor::Move => CursorIcon::Move,
    }
}

/// Whether `window` is a Wayland surface (frame callbacks pace it).
fn is_wayland(window: &Window) -> bool {
    use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
    window
        .window_handle()
        .is_ok_and(|h| matches!(h.as_raw(), RawWindowHandle::Wayland(_)))
}

fn pin_x11_pixels(window: &Window) {
    #[cfg(all(unix, not(any(target_os = "macos", target_os = "ios", target_os = "android"))))]
    {
        use winit::raw_window_handle::{HasDisplayHandle, HasWindowHandle};

        if let (Ok(display), Ok(surface)) = (window.display_handle(), window.window_handle())
            && let Err(error) = gui_display::pin_window(display.as_raw(), surface.as_raw())
        {
            eprintln!("pinning X11 window content: {error}");
        }
    }
    #[cfg(not(all(unix, not(any(target_os = "macos", target_os = "ios", target_os = "android")))))]
    let _ = window;
}

/// Whether the window may be on another display after `event`: moved
/// (onto another screen of the same scale, which neither resizes nor
/// rescales it), resized or rescaled (onto one of another scale), or shown
/// again. Wayland sends no `Moved`; its window learns its output only from
/// a rescale there.
fn display_may_change(event: &WindowEvent) -> bool {
    matches!(
        event,
        WindowEvent::Moved(_)
            | WindowEvent::Resized(_)
            | WindowEvent::ScaleFactorChanged { .. }
            | WindowEvent::Occluded(false)
    )
}

/// What the render thread was last told of the display the window is on:
/// the output (and the OS handle it had, which names its vsync source),
/// and its interval.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Told {
    output: Option<(gui_display::OutputId, u32)>,
    interval: Option<Duration>,
}

/// A monitor in the platform loop's latest display poll.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct DisplayInfo {
    /// The platform's output handle for this session.
    pub id: u32,
    /// Time between refreshes in the current mode.
    pub interval: Duration,
}

static DISPLAYS: std::sync::RwLock<Vec<DisplayInfo>> = std::sync::RwLock::new(Vec::new());

/// The outputs and refresh intervals last reported by the platform loop.
/// Empty before its first poll or on platforms without display enumeration.
#[must_use]
pub fn displays() -> Vec<DisplayInfo> {
    DISPLAYS.read().unwrap_or_else(PoisonError::into_inner).clone()
}

fn remember_displays(outputs: &[gui_display::Output]) {
    update_displays(&mut DISPLAYS.write().unwrap_or_else(PoisonError::into_inner), outputs);
}

fn update_displays(last: &mut Vec<DisplayInfo>, outputs: &[gui_display::Output]) {
    let infos = outputs.iter().map(|output| DisplayInfo {
        id: output.native,
        interval: output.refresh.interval,
    });
    if last.iter().copied().ne(infos.clone()) {
        last.clear();
        last.extend(infos);
    }
}

/// What to tell the render thread of the window's display, and only what
/// it was not told (telling it an interval again resets its fitted vsync,
/// and each `Moved` of a drag asks). The window is on the monitor with the
/// OS handle `native`, for which the toolkit reports `reported`.
///
/// Where the OS's displays are read (ADR-0029) the output is theirs: its
/// interval is the current mode's, and on another output, or the same one
/// under another handle, the render thread gets that output's vsync ticks
/// (where its OS has a source) and starts its fit afresh. Elsewhere
/// (Wayland) the toolkit's rate is all there is.
///
/// The displays are polled first, so what the OS said and was not taken in
/// yet (a monitor winit already reports, before the displays' own wake is
/// handled) is known before anything is told: the render thread is told
/// of the output once, not of winit's rate and then of the output.
fn follow(
    mut displays: Option<&mut gui_display::Displays>,
    native: Option<u32>,
    reported: Option<Duration>,
    told: &mut Told,
) -> Option<ToRender> {
    if let Some(d) = displays.as_deref_mut() {
        // The events need no reading: the outputs are read below as they are now.
        d.poll();
        remember_displays(d.outputs());
    }
    let output = displays
        .as_ref()
        .zip(native)
        .and_then(|(d, n)| d.by_native(n))
        .map(|o| (o.id, o.native, o.refresh.interval));
    let now = Told {
        output: output.map(|(id, native, _)| (id, native)),
        interval: output.map(|(.., interval)| interval).or(reported).or(told.interval),
    };
    let interval = now.interval?;
    let was = std::mem::replace(told, now);
    if now.output != was.output {
        // No source for this output's vsync (X11), or none could be made:
        // the acquires are fitted, as on any display before ADR-0029.
        let ticks = displays.zip(now.output).and_then(|(d, (id, _))| d.ticks(id).ok());
        Some(ToRender::Output { interval, ticks })
    } else if now.interval != was.interval {
        Some(ToRender::Interval(interval))
    } else {
        None
    }
}

/// The OS's handle of the monitor `window` is on, as `gui_display` names
/// outputs: macOS's display id, X11's CRTC.
/// A user event the displays answer: their wake (`UserEvent::Display`) is
/// `follow` on what the window reports (`window`, read only then, `None`
/// with no window), its news for the render thread. What came, went or
/// changed is read off the displays as they are now (`follow` polls them,
/// which also starts or stops a vsync source), and only what the render
/// thread was not told is sent. Any other event is handed back.
fn on_display(
    event: UserEvent,
    displays: Option<&mut gui_display::Displays>,
    window: impl FnOnce() -> Option<(Option<u32>, Option<Duration>)>,
    told: &mut Told,
) -> Result<Option<ToRender>, UserEvent> {
    match event {
        UserEvent::Display => Ok(window().and_then(|(native, reported)| follow(displays, native, reported, told))),
        other => Err(other),
    }
}

/// The insets of `window` the system draws over for good, in points: on
/// iOS, where the surface covers the whole screen, around winit's safe
/// area (status bar, notch, home indicator); none elsewhere. The on-screen
/// keyboard is told apart (`Chrome::keyboard`).
fn safe_area(window: &Window) -> Option<[u32; 4]> {
    #[cfg(target_os = "ios")]
    {
        // In points (logical) and floats throughout: an inset is a
        // difference of two rectangles' edges, never below zero.
        let scale = window.scale_factor();
        let inner = window.inner_position().ok()?.to_logical::<f64>(scale);
        let outer = window.outer_position().ok()?.to_logical::<f64>(scale);
        let inner_size = window.inner_size().to_logical::<f64>(scale);
        let outer_size = window.outer_size().to_logical::<f64>(scale);
        let top = inner.y - outer.y;
        let left = inner.x - outer.x;
        let bottom = outer_size.height - inner_size.height - top;
        let right = outer_size.width - inner_size.width - left;
        let points = |v: f64| u32::try_from(crate::convert::f64_to_u64(v.max(0.0).round())).unwrap_or(0);
        let insets = [points(top), points(right), points(bottom), points(left)];
        (insets != [0; 4]).then_some(insets)
    }
    #[cfg(not(target_os = "ios"))]
    {
        let _ = window;
        None
    }
}

/// Whether the system shows `window` in dark mode: winit's theme, which it
/// does not know on iOS, where UIKit is asked.
fn dark_mode(window: &Window) -> bool {
    #[cfg(target_os = "ios")]
    {
        let _ = window;
        gui_display::dark_mode()
    }
    #[cfg(not(target_os = "ios"))]
    {
        window.theme() == Some(winit::window::Theme::Dark)
    }
}

/// Open `url` with the system's handler, on the platform thread; `done`
/// gets how it went ([`crate::open`]).
fn open_url(url: &str, done: impl FnOnce(crate::open::Opened) + 'static) {
    #[cfg(any(target_os = "macos", target_os = "ios"))]
    gui_display::open_url(url, done);
    #[cfg(not(any(target_os = "macos", target_os = "ios")))]
    done(Err(format!("opening {url} is not supported on this system yet")));
}

/// Points of `window`'s bottom the on-screen keyboard at `frame` covers.
fn keyboard_cover(window: &Window, frame: gui_display::KeyboardFrame) -> u32 {
    let scale = window.scale_factor();
    let Ok(origin) = window.outer_position().map(|p| p.to_logical::<f64>(scale)) else {
        return 0;
    };
    let size = window.outer_size().to_logical::<f64>(scale);
    let covered = covered_bottom((origin.x, origin.y, size.width, size.height), frame);
    u32::try_from(crate::convert::f64_to_u64(covered.round())).unwrap_or(0)
}

/// How much of the bottom of a window at `(x, y, width, height)` a keyboard
/// at `frame` covers, all in the screen's coordinate space: the window's
/// part below the keyboard's top edge. Only a keyboard over the window
/// across and reaching its bottom edge covers it; one beside the window, a
/// floating or undocked one above that edge (left whole, as Flutter's iOS
/// embedder does) and a hidden one below the window cover none.
fn covered_bottom((x, y, width, height): (f64, f64, f64, f64), frame: gui_display::KeyboardFrame) -> f64 {
    let bottom = y + height;
    let across = frame.left < x + width && frame.right > x;
    if !across || frame.bottom < bottom - 0.5 {
        return 0.0;
    }
    (bottom - frame.top).clamp(0.0, height.max(0.0))
}

fn native_of(window: &Window) -> Option<u32> {
    #[cfg(target_os = "macos")]
    {
        use winit::platform::macos::MonitorHandleExtMacOS;
        window.current_monitor().map(|m| m.native_id())
    }
    #[cfg(all(unix, not(any(target_os = "macos", target_os = "ios", target_os = "android"))))]
    {
        use winit::platform::x11::MonitorHandleExtX11;
        window.current_monitor().map(|m| m.native_id())
    }
    // No displays are read here yet (ADR-0029): no handle names one.
    #[cfg(not(any(target_os = "macos", all(unix, not(any(target_os = "ios", target_os = "android"))))))]
    {
        window.current_monitor().and(None)
    }
}

/// The display interval of the monitor `window` is on, when the platform
/// reports it.
fn interval_of(window: &Window) -> Option<Duration> {
    let mhz = window.current_monitor().and_then(|m| m.refresh_rate_millihertz())?;
    Some(clock::Vsync::from_millihertz(mhz).interval())
}

/// The input log `GUI_RECORD_INPUT` names, started for `window` (ADR-0015:
/// a log of the platform's own events, replayed by the compositor's tests).
fn window_header(window: &Window) -> input_log::Header {
    let platform = if cfg!(target_os = "macos") {
        input_log::Platform::MacOs
    } else if cfg!(windows) {
        input_log::Platform::Windows
    } else if is_wayland(window) {
        input_log::Platform::Wayland
    } else if cfg!(all(unix, not(any(target_os = "ios", target_os = "android")))) {
        input_log::Platform::X11
    } else {
        input_log::Platform::Other
    };
    let scale = f64_to_f32(window.scale_factor());
    let size = window.inner_size().to_logical::<f64>(window.scale_factor());
    input_log::Header {
        platform,
        size: (
            u32::try_from(crate::convert::f64_to_u64(size.width.round())).unwrap_or(u32::MAX),
            u32::try_from(crate::convert::f64_to_u64(size.height.round())).unwrap_or(u32::MAX),
        ),
        scale,
        source: String::new(),
    }
}

fn record_input(window: &Window) -> Option<Recorder> {
    let path = std::env::var_os("GUI_RECORD_INPUT")?;
    let mut header = window_header(window);
    header.source = format!("recorded with GUI_RECORD_INPUT, gui {}", env!("CARGO_PKG_VERSION"));
    match Recorder::start(std::path::Path::new(&path), &header) {
        Ok(r) => {
            eprintln!("recording input to {}", std::path::Path::new(&path).display());
            Some(r)
        }
        Err(e) => {
            eprintln!(
                "GUI_RECORD_INPUT: cannot write {}: {e}",
                std::path::Path::new(&path).display()
            );
            None
        }
    }
}

/// What a scroll event the window's tap took becomes, as winit's view
/// would make of it (`scrollWheel:`, winit 0.30.13 `view.rs`): the
/// modifiers the event holds, when they differ from those last told
/// (`update_modifiers`); the pointer moved to where it is, when it is
/// elsewhere and inside the view or a button is down (`mouse_motion`,
/// which skips a place outside the view with no button down); then the
/// wheel, with both of the OS's phases. In that order (Opus r7 N3).
fn tapped_events(s: &gui_display::Scroll, cursor: (f32, f32), held: Modifiers) -> Tapped {
    let m = s.modifiers;
    let now = Modifiers {
        shift: m.shift,
        control: m.control,
        alt: m.alt,
        command: m.command,
    };
    let modifiers = (now != held).then_some(input_log::Event::Modifiers(now));
    let moved = s
        .pointer()
        .map(|p| (f64_to_f32(p.0), f64_to_f32(p.1)))
        .filter(|&p| p != cursor)
        .map(|p| input_log::Event::Moved(p.0, p.1));
    let (x, y) = (f64_to_f32(s.delta.0), f64_to_f32(s.delta.1));
    let delta = if s.precise {
        input_log::WheelDelta::Pixels(x, y)
    } else {
        input_log::WheelDelta::Lines(x, y)
    };
    let wheel = input_log::Event::Wheel {
        delta,
        phase: wheel_phase(s),
    };
    Tapped {
        modifiers,
        moved,
        wheel,
    }
}

/// The events a tapped scroll event becomes ([`tapped_events`]), in order.
#[derive(Debug)]
struct Tapped {
    modifiers: Option<input_log::Event>,
    moved: Option<input_log::Event>,
    wheel: input_log::Event,
}

/// A scroll event's place in its gesture as the OS told it: its momentum's
/// phase while momentum runs (the two are never both set), else its
/// fingers'.
fn wheel_phase(s: &gui_display::Scroll) -> crate::compositor::WheelPhase {
    use crate::compositor::WheelPhase as W;
    use gui_display::ScrollPhase as P;
    match (s.momentum, s.phase) {
        // AppKit sends no `MayBegin` momentum; were it to, it starts the
        // momentum all the same.
        (P::MayBegin | P::Began, _) => W::MomentumBegan,
        (P::Changed | P::Stationary, _) => W::Momentum,
        (P::Ended | P::Cancelled, _) => W::MomentumEnded,
        // Fingers touched, not yet moving (`MayBegin`, a touch-to-stop):
        // the gesture's first contact. It ends the gesture before and
        // stops its fling, though nothing takes it; `Began` follows if the
        // fingers move (the same gesture, begun at this touch), `Cancelled`
        // if they lift without moving.
        (P::None, P::MayBegin) => W::Touched,
        (P::None, P::Began) => W::Began,
        (P::None, P::Changed | P::Stationary) => W::Changed,
        (P::None, P::Ended) => W::Ended,
        (P::None, P::Cancelled) => W::Cancelled,
        (P::None, P::None) => W::None,
    }
}

impl Platform {
    /// One step of the live resize check (`testing`): resizes the window
    /// every 90 ms and closes it after 40 steps.
    #[cfg(feature = "testing")]
    fn live_resize_check(&mut self, event_loop: &ActiveEventLoop) {
        let Some(s) = &mut self.state else { return };
        let Some(check) = &mut s.live_resize_check else { return };
        let now = Instant::now();
        if now < check.next {
            event_loop.set_control_flow(ControlFlow::WaitUntil(check.next));
            return;
        }
        #[cfg(target_os = "macos")]
        if let Some(finished) = gui_display::poll_mouse_resize_check(u64::from(s.window.id())) {
            if finished {
                self.close(event_loop);
            } else {
                check.next = now.checked_add(Duration::from_millis(90)).unwrap_or(now);
                event_loop.set_control_flow(ControlFlow::WaitUntil(check.next));
            }
            return;
        }
        if check.sent >= 40 {
            #[cfg(target_os = "macos")]
            {
                let passed = check.observed == check.sent && check.failed == 0;
                eprintln!(
                    "resize check {}: {} observed, {} failed",
                    if passed { "PASS" } else { "FAIL" },
                    check.observed,
                    check.failed
                );
                if !passed {
                    self.error = Some("live resize check failed".to_owned());
                }
            }
            #[cfg(not(target_os = "macos"))]
            eprintln!("resize check sent {} native geometry changes", check.sent);
            self.close(event_loop);
            return;
        }
        let step = check.sent;
        let width = 630.0 + f64::from(step.abs_diff(19)) * 5.0;
        let height = 520.0 + f64::from(step) * 3.0;
        check.sent = step.saturating_add(1);
        check.next = now.checked_add(Duration::from_millis(90)).unwrap_or(now);
        event_loop.set_control_flow(ControlFlow::WaitUntil(check.next));
        #[cfg(target_os = "macos")]
        gui_display::set_frame(u64::from(s.window.id()), width, height);
        #[cfg(not(target_os = "macos"))]
        let _requested_size = s.window.request_inner_size(LogicalSize::new(width, height));
    }

    /// Sends the drop told so far ([`Self::dropping`]) as one event, where
    /// the pointer is.
    fn send_drop(&mut self) {
        if self.dropping.is_empty() {
            return;
        }
        let paths = std::mem::take(&mut self.dropping);
        // AppKit tells a file dragged in without the pointer's moves:
        // the drop lands where the window server has the pointer now.
        #[cfg(target_os = "macos")]
        if let Some(s) = &self.state
            && let Some((x, y)) = gui_display::pointer_in_window(u64::from(s.window.id()))
        {
            use crate::convert::f64_to_f32;
            self.forward(input_log::Event::Moved(f64_to_f32(x), f64_to_f32(y)), Instant::now());
        }
        self.forward(input_log::Event::FilesDropped(paths), Instant::now());
    }

    fn window_event_now(&mut self, event_loop: &ActiveEventLoop, event: WindowEvent) {
        self.take_scrolls();
        if let Some(state) = self.state.as_mut() {
            state.access.process_event(&state.window, &event);
        }
        let scale = self.scale();
        if display_may_change(&event) {
            self.follow_display();
        }
        match event {
            WindowEvent::CloseRequested => self.close_requested(event_loop),
            WindowEvent::Focused(focused) => {
                self.focused = focused;
                if focused {
                    self.tell(Said::Focused);
                    // The user may have set it in the system's settings
                    // while the window was not focused.
                    if let Some(time) = gui_display::double_click_time() {
                        self.tell(Said::DoubleClickTime(time));
                    }
                }
                // Losing focus releases held keys and cancels pointers,
                // in order with the input before it.
                if !focused {
                    self.key_pairs.clear();
                    self.forward(input_log::Event::Blur, Instant::now());
                }
                self.follow_chrome();
            }
            WindowEvent::ThemeChanged(_) => self.follow_chrome(),
            WindowEvent::Occluded(hidden) => self.occluded(hidden),
            WindowEvent::Resized(size) => {
                // A configure: maximized or fullscreen may have changed with the size.
                self.follow_chrome();
                self.resized(Some((size.width, size.height)));
            }
            WindowEvent::ScaleFactorChanged { .. } => {
                self.follow_chrome();
                self.resized(None);
            }
            // On Wayland, the frame callback asked for after a present: the
            // render thread may draw again. Elsewhere the OS asks for what
            // the window shows (it was exposed): the next frame presents it.
            WindowEvent::RedrawRequested => {
                if let Some(s) = &self.state {
                    let m = if is_wayland(&s.window) {
                        ToRender::FrameCallback(Instant::now())
                    } else {
                        ToRender::Expose
                    };
                    s.threads.to_render.send(m).ok();
                }
            }
            // A scroll event winit made: where the window's scroll tap
            // takes them (macOS), winit makes none.
            event => {
                let physical = match &event {
                    WindowEvent::KeyboardInput { device_id, event, .. } => Some((*device_id, event.physical_key)),
                    _ => None,
                };
                if let Some(mut input) = input_log::from_winit(event, scale) {
                    if let Some(physical) = physical {
                        self.key_pairs.pair(physical, &mut input);
                    }
                    self.forward(input, Instant::now());
                }
            }
        }
    }

    /// Take in the scroll events the window's tap took, in the order the
    /// OS sent them, each stamped with its own time.
    #[cfg(target_arch = "wasm32")]
    fn take_scrolls(&mut self) {}
    #[cfg(not(target_arch = "wasm32"))]
    fn take_scrolls(&mut self) {
        loop {
            let Some(s) = self.tapped.borrow_mut().pop_front() else {
                return;
            };
            let t = tapped_events(&s, self.router.cursor(), self.router.modifiers());
            for e in [t.modifiers, t.moved].into_iter().flatten() {
                self.forward(e, s.at);
            }
            self.forward(t.wheel, s.at);
        }
    }

    /// Send what `event` becomes on, through the render thread (ADR-0033),
    /// stamped `at` (when the OS says it happened where it says so, else
    /// when it came) and with the frame on screen then, which it is routed
    /// in; with `event` itself while an input log is recorded there.
    ///
    /// A primary press is judged first, in that same frame
    /// ([`Self::drags_window`]): one that lands on a part marked to move
    /// the window goes to the window server and never to the UI. The
    /// judgement and the routing read one stamp, so they cannot disagree
    /// (failure classes 26 and 39).
    fn forward(&mut self, event: input_log::Event, at: Instant) {
        let shown = self
            .state
            .as_ref()
            .map(|s| s.threads.presented.seen_at(clock::nanos(at)));
        if let Some(seen) = shown
            && starts_primary_press(&event)
            && self.drags_window(seen, at)
        {
            return;
        }
        let logged = self.recording.then(|| event.clone());
        let routed = self.router.route(event);
        let (Some(s), Some(shown)) = (&self.state, shown) else {
            return;
        };
        match routed {
            Routed::Ui(input) => {
                track_pointer(&s.threads.presented, &input);
                s.threads.input(input, at, shown, logged);
            }
            Routed::Wheel {
                point,
                delta,
                precise,
                phase,
            } => s.threads.wheel(
                Wheel {
                    point,
                    delta,
                    at,
                    precise,
                    phase,
                    shown,
                },
                logged,
            ),
            Routed::Told(told) => s.threads.told(told, at, shown, logged.is_some()),
        }
    }

    /// Whether the primary press at the pointer, stamped `seen` (the frame
    /// on screen as it came, the one it would be routed in), moves the
    /// window (WINDOW-DRAG, D464, D465): the part of that frame under it
    /// says so ([`crate::compositor::window_part_at`], one indexed hit, no
    /// UI round trip), and the platform took it ([`Self::move_window`]).
    /// Then it is logged as the platform's decision, in order with the
    /// input around it, and the UI is sent nothing for it: it holds no
    /// press, so a release the OS drag swallows leaves nothing latched
    /// (class 37). A press the platform could not take goes to the UI.
    fn drags_window(&mut self, seen: Seen, at: Instant) -> bool {
        let point = self.router.cursor();
        let Some(s) = &self.state else { return false };
        let shown = s.threads.presented.resolve(seen);
        let fullscreen = s.window.fullscreen().is_some();
        if crate::compositor::window_part_at(&shown, point, fullscreen) != crate::compositor::WindowPart::Drag {
            return false;
        }
        let Some(clicks) = self.move_window(at, point) else {
            return false;
        };
        if let Some(s) = &self.state {
            s.threads.told(Said::WindowDrag { clicks }, at, seen, self.recording);
        }
        true
    }

    /// Hand the press AppKit is dispatching now to the window server, or
    /// run the title-bar double click on the next turn of the loop, never
    /// inside this dispatch (class 2: zoom and minimize post window events).
    /// The click count, or `None` when AppKit's current event is not this
    /// press (counted, `gui_display::drag_counts`) or the
    /// window cannot move: the press then goes to the UI.
    #[cfg(target_os = "macos")]
    fn move_window(&mut self, _at: Instant, point: (f32, f32)) -> Option<u8> {
        let s = self.state.as_ref()?;
        let window = u64::from(s.window.id());
        match gui_display::drag_window(window, (f64::from(point.0), f64::from(point.1))) {
            gui_display::WindowDrag::Moving => Some(1),
            gui_display::WindowDrag::DoubleClick => {
                self.proxy.send_event(UserEvent::TitleBarDoubleClick).ok();
                Some(2)
            }
            gui_display::WindowDrag::NotThisPress | gui_display::WindowDrag::Refused => None,
        }
    }

    /// Elsewhere: winit's drag, called in the press's own dispatch (a
    /// Wayland move needs the press's serial; Windows posts the caption
    /// press), or, for the second press of a double click
    /// ([`decoration::Caption`]'s GTK rule), maximize or restore on the
    /// next turn. Verified on macOS only (D302).
    #[cfg(not(target_os = "macos"))]
    fn move_window(&mut self, at: Instant, point: (f32, f32)) -> Option<u8> {
        self.state.as_ref()?;
        if self.title_clicks.press(at, point.0, point.1) == Some(WindowAction::ToggleMaximize) {
            self.proxy
                .send_event(UserEvent::Ui(ToPlatform::Window(WindowAction::ToggleMaximize)))
                .ok();
            return Some(2);
        }
        // Not a held press of the bar's: the window server has the pointer.
        self.title_clicks.released();
        let s = self.state.as_ref()?;
        match s.window.drag_window() {
            Ok(()) => Some(1),
            Err(e) => {
                eprintln!("window drag: {e}");
                None
            }
        }
    }

    /// Tell the UI what the platform found of its window now, in order
    /// with the input ([`Threads::told`]), logged as input is.
    fn tell(&self, told: Said) {
        let Some(s) = &self.state else { return };
        let at = Instant::now();
        let shown = s.threads.presented.seen_at(clock::nanos(at));
        s.threads.told(told, at, shown, self.recording);
    }

    /// Tell the UI what the speech recognizer said, each under its number.
    fn tell_speech(&self, said: Vec<(u64, speech::Heard)>) {
        for (id, heard) in said {
            self.tell(Said::Speech { id, heard });
        }
    }

    fn scale(&self) -> f32 {
        self.state.as_ref().map_or(1.0, |s| f64_to_f32(s.window.scale_factor()))
    }

    /// Where `w`'s buttons are over the app, under its transparent title
    /// bar (macOS); none in full screen, where the bar is not over it.
    fn window_buttons(&self, w: &Window) -> Option<[u32; 4]> {
        #[cfg(target_os = "macos")]
        if self.hooks.title_bar != TitleBar::Native && w.fullscreen().is_none() {
            return gui_display::window_buttons(u64::from(w.id()));
        }
        let _ = w;
        None
    }

    /// Tell the UI thread what the decorations show, when that changed.
    fn follow_chrome(&mut self) {
        let Some(s) = &self.state else { return };
        let w = &s.window;
        // With its own frame hidden, winit reports the window decorated
        // again only once the compositor draws the decorations after all.
        let client = self.chrome.client && (self.forced.is_some() || !w.is_decorated());
        let chrome = Chrome {
            client,
            title: self.title.clone(),
            maximized: w.is_maximized(),
            fullscreen: w.fullscreen().is_some(),
            active: self.focused && self.app_active,
            dark: dark_mode(w),
            resizable: w.is_resizable(),
            window_buttons: self.window_buttons(w),
            safe_area: safe_area(w),
            keyboard: self.keyboard.map_or(0, |k| keyboard_cover(w, k)),
        };
        if chrome != self.chrome {
            #[cfg(target_os = "macos")]
            if self.hooks.title_bar == TitleBar::Unified && chrome.fullscreen != self.chrome.fullscreen {
                gui_display::show_unified_toolbar(u64::from(w.id()), !chrome.fullscreen);
            }
            self.tell(Said::Chrome(chrome.clone()));
            self.chrome = chrome;
        }
    }

    /// Do what the window's own decorations asked.
    fn act(&mut self, event_loop: &ActiveEventLoop, action: WindowAction) {
        let Some(s) = &self.state else { return };
        let w = &s.window;
        let done = match action {
            WindowAction::Move => w.drag_window(),
            WindowAction::Resize(edge) => w.drag_resize_window(edge.direction()),
            WindowAction::Minimize => {
                w.set_minimized(true);
                Ok(())
            }
            WindowAction::ToggleMaximize => {
                w.set_maximized(!w.is_maximized());
                Ok(())
            }
            WindowAction::Close => {
                self.close_requested(event_loop);
                Ok(())
            }
            WindowAction::Menu { x, y } => {
                w.show_window_menu(LogicalPosition::new(x, y));
                Ok(())
            }
        };
        if let Err(e) = done {
            eprintln!("window {action:?}: {e}");
        }
    }

    /// The user closed the window: the app ends, or the window hides
    /// ([`WindowHooks::close`]).
    fn close_requested(&mut self, event_loop: &ActiveEventLoop) {
        match self.hooks.close {
            CloseAction::Exit => self.close(event_loop),
            CloseAction::Hide => self.show(false),
        }
    }

    /// Show or hide the window, telling the UI thread it can be seen or
    /// not; a minimized window shown comes back from the Dock.
    fn show(&mut self, shown: bool) {
        let Some(s) = &mut self.state else { return };
        if shown && s.window.is_minimized() == Some(true) {
            s.window.set_minimized(false);
        }
        s.window.set_visible(shown);
        s.visible = shown;
        self.tell(Said::Visible(shown));
        if let Some(speech) = self.speech.as_mut().filter(|_| !shown) {
            let said = speech.hidden();
            self.tell_speech(said);
        }
    }

    /// The window can be seen or not, as winit tells it.
    fn occluded(&mut self, hidden: bool) {
        if let Some(s) = &mut self.state {
            s.visible = !hidden;
        }
        self.tell(Said::Visible(!hidden));
        // On iOS this is the app entering or leaving the background. It may be suspended as soon as this
        // returns, and killed with no more word (D555).
        if cfg!(target_os = "ios")
            && let Some((session, _)) = self.state.as_ref().and_then(|s| s.threads.field.as_ref())
        {
            session.background(hidden, Duration::from_millis(100));
        }
    }

    /// The window cannot run: the error ends `run` with it. On iOS the event
    /// loop never returns, so the error is also written out where it happens.
    fn fail(&mut self, event_loop: &ActiveEventLoop, error: String) {
        #[cfg(target_os = "ios")]
        eprintln!("gui: {error}");
        self.error = Some(error);
        event_loop.exit();
    }

    fn close(&mut self, event_loop: &ActiveEventLoop) {
        // The microphone closes with the window: no ask comes from the UI
        // any more.
        self.speech = None;
        if let Some(sync) = self.state.as_ref().and_then(|state| state.resize.as_ref()) {
            sync.clear();
        }
        if self.state.as_ref().is_none_or(|state| state.threads.field.is_none()) {
            self.tell(Said::Quit);
        }
        event_loop.exit();
    }

    /// The window's size or scale changed: the render thread configures
    /// its surface to the size as it takes it (a swapchain not the window's
    /// size is out of date on Vulkan), showing the last frame at its own
    /// size until the UI commits one laid out at the new size and scale,
    /// which the UI takes in order with the input around it.
    fn resized(&mut self, reported: Option<(u32, u32)>) {
        let at = Instant::now();
        let scale = self.scale();
        let Some(s) = &mut self.state else { return };
        let size = reported.unwrap_or_else(|| {
            let size = s.window.inner_size();
            (size.width, size.height)
        });
        if s.size_told == Some((size, scale)) {
            return;
        }
        let initial = s.size_told.replace((size, scale)).is_none();
        let told = Said::Resized { size, scale };
        let shown = s.threads.presented.seen_at(clock::nanos(at));
        let sync = s
            .resize
            .as_deref()
            .filter(|_| !initial && s.visible && size.0 != 0 && size.1 != 0);
        if let Some(sync) = sync {
            let bound = resize::bound(interval_of(&s.window));
            let deadline = Duration::from_nanos(clock::nanos(at)).saturating_add(bound);
            #[cfg(target_os = "macos")]
            let expected_present = s.resize_present_times.iter().copied().max().unwrap_or_default();
            #[cfg(not(target_os = "macos"))]
            let expected_present = Duration::ZERO;
            #[cfg(target_os = "macos")]
            let expected_cleanup = s.resize_cleanup_times.iter().copied().max().unwrap_or_default();
            #[cfg(not(target_os = "macos"))]
            let expected_cleanup = Duration::ZERO;
            let request = sync.arm(deadline, expected_cleanup);
            #[cfg(all(target_os = "macos", feature = "testing"))]
            let before_flags = Instant::now();
            s.resize_transaction(true);
            #[cfg(all(target_os = "macos", feature = "testing"))]
            let enable = before_flags.elapsed();
            if !s.threads.told_resizing(told, at, shown, self.recording, Some(request)) {
                sync.decline();
            }
            #[cfg(all(target_os = "macos", feature = "testing"))]
            let before_wait = clock::start().elapsed();
            #[cfg(target_os = "macos")]
            let mut present = Duration::ZERO;
            let result = sync.wait_with(request, expected_present, &mut |drawn| {
                #[cfg(target_os = "macos")]
                let start = Instant::now();
                let size = drawn.present(true);
                #[cfg(target_os = "macos")]
                {
                    present = start.elapsed();
                }
                size
            });
            #[cfg(target_os = "macos")]
            let after_wait = clock::start().elapsed();
            s.resize_transaction(false);
            sync.finish(request);
            let presented = result.presented();
            #[cfg(target_os = "macos")]
            if presented.is_some() {
                s.note_resize_present(present);
            }
            #[cfg(any(target_os = "macos", windows))]
            if presented.is_none() {
                self.proxy.send_event(UserEvent::PresentLateResize).ok();
            }
            s.threads.to_render.send(ToRender::Wake).ok();
            #[cfg(target_os = "macos")]
            let after_cleanup = clock::start().elapsed();
            #[cfg(target_os = "macos")]
            {
                s.resize_cleanup_times.rotate_left(1);
                if let Some(sample) = s.resize_cleanup_times.last_mut() {
                    *sample = result.cleanup_sample(request, after_wait, after_cleanup);
                }
            }
            #[cfg(all(target_os = "macos", feature = "testing"))]
            if let Some(check) = &mut s.live_resize_check {
                let total = after_cleanup.saturating_sub(Duration::from_nanos(clock::nanos(at)));
                let cleanup = after_cleanup.saturating_sub(after_wait);
                let wait = after_wait.saturating_sub(before_wait).saturating_sub(present);
                let layers = gui_display::layer_geometry(u64::from(s.window.id()), s.resize_layers.as_ref());
                let physical = (f64::from(size.0), f64::from(size.1));
                let pinned = !layers.is_empty() && layers.iter().all(|layer| layer.pinned && layer.pixels == physical);
                let live = layers.iter().any(|layer| layer.live_resize);
                let budget_decline = result == resize::Wait::PresentWouldOverrun;
                eprintln!(
                    "resize {size:?} presented {presented:?} wait {wait:?} present {present:?} flags {enable:?} total {total:?} bound {bound:?} pinned {pinned} live {live} budget-decline {budget_decline} cleanup {cleanup:?}"
                );
                check.observed = check.observed.saturating_add(1);
                if presented != Some(size) || total > bound || !pinned {
                    check.failed = check.failed.saturating_add(1);
                }
            }
            #[cfg(not(all(target_os = "macos", feature = "testing")))]
            let _ = presented;
        } else {
            s.threads.told(told, at, shown, self.recording);
        }
    }

    /// Tell the render thread which display the window is on now and how
    /// often it refreshes, when that changed.
    fn follow_display(&mut self) {
        let Some(s) = &self.state else { return };
        let news = follow(
            self.displays.as_mut(),
            native_of(&s.window),
            interval_of(&s.window),
            &mut self.told,
        );
        if let Some(news) = news {
            s.threads.to_render.send(news).ok();
        }
    }

    /// The view iOS's keyboard types into, made when first asked for; `None`
    /// on every other system.
    fn typing(&mut self) -> Option<&gui_display::typing::TextInput> {
        if self.typing.is_none() {
            let wake = self.proxy.clone();
            self.typing = gui_display::typing::TextInput::new(move |number, typed| {
                wake.send_event(UserEvent::Typed(number, typed)).ok();
            });
        }
        self.typing.as_ref()
    }

    /// Show the system's magnifier for `at`, or put it away.
    fn magnify(&mut self, at: Option<Loupe>) {
        let Some(at) = at else {
            self.loupe = None;
            return;
        };
        let finger = (f64::from(at.at.0), f64::from(at.at.1));
        if self.loupe.is_none() {
            self.loupe = gui_display::Loupe::begin(finger);
        }
        if let Some(loupe) = &self.loupe {
            loupe.follow(finger, at.caret.map(|b| [b.x, b.y, b.width, b.height].map(f64::from)));
        }
    }

    /// Tell the platform's input method where it may type: on while an
    /// input that takes composed text has focus, its candidates at the
    /// caret, and started afresh when focus moves to another input, or the
    /// app ended a composition itself, so one never carries over.
    fn follow_ime(&mut self, target: Option<ImeTarget>) {
        if self.state.is_none() || target == self.ime {
            return;
        }
        if target.is_some() != self.ime.is_some()
            && let Some(on_typing) = self.hooks.on_typing.as_mut()
        {
            on_typing(target.is_some());
        }
        // iOS's keyboard has a view of its own to type into. A composition
        // the app ended is gone from the text it is told.
        if self.typing().is_some() {
            let moved = target.map(|t| t.field) != self.ime.map(|t| t.field);
            self.ime = target;
            let Some(keys) = &self.typing else { return };
            match target {
                Some(t) => {
                    keys.place([t.area.x, t.area.y, t.area.width, t.area.height].map(f64::from));
                    if moved {
                        keys.begin();
                    }
                }
                None => keys.end(),
            }
            return;
        }
        let Some(state) = self.state.as_ref() else { return };
        let on = target.filter(takes_input_method);
        let was = self.ime.filter(takes_input_method);
        let moved = on.map(|t| (t.field, t.run)) != was.map(|t| (t.field, t.run));
        let window = u64::from(state.window.id());
        if moved && was.is_some() {
            // Before the input method lets go: what it types as it does was
            // typed by the app already.
            gui_display::takes_text(window, false);
            state.window.set_ime_allowed(false);
            // winit forgets the marked text; the input method does too.
            gui_display::discard_marked_text();
        }
        if let Some(t) = on {
            if moved {
                state.window.set_ime_allowed(true);
                gui_display::takes_text(window, true);
            }
            state.window.set_ime_cursor_area(
                LogicalPosition::new(t.area.x, t.area.y),
                LogicalSize::new(t.area.width, t.area.height),
            );
        }
        self.ime = target;
    }
}

/// Whether the platform's input method is on for what is typed at `target`.
/// On a phone it is also the keyboard, the only way to type a password.
fn takes_input_method(target: &ImeTarget) -> bool {
    target.composes || cfg!(any(target_os = "ios", target_os = "android"))
}

impl ApplicationHandler<UserEvent> for Platform {
    /// A quit (⌘Q, the app menu's Quit; the system ending the app on iOS):
    /// the process ends as this returns. After a close, which asked the
    /// loop to end, [`run_until_closed`] returns instead and joins the threads.
    fn exiting(&mut self, event_loop: &ActiveEventLoop) {
        self.speech = None;
        if event_loop.exiting() {
            return;
        }
        if let Some(state) = &mut self.state {
            state.threads.quit_within(QUIT);
        }
        if let Some(observer) = self.on_exit.take() {
            observer.tell();
        }
    }

    /// On iOS the window opens as the app has launched, as UIKit's own apps
    /// do it, not as it first becomes active (`resumed` there): iOS also
    /// launches an app in the background, for a push, a background task or a
    /// message of the watch, and that one becomes active when the user opens
    /// it, maybe never (D572).
    #[cfg(target_os = "ios")]
    fn new_events(&mut self, event_loop: &ActiveEventLoop, cause: winit::event::StartCause) {
        if cause == winit::event::StartCause::Init {
            self.resumed(event_loop);
        }
    }

    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        let Some(start) = self.start.take() else {
            // iOS resumes the app each time it becomes active, and tells
            // winit of no theme change: one made meanwhile is read here.
            return self.follow_chrome();
        };
        // Hidden until the accessibility adapter is attached, which it must
        // be before the window first shows.
        let attrs = WindowAttributes::default()
            .with_title(self.title.clone())
            .with_visible(false)
            .with_active(!self.hooks.open_inactive);
        // On iOS the window is its screen: a size asked for becomes the
        // window's frame there, larger than the screen it shows on.
        #[cfg(not(target_os = "ios"))]
        let attrs = attrs.with_inner_size(LogicalSize::new(1280.0, 820.0));
        #[cfg(target_os = "macos")]
        let attrs = if self.hooks.title_bar != TitleBar::Native {
            use winit::platform::macos::WindowAttributesExtMacOS;
            attrs
                .with_titlebar_transparent(true)
                .with_title_hidden(true)
                .with_fullsize_content_view(true)
        } else {
            attrs
        };
        let window = match event_loop.create_window(attrs) {
            Ok(w) => Arc::new(w),
            Err(e) => {
                self.fail(event_loop, format!("create_window: {e}"));
                return;
            }
        };
        // The content view is the whole window already, so the taller bar
        // resizes nothing.
        #[cfg(target_os = "macos")]
        if self.hooks.title_bar == TitleBar::Unified {
            gui_display::unified_title_bar(u64::from(window.id()));
        }
        // The app owns its title bar's presses: AppKit no longer drags the
        // window from the strip over the content view, only the nodes
        // marked `window_drag` move it (D465 rung 1, `mouseDownCanMoveWindow`).
        #[cfg(target_os = "macos")]
        if self.hooks.title_bar != TitleBar::Native && !gui_display::own_title_bar_drags() {
            eprintln!("gui: AppKit's own title-bar drag could not be turned off; the strip still moves the window");
        }
        // winit has the compositor's first configure by now, so whether it
        // took the decorations is known before the first frame: if not, the
        // window draws its own and hides winit's.
        let client = self.forced.unwrap_or_else(|| compositor_left_decorations(&window));
        if client {
            window.set_decorations(false);
        }
        // The window has the keyboard focus when it is key in an active app:
        // shown from the background (`open -g`) it is made key, and told so,
        // in an app that is not active.
        self.focused = window.has_focus();
        self.app_active = gui_display::app_active().unwrap_or(true);
        // The surface is made here, on the main thread, as Metal wants;
        // the render thread draws into it from then on.
        let gpu = match GpuRenderer::for_window(Arc::clone(&window)) {
            Ok(r) => r,
            Err(e) => {
                self.fail(event_loop, format!("no GPU to paint the window on: {e}"));
                return;
            }
        };
        #[cfg(target_os = "macos")]
        let resize_layers = gui_display::ResizeLayers::resolve(u64::from(window.id()));
        pin_x11_pixels(&window);
        let access = accesskit_winit::Adapter::with_event_loop_proxy(event_loop, &window, self.proxy.clone());
        let proxy = self.proxy.clone();
        let callbacks: Option<Arc<dyn FrameCallbacks>> = if is_wayland(&window) {
            let w: Arc<Window> = Arc::clone(&window);
            Some(w)
        } else {
            None
        };
        let pace = Pace::Surface { callbacks };
        // 60 Hz until the platform says (Wayland's frame callbacks then fit it).
        let reported = interval_of(&window);
        // Publish the initial inventory before an observer can start its session.
        let wake = self.proxy.clone();
        self.displays = gui_display::Displays::connect(&window, move || {
            wake.send_event(UserEvent::Display).ok();
        })
        .ok();
        remember_displays(self.displays.as_ref().map_or(&[], gui_display::Displays::outputs));
        let resize = cfg!(any(target_os = "macos", windows)).then(|| Arc::new(resize::Sync::new()));
        let field =
            self.field.take().and_then(
                |config| match crate::field::Session::start(config, &window_header(&window)) {
                    Ok(session) => Some(session),
                    Err(e) => {
                        eprintln!("field recording: {e}");
                        None
                    }
                },
            );
        self.recording = field.is_some();
        let threads = match spawn(
            gpu,
            pace,
            reported.unwrap_or(Duration::from_micros(16_667)),
            self.title.clone(),
            start,
            Box::new(move |m| {
                proxy.send_event(UserEvent::Ui(m)).ok();
            }),
            Diagnostics {
                field,
                resize: resize.clone(),
                surface_events: Some(self.proxy.clone()),
                on_frame: self.hooks.on_frame.take(),
                ..Diagnostics::default()
            },
        ) {
            Ok(t) => t,
            Err(e) => {
                self.fail(event_loop, format!("cannot start the UI and render threads: {e}"));
                return;
            }
        };
        if let Some(on_open) = self.hooks.on_open.take() {
            match window.window_handle() {
                Ok(handle) => on_open(handle.as_raw()),
                Err(e) => eprintln!("window handle: {e}"),
            }
        }
        window.set_visible(true);
        if !self.recording
            && let Some(r) = record_input(&window)
        {
            // Written where each event is taken, under the route's lock:
            // by the render thread, which also says where it granted
            // frames, drew them and took commits, or by this thread while
            // input goes straight to the UI (ADR-0033).
            threads.forwarding.send(|route| route.record_with(r));
            self.recording = true;
        }
        // The window's scroll events whole, where the OS tells more than
        // winit hands on: queued as they come, taken in before the next
        // event winit hands on, and woken for should none come.
        let tapped = Rc::clone(&self.tapped);
        let wake = self.proxy.clone();
        let scrolls = gui_display::tap_scrolls(u64::from(window.id()), move |s| {
            tapped.borrow_mut().push_back(s);
            wake.send_event(UserEvent::Scrolled).ok();
        });
        let wake = self.proxy.clone();
        let activity = gui_display::watch_activity(move |active| {
            wake.send_event(UserEvent::Activity(active)).ok();
        });
        let wake = self.proxy.clone();
        let keyboard = gui_display::watch_keyboard(move |covered| {
            wake.send_event(UserEvent::Keyboard(covered)).ok();
        });
        let wake = self.proxy.clone();
        let reopen = (self.hooks.close == CloseAction::Hide)
            .then(|| {
                gui_display::on_reopen(move || {
                    wake.send_event(UserEvent::Reopen).ok();
                })
            })
            .flatten();
        self.state = Some(WindowState {
            window,
            access,
            threads,
            _scrolls: scrolls,
            _activity: activity,
            _keyboard: keyboard,
            _reopen: reopen,
            resize,
            #[cfg(target_os = "macos")]
            resize_layers,
            #[cfg(target_os = "macos")]
            resize_present_times: [Duration::from_millis(4); 16],
            #[cfg(target_os = "macos")]
            resize_cleanup_times: [Duration::from_micros(100); 16],
            size_told: None,
            visible: true,
            #[cfg(feature = "testing")]
            live_resize_check: std::env::args_os().any(|arg| arg == "--resize-check").then(|| {
                #[cfg(target_os = "macos")]
                measure_steady_resize_overhead();
                let now = Instant::now();
                LiveResizeCheck {
                    sent: 0,
                    observed: 0,
                    failed: 0,
                    next: now.checked_add(Duration::from_secs(2)).unwrap_or(now),
                }
            }),
        });
        // Launched in the background: iOS lets nothing be drawn there. winit
        // tells of the way to the foreground (`Occluded`), not of this.
        #[cfg(target_os = "ios")]
        if gui_display::in_background() {
            self.occluded(true);
        }
        // The monitor's own rate, as reported: what bounds the fit.
        self.follow_display();
        // Sent before the size, so the first frame is laid out with them.
        self.chrome.client = client;
        self.follow_chrome();
        self.resized(None);
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        self.send_drop();
        #[cfg(feature = "testing")]
        self.live_resize_check(event_loop);
        #[cfg(not(feature = "testing"))]
        let _ = event_loop;
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        if let WindowEvent::DroppedFile(path) = event {
            self.dropping.push(path);
            return;
        }
        self.send_drop();
        self.window_event_now(event_loop, event);
    }

    fn user_event(&mut self, event_loop: &ActiveEventLoop, event: UserEvent) {
        self.take_scrolls();
        let window = || {
            self.state
                .as_ref()
                .map(|s| (native_of(&s.window), interval_of(&s.window)))
        };
        let event = match on_display(event, self.displays.as_mut(), window, &mut self.told) {
            Ok(news) => {
                if let (Some(news), Some(s)) = (news, &self.state) {
                    s.threads.to_render.send(news).ok();
                }
                return;
            }
            Err(other) => other,
        };
        match event {
            UserEvent::Access(event) => {
                // An action is input: routed, logged and sent as any is.
                if let accesskit_winit::WindowEvent::ActionRequested(request) = event.window_event {
                    self.forward(input_log::Event::Act(request), Instant::now());
                    return;
                }
                match event.window_event {
                    accesskit_winit::WindowEvent::InitialTreeRequested => {
                        self.listening = true;
                        self.tell(Said::Access(true));
                    }
                    accesskit_winit::WindowEvent::ActionRequested(_) => {}
                    accesskit_winit::WindowEvent::AccessibilityDeactivated => {
                        self.listening = false;
                        self.tell(Said::Access(false));
                    }
                }
            }
            // Taken in above: the displays by `on_display`, the scrolls as
            // every event's first step.
            UserEvent::Display | UserEvent::Scrolled => {}
            UserEvent::SurfaceRemade => {
                if let Some(s) = &mut self.state {
                    s.refresh_resize_layers();
                }
            }
            UserEvent::Activity(active) => {
                self.app_active = active;
                self.follow_chrome();
            }
            UserEvent::Keyboard(frame) => {
                self.keyboard = Some(frame);
                self.follow_chrome();
            }
            UserEvent::Typed(number, typed) => {
                let composes = self.ime.is_none_or(|t| t.composes);
                let at = Instant::now();
                for event in typed.into_iter().flat_map(|t| input_log::from_typed(t, composes)) {
                    self.forward(event, at);
                }
                self.tell(Said::Typed(number));
            }
            UserEvent::Reopen => self.show(true),
            // The window may have closed or hidden since the press (class
            // 3): the action then finds no shown window and does nothing.
            #[cfg(target_os = "macos")]
            UserEvent::TitleBarDoubleClick => {
                if let Some(s) = &self.state {
                    gui_display::title_bar_double_click(u64::from(s.window.id()));
                }
            }
            #[cfg(any(target_os = "macos", windows))]
            UserEvent::PresentLateResize => {
                if let Some(s) = &mut self.state
                    && let Some(sync) = &s.resize
                {
                    #[cfg(target_os = "macos")]
                    let start = Instant::now();
                    if sync.present_late().is_some() {
                        #[cfg(target_os = "macos")]
                        s.note_resize_present(start.elapsed());
                        s.threads.to_render.send(ToRender::Wake).ok();
                    }
                }
            }
            #[cfg(target_os = "macos")]
            UserEvent::MakeSurface => {
                let Some(s) = &mut self.state else { return };
                match GpuRenderer::make_native_surface(Arc::clone(&s.window)) {
                    Ok(surface) => {
                        s.refresh_resize_layers();
                        s.threads.to_render.send(ToRender::NativeSurface(surface)).ok();
                    }
                    Err(error) => {
                        self.error = Some(format!("recreating the window surface: {error}"));
                        self.close(event_loop);
                    }
                }
            }
            UserEvent::Ui(ToPlatform::Cursor(c)) => {
                if let Some(s) = &self.state {
                    s.window.set_cursor(c);
                }
            }
            UserEvent::Ui(ToPlatform::Window(action)) => self.act(event_loop, action),
            UserEvent::Ui(ToPlatform::Ime(target)) => self.follow_ime(target),
            UserEvent::Ui(ToPlatform::SelectionHaptic) => gui_display::selection_haptic(),
            UserEvent::Ui(ToPlatform::Service(asked)) => {
                if let Some(s) = &self.state {
                    let window = u64::from(s.window.id());
                    let at = [asked.at.x, asked.at.y, asked.at.width, asked.at.height].map(f64::from);
                    match asked.service {
                        Service::LookUp => gui_display::services::look_up(window, &asked.text, at),
                        Service::Share => gui_display::services::share(window, &asked.text, at),
                        Service::Drag => gui_display::services::drag(window, &asked.text, [at[0], at[1]]),
                    }
                }
            }
            UserEvent::Ui(ToPlatform::Loupe(at)) => self.magnify(at),
            UserEvent::Ui(ToPlatform::TypedInto(into)) => {
                if let Some(keys) = self.typing() {
                    keys.follow(into.after, into.field.as_ref());
                }
            }
            // With the window gone, no one waits for the answer.
            UserEvent::Ui(ToPlatform::OpenUrl(id, url)) => {
                if let Some(s) = &self.state {
                    let to_ui = s.threads.to_ui.clone();
                    open_url(&url, move |opened| {
                        to_ui.send(ToUi::Opened(id, opened)).ok();
                    });
                }
            }
            // With the window gone, no one waits for the answer. The chooser
            // may answer from another thread (iOS's Photos copies each image
            // off the main thread).
            UserEvent::Ui(ToPlatform::Pick(id, ask)) => {
                if let Some(s) = &self.state {
                    let to_ui = s.threads.to_ui.clone();
                    gui_display::pick::pick(ask, move |picked| {
                        to_ui.send(ToUi::Picked(id, picked)).ok();
                    });
                }
            }
            UserEvent::Ui(ToPlatform::Speech(ask)) => {
                // With the window gone, or closing, no one hears the answer.
                if let Some(s) = self.state.as_ref().filter(|_| !event_loop.exiting()) {
                    let shown = s.window.is_visible() != Some(false) && s.window.is_minimized() != Some(true);
                    let proxy = &self.proxy;
                    let speech = self.speech.get_or_insert_with(|| {
                        let wake = proxy.clone();
                        speech::Recognizer::new(move |step| {
                            wake.send_event(UserEvent::Speech(step)).ok();
                        })
                    });
                    let said = speech.ask(ask, shown);
                    self.tell_speech(said);
                }
            }
            UserEvent::Speech(step) => {
                if let Some(speech) = &mut self.speech {
                    let said = speech.step(step);
                    self.tell_speech(said);
                }
            }
            UserEvent::Ui(ToPlatform::RenderFailed(why)) => {
                eprintln!("the render thread stopped ({why}); the window shows its last frame and still takes input");
                self.failed = true;
            }
            UserEvent::Ui(ToPlatform::Access(update)) => {
                if let Some(s) = self.state.as_mut()
                    && self.listening
                {
                    s.access.update_if_active(|| *update);
                }
            }
        }
    }
}

/// An app on its UI and render threads with no window (ADR-0015): the
/// render thread draws into its canvas at a fixed rate, and whoever holds
/// this is the platform thread, stamping input. What the stress scenes and
/// the threading tests measure.
pub struct Offscreen {
    threads: Threads,
    log: Arc<Mutex<Vec<FrameStat>>>,
    cursor: (f32, f32),
    /// What [`Self::send`] routes the platform's events by, as the
    /// window's event loop does.
    router: Router,
    /// [`Self::send`] logs what it sends ([`Self::record_input`]).
    recording: bool,
}

impl Offscreen {
    #[doc(hidden)]
    #[must_use]
    #[cfg(any(test, feature = "testing"))]
    pub fn field_writer_name(&self) -> Option<&str> {
        self.threads
            .field
            .as_ref()
            .and_then(|(session, _)| session.worker_name())
    }

    /// Start `start`'s handler on a UI thread, drawn `size` physical pixels
    /// at `scale` by a render thread ticking every `interval`.
    ///
    /// # Errors
    ///
    /// When there is no GPU or a thread cannot start.
    pub fn start(
        start: impl FnOnce() -> Box<dyn WindowHandler> + Send + 'static,
        size: (u32, u32),
        scale: f32,
        interval: Duration,
    ) -> Result<Self, String> {
        Self::start_field(UiStart::Custom(Box::new(start)), size, scale, interval, None)
    }

    pub(crate) fn start_field(
        start: UiStart,
        size: (u32, u32),
        scale: f32,
        interval: Duration,
        field: Option<crate::field::FieldConfig>,
    ) -> Result<Self, String> {
        let gpu = GpuRenderer::headless().map_err(|e| e.to_string())?;
        let log = Arc::new(Mutex::new(Vec::new()));
        let field = field
            .map(|config| {
                let logical = |n| crate::convert::f64_to_u64(f64::from(u32_to_f32(n) / scale).round());
                crate::field::Session::start(
                    config,
                    &input_log::Header {
                        platform: input_log::Platform::Other,
                        size: (
                            u32::try_from(logical(size.0)).unwrap_or(u32::MAX),
                            u32::try_from(logical(size.1)).unwrap_or(u32::MAX),
                        ),
                        scale,
                        source: String::new(),
                    },
                )
            })
            .transpose()
            .map_err(|e| e.to_string())?;
        let recording = field.is_some();
        let threads = spawn(
            gpu,
            Pace::Ticker(interval),
            interval,
            "offscreen".to_owned(),
            start,
            Box::new(|_| {}),
            Diagnostics {
                log: Some(Arc::clone(&log)),
                field,
                ..Diagnostics::default()
            },
        )
        .map_err(|e| e.to_string())?;
        threads.told(
            Said::Resized { size, scale },
            Instant::now(),
            Seen::BeforeFirst,
            recording,
        );
        Ok(Self {
            threads,
            log,
            cursor: (0.0, 0.0),
            router: Router::default(),
            recording,
        })
    }

    /// Log what [`Self::send`] sends, and what the render thread observes,
    /// to `path` from now on, as `GUI_RECORD_INPUT` logs a window's
    /// (ADR-0033): headed `size` logical pixels at `scale`.
    ///
    /// # Errors
    ///
    /// When `path` cannot be written.
    pub fn record_input(&mut self, path: &std::path::Path, size: (u32, u32), scale: f32) -> std::io::Result<()> {
        if self.threads.field.is_some() {
            return Err(std::io::Error::other("field recording already owns the input log"));
        }
        let header = input_log::Header {
            platform: input_log::Platform::Other,
            size,
            scale,
            source: "recorded offscreen".to_owned(),
        };
        let r = Recorder::start(path, &header)?;
        // Its compositor flings as the platform the log names does, so a
        // replay of it does the same (Codex r13: the matrix flings).
        self.threads
            .to_render
            .send(ToRender::Flings(!header.platform.flings_itself()))
            .ok();
        self.threads.forwarding.send(|route| route.record_with(r));
        self.recording = true;
        Ok(())
    }

    /// Make the render thread panic when it next reaches `stage` (fault
    /// injection, [`crate::compositor::thread::PanicStage`]).
    #[cfg(test)]
    pub(crate) fn panic_render_at(&self, stage: crate::compositor::thread::PanicStage) {
        self.threads.to_render.send(ToRender::PanicAt(stage)).ok();
    }

    /// Hold the render thread up for `long`, once, `wait` from now (fault
    /// injection: a busy machine).
    #[cfg(test)]
    pub(crate) fn stall_render_after(&self, wait: Duration, long: Duration) {
        self.threads.to_render.send(ToRender::StallAfter(wait, long)).ok();
    }

    /// Whether the render thread answers within `timeout` that it has
    /// nothing left to draw.
    #[cfg(test)]
    pub(crate) fn render_idle_within(&self, timeout: Duration) -> bool {
        let (tx, rx) = mpsc::channel();
        self.threads.to_render.send(ToRender::Idle(tx)).is_ok() && rx.recv_timeout(timeout).unwrap_or(false)
    }

    /// Send `event` as the platform thread sends one it took from the OS,
    /// stamped now: routed as the window's event loop routes it, and logged
    /// once recording ([`Self::record_input`]).
    pub fn send(&mut self, event: input_log::Event) {
        self.send_at(event, Instant::now());
    }

    /// [`Self::send`] stamped `at` (not after now), as a platform stamps
    /// an event with the time the OS took it: a script's events spaced so
    /// whatever their sending's delays (a trackpad's speed, its fling).
    pub(crate) fn send_at(&mut self, event: input_log::Event, at: Instant) {
        let logged = self.recording.then(|| event.clone());
        let routed = self.router.route(event);
        self.cursor = self.router.cursor();
        let shown = self.threads.presented.seen_at(clock::nanos(at));
        match routed {
            Routed::Ui(input) => {
                track_pointer(&self.threads.presented, &input);
                self.threads.input(input, at, shown, logged);
            }
            Routed::Wheel {
                point,
                delta,
                precise,
                phase,
            } => self.threads.wheel(
                Wheel {
                    point,
                    delta,
                    at,
                    precise,
                    phase,
                    shown,
                },
                logged,
            ),
            Routed::Told(told) => self.threads.told(told, at, shown, logged.is_some()),
        }
    }

    /// Send `input` as the platform thread does, stamped now.
    pub fn input(&mut self, input: Input) {
        if let Input::PointerMoved { x, y } | Input::MouseDown { x, y } | Input::MouseUp { x, y } = input {
            self.cursor = (x, y);
        }
        let now = Instant::now();
        let shown = self.threads.presented.seen_at(clock::nanos(now));
        track_pointer(&self.threads.presented, &input);
        self.threads.input(input, now, shown, None);
    }

    /// Draw `size` physical pixels at `scale` from now on, as a window
    /// resized or moved to another display is.
    pub fn resize(&mut self, size: (u32, u32), scale: f32) {
        let now = Instant::now();
        let shown = self.threads.presented.seen_at(clock::nanos(now));
        self.threads
            .told(Said::Resized { size, scale }, now, shown, self.recording);
    }

    /// Turn the wheel at the pointer by `delta` (a trackpad's when `precise`).
    pub fn wheel(&mut self, delta: (f32, f32), precise: bool) {
        let (point, shown) = (self.cursor, self.shown().seen());
        let wheel = Wheel {
            point,
            delta,
            at: Instant::now(),
            precise,
            phase: crate::compositor::WheelPhase::None,
            shown,
        };
        self.threads.wheel(wheel, None);
    }

    /// What is on screen now.
    #[must_use]
    pub fn shown(&self) -> Shown {
        self.threads.presented.now()
    }

    /// The frame on screen now; before any, an empty one.
    #[must_use]
    pub fn presented(&self) -> Arc<crate::compositor::Presented> {
        match self.shown() {
            Shown::Frame(p) => p,
            Shown::BeforeFirst | Shown::Gone(_) => Arc::default(),
        }
    }

    /// The frames the render thread drew since the last call.
    #[must_use]
    pub fn take_frames(&self) -> Vec<FrameStat> {
        std::mem::take(&mut *self.log.lock().unwrap_or_else(PoisonError::into_inner))
    }

    /// The input the UI took to handle since the last call, in the order
    /// it took them, each with how long after it was sent ([`Self::input`]).
    #[must_use]
    pub fn take_input_latencies(&self) -> Vec<(Input, Duration)> {
        self.threads.latency.as_ref().map_or_else(Vec::new, |l| {
            std::mem::take(&mut *l.lock().unwrap_or_else(PoisonError::into_inner))
        })
    }

    /// The input the render thread handed on since the last call, each
    /// with how long after it was sent: its hop alone (ADR-0033).
    #[must_use]
    pub fn take_forward_latencies(&self) -> Vec<(Input, Duration)> {
        self.threads.forwarded.as_ref().map_or_else(Vec::new, |l| {
            std::mem::take(&mut *l.lock().unwrap_or_else(PoisonError::into_inner))
        })
    }

    /// How the OS schedules the UI and render threads (ADR-0015): each
    /// thread's name and what it was given.
    #[must_use]
    pub fn priorities(&self) -> Vec<(&'static str, Applied)> {
        self.threads
            .priorities
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    /// Lose the render thread's GPU device, as a driver reset would
    /// (ADR-0015's invariant 7: it is made again and the window drawn whole).
    pub fn lose_device(&self) {
        self.threads.to_render.send(ToRender::LoseDevice).ok();
    }

    /// Lose the GPU device with no other answering for `long`, as a GPU
    /// still resetting (fault injection).
    pub fn lose_device_for(&self, long: Duration) {
        self.threads.to_render.send(ToRender::HoldLost(long)).ok();
    }

    /// Make the render thread panic, as a bug in it would (invariant 7: it
    /// starts afresh from a full commit of the UI's).
    pub fn panic_render(&self) {
        self.threads.to_render.send(ToRender::Panic).ok();
    }

    /// Whether input goes through the render thread now (ADR-0033), not
    /// straight to the UI.
    #[must_use]
    pub fn through(&self) -> bool {
        self.threads.forwarding.send(|route| route.through)
    }

    /// The last frame, read back.
    #[must_use]
    pub fn capture(&self) -> Option<Pixels> {
        self.capture_within(Duration::from_secs(5))
    }

    /// The last frame, read back if the render thread answers within
    /// `timeout`.
    #[must_use]
    pub fn capture_within(&self, timeout: Duration) -> Option<Pixels> {
        let (tx, rx) = mpsc::channel();
        self.threads.to_render.send(ToRender::Capture(None, tx)).ok()?;
        rx.recv_timeout(timeout).ok().flatten()
    }
}

impl Drop for Offscreen {
    fn drop(&mut self) {
        if self.threads.field.is_some() {
            self.threads.finish_field();
            return;
        }
        self.threads.to_ui.send(ToUi::Quit).ok();
        self.threads.to_render.send(ToRender::Quit).ok();
    }
}

/// The platform side of the in-process display used by resize checks.
#[cfg(feature = "testing")]
pub(crate) struct ResizeScript {
    threads: Threads,
    sync: Arc<resize::Sync>,
    interval: Duration,
}

#[cfg(feature = "testing")]
impl ResizeScript {
    pub(crate) fn start(
        start: Box<dyn FnOnce() -> Box<dyn WindowHandler> + Send>,
        display: &crate::testing::VirtualDisplay,
        size: (u32, u32),
        scale: f32,
        interval: Duration,
    ) -> Result<Self, String> {
        let mut gpu = GpuRenderer::with_virtual_window(size).map_err(|e| e.to_string())?;
        gpu.bind_virtual_display(display.clone());
        let sync = Arc::new(resize::Sync::new());
        let threads = spawn(
            gpu,
            Pace::Surface { callbacks: None },
            interval,
            "scripted resize".to_owned(),
            UiStart::Custom(start),
            Box::new(|_| {}),
            Diagnostics {
                resize: Some(Arc::clone(&sync)),
                ..Diagnostics::default()
            },
        )
        .map_err(|e| e.to_string())?;
        let at = Instant::now();
        threads.told(Said::Resized { size, scale }, at, Seen::BeforeFirst, false);
        Ok(Self {
            threads,
            sync,
            interval,
        })
    }

    pub(crate) fn resize(&self, size: (u32, u32), scale: f32, wait: bool) -> Option<(u32, u32)> {
        let at = Instant::now();
        let shown = self.threads.presented.seen_at(clock::nanos(at));
        if !wait {
            self.threads.told(Said::Resized { size, scale }, at, shown, false);
            return None;
        }
        let request = self.sync.arm(
            clock::start()
                .elapsed()
                .saturating_add(resize::bound(Some(self.interval))),
            Duration::ZERO,
        );
        if !self
            .threads
            .told_resizing(Said::Resized { size, scale }, at, shown, false, Some(request))
        {
            self.sync.decline();
        }
        let result = self.sync.wait(request);
        self.send(ToRender::Wake);
        result
    }

    pub(crate) fn present_late_resize(&self) {
        if self.sync.present_late().is_some() {
            self.send(ToRender::Wake);
        }
    }

    pub(crate) fn send(&self, message: ToRender) {
        self.threads.to_render.send(message).ok();
    }

    pub(crate) fn read(&self, texture: wgpu::Texture) -> Option<Pixels> {
        let (tx, rx) = mpsc::channel();
        self.send(ToRender::ReadVirtual(texture, tx));
        rx.recv_timeout(Duration::from_secs(2)).ok().flatten()
    }

    pub(crate) fn wheel(&self, point: (f32, f32), delta: (f32, f32), phase: crate::compositor::WheelPhase) {
        let at = Instant::now();
        let shown = self.threads.presented.seen_at(clock::nanos(at));
        self.threads.wheel(
            Wheel {
                point,
                delta,
                at,
                precise: true,
                phase,
                shown,
            },
            None,
        );
    }
}

#[cfg(feature = "testing")]
impl Drop for ResizeScript {
    fn drop(&mut self) {
        self.sync.clear();
        self.threads.join();
    }
}

#[cfg(test)]
mod tests {
    use super::PointerResampler;
    use super::covered_bottom;
    use super::input_log::Router;
    use crate::events::Modifiers;

    /// A keyboard covers a window's part below its top only when it is over
    /// the window across and reaches its bottom edge: an iPhone (window =
    /// screen), an iPad window ending above the screen's bottom, a floating
    /// keyboard, a hidden one and one beside a Stage Manager window.
    #[test]
    fn keyboard_covers_the_window_below_its_top_when_docked() {
        let frame = |left, top, right, bottom| gui_display::KeyboardFrame {
            left,
            top,
            right,
            bottom,
        };
        assert_eq!(
            covered_bottom((0.0, 0.0, 390.0, 844.0), frame(0.0, 508.0, 390.0, 844.0)),
            336.0
        );
        assert_eq!(
            covered_bottom((0.0, 100.0, 768.0, 600.0), frame(0.0, 650.0, 1024.0, 1024.0)),
            50.0
        );
        assert_eq!(
            covered_bottom((0.0, 0.0, 1024.0, 1024.0), frame(300.0, 300.0, 620.0, 600.0)),
            0.0
        );
        assert_eq!(
            covered_bottom((0.0, 0.0, 390.0, 844.0), frame(0.0, 844.0, 390.0, 1180.0)),
            0.0
        );
        assert_eq!(
            covered_bottom((0.0, 100.0, 500.0, 600.0), frame(650.0, 500.0, 970.0, 750.0)),
            0.0
        );
    }

    /// What the compositor scrolled `take` numbers, one container's worth.
    fn pulled(take: u64) -> crate::compositor::Pulled {
        crate::compositor::Pulled {
            take,
            deltas: vec![crate::compositor::ScrollDelta::default()],
        }
    }

    /// The threads of a closed window as `run_until_closed` ends them:
    /// stand-in UI and render threads, each ending on its quit, `app` held
    /// by the UI thread as its handler is.
    fn closing_threads(
        ui: impl FnOnce(std::sync::mpsc::Receiver<super::ToUi>) + Send + 'static,
        render_ended: std::sync::Arc<std::sync::Mutex<Vec<&'static str>>>,
    ) -> super::Threads {
        use std::sync::{Arc, Mutex, mpsc};

        use super::{Compositor, Forwarding, ToRender, ToUi};

        let (to_render, render_rx) = mpsc::channel::<ToRender>();
        let (to_ui, ui_rx) = mpsc::channel::<ToUi>();
        let ui = std::thread::spawn(move || ui(ui_rx));
        let render = std::thread::spawn(move || {
            while let Ok(m) = render_rx.recv() {
                if matches!(m, ToRender::Quit) {
                    render_ended.lock().unwrap().push("render ended");
                    return;
                }
            }
        });
        super::Threads {
            to_ui,
            to_render: to_render.clone(),
            waker: Arc::new(to_render),
            presented: Compositor::new(super::Glyphs::for_os()).timeline(),
            priorities: Arc::new(Mutex::new(Vec::new())),
            forwarding: Forwarding::new(),
            latency: None,
            forwarded: None,
            field: None,
            ui: Some(ui),
            render: Some(render),
        }
    }

    #[test]
    fn a_closed_window_drops_the_app_on_its_ui_thread_before_the_render_thread_ends() {
        use std::sync::{Arc, Mutex};

        struct App(Arc<Mutex<Vec<&'static str>>>);
        impl Drop for App {
            fn drop(&mut self) {
                self.0.lock().unwrap().push("app dropped");
            }
        }
        let order = Arc::new(Mutex::new(Vec::new()));
        let app = App(Arc::clone(&order));
        let mut threads = closing_threads(
            move |rx| {
                let _app = app;
                while let Ok(m) = rx.recv() {
                    if matches!(m, super::ToUi::Quit) {
                        return;
                    }
                }
            },
            Arc::clone(&order),
        );
        assert!(!threads.join(), "both threads ended cleanly");
        assert_eq!(*order.lock().unwrap(), ["app dropped", "render ended"]);
        assert!(threads.ui.is_none() && threads.render.is_none(), "both joined");
    }

    /// A quit lets the app drop before the process ends, and one that hangs holds it up to the limit only.
    #[test]
    fn a_quit_waits_for_the_app_to_drop_up_to_its_limit() {
        use std::sync::{Arc, Mutex, mpsc};
        use std::time::{Duration, Instant};

        let quits = |rx: mpsc::Receiver<super::ToUi>| {
            while let Ok(m) = rx.recv() {
                if matches!(m, super::ToUi::Quit) {
                    return;
                }
            }
        };
        let order = Arc::new(Mutex::new(Vec::new()));
        let dropped = Arc::clone(&order);
        let mut threads = closing_threads(
            move |rx| {
                quits(rx);
                dropped.lock().unwrap().push("app dropped");
            },
            Arc::clone(&order),
        );
        threads.quit_within(Duration::from_secs(10));
        assert_eq!(*order.lock().unwrap(), ["app dropped", "render ended"]);

        let (release, held) = mpsc::channel::<()>();
        let mut threads = closing_threads(
            move |rx| {
                quits(rx);
                held.recv().ok();
            },
            Arc::default(),
        );
        let asked = Instant::now();
        threads.quit_within(Duration::from_millis(50));
        let took = asked.elapsed();
        assert!(
            took >= Duration::from_millis(50) && took < Duration::from_secs(5),
            "{took:?}"
        );
        release.send(()).unwrap();
    }

    #[test]
    fn an_exit_observer_is_told_once() {
        use std::sync::Arc;
        use std::sync::atomic::{AtomicUsize, Ordering};

        let told = Arc::new(AtomicUsize::new(0));
        let count = Arc::clone(&told);
        let observer = crate::ExitObserver::new(move || {
            count.fetch_add(1, Ordering::Relaxed);
        });
        let clone = observer.clone();
        assert!(std::thread::spawn(move || clone.tell()).join().unwrap() && observer.tell());
        assert_eq!(told.load(Ordering::Relaxed), 1, "its clones share the one call");
        let observer = crate::ExitObserver::new(|| panic!("the app's own exit failed"));
        assert!(!observer.tell(), "a panic is caught");
        assert!(observer.tell(), "and it is not called again");
    }

    #[test]
    fn a_ui_thread_that_panicked_makes_the_close_fail() {
        let order = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        let mut threads = closing_threads(|_| panic!("the app panicked"), std::sync::Arc::clone(&order));
        assert!(threads.join(), "a panicked UI thread is a failed close");
        assert_eq!(*order.lock().unwrap(), ["render ended"], "the render thread still ends");
    }

    /// Opus r10 P1, sent as the platform sends (r11 nit: through
    /// [`super::Threads::input`], not a stand-in): a log being recorded as
    /// the render thread panics. The press it had not taken is handed on
    /// as it diverts, and the release the platform sends straight after:
    /// both are in the log, in that order, each after the frame it was
    /// routed in, and the release reaches the UI straight.
    #[test]
    fn input_taken_on_the_fallback_path_is_in_the_log() {
        use std::sync::{Arc, Mutex, mpsc};
        use std::time::{Duration, Instant};

        use super::{Compositor, Forwarding, GpuRenderer, Input, Pace, RenderThread, Seen, ToUi, input_log};

        let Ok(gpu) = GpuRenderer::headless() else {
            eprintln!("no GPU: skipped");
            return;
        };
        let path = std::env::temp_dir().join(format!("gui-fallback-log-{}.txt", std::process::id()));
        let header = input_log::Header {
            platform: input_log::Platform::Other,
            size: (64, 64),
            scale: 1.0,
            source: "a test".to_owned(),
        };
        let Ok(recorder) = input_log::Recorder::start(&path, &header) else {
            eprintln!("no temp file: skipped");
            return;
        };
        let (to_render, rx) = mpsc::channel();
        let (to_ui, ui_rx) = mpsc::channel();
        let compositor = Compositor::new(super::Glyphs::for_os());
        let presented = compositor.timeline();
        let forwarding = Forwarding::new();
        forwarding.send(|route| route.record_with(recorder));
        let mut thread = RenderThread::new(
            compositor,
            gpu,
            rx,
            Box::new(|_| {}),
            Duration::from_millis(1),
            Pace::Ticker(Duration::from_millis(1)),
            None,
        )
        .forwarding(Arc::clone(&forwarding));
        let threads = super::Threads {
            to_ui,
            to_render: to_render.clone(),
            waker: Arc::new(to_render),
            presented,
            priorities: Arc::new(Mutex::new(Vec::new())),
            forwarding,
            latency: None,
            forwarded: None,
            field: None,
            ui: None,
            render: None,
        };
        let at = Instant::now();
        let (down, up) = (Input::MouseDown { x: 1.0, y: 2.0 }, Input::MouseUp { x: 1.0, y: 2.0 });
        threads.input(down, at, Seen::Frame(4), Some(input_log::Event::Primary(true)));
        thread.divert();
        threads.input(up.clone(), at, Seen::Frame(5), Some(input_log::Event::Primary(false)));
        assert!(
            ui_rx
                .try_iter()
                .any(|m| matches!(m, ToUi::RoutedInput(i, ..) if i == up)),
            "the release went straight to the UI"
        );
        let until = Instant::now() + Duration::from_secs(5);
        let log = loop {
            let text = std::fs::read_to_string(&path).unwrap_or_default();
            if let Ok(log) = input_log::InputLog::parse(&text)
                && log.events.len() == 2
            {
                assert_eq!(text.lines().next(), Some("gui-input-log 3"));
                assert!(log.field.is_none(), "a standalone recording has no field metadata");
                break log;
            }
            assert!(Instant::now() < until, "the log has both: {text}");
            std::thread::sleep(Duration::from_millis(5));
        };
        std::fs::remove_file(&path).ok();
        let events: Vec<_> = log.events.iter().map(|e| e.event.clone()).collect();
        assert_eq!(
            events,
            [input_log::Event::Primary(true), input_log::Event::Primary(false)]
        );
        let seen: Vec<_> = log.observed.iter().map(|o| (o.after, o.what)).collect();
        assert_eq!(
            seen,
            [
                // Begun before any commit was applied.
                (0, input_log::Observation::Uncommitted),
                (0, input_log::Observation::Diverted),
                (0, input_log::Observation::Seen(Some(4))),
                (1, input_log::Observation::Seen(Some(5)))
            ]
        );
    }

    /// ADR-0033: what rides with each input the render thread hands on is
    /// taken in right before that input is handled, after the drag moves
    /// held before it, whichever way it came (through the render thread,
    /// or straight while it could not serve); a held move's is taken in as
    /// the move comes, so the move sent later is handled after it.
    #[test]
    fn what_rides_with_input_is_taken_in_right_before_it() {
        use std::sync::mpsc;

        use super::{FromRender, Input, ToUi};
        let (to_ui, rx) = mpsc::channel();
        let (to_render, _render) = mpsc::channel();
        let mut link = super::RenderLink {
            tx: to_render,
            feedback: super::Feedback::default(),
            presented: kept(&[1]),
            spare: None,
            latency: None,
        };
        let now = std::time::Instant::now();
        let through = |input, take| {
            ToUi::Render(FromRender::Input {
                seq: 1,
                recovery: false,
                input,
                at: now,
                sent: now,
                shown: shown(1),
                pulled: pulled(take),
                event: None,
            })
        };
        for msg in [
            through(Input::MouseDown { x: 10.0, y: 10.0 }, 1),
            through(Input::PointerMoved { x: 20.0, y: 10.0 }, 2),
            through(Input::PointerMoved { x: 30.0, y: 10.0 }, 3),
            ToUi::Render(FromRender::Diverted {
                pulled: pulled(4),
                gesture: None,
                returning: false,
                stamp: None,
            }),
            ToUi::Input(Input::MouseUp { x: 30.0, y: 10.0 }, now, pulled(5), shown(1)),
            ToUi::Quit,
        ] {
            to_ui.send(msg).ok();
        }
        let mut seen = Seen(Vec::new());
        super::ui_loop(&mut seen, &rx, &mut link, &|_| {}, "test");
        assert_eq!(
            seen.0,
            [
                "take 1",
                "MouseDown { x: 10.0, y: 10.0 } @1",
                "take 2",
                "take 3",
                "PointerMoved { x: 30.0, y: 10.0 } @1",
                "take 4",
                "take 5",
                "MouseUp { x: 30.0, y: 10.0 } @1",
            ]
        );
    }

    /// Selected text dragged out takes the pointer, its release too: the
    /// moves that come once it is dropped are no drag's, held for a frame.
    #[test]
    fn a_text_drag_ends_the_press_whose_release_never_comes() {
        use std::sync::mpsc;

        use super::{Input, ToUi};
        let moves = |drags: bool| {
            let (to_ui, rx) = mpsc::channel();
            let (to_render, _render) = mpsc::channel();
            let mut link = super::RenderLink {
                tx: to_render,
                feedback: super::Feedback::default(),
                presented: kept(&[1]),
                spare: None,
                latency: None,
            };
            let now = std::time::Instant::now();
            for input in [
                Input::MouseDown { x: 10.0, y: 10.0 },
                Input::PointerMoved { x: 20.0, y: 10.0 },
                Input::PointerMoved { x: 30.0, y: 10.0 },
                Input::PointerLeft,
            ] {
                to_ui
                    .send(ToUi::Input(input, now, crate::compositor::Pulled::default(), shown(1)))
                    .ok();
            }
            to_ui.send(ToUi::Quit).ok();
            let mut seen = Seen(drags.then(|| DRAGS_OUT.to_owned()).into_iter().collect());
            super::ui_loop(&mut seen, &rx, &mut link, &|_| {}, "test");
            seen.0.iter().filter(|s| s.starts_with("PointerMoved")).count()
        };
        assert_eq!(moves(false), 1, "one a frame, while the button is held");
        assert_eq!(moves(true), 2);
    }

    /// One latch in flight at a time (the fault matrix's class): diverted
    /// while its own latch is on its way to the render thread, the UI
    /// holds the input that comes until the latch is back, then handles it
    /// in its order; what is not input (a frame's feedback) goes on.
    #[test]
    fn input_waits_for_the_uis_latch_on_its_way_back() {
        use std::sync::mpsc;

        use super::{FromRender, Input, ToUi};
        let (to_ui, rx) = mpsc::channel();
        let (to_render, _render) = mpsc::channel();
        let mut link = super::RenderLink {
            tx: to_render,
            feedback: super::Feedback::default(),
            presented: kept(&[1]),
            spare: None,
            latency: None,
        };
        let now = std::time::Instant::now();
        for msg in [
            ToUi::Render(FromRender::Diverted {
                pulled: pulled(1),
                gesture: None,
                returning: true,
                stamp: None,
            }),
            ToUi::Input(Input::MouseDown { x: 1.0, y: 1.0 }, now, pulled(2), shown(1)),
            ToUi::Render(FromRender::Lost),
            ToUi::Input(Input::MouseUp { x: 1.0, y: 1.0 }, now, pulled(3), shown(1)),
            ToUi::Render(FromRender::Returned(None)),
            ToUi::Input(Input::PointerLeft, now, pulled(4), shown(1)),
            ToUi::Quit,
        ] {
            to_ui.send(msg).ok();
        }
        let mut seen = Seen(Vec::new());
        super::ui_loop(&mut seen, &rx, &mut link, &|_| {}, "test");
        assert_eq!(
            seen.0,
            [
                "take 1",
                "lost",
                "take 2",
                "MouseDown { x: 1.0, y: 1.0 } @1",
                "take 3",
                "MouseUp { x: 1.0, y: 1.0 } @1",
                "take 4",
                "PointerLeft @1",
            ]
        );
    }

    /// A zero-delta end of one gesture, then a zero-delta begin of the
    /// next, as the window's tap took them: each one wheel event, routed
    /// with its own phase (read off its own event, never matched to
    /// another), the pointer moved to where the second is first. Routed
    /// in order, the end leaves the gesture closed and the begin opens
    /// one: neither is the other's.
    #[test]
    fn a_tapped_zero_delta_end_then_begin_routes_each_with_its_own_phase() {
        use super::input_log::{Event, Routed};
        use crate::compositor::WheelPhase;
        use gui_display::ScrollPhase as P;
        let now = std::time::Instant::now();
        let tapped = |phase, point| tapped(phase, point, now);
        let mut router = Router::default();
        let mut route = |s: &gui_display::Scroll| {
            let t = super::tapped_events(s, router.cursor(), router.modifiers());
            assert!(t.modifiers.is_none(), "none held, none told");
            let moved = t.moved.map(|m| router.route(m));
            (moved, router.route(t.wheel))
        };
        let (moved, end) = route(&tapped(P::Ended, (0.0, 0.0)));
        assert!(moved.is_none(), "where the pointer is already");
        assert!(
            matches!(
                end,
                Routed::Wheel {
                    phase: WheelPhase::Ended,
                    ..
                }
            ),
            "{end:?}"
        );
        let (moved, begin) = route(&tapped(P::Began, (40.0, 20.0)));
        assert_eq!(
            moved,
            Some(Routed::Ui(super::Input::PointerMoved { x: 40.0, y: 20.0 })),
            "the pointer moved to it first"
        );
        assert!(
            matches!(
                begin,
                Routed::Wheel {
                    phase: WheelPhase::Began,
                    point: (40.0, 20.0),
                    ..
                }
            ),
            "{begin:?}"
        );
        let t = super::tapped_events(&tapped(P::MayBegin, (40.0, 20.0)), (40.0, 20.0), Modifiers::default());
        assert!(t.moved.is_none());
        assert!(matches!(
            t.wheel,
            Event::Wheel {
                phase: WheelPhase::Touched,
                ..
            }
        ));
    }

    /// A tapped scroll event at `point`, inside the view, no button down,
    /// no modifier held.
    fn tapped(phase: gui_display::ScrollPhase, point: (f64, f64), at: std::time::Instant) -> gui_display::Scroll {
        gui_display::Scroll {
            phase,
            momentum: gui_display::ScrollPhase::None,
            at,
            delta: (0.0, 0.0),
            precise: true,
            point,
            inside: true,
            buttons: false,
            modifiers: gui_display::ScrollModifiers::default(),
        }
    }

    /// As winit's `scrollWheel:` makes of it (Opus r7 N3): a tapped event
    /// outside the view with no button down moves no pointer (its
    /// `mouse_motion` skips it), one with a button down does; and the
    /// modifiers the event holds are told first when they differ from
    /// those last told (`update_modifiers`), a ⌘ held over the wheel
    /// reaching the UI before the wheel does.
    #[test]
    fn a_tapped_scroll_moves_and_modifies_as_winits_view_would() {
        use super::input_log::Event;
        use gui_display::ScrollPhase as P;
        let now = std::time::Instant::now();
        let outside = gui_display::Scroll {
            inside: false,
            ..tapped(P::Changed, (-5.0, 20.0), now)
        };
        let t = super::tapped_events(&outside, (10.0, 10.0), Modifiers::default());
        assert!(t.moved.is_none(), "outside, no button: no move");
        let dragging = gui_display::Scroll {
            buttons: true,
            ..outside
        };
        let t = super::tapped_events(&dragging, (10.0, 10.0), Modifiers::default());
        assert!(
            matches!(t.moved, Some(Event::Moved(-5.0, 20.0))),
            "a button down: {t:?}"
        );
        let command = gui_display::Scroll {
            modifiers: gui_display::ScrollModifiers {
                command: true,
                ..Default::default()
            },
            ..tapped(P::Changed, (10.0, 10.0), now)
        };
        let t = super::tapped_events(&command, (10.0, 10.0), Modifiers::default());
        assert!(
            matches!(t.modifiers, Some(Event::Modifiers(m)) if m.command && !m.shift),
            "⌘ told: {t:?}"
        );
        let held = Modifiers {
            command: true,
            ..Modifiers::default()
        };
        assert!(
            super::tapped_events(&command, (10.0, 10.0), held).modifiers.is_none(),
            "told once"
        );
        // Routed in order, the wheel sees ⌘ held.
        let mut router = Router::default();
        let t = super::tapped_events(&command, router.cursor(), router.modifiers());
        for e in [t.modifiers, t.moved].into_iter().flatten() {
            router.route(e);
        }
        assert!(router.modifiers().command, "held as the wheel comes");
    }

    #[test]
    fn a_moved_window_reads_its_display_again() {
        // Onto a screen of the same scale and another refresh rate: no
        // resize, no rescale, and the render thread's interval must follow.
        let moved = winit::event::WindowEvent::Moved(winit::dpi::PhysicalPosition::new(1920, 0));
        assert!(super::display_may_change(&moved));
        assert!(super::display_may_change(&winit::event::WindowEvent::Occluded(false)));
        assert!(!super::display_may_change(&winit::event::WindowEvent::Occluded(true)));
        assert!(!super::display_may_change(&winit::event::WindowEvent::Focused(true)));
    }

    #[test]
    fn the_render_thread_is_told_the_display_interval_only_when_it_changed() {
        // Each `Moved` of a drag reads the display again; telling the
        // render thread the same interval would reset its fitted vsync.
        // No displays read (Wayland): the toolkit's rate is all there is.
        use super::{ToRender, Told, follow};
        let hz60 = std::time::Duration::from_micros(16_667);
        let hz120 = std::time::Duration::from_micros(8_333);
        let mut told = Told::default();
        assert!(matches!(follow(None, None, Some(hz60), &mut told), Some(ToRender::Interval(i)) if i == hz60));
        assert!(follow(None, None, Some(hz60), &mut told).is_none());
        assert!(matches!(follow(None, None, Some(hz120), &mut told), Some(ToRender::Interval(i)) if i == hz120));
        assert!(follow(None, None, Some(hz120), &mut told).is_none());
        assert!(
            follow(None, None, None, &mut told).is_none(),
            "a rate not reported is not a change"
        );
        assert_eq!(told.interval, Some(hz120));
    }

    /// The latest inventory reflects a refresh change and output removal.
    #[test]
    fn display_inventory_tracks_refresh_and_unplug() {
        let (mut displays, os) = gui_display::Displays::scripted(|| {});
        let mut latest = Vec::new();
        for id in 1..=3 {
            let mut output = gui_display::Script::output(id, "display");
            output.refresh.interval = std::time::Duration::from_millis(u64::from(id));
            os.plug(output);
        }
        displays.poll();
        super::update_displays(&mut latest, displays.outputs());
        assert_eq!(latest.len(), 3);
        for d in &latest {
            assert_eq!(d.interval.as_millis(), u128::from(d.id));
        }
        os.unplug(1);
        os.change(2, |d| d.refresh.interval = std::time::Duration::from_millis(7));
        displays.poll();
        super::update_displays(&mut latest, displays.outputs());
        assert_eq!(latest.len(), 2);
        assert!(latest.iter().any(|d| d.id == 2 && d.interval.as_millis() == 7));
        assert!(latest.iter().all(|d| d.id != 1));
    }

    /// From the platform's display poll through the render thread's timing.
    #[test]
    fn an_os_display_event_reaches_the_render_threads_vsync() {
        use super::{ToRender, Told, follow};
        use std::time::Duration;
        let hz60 = Duration::from_nanos(16_666_667);
        let hz120 = Duration::from_nanos(8_333_333);
        let woken = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let theirs = std::sync::Arc::clone(&woken);
        let (mut displays, os) = gui_display::Displays::scripted(move || {
            theirs.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        });
        let fast = {
            let mut d = gui_display::Script::output(2, "external");
            d.refresh.interval = hz120;
            d
        };
        os.plug(gui_display::Script::output(1, "built-in"));
        os.plug(fast);
        displays.poll();
        let mut told = Told::default();
        let mut vsync = crate::clock::Vsync::new(Duration::from_millis(10));
        let mut ticks = None;
        let mut take = |news: Option<ToRender>, vsync: &mut crate::clock::Vsync| match news {
            Some(ToRender::Output { interval, ticks: t }) => {
                vsync.moved(interval);
                ticks = t;
                "output"
            }
            Some(ToRender::Interval(i)) => {
                vsync.set_interval(i);
                "interval"
            }
            Some(_) => "other",
            None => "nothing",
        };
        // The window opens on the built-in display: winit says 59.9 Hz, the
        // OS's own mode is what is taken.
        let winit = Some(Duration::from_micros(16_694));
        assert_eq!(
            take(follow(Some(&mut displays), Some(1), winit, &mut told), &mut vsync),
            "output"
        );
        assert_eq!(vsync.interval(), hz60);
        assert_eq!(os.running(1), 1, "its vsync source is started");
        assert_eq!(
            take(follow(Some(&mut displays), Some(1), winit, &mut told), &mut vsync),
            "nothing"
        );

        // Dragged onto the external one (a `Moved`): its interval, its ticks.
        assert_eq!(
            take(follow(Some(&mut displays), Some(2), winit, &mut told), &mut vsync),
            "output"
        );
        assert_eq!(vsync.interval(), hz120);
        displays.poll();
        assert_eq!(
            (os.running(1), os.running(2)),
            (0, 1),
            "the old output's source is closed"
        );

        // The OS changes that display's mode with no window event at all:
        // the wake has the platform thread poll, and the interval follows.
        let before = woken.load(std::sync::atomic::Ordering::SeqCst);
        os.change(2, |d| d.refresh.interval = hz60);
        assert!(woken.load(std::sync::atomic::Ordering::SeqCst) > before);
        assert!(!displays.poll().is_empty());
        assert_eq!(
            take(follow(Some(&mut displays), Some(2), winit, &mut told), &mut vsync),
            "interval"
        );
        assert_eq!(vsync.interval(), hz60);

        // The same panel under another OS handle (a GPU switch): its old
        // source is dead, so the render thread gets the new one.
        os.change(2, |d| d.native = 7);
        displays.poll();
        assert_eq!(
            take(follow(Some(&mut displays), Some(7), winit, &mut told), &mut vsync),
            "output"
        );
        displays.poll();
        assert_eq!((os.running(2), os.running(7)), (0, 1));

        // Pulled out: the OS moves the window to the display that stays.
        os.unplug(7);
        displays.poll();
        assert_eq!(
            take(follow(Some(&mut displays), Some(1), winit, &mut told), &mut vsync),
            "output"
        );
        assert_eq!(told.output.map(|(_, native)| native), Some(1));
    }

    /// The displays' wake is a `UserEvent::Display` for the event loop,
    /// which `user_event` hands to `on_display`: a change the OS told of,
    /// with no window event and no poll yet, reaches the render thread
    /// through that event alone.
    #[test]
    fn the_displays_wake_alone_tells_the_render_thread_of_a_change() {
        use super::{ToRender, Told, UserEvent, on_display};
        use std::time::Duration;
        let hz120 = Duration::from_nanos(8_333_333);
        let winit = Some(Duration::from_micros(16_694));
        // The event loop's proxy, as `connect`'s wake sends to it.
        let (proxy, events) = std::sync::mpsc::channel();
        let (mut displays, os) = gui_display::Displays::scripted(move || {
            proxy.send(UserEvent::Display).ok();
        });
        let mut told = Told::default();
        let dispatch = |displays: &mut gui_display::Displays, told: &mut Told| {
            let mut news = Vec::new();
            while let Ok(event) = events.try_recv() {
                news.push(
                    on_display(event, Some(&mut *displays), || Some((Some(1), winit)), told)
                        .ok()
                        .flatten(),
                );
            }
            news
        };
        os.plug(gui_display::Script::output(1, "built-in"));
        // Kept, as the render thread keeps the output's ticks it was sent.
        let first = dispatch(&mut displays, &mut told);
        assert!(matches!(first.as_slice(), [Some(ToRender::Output { .. })]));
        // The OS changes the mode; its wake is all the platform thread gets.
        os.change(1, |d| d.refresh.interval = hz120);
        let news = dispatch(&mut displays, &mut told);
        assert!(
            matches!(news.as_slice(), [Some(ToRender::Interval(i))] if *i == hz120),
            "the wake's event reads the change and tells it: {} news",
            news.len()
        );
        assert!(dispatch(&mut displays, &mut told).is_empty(), "nothing more woke it");
        // Any other event is not the displays'.
        assert!(
            on_display(
                UserEvent::Ui(super::ToPlatform::RenderFailed(String::new())),
                Some(&mut displays),
                || Some((Some(1), winit)),
                &mut told
            )
            .is_err()
        );
    }

    /// winit may report a monitor the displays have not polled yet (their
    /// wake not handled): the render thread is told of that output once,
    /// not of winit's rate first and of the output after, each a reset.
    #[test]
    fn a_monitor_winit_reports_before_the_displays_poll_resets_the_vsync_once() {
        use super::{ToRender, Told, follow};
        use std::time::Duration;
        let (mut displays, os) = gui_display::Displays::scripted(|| {});
        os.plug(gui_display::Script::output(1, "built-in"));
        let mut told = Told::default();
        let winit = Some(Duration::from_micros(16_694));
        assert!(follow(Some(&mut displays), Some(1), winit, &mut told).is_some());
        // Plugged and the window moved onto it; the displays not polled since.
        let mut fast = gui_display::Script::output(3, "external");
        fast.refresh.interval = Duration::from_nanos(8_333_333);
        os.plug(fast);
        let mut resets = 0;
        for _ in 0..3 {
            match follow(Some(&mut displays), Some(3), winit, &mut told) {
                Some(ToRender::Output { interval, ticks }) => {
                    assert_eq!(interval, Duration::from_nanos(8_333_333));
                    assert!(ticks.is_some());
                    resets += 1;
                }
                Some(_) => resets += 1,
                None => {}
            }
        }
        assert_eq!(resets, 1, "told once, of the output");
    }

    /// A handler that writes down each input and the frame shown as it came.
    struct Seen(Vec<String>);

    /// A [`Seen`] that begins with this has its press drag text out.
    const DRAGS_OUT: &str = "drags out";

    /// The frame `shown` stamps, `-` before the first.
    fn frame_of(shown: &super::Shown) -> String {
        match shown {
            super::Shown::Frame(p) => p.frame.to_string(),
            super::Shown::BeforeFirst => "-".to_owned(),
            super::Shown::Gone(n) => format!("gone {n}"),
        }
    }

    /// The stamp of the frame numbered `frame`.
    fn shown(frame: u64) -> crate::compositor::Seen {
        crate::compositor::Seen::Frame(frame)
    }

    /// A timeline that presented `frames`, each at its number's
    /// nanosecond (long past).
    fn kept(frames: &[u64]) -> std::sync::Arc<crate::compositor::OnScreen> {
        let on = crate::compositor::OnScreen::new();
        for &frame in frames {
            let p = crate::compositor::Presented {
                frame,
                present_at: frame,
                ..crate::compositor::Presented::default()
            };
            on.presented(std::sync::Arc::new(p), &mut std::collections::VecDeque::new());
        }
        on
    }

    impl super::WindowHandler for Seen {
        fn frame(&mut self, _: &mut dyn super::Compose, _: super::MainFrame, _: (u32, u32), _: f32) {}
        fn take_scroll(&mut self, pulled: crate::compositor::Pulled) -> bool {
            if !pulled.is_empty() {
                self.0.push(format!("take {}", pulled.take));
            }
            false
        }
        fn take_gesture(&mut self, _: crate::compositor::HandedGesture) {
            self.0.push("gesture".to_owned());
        }
        fn input(&mut self, input: super::Input, presented: &super::Shown) -> bool {
            if matches!(input, super::Input::MouseDown { .. }) && self.0.first().is_some_and(|s| s == DRAGS_OUT) {
                crate::services::ask(super::Service::Drag, "text", crate::Bounds::default());
            }
            self.0.push(format!("{input:?} @{}", frame_of(presented)));
            false
        }
        fn cursor(&self) -> super::Cursor {
            super::Cursor::Default
        }
        fn ime_target(&mut self) -> Option<super::ImeTarget> {
            None
        }
        #[expect(clippy::unreachable, reason = "no screen reader connects in the test")]
        fn access_update(&mut self, _: f32, _: &str) -> accesskit::TreeUpdate {
            unreachable!("no screen reader connects")
        }
        fn access_reset(&mut self) {}
        fn idle(&mut self, _: &mut dyn super::Compose) -> super::Wake {
            super::Wake {
                redraw: false,
                animating: false,
                next_timer: None,
            }
        }
        fn focused(&mut self) -> bool {
            false
        }
        fn renderer_lost(&mut self) {
            self.0.push("lost".to_owned());
        }
        fn chrome(&mut self, _: super::Chrome) -> bool {
            false
        }
        fn window_actions(&mut self) -> Vec<super::WindowAction> {
            Vec::new()
        }
    }

    #[derive(Default)]
    struct TurnCounter {
        frames: usize,
        moves: usize,
    }

    impl super::WindowHandler for TurnCounter {
        fn frame(&mut self, _: &mut dyn super::Compose, _: super::MainFrame, _: (u32, u32), _: f32) {
            self.frames = self.frames.saturating_add(1);
        }
        fn take_scroll(&mut self, _: crate::compositor::Pulled) -> bool {
            false
        }
        fn take_gesture(&mut self, _: crate::compositor::HandedGesture) {}
        fn input(&mut self, input: super::Input, _: &super::Shown) -> bool {
            self.moves = self
                .moves
                .saturating_add(usize::from(matches!(input, super::Input::PointerMoved { .. })));
            false
        }
        fn cursor(&self) -> super::Cursor {
            super::Cursor::Default
        }
        fn ime_target(&mut self) -> Option<super::ImeTarget> {
            None
        }
        fn access_update(&mut self, _: f32, _: &str) -> accesskit::TreeUpdate {
            accesskit::TreeUpdate {
                nodes: Vec::new(),
                tree: None,
                tree_id: accesskit::TreeId::ROOT,
                focus: accesskit::NodeId(0),
            }
        }
        fn access_reset(&mut self) {}
        fn idle(&mut self, _: &mut dyn super::Compose) -> super::Wake {
            super::Wake {
                redraw: false,
                animating: false,
                next_timer: None,
            }
        }
        fn focused(&mut self) -> bool {
            false
        }
        fn renderer_lost(&mut self) {}
        fn chrome(&mut self, _: super::Chrome) -> bool {
            false
        }
        fn window_actions(&mut self) -> Vec<super::WindowAction> {
            Vec::new()
        }
    }

    #[test]
    fn recording_steady_hover_and_drag_turns_allocates_nothing() {
        use super::{FromRender, Input, MainFrame, Pulled, RenderLink, ToUi, input_log};
        use crate::field::{FieldConfig, Session};
        use std::sync::mpsc;
        use std::time::Instant;

        const FRAMES: usize = 120;
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../target")
            .join(format!("field-turn-allocations-{}", std::process::id()));
        let config = FieldConfig::new(&dir, crate::field::app!());
        let header = input_log::Header {
            platform: input_log::Platform::Other,
            size: (100, 100),
            scale: 1.0,
            source: String::new(),
        };
        let session = Session::start(config, &header).expect("field recorder");
        crate::field::enter_ui(Some(session.sender.clone()));
        assert!(crate::field::enabled());
        let at = Instant::now();
        let (render, _render_rx) = mpsc::channel();
        let mut link = RenderLink {
            tx: render,
            feedback: super::Feedback::default(),
            presented: kept(&[1]),
            spare: None,
            latency: None,
        };
        let routed = |input, event| ToUi::RoutedInput(input, at, Pulled::default(), shown(1), Some(event), 0, false);
        let queued = |frames, motion, drag| {
            let (sender, receiver) = mpsc::channel();
            if drag {
                sender
                    .send(routed(
                        Input::MouseDown { x: 10.0, y: 10.0 },
                        input_log::Event::Primary(true),
                    ))
                    .ok();
            }
            for _ in 0..frames {
                if motion {
                    sender
                        .send(routed(
                            Input::PointerMoved { x: 20.0, y: 10.0 },
                            input_log::Event::Moved(20.0, 10.0),
                        ))
                        .ok();
                }
                sender
                    .send(ToUi::Render(FromRender::Grant(
                        MainFrame::at(crate::clock::nanos(at)),
                        at,
                    )))
                    .ok();
            }
            sender.send(ToUi::Quit).ok();
            receiver
        };
        for (case, motion, drag) in [("steady", false, false), ("hover", true, false), ("drag", true, true)] {
            super::ui_loop(
                &mut TurnCounter::default(),
                &queued(1, motion, drag),
                &mut link,
                &|_| {},
                "warm field turns",
            );
            let receiver = queued(FRAMES, motion, drag);
            let mut counter = TurnCounter::default();
            let ((), allocations) = crate::heap::allocations(|| {
                super::ui_loop(&mut counter, &receiver, &mut link, &|_| {}, "field turns");
            });
            assert_eq!(counter.frames, FRAMES, "{case}");
            assert_eq!(counter.moves, FRAMES * usize::from(motion), "{case}");
            assert_eq!(allocations, 0, "{case}");
            println!("{case}: {FRAMES} frames, {allocations} UI allocations");
        }
        session.finish();
        std::fs::remove_dir_all(dir).expect("fixture directory");
        println!(
            "ToUi={} FromRender={}",
            std::mem::size_of::<ToUi>(),
            std::mem::size_of::<FromRender>()
        );
    }

    #[test]
    fn held_moves_keep_the_frame_they_came_under_and_go_before_what_follows() {
        use std::sync::mpsc;

        use super::{FromRender, Input, MainFrame, ToUi};
        let (to_ui, rx) = mpsc::channel();
        let (to_render, _render) = mpsc::channel();
        let mut link = super::RenderLink {
            tx: to_render,
            feedback: super::Feedback::default(),
            presented: kept(&[1, 2]),
            spare: None,
            latency: None,
        };
        let (a, b) = (shown(1), shown(2));
        let now = std::time::Instant::now();
        let input = |i, p: &crate::compositor::Seen| ToUi::Input(i, now, crate::compositor::Pulled::default(), *p);
        // A drag's moves under two frames shown, then the pointer leaves
        // before the next frame: each move goes under its own frame, both
        // before the leave, and none after it.
        for msg in [
            input(Input::MouseDown { x: 10.0, y: 10.0 }, &a),
            input(Input::PointerMoved { x: 20.0, y: 10.0 }, &a),
            input(Input::PointerMoved { x: 30.0, y: 10.0 }, &b),
            input(Input::PointerLeft, &b),
            ToUi::Render(FromRender::Begin(MainFrame::at(1.0))),
            ToUi::Quit,
        ] {
            to_ui.send(msg).ok();
        }
        let mut seen = Seen(Vec::new());
        super::ui_loop(&mut seen, &rx, &mut link, &|_| {}, "test");
        assert_eq!(
            seen.0,
            [
                "MouseDown { x: 10.0, y: 10.0 } @1",
                "PointerMoved { x: 20.0, y: 10.0 } @1",
                "PointerMoved { x: 30.0, y: 10.0 } @2",
                "PointerLeft @2"
            ]
        );
    }

    #[test]
    fn a_wheel_the_compositor_forwards_keeps_its_own_point_and_frame() {
        use std::sync::mpsc;

        use super::{FromRender, Input, ToUi};
        let (to_ui, rx) = mpsc::channel();
        let (to_render, _render) = mpsc::channel();
        let mut link = super::RenderLink {
            tx: to_render,
            feedback: super::Feedback::default(),
            presented: kept(&[1, 2]),
            spare: None,
            latency: None,
        };
        let now = std::time::Instant::now();
        let none = crate::compositor::Pulled::default;
        // The pointer last moved under frame 1 at (10, 10); the compositor
        // then forwards a wheel it found at (50, 60) under frame 2: the
        // wheel lands there, under that frame, after the held move.
        for msg in [
            ToUi::Input(Input::MouseDown { x: 10.0, y: 10.0 }, now, none(), shown(1)),
            ToUi::Input(Input::PointerMoved { x: 10.0, y: 10.0 }, now, none(), shown(1)),
            ToUi::Render(FromRender::Wheel {
                input: Input::WheelAt {
                    step: crate::compositor::WheelStep {
                        point: (50.0, 60.0),
                        ..crate::compositor::WheelStep::default()
                    },
                    dx: 0.0,
                    dy: 40.0,
                    target: None,
                },
                seq: 3,
                at: now,
                sent: now,
                shown: shown(2),
                pulled: none(),
                event: None,
            }),
            ToUi::Quit,
        ] {
            to_ui.send(msg).ok();
        }
        let mut seen = Seen(Vec::new());
        super::ui_loop(&mut seen, &rx, &mut link, &|_| {}, "test");
        assert_eq!(
            seen.0,
            [
                "MouseDown { x: 10.0, y: 10.0 } @1",
                "PointerMoved { x: 10.0, y: 10.0 } @1",
                "WheelAt { step: WheelStep { point: (50.0, 60.0), time: 0, precise: false, phase: None, gesture: None }, dx: 0.0, dy: 40.0, target: None } @2"
            ]
        );
    }

    /// A handler past the render thread's end (ADR-0033, `Failed`): each
    /// input it handles brings `fanout` more while fewer than `cap` came (a
    /// flood: the queue never empties), then the app stops; each frame
    /// commits through the link and writes down how many inputs came
    /// before it, whether a spare commit came back for it and whether the
    /// renderer said it drew, and how many inputs were queued as it ended
    /// (`sent` less those handled: the referee's own count, read from no
    /// state of the loop); the app stops after `frames_wanted`.
    struct Flood {
        tx: std::sync::mpsc::Sender<super::ToUi>,
        inputs: u32,
        sent: u32,
        fanout: u32,
        cap: u32,
        frames: Vec<(u32, bool, bool)>,
        queued: Vec<u32>,
        frames_wanted: usize,
    }

    impl Flood {
        fn new(tx: std::sync::mpsc::Sender<super::ToUi>, cap: u32, frames_wanted: usize) -> Self {
            Self {
                tx,
                inputs: 0,
                sent: 0,
                fanout: 1,
                cap,
                frames: Vec::new(),
                queued: Vec::new(),
                frames_wanted,
            }
        }

        fn input() -> super::ToUi {
            super::ToUi::Input(
                super::Input::PointerLeft,
                std::time::Instant::now(),
                crate::compositor::Pulled::default(),
                shown(1),
            )
        }
    }

    impl super::WindowHandler for Flood {
        fn frame(&mut self, target: &mut dyn super::Compose, _: super::MainFrame, _: (u32, u32), _: f32) {
            let spare = target.spare();
            self.frames
                .push((self.inputs, spare.is_some(), target.drawn().submitted));
            target.commit(spare.unwrap_or_default(), None);
            self.queued.push(self.sent.saturating_sub(self.inputs));
            if self.frames.len() >= self.frames_wanted {
                self.tx.send(super::ToUi::Quit).ok();
            }
        }
        fn take_scroll(&mut self, _: crate::compositor::Pulled) -> bool {
            false
        }
        fn take_gesture(&mut self, _: crate::compositor::HandedGesture) {}
        fn input(&mut self, _: super::Input, _: &super::Shown) -> bool {
            self.inputs = self.inputs.saturating_add(1);
            if self.inputs < self.cap {
                for _ in 0..self.fanout {
                    self.tx.send(Self::input()).ok();
                    self.sent = self.sent.saturating_add(1);
                }
            } else {
                self.tx.send(super::ToUi::Quit).ok();
            }
            true
        }
        fn cursor(&self) -> super::Cursor {
            super::Cursor::Default
        }
        fn ime_target(&mut self) -> Option<super::ImeTarget> {
            None
        }
        #[expect(clippy::unreachable, reason = "no screen reader connects in the test")]
        fn access_update(&mut self, _: f32, _: &str) -> accesskit::TreeUpdate {
            unreachable!("no screen reader connects")
        }
        fn access_reset(&mut self) {}
        fn idle(&mut self, _: &mut dyn super::Compose) -> super::Wake {
            super::Wake {
                redraw: !self.frames.is_empty() && self.frames.len() < self.frames_wanted,
                animating: false,
                next_timer: None,
            }
        }
        fn focused(&mut self) -> bool {
            false
        }
        fn renderer_lost(&mut self) {}
        fn chrome(&mut self, _: super::Chrome) -> bool {
            false
        }
        fn window_actions(&mut self) -> Vec<super::WindowAction> {
            Vec::new()
        }
    }

    /// The messages that bring a window past the render thread's end: a
    /// size (a frame is wanted), what the renderer last said it drew, and
    /// its failure.
    fn failing() -> [super::ToUi; 3] {
        use super::{FromRender, Said, ToUi};
        let drawn = crate::scene::Drawn {
            submitted: true,
            ..crate::scene::Drawn::default()
        };
        [
            ToUi::Told(
                Said::Resized {
                    size: (100, 100),
                    scale: 1.0,
                },
                crate::compositor::Pulled::default(),
                None,
            ),
            ToUi::Render(FromRender::Drawn(Box::new(super::Feedback {
                drawn,
                held: crate::scene::Held::default(),
            }))),
            ToUi::Render(FromRender::Failed("test".to_owned())),
        ]
    }

    /// Issues 19 and 20 (class 33, a queue drained until empty): past the
    /// render thread's end, an input flood (each input handled brings the
    /// next, so the queue is never empty) does not hold the UI's own frame
    /// back until it stops. The frame runs after what was queued when it
    /// came due, as a grant would in its place in the queue (failed: no
    /// frame before the flood's 1000th input).
    #[test]
    fn past_the_render_threads_end_an_input_flood_does_not_starve_the_own_frame() {
        use std::sync::mpsc;
        let (to_ui, rx) = mpsc::channel();
        let (to_render, _render) = mpsc::channel();
        let mut link = super::RenderLink {
            tx: to_render,
            feedback: super::Feedback::default(),
            presented: kept(&[1]),
            spare: None,
            latency: None,
        };
        for m in failing() {
            to_ui.send(m).ok();
        }
        to_ui.send(Flood::input()).ok();
        let mut flood = Flood::new(to_ui, 1000, 1);
        super::ui_loop(&mut flood, &rx, &mut link, &|_| {}, "test");
        let first = flood.frames.first().map(|f| f.0);
        assert!(
            first.is_some_and(|n| n <= 2),
            "the own frame ran after {first:?} of {} inputs",
            flood.inputs
        );
    }

    /// Issue 15 (classes 1 and 13: stale state after a fault, a fresh
    /// allocation every frame): past the render
    /// thread's end nothing takes a commit or sends a spare back, so each
    /// own frame's commit comes back as the next one's spare and none is
    /// made afresh; what the renderer said it drew and held no longer
    /// holds (failed: no spare, `submitted` frozen at true).
    #[test]
    fn past_the_render_threads_end_a_commit_is_the_next_frames_spare() {
        use std::sync::mpsc;
        let (to_ui, rx) = mpsc::channel();
        // The render thread may still hold its end of the channel a while.
        let (to_render, _render) = mpsc::channel();
        let mut link = super::RenderLink {
            tx: to_render,
            feedback: super::Feedback::default(),
            presented: kept(&[1]),
            spare: None,
            latency: None,
        };
        for m in failing() {
            to_ui.send(m).ok();
        }
        let mut flood = Flood::new(to_ui, 0, 3);
        super::ui_loop(&mut flood, &rx, &mut link, &|_| {}, "test");
        assert_eq!(
            flood.frames,
            [(0, false, false), (0, true, false), (0, true, false)],
            "(inputs, spare back, drawn) per own frame"
        );
        assert!(link.feedback.held == crate::scene::Held::default(), "nothing held");
    }

    /// The window loop's seeded generator past the render thread's end
    /// (issues 15, 19, 20): a backlog, a flood that brings 0 to 2 inputs
    /// for each it handles, and a number of own frames, each drawn from the
    /// seed; the display interval is zero, so each own frame falls due as
    /// the last ends. The referee counts from the handler's side alone:
    /// between two own frames the loop handles no more inputs than were
    /// queued as the first ended (the frame's place in the queue), every
    /// own frame after the first takes the last one's commit back as its
    /// spare, and none says it drew.
    #[test]
    fn seeded_past_the_render_threads_end_each_own_frame_keeps_its_place() {
        use std::sync::mpsc;

        use super::{FromRender, MainFrame, ToUi};
        crate::testing::run_seeded(48, &[], |seed| {
            let mut rng = crate::testing::Rng::new(seed);
            let backlog = u32::try_from(rng.below(16)).unwrap_or(0);
            let fanout = u32::try_from(rng.below(3)).unwrap_or(0);
            let wanted = 2 + rng.index(5);
            let (to_ui, rx) = mpsc::channel();
            let (to_render, _render) = mpsc::channel();
            let mut link = super::RenderLink {
                tx: to_render,
                feedback: super::Feedback::default(),
                presented: kept(&[1]),
                spare: None,
                latency: None,
            };
            let [resized, drawn, failed] = failing();
            let mut grant = MainFrame::at(1_u64);
            grant.interval = std::time::Duration::ZERO;
            for m in [resized, ToUi::Render(FromRender::Begin(grant)), drawn, failed] {
                to_ui.send(m).ok();
            }
            for _ in 0..backlog {
                to_ui.send(Flood::input()).ok();
            }
            let mut flood = Flood::new(to_ui, 20_000, wanted);
            flood.fanout = fanout;
            flood.sent = backlog;
            super::ui_loop(&mut flood, &rx, &mut link, &|_| {}, "test");
            let at = format!("seed {seed}: backlog {backlog}, fanout {fanout}, frames {wanted}");
            // The granted frame, then the own ones.
            assert_eq!(flood.frames.len(), wanted, "{at}: every frame ran ({:?})", flood.frames);
            for i in 1..flood.frames.len() {
                let (handled, spare, drew) = flood.frames[i];
                let between = handled - flood.frames[i - 1].0;
                // With a zero interval the frame is due at once, so it runs after exactly the
                // inputs queued before it: fewer would run it ahead of them, more would starve it.
                assert_eq!(
                    between,
                    flood.queued[i - 1],
                    "{at}: own frame {i} came after {between} inputs, {} were queued before it",
                    flood.queued[i - 1]
                );
                assert_eq!(spare, i > 1, "{at}: own frame {i} took the last commit back");
                assert!(!drew, "{at}: own frame {i} drew nothing");
            }
        });
    }

    /// A handler that writes down the frame on screen each time it is idle
    /// and it changed, waits for the next vblank a frame entered shows
    /// from, and quits once `last` shows. Its cursor is a grab while `last`
    /// shows (hover worked out at its vblank, no input).
    struct Idles {
        log: Vec<String>,
        last: u64,
        shows_last: bool,
        quit: std::sync::mpsc::Sender<super::ToUi>,
        /// The field its input method types into.
        ime: crate::focus::FocusId,
        /// How long its first idle stalls before it reads the screen: a
        /// loaded machine's late start (issue 577).
        stall: Option<std::time::Duration>,
        /// Entered by its first idle, once it has read the screen: a frame
        /// for a vblank this long after that idle. Timed from the idle,
        /// not from the test's start, so how late the loop starts cannot
        /// skip the frame before it (issue 577).
        enter: Option<(std::time::Duration, Enter)>,
    }

    /// What the first idle calls with the vblank it asks for.
    type Enter = Box<dyn FnOnce(std::time::Instant)>;

    impl super::WindowHandler for Idles {
        fn frame(&mut self, _: &mut dyn super::Compose, _: super::MainFrame, _: (u32, u32), _: f32) {}
        fn take_scroll(&mut self, _: crate::compositor::Pulled) -> bool {
            false
        }
        fn take_gesture(&mut self, _: crate::compositor::HandedGesture) {}
        fn input(&mut self, _: super::Input, _: &super::Shown) -> bool {
            false
        }
        fn cursor(&self) -> super::Cursor {
            if self.shows_last {
                super::Cursor::Grab
            } else {
                super::Cursor::Default
            }
        }
        /// A field the input method types into, its area where the frame
        /// on screen has its caret: one of its own once `last` shows.
        fn ime_target(&mut self) -> Option<super::ImeTarget> {
            Some(super::ImeTarget {
                field: self.ime,
                area: crate::geometry::Bounds {
                    x: if self.shows_last { 20.0 } else { 0.0 },
                    y: 0.0,
                    width: 2.0,
                    height: 16.0,
                },
                composes: true,
                run: 0,
            })
        }
        #[expect(clippy::unreachable, reason = "no screen reader connects in the test")]
        fn access_update(&mut self, _: f32, _: &str) -> accesskit::TreeUpdate {
            unreachable!("no screen reader connects")
        }
        fn access_reset(&mut self) {}
        fn idle(&mut self, target: &mut dyn super::Compose) -> super::Wake {
            if let Some(stall) = self.stall.take() {
                std::thread::sleep(stall);
            }
            let (now, mut next) = target.shown_and_next();
            let at = format!("@{}", frame_of(&now));
            if self.log.last() != Some(&at) {
                self.log.push(at);
            }
            if let Some((after, enter)) = self.enter.take() {
                let now = std::time::Instant::now();
                enter(now.checked_add(after).unwrap_or(now));
                // Only the wake it asks for: what shows is read next idle.
                next = target.shown_and_next().1;
            }
            self.shows_last = now.seen() == crate::compositor::Seen::Frame(self.last);
            if self.shows_last {
                self.quit.send(super::ToUi::Quit).ok();
            }
            super::Wake {
                redraw: false,
                animating: false,
                next_timer: next.map(crate::clock::instant_of),
            }
        }
        fn focused(&mut self) -> bool {
            false
        }
        fn renderer_lost(&mut self) {}
        fn chrome(&mut self, _: super::Chrome) -> bool {
            false
        }
        fn window_actions(&mut self) -> Vec<super::WindowAction> {
            Vec::new()
        }
    }

    /// A frame entered for a vblank still to come, which puts a box under
    /// the resting pointer, wakes the UI then, with no message: what it
    /// does at each frame shown (hover) is timed by the timeline, not by a
    /// message that may come late or not at all.
    ///
    /// Issue 577: the frame is entered by the loop's first idle, for a
    /// vblank 30 ms after it, so the frame before it shows first however
    /// late the loop starts; the first idle stalls 40 ms to prove it (the
    /// vblank timed from the test's start was past by then, and `@1` was
    /// never seen).
    #[test]
    fn the_ui_wakes_at_the_vblank_a_frame_entered_shows_from() {
        use std::cell::Cell;
        use std::rc::Rc;
        use std::sync::mpsc;
        use std::time::{Duration, Instant};

        let (to_ui, rx) = mpsc::channel();
        let (to_render, _render) = mpsc::channel();
        // Start the process clock before anything samples it: the first
        // idle reads `Instant::now()` before converting it, and a clock
        // started by that conversion would put the sample at 0 ns, before
        // frame 1's 1 ns, so frame 1 would read as not yet shown (issue 577).
        let _origin: u64 = crate::clock::nanos(Instant::now());
        let presented = kept(&[1]);
        presented.point(Some((10.0, 10.0)));
        let rect = crate::geometry::Bounds {
            x: 0.0,
            y: 0.0,
            width: 32.0,
            height: 32.0,
        };
        // The vblank it was entered for, and whether the box came under
        // the pointer.
        let entered: Rc<Cell<Option<(Instant, bool)>>> = Rc::default();
        let (on, e) = (std::sync::Arc::clone(&presented), Rc::clone(&entered));
        let enter = Box::new(move |vblank: Instant| {
            let b = crate::compositor::Presented::boxed(2, crate::clock::nanos(vblank), Some((7, rect)));
            let moves = on.presented(std::sync::Arc::new(b), &mut std::collections::VecDeque::new());
            e.set(Some((vblank, moves)));
        });
        let mut link = super::RenderLink {
            tx: to_render,
            feedback: super::Feedback::default(),
            presented,
            spare: None,
            latency: None,
        };
        // Should it never wake, the test ends all the same, and fails.
        let late = to_ui.clone();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_secs(2));
            late.send(super::ToUi::Quit).ok();
        });
        let mut idles = Idles {
            log: Vec::new(),
            last: 2,
            shows_last: false,
            quit: to_ui,
            ime: crate::focus::FocusHandle::new().id(),
            stall: Some(Duration::from_millis(40)),
            enter: Some((Duration::from_millis(30), enter)),
        };
        let cursors = std::cell::RefCell::new(Vec::new());
        let imes = std::cell::RefCell::new(Vec::new());
        let platform = |m: super::ToPlatform| match m {
            super::ToPlatform::Cursor(c) => cursors.borrow_mut().push(c),
            super::ToPlatform::Ime(t) => imes.borrow_mut().push(t.map(|t| t.area.x)),
            _ => {}
        };
        super::ui_loop(&mut idles, &rx, &mut link, &platform, "test");
        let ended = Instant::now();
        let (vblank, moves) = entered.get().expect("the first idle entered the frame");
        assert!(moves, "the box comes under the pointer");
        assert_eq!(idles.log, ["@1", "@2"]);
        // Opus r9 P1: the cursor follows hover worked out at the vblank,
        // with no input and no frame drawn.
        assert_eq!(
            cursors.borrow().last(),
            Some(&super::cursor_icon(super::Cursor::Grab)),
            "{:?}",
            cursors.borrow()
        );
        // Review r12: so does the input method's area, a value of the frame
        // on screen as the cursor is, told once each time it changes.
        assert_eq!(*imes.borrow(), [Some(0.0), Some(20.0)]);
        // It woke at the vblank, not before, and not at the 2 s fallback.
        assert!(
            crate::clock::nanos(ended) >= crate::clock::nanos(vblank)
                && ended.saturating_duration_since(vblank) < Duration::from_secs(1),
            "woke at the vblank: {:?} after it",
            ended.saturating_duration_since(vblank)
        );
    }

    fn close(a: Option<(f32, f32)>, b: (f32, f32)) -> bool {
        a.is_some_and(|a| (a.0 - b.0).abs() < 1e-3 && (a.1 - b.1).abs() < 1e-3)
    }

    #[test]
    fn a_drag_is_sampled_5_ms_before_present() {
        let mut r = PointerResampler::default();
        r.push(0.000, 0.0, 0.0);
        r.push(0.010, 10.0, 0.0);
        r.push(0.020, 20.0, 0.0);
        // Presented at 20 ms: where the pointer was at 15 ms.
        let at = r.sample(0.020);
        assert!(close(at, (15.0, 0.0)), "{at:?}");
        assert_eq!(r.sample(0.030), None, "no move since: nothing to send");
    }

    #[test]
    fn a_drag_is_predicted_at_most_8_ms_and_half_a_gap_ahead() {
        let mut r = PointerResampler::default();
        r.push(0.000, 0.0, 0.0);
        r.push(0.020, 20.0, 0.0);
        // Wanted at 35 ms: 15 ms past the last sample, capped at 8 ms.
        assert!(close(r.sample(0.040), (28.0, 0.0)));
        let mut r = PointerResampler::default();
        r.push(0.000, 0.0, 0.0);
        r.push(0.004, 4.0, 0.0);
        // Half the 4 ms gap.
        assert!(close(r.sample(0.020), (6.0, 0.0)));
        let mut r = PointerResampler::default();
        r.push(0.000, 0.0, 0.0);
        r.push(0.001, 5.0, 0.0);
        // Samples 1 ms apart are not predicted from.
        assert!(close(r.sample(0.020), (5.0, 0.0)));
    }

    #[test]
    fn a_release_flushes_the_last_raw_position() {
        let mut r = PointerResampler::default();
        r.push(0.000, 0.0, 0.0);
        r.push(0.010, 10.0, 3.0);
        assert!(r.holds());
        assert_eq!(r.flush(), Some((10.0, 3.0)));
        assert!(!r.holds());
        assert_eq!(r.sample(0.1), None);
    }
}
