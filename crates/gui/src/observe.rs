//! What a user does in a live window, for an app's own observer ([`crate::RunOptions::on_input`]): each click, drag,
//! hover, scroll and key with the component it landed on. Nothing is collected unless the app sets an observer.
//!
//! A password field's keys and committed text are reported without their content. Everything else is reported as it
//! is.

use std::sync::Arc;
use std::time::Duration;

/// A moment on the engine's clock ([`crate::clock::current_time`]): real
/// time live, the script's in a scenario, the log's in a replay.
type Moment = Duration;

fn now() -> Moment {
    crate::clock::current_time()
}

use crate::compositor::Presented;
use crate::element::InputType;
use crate::events::{ImeEvent, Key, TouchPhase};
use crate::geometry::NodeId;
use crate::layer::PointerButton;
use crate::layout::{Content, Frame};
use crate::window::Input;

pub use crate::compositor::present::Gesture as ScrollGesture;

/// An input first shown by the enclosing record in [`crate::profile::Feed::presents`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct PresentInput {
    /// Nonzero input identity within the session and OS window.
    pub input_seq: u32,
    /// Arrival on the same session clock as the present's shown time.
    pub arrival_ns: u64,
    /// Input category at platform intake, used for the shown latency floor.
    pub kind: InputKind,
}

const _: () = assert!(std::mem::size_of::<PresentInput>() == 16);

crate::engine::engine_local! {
    /// The platform input currently being dispatched on this UI thread.
    [Fresh] static ROUTED: std::cell::Cell<(u32, u64)> = std::cell::Cell::new((0, 0));
}

pub(crate) struct Routing((u32, u64));

pub(crate) fn routing(seq: u32, at_ns: u64) -> Routing {
    Routing(ROUTED.try_with_arena(|r| r.replace((seq, at_ns))).unwrap_or_default())
}

impl Drop for Routing {
    fn drop(&mut self) {
        ROUTED.try_with_arena(|r| r.set(self.0)).ok();
    }
}

pub(crate) fn routed() -> (u32, u64) {
    ROUTED.try_with_arena(std::cell::Cell::get).unwrap_or_default()
}

/// A pointer resting this long on one thing hovers it.
const HOVER: Duration = Duration::from_millis(500);
/// A press that moves farther than this (logical pixels) drags.
const DRAG: f32 = 4.0;
/// The most characters of a label.
const LABEL: usize = 120;

/// What happened.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum InputKind {
    /// The primary button or a finger went down and came up where it was.
    Click,
    /// It came up elsewhere: [`InputSeen::to`] says where.
    Drag,
    /// The pointer rested on something for [`InputSeen::took`], told once it leaves, presses or leaves the window.
    Hover,
    /// Another button went down.
    SecondaryClick,
    /// A completed scroll gesture, or a wheel dispatched directly.
    Scroll,
    /// A key went down.
    Key,
    /// An input method committed text.
    Text,
    /// Input outside the click, key, text and scroll categories.
    Other,
}

impl InputKind {
    pub(crate) fn intake(input: &Input) -> Self {
        match input {
            Input::MouseDown { .. } | Input::MouseUp { .. } | Input::ButtonDown { .. } => Self::Click,
            Input::Touch(t) if matches!(t.phase, TouchPhase::Started | TouchPhase::Ended) => Self::Click,
            Input::Key(_) | Input::KeyUp(_) => Self::Key,
            Input::Ime(ImeEvent::Commit(_)) => Self::Text,
            Input::Wheel { .. } | Input::WheelAt { .. } => Self::Scroll,
            _ => Self::Other,
        }
    }
}

/// One input, with what it landed on as the screen was when it came.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct InputSeen {
    /// Render thread's input sequence, zero when dispatched directly.
    pub seq: u32,
    /// Arrival time on the session clock, in nanoseconds.
    pub at_ns: u64,
    /// Completed scroll gesture, when reported by the compositor.
    pub gesture: Option<ScrollGesture>,
    /// What happened.
    pub kind: InputKind,
    /// Where a click or hover landed, or a drag started, in logical window pixels.
    pub at: Option<(f32, f32)>,
    /// Where a drag ended.
    pub to: Option<(f32, f32)>,
    /// The named components a drag ended on, outermost first.
    pub to_path: Vec<&'static str>,
    /// The text of what a drag ended on.
    pub to_label: Option<String>,
    /// How long a hover or a drag lasted.
    pub took: Option<Duration>,
    /// The named components it landed on (or that hold the focus), outermost first.
    pub path: Vec<&'static str>,
    /// The text of what it landed on, shortened.
    pub label: Option<String>,
    /// The key's name, the committed text or the button; `None` for a password field's keys and text.
    pub key: Option<String>,
    /// It was typed into a password field, so its content is left out.
    pub secure: bool,
}

