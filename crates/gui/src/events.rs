//! What a handler receives: where the pointer was, which key, which modifiers.

pub use winit::keyboard::{Key, NamedKey};

use crate::geometry::Bounds;

/// Modifier keys held during an event.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct Modifiers {
    /// Whether Shift was held for this event.
    pub shift: bool,
    /// Whether Control was held for this event.
    pub control: bool,
    /// Whether Alt or Option was held for this event.
    pub alt: bool,
    /// ⌘ on macOS, the Windows key elsewhere.
    pub command: bool,
}

impl Modifiers {
    gui_api!(
        /// Set whether Shift is held.
        shift: bool => [const],
        /// Set whether Control is held.
        control: bool => [const],
        /// Set whether Alt or Option is held.
        alt: bool => [const],
        /// Set whether the platform command key is held.
        command: bool => [const],
    );

    /// The platform's shortcut modifier: ⌘ on macOS, Ctrl elsewhere.
    #[must_use]
    pub fn primary(&self) -> bool {
        if cfg!(target_os = "macos") {
            self.command
        } else {
            self.control
        }
    }

    /// The modifier that moves the caret and deletes by words: ⌥ on macOS,
    /// Ctrl elsewhere.
    #[must_use]
    pub fn word(&self) -> bool {
        if cfg!(target_os = "macos") {
            self.alt
        } else {
            self.control
        }
    }
}

/// A press or click of the primary button.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct ClickEvent {
    /// Horizontal position mapped into the receiving node's layout space.
    pub x: f32,
    /// Vertical position mapped into the receiving node's layout space.
    pub y: f32,
    /// The point in window coordinates. A keyboard or accessibility
    /// activation uses the centre of the node as shown.
    pub window_position: (f32, f32),
    /// The box of the node whose handler runs.
    pub bounds: Bounds,
    /// Modifier keys held when the event arrived.
    pub modifiers: Modifiers,
    /// The press's place in a run of presses of one button close in time
    /// and place: 1 for a single click, 2 for a double click, 3 for a
    /// triple (the web's `MouseEvent.detail`). 0 for an activation with no
    /// pointer press: a key, or assistive technology.
    pub count: u32,
}

/// Files another app dropped on a node ([`crate::Div::on_drop_files`]).
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct FileDrop {
    /// The files' paths: every file of the one drop, like a web `drop`
    /// event's `dataTransfer.files`.
    pub paths: Vec<std::path::PathBuf>,
    /// Where it was dropped, in window coordinates.
    pub window_position: (f32, f32),
}

/// The pointer moving over a node.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct PointerEvent {
    /// Horizontal position mapped into the receiving node's layout space.
    pub x: f32,
    /// Vertical position mapped into the receiving node's layout space.
    pub y: f32,
    /// The sampled pointer position in window pixels.
    pub window_position: (f32, f32),
    /// Layout-space bounds of the receiving node.
    pub bounds: Bounds,
}

/// The mounted picture and the pointer in its content box's coordinate system.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct DrawingHoverEvent {
    pub(crate) at: (f32, f32),
    pub(crate) area: Bounds,
    pub(crate) scale: f32,
    pub(crate) picture: crate::chunk::Drawing,
}

#[derive(Clone, Copy)]
pub(crate) enum HoverEvent {
    Boundary(bool),
    Plot(Option<crate::chunk::plot::Hover>),
}

/// The wheel (or a trackpad's scroll) over a node: where the pointer is
/// (window pixels), how far (pixels, down and right positive), the node's box.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct WheelEvent {
    /// Horizontal position in window pixels.
    pub x: f32,
    /// Vertical position in window pixels.
    pub y: f32,
    /// Horizontal scroll in pixels, positive to the right.
    pub dx: f32,
    /// Vertical scroll in pixels, positive downward.
    pub dy: f32,
    /// Window bounds of the receiving node.
    pub bounds: Bounds,
    /// Modifier keys held when the wheel arrived.
    pub modifiers: Modifiers,
}

/// Where a drag is: it starts, moves, and then ends or is cancelled, once.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DragPhase {
    /// The pointer begins dragging the captured node.
    Start,
    /// The captured pointer moved while held.
    Move,
    /// The button or the finger was released: the drag does what it was for.
    End,
    /// The drag stopped without a release (`pointercancel`): the dragged
    /// node became disabled, by itself or by an ancestor. Nothing follows;
    /// the handler settles without acting on the release (no fling, no
    /// dismiss, no commit beyond what moves already wrote).
    Cancel,
}