/// Told, on the UI thread, of what a user does in a window. It gets copies, no way into the engine, and must return at
/// once. One that panics is not called again.
#[derive(Clone)]
pub struct InputObserver(Arc<dyn Fn(InputSeen) + Send + Sync>);

impl InputObserver {
    /// Watch inputs with `observe`.
    #[must_use]
    pub fn new(observe: impl Fn(InputSeen) + Send + Sync + 'static) -> Self {
        Self(Arc::new(observe))
    }

    /// Tell it of `seen`, as the window does; `false` when it panicked. One observer calls another through this.
    pub fn tell(&self, seen: InputSeen) -> bool {
        // Caught by the engine's one catching site; its panic is dropped
        // quietly, and the observer is called no more.
        crate::engine::attempt(|| (self.0)(seen))
            .map_err(crate::engine::Failed::dismiss)
            .is_ok()
    }
}

/// A panic inside it is caught where it is called, so [`crate::RunOptions`] stays unwind safe.
impl std::panic::UnwindSafe for InputObserver {}
impl std::panic::RefUnwindSafe for InputObserver {}

impl std::fmt::Debug for InputObserver {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("InputObserver")
    }
}

/// Equal when they are clones of one observer.
impl PartialEq for InputObserver {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

impl Eq for InputObserver {}

/// What the pointer rests on.
struct Resting {
    node: NodeId,
    since: Moment,
    seen: InputSeen,
}

/// A button or finger that is down.
struct Press {
    /// The finger, `None` for the mouse.
    finger: Option<u64>,
    since: Moment,
    /// Where it is now.
    at: (f32, f32),
    dragged: bool,
    /// The click it is, unless it drags.
    seen: InputSeen,
}

/// A window's observer and the gestures under way.
pub(crate) struct Watch {
    observer: Option<InputObserver>,
    resting: Option<Resting>,
    press: Option<Press>,
}

impl Watch {
    pub(crate) fn new(observer: Option<InputObserver>) -> Self {
        Self {
            observer,
            resting: None,
            press: None,
        }
    }

    /// Whether there is anyone to tell.
    pub(crate) fn on(&self) -> bool {
        self.observer.is_some()
    }

    fn tell(&mut self, seen: InputSeen) {
        if self.observer.as_ref().is_some_and(|o| !o.tell(seen)) {
            self.observer = None;
        }
    }

    /// Tell what [`Self::read`] returned, outside the turn it read in.
    pub(crate) fn tell_all(&mut self, seen: Vec<InputSeen>) {
        for seen in seen {
            self.tell(seen);
        }
    }

    /// The compositor scrolled.
    pub(crate) fn scrolled(&mut self, frame: &Frame, gesture: ScrollGesture) {
        if self.on() {
            self.tell(InputSeen {
                seq: gesture.first_input_seq,
                path: gesture
                    .scroller
                    .and_then(|slot| frame.at_address(slot))
                    .map(|i| path(frame, i))
                    .unwrap_or_default(),
                at_ns: gesture.began_ns,
                gesture: Some(gesture),
                ..InputSeen::new(InputKind::Scroll)
            });
        }
    }

    /// What `input` says the user did, against the frame on screen. Called in a turn of its window, whose focus it
    /// reads.
    pub(crate) fn read(&mut self, frame: &Frame, shown: &Presented, input: &Input) -> Vec<InputSeen> {
        let screen = Screen { frame, shown };
        let now = now();
        let mut told = Vec::new();
        match input {
            Input::PointerMoved { x, y } => self.moved(screen, None, (*x, *y), now, &mut told),
            Input::PointerLeft => self.left(now, &mut told),
            Input::Blur => {
                self.left(now, &mut told);
                told.extend(self.press.take().map(|p| p.seen));
            }
            Input::MouseDown { x, y } => self.pressed(screen, None, (*x, *y), now, &mut told),
            Input::MouseUp { x, y } => self.released(screen, None, (*x, *y), now, &mut told),
            Input::Touch(touch) => {
                let (finger, at) = (Some(touch.id), (touch.x, touch.y));
                match touch.phase {
                    TouchPhase::Started => self.pressed(screen, finger, at, now, &mut told),
                    TouchPhase::Moved => self.moved(screen, finger, at, now, &mut told),
                    TouchPhase::Ended => self.released(screen, finger, at, now, &mut told),
                    TouchPhase::Cancelled => told.extend(self.press.take_if(|p| p.finger == finger).map(|p| p.seen)),
                }
            }
            Input::ButtonDown { x, y, button } => {
                let name = match button {
                    PointerButton::Primary => "primary",
                    PointerButton::Secondary => "secondary",
                    PointerButton::Middle => "middle",
                    _ => "other",
                };
                self.left(now, &mut told);
                let at = (*x, *y);
                let mut seen = landed(frame, screen.hit(at), InputKind::SecondaryClick, at);
                seen.key = Some(name.to_owned());
                told.push(seen);
            }
            Input::WheelAt { step, .. } if step.gesture.is_none() => told.push(InputSeen::new(InputKind::Scroll)),
            Input::Wheel { .. } | Input::WheelAt { .. } if routed().0 == 0 => {
                told.push(InputSeen::new(InputKind::Scroll))
            }
            Input::Key(key) => told.push(typed(
                frame,
                InputKind::Key,
                match &key.key {
                    Key::Named(named) => format!("{named:?}"),
                    _ => key.text.clone().unwrap_or_else(|| format!("{:?}", key.key)),
                },
            )),
            Input::Ime(ImeEvent::Commit(text)) => told.push(typed(frame, InputKind::Text, text.clone())),
            _ => {}
        }
        told
    }

    /// The hover under way ends; it is one when it lasted.
    fn left(&mut self, now: Moment, told: &mut Vec<InputSeen>) {
        if let Some(resting) = self.resting.take() {
            let took = now.saturating_sub(resting.since);
            let names_something = !resting.seen.path.is_empty() || resting.seen.label.is_some();
            if took >= HOVER && names_something {
                let mut seen = resting.seen;
                seen.took = Some(took);
                told.push(seen);
            }
        }
    }

    fn moved(
        &mut self,
        screen: Screen<'_>,
        finger: Option<u64>,
        at: (f32, f32),
        now: Moment,
        told: &mut Vec<InputSeen>,
    ) {
        if let Some(press) = &mut self.press {
            if press.finger == finger {
                press.at = at;
                press.dragged |= press.seen.at.is_some_and(|(x, y)| (at.0 - x).hypot(at.1 - y) > DRAG);
            }
            return;
        }
        if finger.is_some() {
            return;
        }
        let hit = screen.hit(at);
        let node = hit.and_then(|i| screen.frame.node(i)).map(|n| n.id);
        if self.resting.as_ref().map(|r| r.node) == node {
            return;
        }
        self.left(now, told);
        self.resting = node.map(|node| Resting {
            node,
            since: now,
            seen: landed(screen.frame, hit, InputKind::Hover, at),
        });
    }

    fn pressed(
        &mut self,
        screen: Screen<'_>,
        finger: Option<u64>,
        at: (f32, f32),
        now: Moment,
        told: &mut Vec<InputSeen>,
    ) {
        self.left(now, told);
        // A second finger leaves the first to its own release.
        if self.press.is_some() {
            return;
        }
        self.press = Some(Press {
            finger,
            since: now,
            at,
            dragged: false,
            seen: landed(screen.frame, screen.hit(at), InputKind::Click, at),
        });
    }

    fn released(
        &mut self,
        screen: Screen<'_>,
        finger: Option<u64>,
        at: (f32, f32),
        now: Moment,
        told: &mut Vec<InputSeen>,
    ) {
        self.moved(screen, finger, at, now, told);
        let Some(press) = self.press.take_if(|p| p.finger == finger) else {
            return;
        };
        let mut seen = press.seen;
        if press.dragged {
            let end = landed(screen.frame, screen.hit(at), InputKind::Drag, at);
            seen.kind = InputKind::Drag;
            seen.to = Some(at);
            seen.to_path = end.path;
            seen.to_label = end.label;
            seen.took = Some(now.saturating_sub(press.since));
        }
        told.push(seen);
    }
}

impl InputSeen {
    fn new(kind: InputKind) -> Self {
        let (seq, at_ns) = routed();
        Self {
            seq,
            at_ns,
            gesture: None,
            kind,
            at: None,
            to: None,
            to_path: Vec::new(),
            to_label: None,
            took: None,
            path: Vec::new(),
            label: None,
            key: None,
            secure: false,
        }
    }
}

fn shorten(text: &str) -> String {
    text.chars().take(LABEL).collect()
}

fn secure(frame: &Frame, i: usize) -> bool {
    frame
        .node(i)
        .is_some_and(|n| matches!(&n.content, Content::Input { mode, .. } if mode.input_type == InputType::Password))
}

/// The named components holding node `i`, outermost first.
fn path(frame: &Frame, i: usize) -> Vec<&'static str> {
    let mut path: Vec<_> = frame
        .ancestors(i)
        .filter_map(|a| frame.node(a).and_then(|n| n.name))
        .collect();
    path.reverse();
    path
}