impl DragPhase {
    /// It is the drag's last phase: [`Self::End`] or [`Self::Cancel`].
    #[must_use]
    pub const fn is_last(self) -> bool {
        matches!(self, Self::End | Self::Cancel)
    }
}

/// Which pointer an input comes from, as Chrome's `pointerId`: the mouse,
/// or one touch or pen contact (the id its [`TouchEvent`]s carry).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PointerId {
    /// The window's mouse pointer.
    Mouse,
    /// Touch or pen contact with the supplied platform identifier.
    Contact(u64),
}

/// The pointer pressed on a node and moving until release.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct DragEvent {
    /// Horizontal position mapped into the captured node's layout space.
    pub x: f32,
    /// Vertical position mapped into the captured node's layout space.
    pub y: f32,
    /// The sampled pointer position in window pixels.
    pub window_position: (f32, f32),
    /// The box of the dragged node, as of the last frame.
    pub bounds: Bounds,
    /// Current stage of the captured drag.
    pub phase: DragPhase,
    /// Which pointer drags: a node is captured by one pointer at a time,
    /// from its `Start` to its `End` or `Cancel` (another pointer pressing
    /// it meanwhile drags nothing), unless it takes several
    /// ([`crate::Div::multi_pointer`]).
    pub pointer: PointerId,
    /// What pressed: a mouse, a pen or a finger.
    pub kind: crate::layer::PointerKind,
    /// The press went down on a control inside the dragged node (a node
    /// that takes clicks, a text input, or a button, link, checkbox, radio,
    /// switch, slider, combobox or label), not on the node itself: a
    /// drawer's swipe leaves such a press to it when it is a mouse's.
    pub on_control: bool,
    /// The count of the press that began the drag in its run of clicks
    /// ([`ClickEvent::count`]): 2 for the second press of a double click.
    pub count: u32,
}

/// Nodes a pointer captures together ([`crate::Div::capture_group`]): the
/// pointer that starts dragging or touching one holds them all until it
/// lets go, and another pointer pressing any of them meanwhile drags or
/// touches nothing there (a splitter family's groups, which one crossing
/// drags together).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct CaptureGroup(u64);

impl Default for CaptureGroup {
    fn default() -> Self {
        Self::new()
    }
}

impl CaptureGroup {
    /// A group of its own.
    #[must_use]
    pub fn new() -> Self {
        static NEXT: crate::engine::IdKind = crate::engine::IdKind::new("capture group");
        Self(crate::engine::unique_id(&NEXT))
    }
}

/// Where a finger or a pen is in its contact with the screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TouchPhase {
    /// The contact first touched the screen.
    Started,
    /// An existing contact changed position.
    Moved,
    /// The contact lifted normally.
    Ended,
    /// The platform took it away (a system gesture began).
    Cancelled,
}

/// A finger or a pen on the screen (winit's `Touch`): which contact, what
/// it is, where (window pixels).
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct TouchEvent {
    /// Identifier shared by events from the same contact.
    pub id: u64,
    /// Device responsible for the contact.
    pub kind: crate::layer::PointerKind,
    /// Current stage of this touch sequence.
    pub phase: TouchPhase,
    /// Horizontal position in window pixels.
    pub x: f32,
    /// Vertical position in window pixels.
    pub y: f32,
}

/// A key press or release.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct KeyEvent {
    /// Logical key reported by the platform.
    pub key: Key,
    /// Text typed by the press, if any. A release has no text.
    pub text: Option<String>,
    /// Modifier keys held when the event arrived.
    pub modifiers: Modifiers,
    /// Whether the platform repeated a held press.
    pub repeat: bool,
}

/// What an input method does to the focused text input (winit's `Ime`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ImeEvent {
    /// Composing: show this text at the caret; empty ends the composition
    /// with nothing typed.
    Preedit(crate::edit::Preedit),
    /// Composed: type this text.
    Commit(String),
}

#[cfg(any(test, feature = "testing"))]
impl TouchEvent {
    /// Construct a touch sample for input replay in tests.
    #[must_use]
    pub const fn for_test(id: u64, kind: crate::layer::PointerKind, phase: TouchPhase, x: f32, y: f32) -> Self {
        Self { id, kind, phase, x, y }
    }
}

impl KeyEvent {
    /// Construct a logical key press for input replay in tests.
    #[cfg(any(test, feature = "testing"))]
    #[must_use]
    pub fn for_test(key: Key, text: Option<String>, modifiers: Modifiers) -> Self {
        Self {
            key,
            text,
            modifiers,
            repeat: false,
        }
    }

    /// Whether this is the named key `k`.
    #[must_use]
    pub fn is(&self, k: NamedKey) -> bool {
        self.key == Key::Named(k)
    }
}