/// The first text of node `i` or below it: its accessible label, else what it reads.
fn label(frame: &Frame, i: usize) -> Option<String> {
    frame
        .entries_from(i)
        .take_while(|&(j, _)| j == i || frame.is_below(j, i))
        .find_map(|(j, node)| {
            if let Some(label) = frame.behaviour(j).and_then(|b| b.semantics.label.as_deref()) {
                return Some(shorten(label));
            }
            match &node.content {
                Content::Text { content, .. } => Some(shorten(content)),
                // A password field's shown text is bullets already.
                Content::Input { edit, placeholder, .. } => {
                    Some(shorten(if edit.text.is_empty() { placeholder } else { &edit.text }))
                }
                _ => None,
            }
        })
        .filter(|label| !label.is_empty())
}

/// Observe the same presentation as dispatch. Picking from layout alone would
/// paint the entire window again for every pointer move, even between frames.
#[derive(Clone, Copy)]
struct Screen<'a> {
    frame: &'a Frame,
    shown: &'a Presented,
}

impl Screen<'_> {
    fn hit(self, at: (f32, f32)) -> Option<usize> {
        crate::interact::hit_presented(self.frame, Some(self.shown), at.0, at.1)
    }
}

/// A `kind` of pointer input at `at`, with what is there.
fn landed(frame: &Frame, hit: Option<usize>, kind: InputKind, at: (f32, f32)) -> InputSeen {
    InputSeen {
        at: Some(at),
        path: hit.map(|i| path(frame, i)).unwrap_or_default(),
        label: hit.and_then(|i| label(frame, i)),
        ..InputSeen::new(kind)
    }
}

/// Keys or committed text, with what holds the focus.
fn typed(frame: &Frame, kind: InputKind, content: String) -> InputSeen {
    let focused = crate::focus::focused().and_then(|id| {
        frame
            .entries()
            .find_map(|(i, _)| (frame.behaviour(i)?.focus?.id() == id).then_some(i))
    });
    let secure = focused.is_some_and(|i| secure(frame, i));
    InputSeen {
        path: focused.map(|i| path(frame, i)).unwrap_or_default(),
        key: (!secure).then_some(content),
        secure,
        ..InputSeen::new(kind)
    }
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex, PoisonError};
    use std::time::Duration;

    use super::{InputKind, InputObserver, InputSeen, Watch};
    use crate::layout::Frame;
    use crate::window::Input;

    fn watching() -> (Watch, Arc<Mutex<Vec<InputSeen>>>) {
        let told = Arc::new(Mutex::new(Vec::new()));
        let t = Arc::clone(&told);
        let observer = InputObserver::new(move |seen| t.lock().unwrap_or_else(PoisonError::into_inner).push(seen));
        (Watch::new(Some(observer)), told)
    }

    #[test]
    fn observer_picks_only_what_the_input_frame_showed() {
        use crate::prelude::*;
        let mut s = crate::app::Scenario::measuring(
            || crate::div().named("session").size(80.0).into_element(),
            100,
            100,
            1.0,
        )
        .expect("scenario");
        s.frame("session").expect("frame");
        let (mut w, _) = watching();
        let blank = super::Presented::default();
        let shown = s.presented();
        for (screen, expected) in [(&blank, false), (shown.as_ref(), true)] {
            w.read(s.last(), screen, &Input::PointerMoved { x: 10.0, y: 10.0 });
            assert_eq!(w.resting.is_some(), expected);
            w.read(s.last(), screen, &Input::MouseDown { x: 10.0, y: 10.0 });
            let clicks = w.read(s.last(), screen, &Input::MouseUp { x: 10.0, y: 10.0 });
            assert_eq!(clicks[0].path.contains(&"session"), expected);
        }
    }

    /// Report each completed scroll and measure drag length on the engine clock.
    #[test]
    fn scrolls_and_drags_are_timed_by_the_engine_clock() {
        let (mut w, told) = watching();
        crate::clock::script_fresh(Duration::ZERO);
        let frame = Frame::default();
        w.scrolled(&frame, Default::default());
        crate::clock::script(Duration::from_millis(400));
        w.scrolled(&frame, Default::default());
        crate::clock::script(Duration::from_millis(900));
        w.scrolled(&frame, Default::default());
        let scrolls = told
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .iter()
            .filter(|s| s.kind == InputKind::Scroll)
            .count();
        assert_eq!(scrolls, 3, "one scroll per completed gesture");
        let shown = super::Presented::default();
        let seen = w.read(&frame, &shown, &Input::MouseDown { x: 0.0, y: 0.0 });
        assert!(seen.is_empty());
        crate::clock::script(Duration::from_millis(1200));
        let seen = w.read(&frame, &shown, &Input::MouseUp { x: 40.0, y: 0.0 });
        assert_eq!(seen.len(), 1);
        assert_eq!(seen[0].kind, InputKind::Drag);
        assert_eq!(
            seen[0].took,
            Some(Duration::from_millis(300)),
            "the drag took 300 ms of the engine's clock"
        );
    }
}
