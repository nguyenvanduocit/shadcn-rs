//! Routing pointer, touch, wheel and keyboard input to the nodes of the
//! last frame: hit testing (stopping at the top modal layer), hover and
//! press state, clicks, taps, long presses and drags, dismissing layers
//! (ADR-0024: a press or focus outside, Escape, a scroll), scrolling, Tab
//! through the focus scopes, and text editing.

use crate::hash::Set;
use std::borrow::Cow;

use accesskit::{Action, ActionData, ActionRequest};

use crate::access;
use crate::compositor::motion;
use crate::edit::{APPLE, Holds, TextField};
use crate::element::InputMode;
use crate::engine::{Commit, Owned};
use crate::events::{
    ClickEvent, DragEvent, DragPhase, ImeEvent, Key, KeyEvent, Modifiers, NamedKey, PointerId, TouchEvent, TouchPhase,
};
use crate::focus::{self, FocusId, FocusManager, Modality};
use crate::geometry::{Bounds, NodeId};
use crate::gesture::Gesture;
use crate::layer::{Dismiss, DismissReason, PointerButton, PointerKind, PointerOutside, Stack};
use crate::layout::{Behaviour, Content, Frame, LayoutTree, UiState, input_text};
use crate::reactive::Signal;
use crate::scroll::ScrollHandle;
use crate::style::{Cursor, ResolvedText};
use crate::text::handle::with_knobs;
use crate::text::unit::{Place, Unit};
use crate::text::{Step, TextSystem};
use crate::text_menu::{FieldMenu, MenuOf};

/// Pixels scrolled per wheel line.
pub const LINE_SCROLL: f32 = 40.0;

/// What the pointer and the keyboard are doing to one node, one signal per
/// flag (ADR-0022): a binding that reads [`Self::focus_visible`] runs again
/// when focus shows or hides, not when the pointer comes over the node.
///
/// A handle to a node's flags, not the flags: made anywhere
/// ([`Interaction::new`] costs a number, no signal), given to a node
/// ([`crate::Div::interaction`]) and read in that node's bindings, or in its
/// children's for what a container's state changes below it
/// (`.background(move || if i.hovered() { a } else { b })`). The flags are
/// the node's own (`NodeFlags`): the layout tree makes them once, when
/// the node is first built with a handle, keeps them while the node lives
/// and binds the handle it was last given to them. A part a render makes
/// again with a new handle each time (a table row, a checkbox's box) binds
/// the new handle to the same flags: a render makes no signal, and the
/// handle reads the node as it is. Hit testing and focus write the flags,
/// each only when it changes; the layout tree writes all of them from the
/// window's input state when the node is built or patched.
///
/// Read where no reader runs, a flag is the value it holds now. Read before
/// its node is built (an effect made before the tree, a control node's
/// source run before its node is laid out), a handle reads off, and the
/// reader runs again once the handle is bound; a body running once reads
/// it untracked, and nothing runs again.
///
/// It names one node: given to two, it holds the flags of whichever was
/// built last. A handle whose node has gone (or was given another handle)
/// reads every flag off, the look of a node at rest.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Interaction(u64);

/// A node's flags, one signal per flag, made by the layout tree once per
/// node that is given an [`Interaction`] and disposed with the node: what
/// hit testing and focus write, and what the handles bound to it read.
/// A closure reads a flag's signal under its own tracker; a source
/// ([`Interaction::hover`]) registers with the handle (its chain of the
/// flag sources' list, `value::source`), which a write of a flag wakes,
/// for that flag alone, through `bound`.
#[derive(Clone)]
pub(crate) struct NodeFlags {
    hovered: Owned<bool>,
    /// A finger's press lights it up as the pointer over it does
    /// ([`Interaction::hovered`] is either).
    touched: Owned<bool>,
    pressed: Owned<bool>,
    focused: Owned<bool>,
    focus_visible: Owned<bool>,
    focus_within: Owned<bool>,
    disabled: Owned<bool>,
    opens_popup: Owned<bool>,
    /// The handle bound to them, shared by every copy: the world's that
    /// made the flags (a check binds none of the live ones, review r18).
    bound: std::rc::Rc<crate::engine::WorldCell<Option<Interaction>>>,
}

crate::engine::fork_clone_by_clone!(NodeFlags);

impl PartialEq for NodeFlags {
    fn eq(&self, other: &Self) -> bool {
        self.hovered == other.hovered && std::rc::Rc::ptr_eq(&self.bound, &other.bound)
    }
}

/// Wake the sources of `handle` registered for any of `mask` (none in a
/// cold frame: what it writes is undone). A write of a flag of the node it
/// is bound to wakes them for that flag; binding it to a node, or
/// unbinding it, wakes all of them.
fn wake_sources(handle: Interaction, mask: u8) {
    crate::value::source::wake_handle(handle.0, mask);
}

impl std::fmt::Debug for NodeFlags {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("NodeFlags").field(&self.hovered).finish()
    }
}

/// One of an [`Interaction`]'s flags, as a source names it
/// ([`Interaction::when`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Flag {
    /// [`Interaction::hovered`].
    Hovered,
    /// [`Interaction::pressed`].
    Pressed,
    /// [`Interaction::focused`].
    Focused,
    /// [`Interaction::focus_visible`].
    FocusVisible,
    /// [`Interaction::focus_within`].
    FocusWithin,
    /// [`Interaction::disabled`].
    Disabled,
}

impl Flag {
    /// Its bit in a wake's mask.
    pub(crate) const fn bit(self) -> u8 {
        match self {
            Self::Hovered => 1,
            Self::Pressed => 1 << 1,
            Self::Focused => 1 << 2,
            Self::FocusVisible => 1 << 3,
            Self::FocusWithin => 1 << 4,
            Self::Disabled => 1 << 5,
        }
    }
}

/// The handles made, numbered ([`crate::engine::unique_id`]): a number a
/// fork hands out is never handed out again live.
static INTERACTIONS: crate::engine::IdKind = crate::engine::IdKind::new("interaction");

// What the handles of this thread are bound to: a piece each, so a cold
// frame forks each by its own policy (its maps by overlay, its scalars
// whole) and no composite log needs a mutable path to its maps (ADR-0034,
// S7: a logged map is written through its overlay API alone).
crate::engine::engine_local! {
    /// The flags each handle is bound to.
    [Fork(log)] static BOUND: std::cell::RefCell<crate::engine::ForkMap<u64, NodeFlags>> =
        std::cell::RefCell::default();
    /// Which node each tracked handle names. Its signal is made on the
    /// first tracked read and swept once its last reader leaves.
    [Fork(log)] static WAITERS: std::cell::RefCell<crate::engine::ForkMap<u64, Signal<()>>> =
        std::cell::RefCell::default();
    /// How many waiters there may be before the next sweep: twice those
    /// the last one kept, at least [`SWEEP_FROM`].
    [Fork] static SWEEP_AT: std::cell::Cell<usize> = const { std::cell::Cell::new(SWEEP_FROM) };
    /// The drag handler running now claimed its pointer's press
    /// ([`claim_press`]); read and cleared around each drag event.
    [Fork] static CLAIMED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// The press of the pointer whose drag this is, is a drag, not a click:
/// its release clicks nothing under it (a carousel dragged past its slop,
/// reka's `swallowNextClick`). Called from an `on_drag` handler; it claims
/// only the press of the pointer (the mouse, or one contact) whose drag
/// event the handler is given, and that pointer's next press starts
/// unclaimed.
pub fn claim_press() {
    CLAIMED.with(|c| c.set(true));
}

/// Whether the window has the keyboard focus (tracked; true until the
/// platform says otherwise): toasts pause while it has not (reka's
/// `pauseOnWindowBlur`), a drag ends where it is when it loses it.
#[must_use]
pub fn window_active() -> bool {
    crate::focus::window_signals().active.get()
}

/// Record whether the window has the keyboard focus, written only when it
/// changed (the platform's focus event, a scenario's [`crate::app::Scenario::set_window_active`]).
pub(crate) fn set_window_active(t: &crate::engine::Turn, active: bool) {
    let Some(s) = crate::focus::window_signals_to_write() else {
        return;
    };
    crate::engine::commit(t, |c| s.active.put(active, c));
}

/// Where the pointer is over the window, in window pixels, `None` while it
/// is outside it (tracked): what a hover card's or a tooltip's grace area
/// follows between its trigger and its content once the pointer has left
/// both (reka's `pointermove` on the document).
#[must_use]
pub fn pointer_position() -> Option<(f32, f32)> {
    crate::focus::window_signals().pointer.get()
}

/// Record where the pointer is, written only when it moved.
fn track_pointer(at: Option<(f32, f32)>) {
    let Some(s) = crate::focus::window_signals_to_write() else {
        return;
    };
    crate::engine::commit_here(|c| s.pointer.put(at, c));
}

/// The user acts by `m` now, as the input that shows it comes in, before
/// any handler of it runs.
fn acts_by(m: Modality) {
    crate::engine::commit_here(|c| focus::set_modality(m, c));
}

/// The fewest waiters a sweep waits for ([`WAITERS`]).
const SWEEP_FROM: usize = 16;

/// Drop the waiters nothing reads and dispose of them. Never in a
/// check: the waiters are the live world's. The next sweep waits for
/// twice those kept, so a sweep costs O(1) a waiter made.
fn sweep_waiters() {
    if crate::reactive::is_cold() {
        return;
    }
    let mut unread: Vec<(u64, Signal<()>)> = WAITERS.with_borrow(|w| {
        w.iter()
            .filter(|(_, s)| !crate::reactive::is_read(**s))
            .map(|(k, s)| (*k, *s))
            .collect()
    });
    // Disposed in handle order, not the map's: the arena's free list, and
    // the ids made after, stay the same on every run (ADR-0034, S6).
    unread.sort_unstable_by_key(|(k, _)| *k);
    let kept = WAITERS.with_borrow_mut(|w| {
        for (k, _) in &unread {
            w.remove(k);
        }
        w.len()
    });
    let gone = unread.into_iter().map(|(_, s)| s);
    SWEEP_AT.set(kept.saturating_mul(2).max(SWEEP_FROM));
    for s in gone {
        s.dispose_quietly();
    }
}

/// Waiters held now (tests: what readers that went leave behind).
#[cfg(test)]
pub(crate) fn waiters_held() -> usize {
    WAITERS.with_borrow(|w| w.len())
}

/// Sweep now (tests).
#[cfg(test)]
pub(crate) fn sweep_now() {
    sweep_waiters();
}

/// What a pointer or keyboard event is to the nodes it reaches, which
/// decides how a node that cannot be used stops it (ADR-0025 §2, the
/// primitives' convention 6). Disabled is inherited (a node under a
/// disabled one is disabled, [`disabled`]), so a press inside a disabled
/// subtree lands on disabled nodes up to the subtree's root, and on
/// enabled ones above it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Reach {
    /// It acts on what it lands on: a click, Enter or Space, a screen
    /// reader's Click. A disabled or unavailable node takes none and none
    /// passes through it to its ancestors, as `aria-disabled` asks.
    Activation,
    /// A gesture an ancestor may own: a press, a drag, a touch, a long
    /// press, a secondary click. It passes a disabled or unavailable node
    /// by to its ancestors, as pointer events bubble past an
    /// `aria-disabled` element on the web and, in Chrome, past a disabled
    /// form control (a drawer swipes from a disabled button or an
    /// unavailable day, a context menu opens around an unavailable item);
    /// the node's own handler does not run, as it would act on it.
    Gesture,
}

impl Reach {
    /// Whether `b`'s own handler of this kind runs.
    fn runs_on(self, b: &Behaviour) -> bool {
        b.takes_clicks()
    }

    /// Whether the event goes on through `b` to its ancestors.
    fn passes(self, b: &Behaviour) -> bool {
        match self {
            Self::Activation => b.takes_clicks(),
            Self::Gesture => true,
        }
    }

    /// The nearest node from `h` up (itself first) that takes an event of
    /// this kind with a handler `has` finds on it.
    fn target(self, frame: &Frame, h: usize, has: impl Fn(&Behaviour) -> bool) -> Option<usize> {
        for i in frame.ancestors(h) {
            let b = frame.behaviour(i)?;
            if self.runs_on(b) && has(b) {
                return Some(i);
            }
            if !self.passes(b) {
                return None;
            }
        }
        None
    }

    /// Whether an event of this kind from `from` goes up to `to`: `to` is
    /// `from` or above it, and every node from `from` up to below `to`
    /// passes it on.
    fn reaches(self, frame: &Frame, from: usize, to: usize) -> bool {
        for i in frame.ancestors(from) {
            if i == to {
                return true;
            }
            if !frame.behaviour(i).is_some_and(|b| self.passes(b)) {
                return false;
            }
        }
        false
    }
}

/// Whether node `i` of `frame` is disabled ([`crate::Div::disabled`]), by
/// itself or by an ancestor: it takes no focus, keys or activation, and
/// its own handlers do not run. A node the frame does not hold is.
fn disabled(frame: &Frame, i: usize) -> bool {
    frame.behaviour(i).is_none_or(|b| b.disabled)
}

/// How far `p` is past the end of `lo..=hi` it is beyond: 0 within.
fn past(p: f32, lo: f32, hi: f32) -> f32 {
    if p < lo {
        p - lo
    } else if p > hi {
        p - hi
    } else {
        0.0
    }
}

/// Which way `d` goes, 0 for no way (`signum` is 1 at 0).
fn sign(d: f32) -> f32 {
    if d > 0.0 {
        1.0
    } else if d < 0.0 {
        -1.0
    } else {
        0.0
    }
}

/// Whether a pointer past the edges of `scroll` by `pull` has some way left
/// to pull it.
fn pulls(scroll: &crate::layout::Scroll, pull: (f32, f32)) -> bool {
    crate::compositor::wheel_moves(
        scroll.pos,
        scroll.user_range(),
        motion::units2((sign(pull.0), sign(pull.1))),
    )
}

/// Whether a primary press on the node `b` describes is the app's to
/// handle, the one predicate the window-drag rule reads (WINDOW-DRAG,
/// D464: the nearest node up its chain that handles presses or is marked
/// [`crate::Div::window_drag`] decides): a click, press, release, drag,
/// secondary-click, long-press or touch handler, a focus a press hands on
/// or takes, a label's control, a text field (a read-only, selectable one
/// too), a link span (its whole box), or a scroll container its user
/// scrolls (`user_scroll`: the axes its node lets the user scroll, which
/// a touch drags). Disabled counts: enabling a button never changes what
/// moves the window under it. Hover, pointer-move, wheel and key handlers
/// do not count: a press over them does nothing of theirs.
pub(crate) fn handles_presses(b: &Behaviour, user_scroll: bool) -> bool {
    let h = &b.handlers;
    h.click.is_some()
        || h.mouse_down.is_some()
        || h.release.is_some()
        || h.drag.is_some()
        || h.secondary_click.is_some()
        || h.long_press.is_some()
        || h.touch.is_some()
        || h.press_focuses.is_some()
        || h.label_for.is_some()
        || b.focus.is_some()
        || b.field.is_some()
        || !b.spans.is_empty()
        || user_scroll
}

/// Content that can own a pointer or keyboard interaction inside another control.
fn interactive(b: &Behaviour) -> bool {
    b.focus.is_some()
        || b.field.is_some()
        || b.handlers.click.is_some()
        || b.handlers.key_down.is_some()
        || is_control(b)
}

/// Whether the node `b` describes says it is a control.
fn is_control(b: &Behaviour) -> bool {
    use accesskit::Role;
    matches!(
        b.semantics.role,
        Some(
            Role::Button
                | Role::DefaultButton
                | Role::DisclosureTriangle
                | Role::ColorWell
                | Role::Link
                | Role::CheckBox
                | Role::RadioButton
                | Role::Switch
                | Role::Slider
                | Role::ScrollBar
                | Role::SpinButton
                | Role::ComboBox
                | Role::EditableComboBox
                | Role::ListBox
                | Role::ListBoxOption
                | Role::Tab
                | Role::MenuItem
                | Role::MenuItemCheckBox
                | Role::MenuItemRadio
                | Role::MenuListOption
                | Role::TreeItem
                | Role::TextInput
                | Role::MultilineTextInput
                | Role::SearchInput
                | Role::PasswordInput
                | Role::NumberInput
                | Role::DateInput
                | Role::DateTimeInput
                | Role::TimeInput
                | Role::WeekInput
                | Role::MonthInput
                | Role::EmailInput
                | Role::PhoneNumberInput
                | Role::UrlInput
                | Role::Label
        )
    )
}

/// An ancestor may drag from a disabled or unavailable control. A live text
/// field keeps its existing selection gesture even when unavailable.
/// Whether node `i` waits for a finger's long press before it drags
/// ([`crate::Div::drag_after_long_press`]).
fn drags_after_long_press(frame: &Frame, i: usize) -> bool {
    frame.behaviour(i).is_some_and(|b| b.handlers.drag_after_long_press)
}

/// Whether `b` drags from any press: it has a drag that is not an edge
/// drag ([`crate::Div::edge_drag`]), which only a finger at its edge
/// starts ([`edge_drag_at`]).
fn drags_anywhere(b: &Behaviour) -> bool {
    b.handlers.drag.is_some() && b.handlers.edge_drag.is_none()
}

/// The nearest node from `h` up whose edge drag a finger that went down at
/// `start` and has moved by `moved` starts: down within
/// [`crate::gesture::EDGE`] of that node's edge, and moved away from it more
/// than along it.
fn edge_drag_at(frame: &Frame, shown: &Shown, h: usize, start: (f32, f32), moved: (f32, f32)) -> Option<usize> {
    let i = Reach::Gesture.target(frame, h, |b| {
        b.handlers.drag.is_some() && b.handlers.edge_drag.is_some()
    })?;
    let side = frame.behaviour(i)?.handlers.edge_drag?;
    let b = shown.bounds(i);
    let edge = crate::gesture::EDGE;
    let (from, inward, across) = match side {
        crate::Side::Left => (start.0 - b.x, moved.0, moved.1),
        crate::Side::Right => (b.x + b.width - start.0, -moved.0, moved.1),
        crate::Side::Top => (start.1 - b.y, moved.1, moved.0),
        crate::Side::Bottom => (b.y + b.height - start.1, -moved.1, moved.0),
    };
    ((0.0..=edge).contains(&from) && inward > across.abs()).then_some(i)
}

fn on_control(frame: &Frame, chain: impl Iterator<Item = usize>, ancestor: usize) -> bool {
    chain
        .take_while(|&i| i != ancestor)
        .filter_map(|i| frame.behaviour(i))
        .any(|b| (b.field.is_some() && !b.disabled) || (b.takes_clicks() && interactive(b)))
}

/// Whether node `i` takes a finger's pan of `pan` (the way its content
/// would move, against the finger's) past the end of what scrolls inside it.
fn takes_past(frame: &Frame, i: usize, pan: (f32, f32)) -> bool {
    let side = frame.behaviour(i).and_then(|b| b.handlers.pan_past);
    side.is_some_and(|side| {
        let toward = match side {
            crate::Side::Top => pan.1,
            crate::Side::Bottom => -pan.1,
            crate::Side::Left => pan.0,
            crate::Side::Right => -pan.0,
        };
        toward > 0.0
    })
}

/// The axis `pan` mostly goes along.
fn main_axis(pan: (f32, f32)) -> crate::style::Axis {
    if pan.1.abs() >= pan.0.abs() {
        crate::style::Axis::Vertical
    } else {
        crate::style::Axis::Horizontal
    }
}

/// Whether scroll container `i` can still scroll by `pan` along the axis
/// the pan mostly goes (down and right positive).
fn can_scroll_toward(frame: &Frame, i: usize, pan: (f32, f32)) -> bool {
    let Some(s) = frame.node(i).and_then(laid_scroll) else {
        return false;
    };
    let range = s.user_range();
    let (d, pos, start, end) = if pan.1.abs() >= pan.0.abs() {
        (pan.1, s.pos.1, range.start.1, range.end.1)
    } else {
        (pan.0, s.pos.0, range.start.0, range.end.0)
    };
    end > start && ((d > 0.0 && pos < end) || (d < 0.0 && pos > start))
}

/// A flag, tracked; off once its node has gone.
fn read(flag: Owned<bool>) -> bool {
    flag.is_alive() && flag.get()
}

impl Default for Interaction {
    fn default() -> Self {
        Self::new()
    }
}

impl Interaction {
    /// A handle bound to no node yet: every flag off.
    #[must_use]
    pub fn new() -> Self {
        Self(crate::engine::unique_id(&INTERACTIONS))
    }

    /// Whether a node's flags are bound to it (a cold layout binds only
    /// the handles no live node holds: those its own renders made).
    pub(crate) fn is_bound(self) -> bool {
        BOUND.with_borrow(|b| b.contains_key(&self.0))
    }

    /// Subscribe a tracked reader to changes of binding, including a move
    /// directly between nodes. The caller also reads the current node's flag.
    fn flags(self) -> Option<NodeFlags> {
        if crate::reactive::tracking() {
            self.binding_signal().get();
        }
        BOUND.with_borrow(|b| b.get(&self.0).cloned())
    }

    /// `flag` as it is now, untracked (a source's mount, woken through
    /// [`Self::sources`], not by its binding): one lookup.
    pub(crate) fn peek(self, flag: Flag) -> bool {
        let signals = BOUND.with_borrow(|b| {
            let f = b.get(&self.0)?;
            Some((f.signal(flag), (flag == Flag::Hovered).then_some(f.touched)))
        });
        let on = |s: Owned<bool>| s.is_alive() && s.get_untracked();
        signals.is_some_and(|(s, touched)| on(s) || touched.is_some_and(on))
    }

    /// `flag`, tracked (a source read as a closure is).
    pub(crate) fn flag(self, flag: Flag) -> bool {
        match flag {
            Flag::Hovered => self.hovered(),
            _ => self.flags().is_some_and(|f| read(f.signal(flag))),
        }
    }

    /// Its number: the chain its sources register in, bound or not.
    pub(crate) const fn id(self) -> u64 {
        self.0
    }

    fn binding_signal(self) -> Signal<()> {
        if let Some(w) = WAITERS.with_borrow(|w| w.get(&self.0).copied().filter(|s| s.is_alive())) {
            return w;
        }
        if WAITERS.with_borrow(|w| w.len()) >= SWEEP_AT.get() {
            sweep_waiters();
        }
        let made = crate::reactive::detached(|| Signal::new(()));
        WAITERS.with_borrow_mut(|w| w.insert(self.0, made));
        made
    }

    /// The binding map already names the new node (or none) when readers run.
    fn binding_changed(self) {
        let waiter = WAITERS.try_with(|cell| cell.with(|w| w.get(&self.0).copied()));
        if let Ok(Some(w)) = waiter
            && w.is_alive()
        {
            w.trigger();
        }
        wake_sources(self, crate::value::source::EVERY);
    }

    /// The pointer is over the node or one of its descendants, and the node
    /// is not disabled (CSS `:hover`, of a node that takes the pointer); or a
    /// finger's press shows on it: the node is the control pressed, or lies
    /// in it under the finger (`interact/look.rs`). So what a control looks
    /// like under a mouse is what it looks like under a finger. Read it for
    /// how a node looks, [`Self::pointed`] for what else a resting pointer
    /// does. No `on_hover` runs for a finger.
    #[must_use]
    pub fn hovered(self) -> bool {
        // Both read, so the reader runs again when either changes.
        self.flags().is_some_and(|f| read(f.hovered) | read(f.touched))
    }

    /// A mouse's pointer is over the node or one of its descendants, and the
    /// node is not disabled: [`Self::hovered`] without a finger's press, for
    /// what a pointer resting there does (a toast's time stops), not for how
    /// the node looks.
    #[must_use]
    pub fn pointed(self) -> bool {
        self.flags().is_some_and(|f| read(f.hovered))
    }

    /// A finger's press shows on the node: [`Self::hovered`] without a
    /// mouse's pointer, for a control that looks no different under a mouse
    /// and still has to answer a finger.
    #[must_use]
    pub fn touched(self) -> bool {
        self.flags().is_some_and(|f| read(f.touched))
    }

    /// A pointer went down on the node or one of its descendants and is
    /// still down (the mouse's primary button, a finger, a pen: any of
    /// them, whatever the others do), and the node is not disabled
    /// (`:active`). A finger's or a pen's holds as its press shows: later in
    /// something that scrolls, and a while longer after a quick tap
    /// (`interact/look.rs`).
    #[must_use]
    pub fn pressed(self) -> bool {
        self.flags().is_some_and(|f| read(f.pressed))
    }

    /// The node holds keyboard focus (`:focus`).
    #[must_use]
    pub fn focused(self) -> bool {
        self.flags().is_some_and(|f| read(f.focused))
    }

    /// The node holds focus and shows it: focus came by keyboard, or the
    /// node is a text input, which shows focus however it came
    /// (`:focus-visible`).
    #[must_use]
    pub fn focus_visible(self) -> bool {
        self.flags().is_some_and(|f| read(f.focus_visible))
    }

    /// The node or one of its descendants holds focus (`:focus-within`).
    #[must_use]
    pub fn focus_within(self) -> bool {
        self.flags().is_some_and(|f| read(f.focus_within))
    }

    /// The node is disabled ([`crate::Div::disabled`], `:disabled`): it takes
    /// no clicks, keys or focus, and is never hovered or pressed.
    #[must_use]
    pub fn disabled(self) -> bool {
        self.flags().is_some_and(|f| read(f.disabled))
    }

    /// The node opens a popup ([`crate::Div::aria_has_popup`],
    /// `[aria-haspopup]`): it holds still while it is pressed, as what it
    /// opens is placed by it.
    #[must_use]
    pub fn opens_popup(self) -> bool {
        self.flags().is_some_and(|f| read(f.opens_popup))
    }
}

/// A node's flags and the handle bound to them, as the layout tree keeps
/// them on the node: made with the first handle, bound to each handle the
/// node is given after, unbound and disposed when the node goes.
#[derive(Default)]
pub(crate) struct NodeInteraction {
    flags: Option<NodeFlags>,
    bound: Option<Interaction>,
}

impl NodeInteraction {
    /// Bind `handle` to the node's flags, made now if the node has none;
    /// the flags.
    pub(crate) fn bind(&mut self, handle: Interaction) -> NodeFlags {
        let flags = self
            .flags
            .get_or_insert_with(|| NodeFlags {
                hovered: Owned::labeled("hovered", false),
                touched: Owned::labeled("touched", false),
                pressed: Owned::labeled("pressed", false),
                focused: Owned::labeled("focused", false),
                focus_visible: Owned::labeled("focus visible", false),
                focus_within: Owned::labeled("focus within", false),
                disabled: Owned::labeled("disabled", false),
                opens_popup: Owned::labeled("opens popup", false),
                bound: std::rc::Rc::new(crate::engine::WorldCell::new(
                    "the handle bound to a node's flags",
                    None,
                )),
            })
            .clone();
        if self.bound != Some(handle) {
            self.unbind();
            self.bound = Some(handle);
            let cold = crate::value::source::cold();
            if !cold {
                flags.bound.set(Some(handle));
            }
            BOUND.with_borrow_mut(|b| {
                // The node it named before (given to two, it names the
                // last) writes it no more.
                if let Some(was) = b.insert(handle.0, flags.clone())
                    && was != flags
                    && !cold
                {
                    was.bound.set(None);
                }
            });
            handle.binding_changed();
        }
        flags
    }

    /// The node's flags, if it was ever given a handle.
    pub(crate) fn flags(&self) -> Option<NodeFlags> {
        self.flags.clone()
    }

    /// The handle bound to the node, if any.
    pub(crate) const fn handle(&self) -> Option<Interaction> {
        self.bound
    }

    /// The node was given no handle: its flags go.
    pub(crate) fn clear(&mut self) {
        self.unbind();
        if let Some(f) = self.flags.take() {
            f.dispose();
        }
    }

    /// Unbind the handle it holds, if it is still bound to these flags.
    fn unbind(&mut self) {
        let (Some(handle), Some(flags)) = (self.bound.take(), &self.flags) else {
            return;
        };
        // The thread may be ending (its handles with it).
        let unbound = BOUND
            .try_with(|b| {
                b.try_with_mut(|b| {
                    if b.get(&handle.0) == Some(flags) {
                        b.remove(&handle.0);
                        return true;
                    }
                    false
                })
                .unwrap_or(false)
            })
            .unwrap_or(false);
        if unbound {
            if !crate::value::source::cold() {
                flags.bound.set(None);
            }
            handle.binding_changed();
        }
    }
}

/// Its node went: the handle unbound and the flags disposed, in the world
/// that made it ([`crate::engine::Ends`], ADR-0035): a live node a check
/// drops ends live, after the switch (Opus r19 I1).
impl crate::engine::Ending for NodeInteraction {
    fn end(mut self) {
        self.clear();
    }
}

impl NodeFlags {
    /// Write the flags that differ from `flags` (the layout tree, building
    /// the node).
    pub(crate) fn write(&self, flags: Flags) {
        let changed = crate::engine::commit_here(|c| {
            // Read by closures alone: no source waits for it.
            self.opens_popup.put(flags.opens_popup, c);
            self.put(Flag::Hovered, flags.hovered, c)
                | self.put_touched(flags.touched, c)
                | self.put(Flag::Pressed, flags.pressed, c)
                | self.put(Flag::Focused, flags.focused, c)
                | self.put(Flag::FocusVisible, flags.focus_visible, c)
                | self.put(Flag::FocusWithin, flags.focus_within, c)
                | self.put(Flag::Disabled, flags.disabled, c)
        });
        self.wake(changed);
    }

    /// The node left the frame but stays retained (hidden: ADR-0026, "As
    /// built (K4e)"): neither hovered, pressed nor focused, as a node
    /// removed reads; `disabled` and `opens_popup` stay as its attributes
    /// give them.
    pub(crate) fn leave_frame(&self) {
        let changed = crate::engine::commit_here(|c| {
            self.put(Flag::Hovered, false, c)
                | self.put_touched(false, c)
                | self.put(Flag::Pressed, false, c)
                | self.put(Flag::Focused, false, c)
                | self.put(Flag::FocusVisible, false, c)
                | self.put(Flag::FocusWithin, false, c)
        });
        self.wake(changed);
    }

    /// Hit testing: the pointer came over the node or left it.
    pub(crate) fn set_hovered(&self, on: bool, c: &Commit) {
        self.wake(self.put(Flag::Hovered, on, c));
    }

    /// Hit testing: the button went down on the node or came up.
    pub(crate) fn set_pressed(&self, on: bool, c: &Commit) {
        self.wake(self.put(Flag::Pressed, on, c));
    }

    /// A finger's press came to show on the node or to show no more.
    pub(crate) fn set_touched(&self, on: bool, c: &Commit) {
        self.wake(self.put_touched(on, c));
    }

    /// Focus moved, or came to show or hide.
    pub(crate) fn set_focus(&self, focused: bool, visible: bool, within: bool, c: &Commit) {
        let changed = self.put(Flag::Focused, focused, c)
            | self.put(Flag::FocusVisible, visible, c)
            | self.put(Flag::FocusWithin, within, c);
        self.wake(changed);
    }

    /// The signal of `flag`.
    const fn signal(&self, flag: Flag) -> Owned<bool> {
        match flag {
            Flag::Hovered => self.hovered,
            Flag::Pressed => self.pressed,
            Flag::Focused => self.focused,
            Flag::FocusVisible => self.focus_visible,
            Flag::FocusWithin => self.focus_within,
            Flag::Disabled => self.disabled,
        }
    }

    /// Write `on` to `flag`; its bit when that changed it, else 0.
    fn put(&self, flag: Flag, on: bool, c: &Commit) -> u8 {
        if self.signal(flag).put(on, c) { flag.bit() } else { 0 }
    }

    /// [`Self::put`] for a finger's press, read as part of
    /// [`Flag::Hovered`].
    fn put_touched(&self, on: bool, c: &Commit) -> u8 {
        if self.touched.put(on, c) {
            Flag::Hovered.bit()
        } else {
            0
        }
    }

    /// The sources of the handle bound to them registered for any of
    /// `changed` run again.
    fn wake(&self, changed: u8) {
        if let Some(handle) = self.bound.get() {
            wake_sources(handle, changed);
        }
    }

    /// Out of the graph (its node went); safe from a `Drop`.
    fn dispose(self) {
        for s in [
            self.hovered,
            self.touched,
            self.pressed,
            self.focused,
            self.focus_visible,
            self.focus_within,
            self.disabled,
            self.opens_popup,
        ] {
            s.dispose_quietly();
        }
    }
}

/// The value of each of an [`Interaction`]'s flags.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Flags {
    pub(crate) hovered: bool,
    pub(crate) touched: bool,
    pub(crate) pressed: bool,
    pub(crate) focused: bool,
    pub(crate) focus_visible: bool,
    pub(crate) focus_within: bool,
    pub(crate) disabled: bool,
    pub(crate) opens_popup: bool,
}

/// The focus flags (`focused`, `focus_visible`, `focus_within`) of the
/// node at `path` in `layer`, which holds the focus or not (`focused`) and
/// is a text field or not, while the focused node is at `focus` (its path
/// and layer) and focus came by keyboard or not. One rule for the layout
/// tree, which writes them where it builds a node, and for the input
/// state, which writes them where focus moves: focus shows on a node the
/// keyboard focused, and on a text field however it was focused, as
/// Chrome's `:focus-visible`; it is within a node it is in or under, in
/// the node's layer.
pub(crate) fn focus_flags(
    id: NodeId,
    layer: u64,
    focused: bool,
    field: bool,
    focus: Option<&crate::layout::FocusAt>,
    by_keyboard: bool,
) -> (bool, bool, bool) {
    let within = focused || focus.is_some_and(|f| f.within(id, layer));
    (focused, focused && (by_keyboard || field), within)
}

/// A node held across frames by its identity, not by its index: its path
/// (position and key, what [`access::id_of`] and the compositor's node key
/// are made from) and the component instance that made it. A frame rebuilt
/// while it is held (a node before it came or went) moves the indices
/// after, and the path finds the same node there, or finds it gone; a node
/// another instance made at its path (a component replaced by another in
/// one rebuild) is another node, and it is gone. Where it was last found is
/// kept, so that while the frame is only written in place finding it costs
/// one compare.
#[derive(Clone, Debug)]
struct Held {
    id: NodeId,
    /// It and the nodes above it, innermost first, as it was found: what a
    /// press "covers" once it is gone (ADR-0026: taken once, no walk).
    above: std::rc::Rc<[NodeId]>,
    /// The instance that made it ([`owner_of`]): what a teardown that
    /// takes it with it is told by.
    owner: Option<crate::reactive::OwnerId>,
    /// The frame epoch and index it was last found at: the world's that
    /// made it, a check finding a live one keeps nothing (ADR-0034, S7).
    at: crate::engine::WorldCell<(u64, usize)>,
}

impl Held {
    /// Node `i` of `frame`.
    fn of(frame: &Frame, i: usize) -> Option<Self> {
        let n = frame.node(i)?;
        Some(Self {
            id: n.id,
            above: frame.above(i).filter_map(|k| frame.node(k).map(|n| n.id)).collect(),
            owner: owner_of(frame, i),
            at: crate::engine::WorldCell::new("where a held node was last found", (frame.epoch(), i)),
        })
    }

    /// Its index in `frame`, if `frame` holds it. Looked for once per
    /// rebuild of the frame: while nodes are only written in place it is
    /// where (or, gone, as absent as) it was last found; after one, by id.
    fn find(&self, frame: &Frame) -> Option<usize> {
        const GONE: usize = usize::MAX;
        let (epoch, i) = self.at.get();
        let here = |i: usize| frame.node(i).is_some_and(|n| n.id == self.id);
        if epoch == frame.epoch() && (i == GONE || here(i)) {
            return (i != GONE).then_some(i);
        }
        let found = if here(i) { Some(i) } else { frame.index_of(self.id) };
        if self.at.is_here() {
            self.at.set((frame.epoch(), found.unwrap_or(GONE)));
        }
        found
    }
}

/// The component instance that made node `i` of `frame`: the nearest whose
/// output's root is it or above it, every node having one under a
/// component; else (a tree made outside any) what owned its handlers as
/// they were made.
pub(crate) fn owner_of(frame: &Frame, i: usize) -> Option<crate::reactive::OwnerId> {
    frame
        .ancestors(i)
        .find_map(|j| frame.behaviour(j).and_then(|b| b.handlers.instance))
        .or_else(|| frame.behaviour(i).and_then(|b| b.handlers.owner))
}

/// Whether node `i` of `frame` is a container away from where it opens: 0 on
/// each axis, or the start of a list's rows built around another origin.
pub(crate) fn scrolled_away(frame: &Frame, i: usize) -> bool {
    let away = |pos: i64, start: i64| pos != 0 && pos != start;
    frame
        .node(i)
        .and_then(shown::laid_scroll)
        .is_some_and(|s| away(s.pos.0, s.start.0) || away(s.pos.1, s.start.1))
}

/// A node a gesture captured as it started, its handler of that gesture
/// and its box: those it had when last found, so a node that went still
/// gets the cancel that lets it go, with where it last was.
struct Grip<E> {
    node: Held,
    handler: crate::element::Handler<E>,
    /// Its box as the frame shown last showed it ([`Shown::bounds`]).
    shown_box: Bounds,
    /// The nodes captured with it ([`crate::Div::capture_group`]).
    group: Option<crate::events::CaptureGroup>,
}

/// Where a node's handler of a gesture's kind is.
type Pick<E> = fn(&Behaviour) -> Option<&crate::element::Handler<E>>;

/// A trackpad gesture dragging an edge-drag node ([`crate::Div::edge_drag`]).
struct WheelDrag {
    /// The compositor's identity of the gesture ([`crate::compositor::WheelStep::gesture`]).
    gesture: Option<u64>,
    grip: Grip<DragEvent>,
    /// Where the fingers have carried the pointer, window pixels.
    at: (f32, f32),
    /// The fingers lifted: the drag ended, and the momentum after drags nothing.
    lifted: bool,
}

fn drag_of(b: &Behaviour) -> Option<&crate::element::Handler<DragEvent>> {
    b.handlers.drag.as_ref()
}

fn touch_of(b: &Behaviour) -> Option<&crate::element::Handler<TouchEvent>> {
    b.handlers.touch.as_ref()
}

impl<E> Grip<E> {
    /// Node `i` of `frame` and its handler `pick` finds, its box as
    /// `shown` showed it ([`Shown::bounds`]).
    fn of(frame: &Frame, shown: &Shown, i: usize, pick: Pick<E>) -> Option<Self> {
        let b = frame.behaviour(i)?;
        Some(Self {
            handler: std::rc::Rc::clone(pick(b)?),
            shown_box: shown.bounds(i),
            node: Held::of(frame, i)?,
            group: b.handlers.capture_group,
        })
    }

    /// Whether it holds node `i` of `frame`, or a node of the capture
    /// group `group` (node `i`'s).
    fn holds(&self, frame: &Frame, i: usize, group: Option<crate::events::CaptureGroup>) -> bool {
        (group.is_some() && self.group == group) || self.node.find(frame) == Some(i)
    }

    /// Its node's index in `frame` while it still takes the gesture: there,
    /// neither disabled nor unavailable (the test a gesture starts by,
    /// [`Reach::runs_on`]), and with a handler of its kind, which it keeps,
    /// with its box as `shown` showed it. `None` once it does not: the
    /// gesture is cancelled.
    fn live(&mut self, frame: &Frame, shown: &Shown, pick: Pick<E>) -> Option<usize> {
        let i = self.node.find(frame)?;
        self.shown_box = shown.bounds(i);
        let b = frame.behaviour(i).filter(|b| b.takes_clicks())?;
        self.handler = std::rc::Rc::clone(pick(b)?);
        Some(i)
    }

    /// Its node's box as `shown` showed it, or, gone, as it was last found.
    fn bounds_in(&mut self, frame: &Frame, shown: &Shown) -> Bounds {
        if let Some(i) = self.node.find(frame) {
            self.shown_box = shown.bounds(i);
        }
        self.shown_box
    }

    /// What the log calls its node in `frame`: as the frame has it, or by
    /// path when it went.
    fn label(&self, frame: &Frame) -> String {
        match self.node.find(frame) {
            Some(i) => label(frame, i),
            None => format!("{} (gone)", self.node.id),
        }
    }
}

/// A pointer that is down (the mouse's primary button, a finger, a pen)
/// and all it holds, as Chrome keeps it per pointer: what it went down on
/// and shows pressed, what it captured (its drag, its raw touch phases),
/// its gesture, its claim. Nothing of one pointer is another's: a tap or a
/// pan of one leaves every other as it was.
struct Pointer {
    id: PointerId,
    kind: PointerKind,
    /// The node under it as it went down (a contact's: what its long
    /// press and pan start from). `None` once a frame did not hold it: a
    /// node made again with the same key is another, and is not pressed.
    hit: Option<Held>,
    /// The control beside it that a finger's tap and pressed look are for,
    /// in place of [`Self::hit`]: settled as it goes down ([`touch`]).
    aim: touch::Aim,
    /// The box [`Self::hit`] had on screen as it went down, before the look
    /// of the press moved it ([`InputState::carried`]).
    hit_box: Option<Bounds>,
    /// The node it went down on and those above it (innermost first), kept
    /// once that node has gone ([`Self::hit`] is then `None`): a contact's
    /// tap lifting on what is left above it clicks there.
    down: Option<std::rc::Rc<[NodeId]>>,
    /// What its pan starts from, innermost first: [`Self::down`], or, when
    /// what the screen showed there was made again before it went down, the
    /// scroll container it was in and those above that
    /// ([`Shown::scroller`]). It pans there and presses nothing.
    pans: Option<std::rc::Rc<[NodeId]>>,
    /// A finger can land on empty space because a modal blocks the tree
    /// below. Only that same modal may receive the resulting outside tap.
    outside_modal: Option<NodeId>,
    /// What it went down on was gone already: the innermost node left of
    /// those that was in ([`Shown::gone`]), by which its tap is inside a
    /// layer or outside it.
    gone_in: Option<NodeId>,
    /// Its hit and the nodes above it show pressed (`:active`).
    pressing: bool,
    /// Where it went down, and where it was last, on screen.
    start: (f32, f32),
    last: (f32, f32),
    /// A drag that returned to its starting point still suppresses label activation.
    dragged_label: bool,
    /// The node receiving its drag events (a captured pointer).
    drag: Option<Grip<DragEvent>>,
    /// It went down on a control inside the node it drags.
    on_control: bool,
    /// Where its drag last saw it in the dragged node's own space
    /// ([`InputState::local`]). A frame moves the drag only when that
    /// changed (what it drags moved under a resting pointer), not for
    /// every frame that placed the same boxes again.
    seen: Option<(f32, f32)>,
    /// The text input it selects in by dragging.
    selecting: Option<Held>,
    /// The mouse holds the selected text it went down on, since this time on
    /// the frame clock ([`carry`]).
    holds_selected: Option<u64>,
    /// A contact was held on a text input ([`InputState::hold_text`]) or took
    /// a handle there: the revision of its value then, and what it moves.
    word: Option<(u64, Holds)>,
    /// A drag handler of its claimed it ([`claim_press`]): its release
    /// clicks nothing.
    claimed: bool,
    /// The node whose `on_touch` takes a contact's raw phases: found once,
    /// as it went down, and kept until it lifts, or until that node is
    /// disabled, made unavailable or goes, which gets `Cancelled` then.
    raw: Option<Grip<TouchEvent>>,
    /// A contact's tap, long press and pan, being recognized.
    gesture: Option<crate::gesture::Press>,
    /// The handle of a selection a contact went down on ([`handle`]).
    grab: Option<handle::Grab>,
    /// A text menu was open, or away for a scroll, as a contact went down.
    menu: bool,
    /// A contact past the slop that still presses the control it went down
    /// on: nothing scrolls or drags the way it goes ([`touch`]).
    slides: bool,
    /// When its press shows, while it presses something ([`look`]).
    shows: look::Shows,
    /// The menu item under a contact that slides after its long press.
    over: Option<Held>,
    /// A contact pans, its moves scrolling: the axis its pan began along.
    panning: Option<crate::style::Axis>,
    /// What its pan moved lately: its speed as it lifts ([`glide`]).
    pulled: glide::Pulled,
    /// A contact held into a long press that ran a handler (`on_long_press`,
    /// or the `on_secondary_click` it falls back to): its moves neither pan
    /// nor drag, and its lift is a release ([`crate::Div::on_release`]).
    long: bool,
    /// The container a contact's pan latched to: its own, which no other
    /// contact going down or lifting ends.
    latch: crate::compositor::WheelGesture<Held>,
    /// Its press's number, new for each pointer that goes down: its pan's
    /// gesture identity ([`crate::compositor::WheelStep::gesture`]), an
    /// identity alone, never an order.
    press: u64,
    /// Its press's count in a run of clicks ([`ClickEvent::count`]).
    clicks: u32,
}

/// Where presses take their numbers ([`Pointer::press`]): an identity, so
/// from the source a fork does not roll back (ADR-0028).
static PRESSES: crate::engine::IdKind = crate::engine::IdKind::new("press");

impl Pointer {
    fn new(id: PointerId, kind: PointerKind, at: (f32, f32)) -> Self {
        Self {
            id,
            kind,
            hit: None,
            aim: touch::Aim::Exact,
            hit_box: None,
            down: None,
            pans: None,
            outside_modal: None,
            gone_in: None,
            pressing: false,
            start: at,
            last: at,
            dragged_label: false,
            drag: None,
            on_control: false,
            seen: None,
            selecting: None,
            holds_selected: None,
            word: None,
            claimed: false,
            raw: None,
            gesture: None,
            grab: None,
            menu: false,
            slides: false,
            shows: look::Shows::Since(0),
            over: None,
            panning: None,
            pulled: glide::Pulled::default(),
            long: false,
            latch: crate::compositor::WheelGesture::default(),
            press: crate::engine::unique_id(&PRESSES),
            clicks: 1,
        }
    }

    /// The text input it selects in, as `frame` has it. A contact held on a
    /// word selects no more once the value is another: the word it keeps is
    /// not in that one.
    fn selects_in(&self, frame: &Frame) -> Option<(usize, TextField)> {
        let i = self.selecting.as_ref()?.find(frame)?;
        let field = frame.behaviour(i)?.field.filter(TextField::is_alive)?;
        let same = self
            .word
            .is_none_or(|(w, _)| w == field.edit.with_untracked(crate::edit::TextEdit::revision));
        same.then_some((i, field))
    }

    /// Where a contact selects to: where it is, or, holding a handle, where
    /// that end is by it.
    fn selects_at(&self) -> (f32, f32) {
        self.grab.map_or(self.last, |g| g.moves_to(self.last))
    }

    /// The node it presses, as `frame` has it: what it went down on, or the
    /// control beside it.
    fn pressed(&self, frame: &Frame) -> Option<usize> {
        match &self.aim {
            touch::Aim::Exact => self.hit.as_ref()?.find(frame),
            touch::Aim::At(control) => control.find(frame),
            touch::Aim::Gone => None,
        }
    }

    /// It is on none of the nodes that are `gone` any more: whether it
    /// showed one pressed.
    fn lose(&mut self, gone: impl Fn(&Held) -> bool) -> bool {
        let hit = self.hit.take_if(|h| gone(h)).is_some();
        let aim = matches!(&self.aim, touch::Aim::At(h) if gone(h));
        if aim {
            self.aim = touch::Aim::Gone;
        }
        (hit || aim) && self.pressing
    }

    /// What its pan starts from in `frame`: the node it went down on, or,
    /// that gone, the nearest above it still there. Text being written is
    /// made again under a finger that scrolls it.
    fn from(&self, frame: &Frame) -> Option<usize> {
        let hit = self.hit.as_ref().and_then(|h| h.find(frame));
        hit.or_else(|| {
            self.pans
                .iter()
                .flat_map(|d| d.iter())
                .find_map(|&id| frame.index_of(id))
        })
    }

    /// The contact id its touch events carry.
    fn contact(&self) -> u64 {
        match self.id {
            PointerId::Contact(id) => id,
            PointerId::Mouse => 0,
        }
    }
}

/// Run `f`, a drag handler being given an event; whether it claimed the
/// press ([`claim_press`]). The claim is the pointer's whose event it is:
/// a drag event dispatched inside `f` (nested) claims for its own pointer
/// and leaves the claim `f` made before or after it as it was.
fn claiming(f: impl FnOnce()) -> bool {
    /// Puts the outer claim back however `f` ends, a panic unwinding
    /// through it included.
    struct Restore(bool);
    impl Drop for Restore {
        fn drop(&mut self) {
            CLAIMED.with(|c| c.set(self.0));
        }
    }
    let restore = Restore(CLAIMED.with(|c| c.replace(false)));
    f();
    let mine = CLAIMED.with(std::cell::Cell::get);
    drop(restore);
    mine
}

/// A node's hover handler, told whether the pointer is over it.
type HoverHandler = std::rc::Rc<dyn Fn(crate::events::HoverEvent)>;

/// A pointer's reach of `radius` window pixels at `p`, for node `i`'s own
/// space: the window's offset as the linear map of the node's offset (the
/// inverse of the scales, flips and turns above it, read off one window
/// pixel along each axis), and the longest extent of the radius's preimage
/// (the larger singular value of that inverse) bounding the walk. `None`
/// under a scale of 0.
fn plot_reach(shown: &Shown, i: usize, p: (f32, f32), radius: f32) -> Option<crate::chunk::plot::Reach> {
    let o = shown.local(i, p)?;
    let x = shown.local(i, (p.0 + 1.0, p.1))?;
    let y = shown.local(i, (p.0, p.1 + 1.0))?;
    // Columns of the local-per-window map.
    let (a, b) = ((x.0 - o.0, x.1 - o.1), (y.0 - o.0, y.1 - o.1));
    let det = a.0 * b.1 - a.1 * b.0;
    let t = a.0 * a.0 + a.1 * a.1 + b.0 * b.0 + b.1 * b.1;
    let gap = (t * t - 4.0 * det * det).max(0.0).sqrt();
    let widest = ((t + gap) / 2.0).sqrt();
    let map = [b.1 / det, -b.0 / det, -a.1 / det, a.0 / det];
    (widest.is_finite() && map.iter().all(|v| v.is_finite())).then_some(crate::chunk::plot::Reach {
        window: radius,
        local: radius * widest,
        map,
    })
}

struct HoveredDrawing {
    #[cfg(test)]
    queries: usize,
    node: ClickNode,
    owner: Option<crate::reactive::OwnerId>,
    local: Option<crate::chunk::plot::Hover>,
    event: crate::events::DrawingHoverEvent,
    result: Option<crate::chunk::plot::Hover>,
    /// The bits of the reach it was judged with.
    reach: [u32; 6],
    handler: HoverHandler,
}

/// The focused target at keydown, retained across its handler and the
/// pipeline's refresh before the default action.
pub(crate) struct KeyTarget {
    focus: Option<FocusId>,
    path: KeyPath,
    pub(crate) handler_ran: bool,
}

pub(crate) type KeyPath = smallvec::SmallVec<[(Option<usize>, NodeId); 8]>;

/// Repair all shifted indices in one walk after a handler changes the tree.
pub(crate) fn repair_key_path(frame: &Frame, path: &mut [(Option<usize>, NodeId)]) {
    let mut missing = crate::hash::Map::default();
    for (at, id) in path {
        if !at.and_then(|i| frame.node(i)).is_some_and(|n| n.id == *id) {
            *at = None;
            missing.insert(*id, at);
        }
    }
    if !missing.is_empty() {
        for (i, n) in frame.entries() {
            if let Some(at) = missing.remove(&n.id) {
                *at = Some(i);
                if missing.is_empty() {
                    break;
                }
            }
        }
    }
}

/// The window's input state that lives between frames: hover, the pointers
/// down, focus.
///
/// Send keys and repeats through the window so a handler's changes are
/// resolved before its default edit. A frame snapshot alone cannot do this.
///
/// ```compile_fail
/// let _ = gui::interact::InputState::key;
/// ```
///
/// ```compile_fail
/// let _ = gui::interact::InputState::key_repeated;
/// ```
#[derive(Default)]
pub struct InputState {
    pub(crate) state: UiState,
    /// Where the mouse is, while over the window.
    pointer: Option<(f32, f32)>,
    /// Live tree that resolved hover in the presentation held by `shown`.
    resting_tree: Option<RestingHover>,
    drawing_hover: Option<HoveredDrawing>,
    /// The pointers down, each with all it holds.
    pointers: Vec<Pointer>,
    /// The taps that show for a while yet ([`look`]).
    kept: Vec<look::Kept>,
    modifiers: Modifiers,
    /// Press order matters when blur releases several keys at once.
    held_keys: smallvec::SmallVec<[Key; 8]>,
    #[cfg(test)]
    pub(crate) window_key_visits: usize,
    /// The field an input method is composing in, so its composition goes
    /// when focus leaves it.
    composing: Option<TextField>,
    /// What the screen shows, as last known ([`Self::show`]): input lands
    /// where it shows each node, and a frame compares against it.
    shown: Option<std::sync::Arc<crate::compositor::Presented>>,
    /// Its boxes by node, made once per hit table rather than searched for
    /// each node of each input ([`Shown`]).
    hit_keys: HitKeys,
    /// While one input is routed in another frame than the one on screen
    /// ([`Self::route_in`]): the frame on screen and its boxes by node,
    /// set aside for that dispatch. Hover and the cursor read the frame on
    /// screen alone; only the dispatch reads the one routed in.
    screen: Option<(Option<std::sync::Arc<crate::compositor::Presented>>, HitKeys)>,
    /// The buffer of the boxes by node the last such dispatch made, kept.
    routed_keys: HitKeys,
    /// What the input method's area last worked out of the focused field's
    /// text, kept while the screen shows the same record of it.
    ime_text: Option<ImeText>,
    /// Where an input method was last told to type ([`Self::ime_target`]).
    ime_told: Option<ImeTarget>,
    /// The number of the last thing a phone's keyboard typed that is handled,
    /// and the text it was last told it types into ([`Self::typed_into`]).
    typed: u64,
    typed_told: Option<typing::Told>,
    /// [`ImeTarget::run`].
    ime_run: u64,
    /// The scroll container the wheel's gesture under way latched to, by
    /// the compositor's rules ([`crate::compositor::WheelGesture`]); a
    /// contact's pan keeps its own ([`Pointer::latch`]).
    scroll_latch: crate::compositor::WheelGesture<Held>,
    /// That gesture's motion as the UI routed it (its recent events, its
    /// lift), handed with its latch ([`Self::hand_gesture`]).
    scroll_motion: crate::compositor::GestureMotion,
    /// The trackpad gesture an edge drag follows ([`Self::wheel_drag_step`]).
    wheel_drag: Option<WheelDrag>,
    /// When a drag selecting in a text field held past its edge last
    /// scrolled it ([`Self::autoscroll`]).
    autoscrolled: Option<std::time::Duration>,
    /// The press the selection of an area started from ([`area`]).
    area_press: Option<area::AreaPress>,
    /// The wakeup it queued for its next step, cancelled when it stops.
    autoscroll_timer: Option<crate::clock::TimerId>,
    /// The scroll handles the last main frame gave a reach (ADR-0015).
    reaching: Vec<ScrollHandle>,
    /// The frame's scroll containers by key: what a compositor delta finds
    /// its container in ([`Self::take_scroll`]).
    scrollers: ScrollIndex,
    /// The containers the last compositor deltas moved, kept as room.
    scrolled: Vec<usize>,
    /// The containers the reader scrolled through the UI since the last
    /// commit, moved or held against an edge ([`Self::take_reader_scrolled`]).
    reader_scrolled: Vec<NodeId>,
    /// What placing text fields last said of their scroll, swapped with
    /// the layout's own list each settle ([`LayoutTree::swap_fields`]).
    fields: Vec<crate::layout::FieldSettled>,
    /// The focus and whether it showed when the nodes' [`Interaction`]s
    /// were last written: focus moved since when it differs.
    shown_focus: Option<(Option<FocusId>, bool)>,
    /// What was last brought into view for having the focus.
    in_view: in_view::InView,
    /// How many ids the layout had freed when what gone nodes held was
    /// last let go of ([`LayoutTree::freed`]).
    freed_seen: u64,
    /// The nodes hit testing wrote hovered, pressed, lit by a finger, and
    /// focused or with focus within: a change writes the nodes that left the
    /// chain and those that came to it, not the frame.
    hover_marks: Marked,
    press_marks: Marked,
    touch_marks: Marked,
    focus_marks: Marked,
    /// Room for a chain of nodes, kept so a pointer move allocates nothing.
    chain: Vec<usize>,
    lit: Vec<usize>,
    was: Vec<usize>,
    /// The hover handlers a change tells, gathered after the change is
    /// written ([`Self::commit_hover`]); kept so a move allocates nothing.
    told: Vec<(HoverHandler, crate::events::HoverEvent)>,
    /// The layers of the frame input goes to (ADR-0024).
    layers: Stack,
    /// The open focus scopes.
    focus: FocusManager,
    /// The mouse's run of clicks so far ([`ClickEvent::count`]).
    click_run: Option<crate::gesture::ClickRun>,
    /// How soon a press follows the last to go on with that run, once the
    /// platform has said ([`crate::gesture::MULTI_CLICK`] until then).
    double_click_time: Option<std::time::Duration>,
    /// The last tap: when it lifted, where, and its count in a run of taps.
    tapped: Option<(std::time::Duration, (f32, f32), u32)>,
    /// What a finger scrolled, gliding on since it lifted.
    glide: Option<glide::Glide>,
    /// The menu put away while what its text is in scrolls, and when that
    /// last moved: it comes back once that rests
    /// ([`Self::settle_text_menu`]).
    away: Option<(crate::text_menu::TextMenu, std::time::Duration)>,
}

/// How long what a text is in has not scrolled for its menu to come back:
/// longer than from one step of a fling to the next.
const MENU_RESTS: std::time::Duration = std::time::Duration::from_millis(150);

/// Nodes of a frame a flag was written on, by index, and the frame they
/// index: the [`Frame::epoch`] it had then.
#[derive(Default)]
struct Marked {
    epoch: Option<u64>,
    nodes: Vec<usize>,
}

#[derive(Clone, Copy, PartialEq)]
struct RestingHover {
    epoch: u64,
    revision: usize,
    pointer: Option<(f32, f32)>,
}

impl Marked {
    /// The nodes marked, as indices of `frame`, into `into`: those kept
    /// when `frame` has not been rebuilt since they were marked, else the
    /// nodes `rest` picks (one walk of the frame, as its rebuild was).
    fn take(&self, frame: &Frame, into: &mut Vec<usize>, rest: impl Fn(usize) -> bool) {
        into.clear();
        if self.epoch == Some(frame.epoch()) {
            into.extend_from_slice(&self.nodes);
        } else if self.epoch.is_some() {
            into.extend(frame.entries().map(|(i, _)| i).filter(|&i| rest(i)));
        }
    }

    /// Mark `nodes` of `frame`.
    fn mark(&mut self, frame: &Frame, nodes: &[usize]) {
        self.epoch = Some(frame.epoch());
        self.nodes.clear();
        self.nodes.extend_from_slice(nodes);
    }
}

/// Call `f(i, on)` for each node in one of `was` and `now` alone: on when
/// it is in `now`. Both are chains of ancestors, a few nodes each.
fn each_change(was: &[usize], now: &[usize], mut f: impl FnMut(usize, bool)) {
    for &i in was {
        if !now.contains(&i) {
            f(i, false);
        }
    }
    for &i in now {
        if !was.contains(&i) {
            f(i, true);
        }
    }
}

/// [`each_change`] for `was` and `now` sorted, without repeats: one walk
/// of both, however many nodes (every pointer's chain, pressed).
fn each_change_sorted(was: &[usize], now: &[usize], mut f: impl FnMut(usize, bool)) {
    let (mut a, mut b) = (was.iter().peekable(), now.iter().peekable());
    loop {
        match (a.peek().copied(), b.peek().copied()) {
            (Some(&x), Some(&y)) if x == y => {
                a.next();
                b.next();
            }
            (Some(&x), Some(&y)) if x < y => {
                f(x, false);
                a.next();
            }
            (Some(_), Some(&y)) | (None, Some(&y)) => {
                f(y, true);
                b.next();
            }
            (Some(&x), None) => {
                f(x, false);
                a.next();
            }
            (None, None) => break,
        }
    }
}

/// Writes a flag of the nodes `now`, and of those that had it and are not
/// among them: `set` on each that changed, the `paths` the next frame is
/// built with, and the `marks` to know them by the next time.
fn write_change(
    frame: &Frame,
    now: &mut Vec<usize>,
    was: &mut Vec<usize>,
    marks: &mut Marked,
    paths: &mut Set<NodeId>,
    mut set: impl FnMut(&NodeFlags, bool),
) {
    // Sorted, once each: the nodes marked before are too (kept so, or
    // taken in frame order), so the change is one walk of both.
    now.sort_unstable();
    now.dedup();
    marks.take(frame, was, |i| frame.node(i).is_some_and(|n| paths.contains(&n.id)));
    each_change_sorted(was, now, |i, on| {
        if let Some(b) = frame.behaviour(i)
            && let Some(it) = &b.interaction
        {
            set(it, on && !b.disabled);
        }
    });
    InputState::set_paths(frame, now, paths);
    marks.mark(frame, now);
}

/// Where an input method types, in window coordinates, and the input it
/// belongs to: the text being composed, or the caret and what is selected on
/// its line, with about three characters either side so the candidate
/// window need not move as the composition grows (Parley's `PlainEditor`).
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct ImeTarget {
    /// Focus identity of the text field receiving composition events.
    pub field: FocusId,
    /// Composition or caret bounds in window coordinates for positioning the candidate window.
    pub area: Bounds,
    /// Whether it takes composed text. A password takes only keys: it gets
    /// no input method, but a phone's keyboard comes up for it all the same.
    pub composes: bool,
    /// Counts the compositions the app ended itself ([`InputState::finish_composition`]):
    /// the input method starts afresh when it is another.
    pub(crate) run: u64,
}

/// Identity to revalidate after a click or focus callback changes the frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct ClickNode {
    slot: crate::layout::Slot,
    id: NodeId,
}

impl ClickNode {
    fn at(frame: &Frame, index: usize) -> Option<Self> {
        Some(Self {
            slot: frame.address(index)?,
            id: frame.node(index)?.id,
        })
    }

    fn find(self, frame: &Frame) -> Option<usize> {
        let index = frame.at_address(self.slot)?;
        (frame.node(index)?.id == self.id).then_some(index)
    }
}

/// Next step of a label activation after the pipeline refreshes the frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum LabelAction {
    Pressed(ClickNode),
    Clicked(ClickNode),
    Focused(ClickNode, bool),
}

/// What an input did.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Outcome {
    /// The frame must be rebuilt (hover, press, focus or scroll changed, or a handler ran).
    pub redraw: bool,
    /// A line for the debug log naming what handled it.
    pub handled_by: Option<String>,
    /// Original label whose default action follows this dispatch.
    pub(crate) label_click: Option<LabelAction>,
}

impl Outcome {
    fn redraw() -> Self {
        Self {
            redraw: true,
            handled_by: None,
            label_click: None,
        }
    }

    fn by(what: String) -> Self {
        Self {
            redraw: true,
            handled_by: Some(what),
            label_click: None,
        }
    }

    pub(crate) fn merge(self, other: Self) -> Self {
        Self {
            redraw: self.redraw || other.redraw,
            handled_by: self.handled_by.or(other.handled_by),
            label_click: self.label_click.or(other.label_click),
        }
    }
}

fn label(frame: &Frame, i: usize) -> String {
    frame
        .node(i)
        .map(|n| format!("{} {}", frame.path_of(i), crate::inspect::describe(n)))
        .unwrap_or_default()
}

/// What [`InputState::scroll_to_show`] scrolls for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ScrollFor {
    /// A screen reader's ask: a virtual list moves to the whole row it is in.
    Reader,
    /// The end of a selection that moves.
    Selection,
    /// What has the focus: only what the user can scroll moves, and not where
    /// it covers all that shows.
    Focus,
}

mod area;
mod carry;
mod glide;
mod handle;
mod in_view;
mod look;
mod loupe;
pub(crate) mod shown;
mod touch;
mod typing;
pub use loupe::Loupe;
use shown::{HitKeys, Shown, ShownField, laid_bounds, laid_content_box, laid_scroll, painted, shown_node};
pub(crate) use shown::{laid_local_point, laid_painted_rect};
pub use typing::TypedInto;

/// The part of the input method's area a field's shown text alone decides
/// ([`InputState::ime_target`]), kept by the record it was worked out of.
/// A record is shared, unchanged, by every frame that shows the field the
/// same, and a new one is made when its text, caret, selection,
/// composition, box or type changes: so the same record (held weakly, its
/// address never another's) means the same answer, and a 20k-line field
/// that shows unchanged is laid out once, not on every wake. The text
/// settings ([`crate::text::settings::TextSettings`], reloaded as the window regains
/// focus) are not part of the key: they decide only how glyphs rasterize
/// (antialiasing, subpixel order, gamma, stem darkening, read by the
/// renderer alone), never where text or its caret lies.
struct ImeText {
    record: std::sync::Weak<crate::compositor::ShownText>,
    focus: FocusId,
    /// Where its text sits from its box's corner, unscrolled.
    rel: (f32, f32),
    /// Its caret with the composition, or the selection on the caret's
    /// line, in its text.
    caret: Bounds,
}

/// Lays out `field`'s text as it showed and works out [`ImeText::rel`]
/// and [`ImeText::caret`].
fn ime_text_of(text: &mut TextSystem, field: &ShownField) -> ((f32, f32), Bounds) {
    let (content, area) = (&field.content, field.area);
    let it = input_text(
        text,
        content,
        &field.text,
        area,
        field.multiline,
        field.focused,
        (0.0, 0.0),
    );
    let caret = text.caret(content, &it.t, it.width, field.caret);
    let (from, to, composing) = match field.preedit {
        Some((a, b)) => (a, b, true),
        None => (field.selection.0, field.selection.1, false),
    };
    let mut bounds = Bounds {
        x: caret.x,
        y: caret.y,
        width: 0.0,
        height: caret.height,
    };
    for b in text.selection(&**content, &it.t, it.width, from, to) {
        // All of a composition; of a selection, its part on the caret's line.
        if composing || (b.y - caret.y).abs() < 0.5 {
            bounds = union(bounds, b);
        }
    }
    ((it.origin.0 - area.x, it.origin.1 - area.y), bounds)
}

#[cfg(test)]
crate::engine::engine_local! {
    /// Frame nodes the input side's indexes looked at on this thread
    /// ([`ScrollIndex`], the layer stack's refresh).
    [Fork] static SCROLL_INDEX_VISITS: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

/// Frame nodes the input side's indexes looked at on this thread so far.
#[cfg(test)]
pub(crate) fn index_visits() -> u64 {
    SCROLL_INDEX_VISITS.with(std::cell::Cell::get)
}

/// One frame node looked at by an index the input side keeps of a frame
/// ([`ScrollIndex`], [`crate::layer::Stack`]): counted in tests, so a
/// cost test sees every walk on its path.
pub(crate) fn visited() {
    #[cfg(test)]
    SCROLL_INDEX_VISITS.with(|n| n.set(n.get().saturating_add(1)));
}

/// A frame's scroll containers (those with an offset: containers and
/// text fields) by node key, sorted: a compositor delta finds its
/// container by a binary search. Kept up to date from what the frame says
/// changed since it last read it. A rebuild reads the published scroller
/// projection. Taking in a delta costs no frame walk.
#[derive(Default)]
struct ScrollIndex {
    read: crate::layout::ReadAt,
    by_key: Vec<(crate::compositor::NodeKey, usize)>,
}

impl ScrollIndex {
    /// Bring it up to `frame`.
    fn refresh(&mut self, frame: &Frame) {
        use crate::compositor::NodeKey;
        use crate::layout::SlotChange;
        match frame.slot_changes.since(&mut self.read) {
            crate::layout::Since::Logged(log) => {
                for c in log {
                    visited();
                    if let SlotChange::Removed { id, .. } = *c {
                        let entry = (NodeKey::of(id), c.slot().index());
                        if let Ok(at) = self.by_key.binary_search(&entry) {
                            self.by_key.remove(at);
                        }
                        continue;
                    }
                    let Some(i) = frame.at_address(c.slot()) else { continue };
                    let Some(n) = frame.node(i) else { continue };
                    let entry = (NodeKey::of(n.id), i);
                    match (self.by_key.binary_search(&entry), laid_scroll(n).is_some()) {
                        (Err(at), true) => self.by_key.insert(at, entry),
                        (Ok(at), false) => {
                            self.by_key.remove(at);
                        }
                        _ => {}
                    }
                }
            }
            crate::layout::Since::Rebuilt | crate::layout::Since::FellBehind => {
                self.by_key.clear();
                for (i, n) in frame.published_scrollers() {
                    visited();
                    self.by_key.push((NodeKey::of(n.id), i));
                }
                self.by_key.sort_unstable();
            }
        }
    }

    /// The container of `frame` keyed `key` made by `owner`: the one a
    /// delta naming both scrolled, by identity (one another instance
    /// replaced at its path while the delta was on its way is another).
    fn find(
        &self,
        frame: &Frame,
        key: crate::compositor::NodeKey,
        owner: Option<crate::reactive::OwnerId>,
    ) -> Option<usize> {
        let from = self.by_key.partition_point(|e| e.0 < key);
        self.by_key
            .get(from..)
            .unwrap_or_default()
            .iter()
            .take_while(|e| e.0 == key)
            .map(|e| e.1)
            .find(|&i| {
                visited();
                owner_of(frame, i) == owner
            })
    }
}

/// Who holds a scroll container's offset, each by one rule: code, through
/// its [`ScrollHandle`]; a text field, through its view
/// ([`TextField::scroll_generation`]); or else the window's interaction
/// state, by the container's identity. Each keeps a generation the UI's
/// own writes bump and the compositor's scroll taken in does not.
enum Holder<'f> {
    Handle(&'f ScrollHandle),
    Field(TextField),
    State(NodeId),
}

impl<'f> Holder<'f> {
    /// Who holds the offset of `frame`'s node `i` (a scroll container or a
    /// text field).
    fn of(frame: &'f Frame, i: usize) -> Option<Self> {
        let b = frame.behaviour(i);
        // A text input takes no scroll handle ([`crate::Div::track_scroll`]):
        // its field's view is the one owner of its offset.
        if let Some(f) = b.and_then(|b| b.field) {
            return Some(Self::Field(f));
        }
        if let Some(h) = b.and_then(|b| b.scroll.as_ref()) {
            return Some(Self::Handle(h));
        }
        frame.node(i).map(|n| Self::State(n.id))
    }

    /// Its offset as of now, `laid` where it took in nothing since.
    fn now(&self, state: &UiState, laid: crate::layout::Scroll) -> motion::Exact {
        match self {
            Self::Handle(h) => h.now().unwrap_or(laid.pos),
            Self::Field(f) => f.pos(),
            Self::State(id) => state.scroll.get(id).copied().unwrap_or(laid.pos),
        }
    }

    /// How many times the UI jumped it, as of now (not as last laid out):
    /// what the compositor's fling is compared with as it is taken in.
    fn generation(&self, state: &UiState) -> u64 {
        match self {
            Self::Handle(h) => h.generation(),
            Self::Field(f) => f.scroll_generation(),
            Self::State(id) => state.scroll_generation.get(id).copied().unwrap_or_default(),
        }
    }

    /// Move it by `delta`: the compositor's scroll taken in, or the UI's
    /// own wheel (`wheel`, counted as one step on a handle, its overlay
    /// scrollbar shown against an edge too). Added to where the UI holds it
    /// now, what it took in or wrote since `laid` (its last layout)
    /// included, clamped to that layout's range (ADR-0032, I2 and I5): a
    /// displacement, never a jump, so no generation starts and what the
    /// compositor moves by itself goes on. Whether it moved. Exactly
    /// ([`crate::compositor::motion`]): what is added is what it moves,
    /// up to the range's end.
    fn add(
        &self,
        state: &mut UiState,
        laid: crate::layout::Scroll,
        delta: motion::Exact,
        wheel: bool,
        site: crate::profile::site::Site,
    ) -> bool {
        let clamp = |pos: motion::Exact| {
            let range = if wheel {
                // The holder may have taken a jump since the frame was published.
                crate::layout::Scroll { pos, ..laid }.user_range()
            } else {
                laid.program_range()
            };
            range.clamp(motion::add2(pos, delta))
        };
        match self {
            Self::Handle(h) if wheel => h.wheel(laid.user_range().admitted(delta)),
            Self::Handle(h) => h.add(delta),
            Self::Field(f) => {
                let (was, next) = (f.pos(), clamp(f.pos()));
                if was == next {
                    return false;
                }
                let _scroll = crate::scroll::offset_changed(site);
                f.synced(next);
                true
            }
            Self::State(id) => {
                let id = *id;
                let was = state.scroll.get(&id).copied().unwrap_or(laid.pos);
                let next = clamp(was);
                if next == was {
                    return false;
                }
                let _scroll = crate::scroll::offset_changed(site);
                state.set_scroll(id, next);
                #[cfg(test)]
                crate::scroll::counted_offset_write();
                true
            }
        }
    }
}

/// Whether `path` is the node at `down` or above it: its segments begin
/// `down`'s. While the node at `down` is `gone`, only those above it are:
/// one made again with its key is another.
fn covers(id: NodeId, down: &[NodeId], gone: bool) -> bool {
    // `down` is the node and those above it, innermost first.
    let above = if gone { down.get(1..).unwrap_or_default() } else { down };
    above.contains(&id)
}

/// What a press that went down on node `from` and came up on node `h`
/// clicks, as Chrome's click target: the nearest common ancestor of the
/// two that has a click handler, if the press reaches it, no node from
/// `from` up to that ancestor being disabled or unavailable. Found up the
/// two chains, whatever the size of the tree.
fn click_target(
    frame: &Frame,
    from: usize,
    h: usize,
    forwards: impl Fn(usize, &Behaviour) -> bool,
) -> Option<(usize, bool)> {
    frame.node(from)?;
    let common = frame.ancestors(h).find(|&i| frame.is_below(from, i))?;
    if !Reach::Activation.reaches(frame, from, common) {
        return None;
    }
    for i in frame.ancestors(common) {
        let b = frame.behaviour(i)?;
        if !Reach::Activation.passes(b) {
            break;
        }
        if b.handlers.label_for.is_some() {
            if forwards(i, b) {
                return Some((i, true));
            }
        } else if b.handlers.click.is_some() {
            return Some((i, false));
        }
    }
    None
}

/// Whether this node has a click action of its own, including its label default.
pub(crate) fn has_click_action(frame: &Frame, i: usize, b: &Behaviour, floor: usize) -> bool {
    b.takes_clicks()
        && (b.handlers.click.is_some()
            || b.handlers
                .label_for
                .and_then(|name| frame.ref_index(name))
                .is_some_and(|control| control != i && label_control_is_live(frame, control, floor)))
}

fn label_control_is_live(frame: &Frame, i: usize, floor: usize) -> bool {
    frame.node(i).is_some_and(|node| frame.layer_number(node) >= floor) && frame.shown(i) && !disabled(frame, i)
}

/// The topmost node under `(x, y)` that takes the pointer in `frame`
/// before any frame of it was presented: by the one hit rule
/// (`crate::clip::hit_in`) on the frame as paint makes it, no layer
/// drawn (`painted`); nothing below the top modal layer does (ADR-0024).
#[must_use]
pub fn hit(frame: &Frame, x: f32, y: f32) -> Option<usize> {
    let laid = painted(frame);
    shown_node(frame, &laid, (x, y), Stack::of(frame).floor_layer, false)
}

/// The node of `frame` under `(x, y)` on screen while `presented` shows:
/// the devtools' pick, by the rule a click lands by (`crate::clip::hit_in`
/// on what was presented, its node found in `frame` by path and instance).
/// Without a frame presented, the frame as paint makes it ([`hit`]).
#[must_use]
pub fn hit_presented(frame: &Frame, presented: Option<&crate::compositor::Presented>, x: f32, y: f32) -> Option<usize> {
    match presented {
        Some(p) => shown_node(frame, p, (x, y), Stack::of(frame).floor_layer, false),
        None => hit(frame, x, y),
    }
}

/// Resolve the node shown by the compositor and verify its component instance.
fn node_of(frame: &Frame, target: crate::compositor::HitTarget) -> Option<usize> {
    let id = NodeId::from_published(target.key.get())?;
    let i = match target.slot {
        Some(slot) => frame
            .at_address(slot)
            .filter(|&i| frame.node(i).is_some_and(|node| node.id == id))?,
        None => frame.index_of(id)?,
    };
    (owner_of(frame, i) == target.owner).then_some(i)
}

#[cfg(test)]
impl InputState {
    /// An input state that took `frame` in as `shown` presents it, as the
    /// window's input does before it routes a point.
    pub(crate) fn showing(frame: &Frame, shown: std::sync::Arc<crate::compositor::Presented>) -> Self {
        let mut s = Self::default();
        s.show(Some(shown));
        s.take_in(frame);
        s
    }

    /// The node input at `(x, y)` lands on ([`Self::locate`]).
    pub(crate) fn hit_shown(&self, frame: &Frame, x: f32, y: f32) -> Option<usize> {
        self.locate(frame, x, y).0
    }
}

impl InputState {
    /// Borrow the current input state used by the layout tree.
    #[must_use]
    pub fn state(&self) -> &UiState {
        &self.state
    }

    /// The layers open, bottom first: the node of each in `frame`.
    pub(crate) fn layer_nodes(&self) -> impl Iterator<Item = usize> + '_ {
        self.layers.entries.iter().map(|e| e.node)
    }

    /// The screen shows `presented` now (`None`: the frame as laid out,
    /// the devtools'): input that comes next lands where it shows each
    /// node, and each frame after is compared against it, so a press, the
    /// frames after and the moves after all see a node at one place.
    pub fn show(&mut self, presented: Option<std::sync::Arc<crate::compositor::Presented>>) {
        self.resting_tree = None;
        let same = match (&self.shown, &presented) {
            (Some(a), Some(b)) => std::sync::Arc::ptr_eq(a, b),
            (None, None) => true,
            _ => false,
        };
        if !same && let Some(p) = &presented {
            self.hit_keys.fill(&p.hits);
        }
        self.shown = presented;
    }

    /// Route the input dispatched next in `routed`, the frame it came under
    /// (ADR-0015), until [`Self::routed`]: one frame per question. The
    /// frame on screen ([`Self::show`]) is set aside meanwhile and is what
    /// hover and the cursor read after, so an input routed in an older
    /// frame never rolls them back to it (a key, a modifier, a press where
    /// the pointer rests).
    pub(crate) fn route_in(&mut self, routed: std::sync::Arc<crate::compositor::Presented>) {
        debug_assert!(self.screen.is_none(), "one dispatch at a time");
        if self.shown.as_ref().is_some_and(|s| std::sync::Arc::ptr_eq(s, &routed)) {
            return;
        }
        let keys = std::mem::replace(&mut self.hit_keys, std::mem::take(&mut self.routed_keys));
        self.screen = Some((self.shown.take(), keys));
        self.show(Some(routed));
    }

    /// The dispatch [`Self::route_in`] began is over. A move or a leave
    /// (`hovers`) worked hover out where it put the pointer, in the frame
    /// it was routed in: that frame is what hover was last worked out in,
    /// until the frame on screen is checked against it. Anything else
    /// leaves the frame on screen as it was.
    pub(crate) fn routed(&mut self, hovers: bool) {
        let Some((shown, keys)) = self.screen.take() else {
            return;
        };
        if hovers {
            self.routed_keys = keys;
        } else {
            self.routed_keys = std::mem::replace(&mut self.hit_keys, keys);
            self.shown = shown;
        }
    }

    /// Read `frame` before input goes to it: its layers, when it changed.
    /// Where the screen shows each of its nodes is the frame shown's
    /// ([`Self::show`], [`Shown`]).
    fn take_in(&mut self, frame: &Frame) {
        self.layers.refresh(frame);
    }

    /// What the screen showed, for `frame`'s nodes ([`Shown`]): the frame
    /// input is routed in during a dispatch, the frame on screen
    /// otherwise; with none shown to this state (the devtools' frame as
    /// laid out; a pipeline always shows one), the frame laid out. The
    /// only way input reads geometry.
    fn shown<'s>(&'s self, frame: &'s Frame) -> Shown<'s> {
        Shown::new(frame, self.shown.as_deref(), &self.hit_keys)
    }

    /// The node under `(x, y)` on screen and the point where it lies in
    /// it, above the top modal layer of the frame last taken in.
    fn locate(&self, frame: &Frame, x: f32, y: f32) -> (Option<usize>, f32, f32) {
        let shown = self.shown(frame);
        match shown.hit(self.layers.floor_layer, false, (x, y)) {
            Some(i) => {
                let (lx, ly) = shown.to_node(i, (x, y));
                (Some(i), lx, ly)
            }
            None => (None, x, y),
        }
    }

    /// Where the node shown at `at` was, when a press there found nothing
    /// (`h`, [`Self::locate`]) because that node is gone ([`Shown::gone`]).
    fn gone_at(&self, frame: &Frame, h: Option<usize>, at: (f32, f32)) -> Option<shown::Gone> {
        h.is_none().then(|| self.shown(frame).gone(at)).flatten()
    }

    /// The scroll container the screen showed at `at`, where what it showed
    /// there is gone ([`Shown::scroller`]).
    fn scroller_at(&self, frame: &Frame, at: (f32, f32)) -> Option<usize> {
        self.shown(frame).scroller(self.layers.floor_layer, at)
    }

    /// The frame shown, when input is routed through one.
    #[must_use]
    pub(crate) fn presented(&self) -> Option<&crate::compositor::Presented> {
        self.shown.as_deref()
    }

    /// A press at a held edge cancels the scroll before refreshing the live
    /// tree, so the target cannot retire the row visible at the press.
    pub(crate) fn cancel_held_scroll(&mut self, frame: &Frame, input: &crate::window::Input) -> Option<Outcome> {
        use crate::window::Input;
        let (point, pointer) = match input {
            Input::MouseDown { x, y } => ((*x, *y), Some(PointerId::Mouse)),
            Input::ButtonDown { x, y, .. } => ((*x, *y), None),
            Input::Touch(ev) if ev.phase == TouchPhase::Started => ((ev.x, ev.y), Some(PointerId::Contact(ev.id))),
            _ => return None,
        };
        let shown = Shown::new(frame, self.shown.as_deref(), &self.hit_keys);
        let (i, drawn, generation) = shown.held_scroll_stop(point, &mut self.scrollers)?;
        let Holder::Handle(handle) = Holder::of(frame, i)? else {
            return None;
        };
        if !handle.stop_at_drawn(drawn, generation) {
            return None;
        }
        acts_by(Modality::Pointer);
        if !matches!(input, Input::Touch(_)) {
            self.pointer_at(point.0, point.1);
        }
        let out = pointer.map_or_else(Outcome::default, |id| self.let_go(frame, |p| p.id == id));
        Some(out.merge(Outcome::redraw()))
    }

    /// How far each container moving may scroll before the commit after
    /// this frame's shows (a main frame brought it, ADR-0015): what a
    /// virtual list builds beyond its viewport. A reach holds for one
    /// frame: a container no longer moving has none. Whether any was set.
    pub fn reach(&mut self, frame: &Frame, reach: &[crate::compositor::ScrollDelta]) -> bool {
        for h in self.reaching.drain(..) {
            h.set_reach((0.0, 0.0));
        }
        if reach.is_empty() {
            return false;
        }
        self.scrollers.refresh(frame);
        for d in reach {
            if let Some(i) = self.scrollers.find(frame, d.key, d.owner)
                && let Some(Holder::Handle(h)) = Holder::of(frame, i)
                && d.reach != (0.0, 0.0)
            {
                h.set_reach(d.reach);
                self.reaching.push(*h);
            }
        }
        !self.reaching.is_empty()
    }

    /// Take in what the compositor moved (ADR-0032, I2: before an input is
    /// handled, and before a frame is built): each container's offset
    /// moves by its delta, added to where the UI holds it now, once, in the
    /// order taken; nothing is refused, so a jump the UI made since stays
    /// and what the compositor moved after it lands on top. Its wheel steps
    /// are counted, each once. Whether any moved or counted.
    pub fn take_scroll(&mut self, frame: &Frame, deltas: &[crate::compositor::ScrollDelta]) -> bool {
        if deltas.is_empty() {
            return false;
        }
        // Each delta finds its container by key, not by a walk of the
        // frame: what it costs is the deltas', whatever the frame's size.
        self.scrollers.refresh(frame);
        let mut moved = false;
        let mut scrolled = std::mem::take(&mut self.scrolled);
        scrolled.clear();
        for d in deltas {
            // By identity: a container another instance replaced at its
            // path while the delta was on its way is another.
            let Some(i) = self.scrollers.find(frame, d.key, d.owner) else {
                continue;
            };
            let (Some(s), Some(holder)) = (frame.node(i).and_then(laid_scroll), Holder::of(frame, i)) else {
                continue;
            };
            // The compositor's fling, moved before a jump the UI made since,
            // is left out: the jump stops it (cc's clobbering commit). The
            // reader's own input is taken whole (ADR-0032 I4).
            let delta = if d.synthetic != (0, 0) && holder.generation(&self.state) != d.generation {
                motion::sub2(d.delta, d.synthetic)
            } else {
                d.delta
            };
            let site = frame.node(i).map_or_default(|node| node.charged.site);
            if holder.add(&mut self.state, s, delta, false, site) {
                moved = true;
                scrolled.push(i);
            }
            // Apply the input before letting its callback request a new
            // offset. Each wheel step counts even at the edge.
            if let Holder::Handle(h) = &holder
                && d.steps > 0
            {
                h.wheeled_by(d.steps);
                moved = true;
            }
        }
        if !scrolled.is_empty() {
            // What a scroll dismisses is read from the layers alone.
            self.layers.refresh(frame);
            for &i in &scrolled {
                self.dismiss_scrolled(frame, i);
            }
        }
        self.scrolled = scrolled;
        moved
    }

    /// Scroll the container at `i` by `delta` from where it was laid out,
    /// exactly ([`crate::compositor::motion`]), as the UI's own scroll does
    /// (its wheel, a drag past its edge, a node brought into view): added
    /// to where the UI holds it now ([`Holder::add`]), so what the
    /// compositor moved and the UI took in since stays, and what it moves
    /// by itself goes on.
    fn scroll_by(&mut self, frame: &Frame, i: usize, delta: motion::Exact, user: bool) {
        if let (Some(holder), Some(s)) = (Holder::of(frame, i), frame.node(i).and_then(laid_scroll)) {
            let site = frame.node(i).map_or_default(|node| node.charged.site);
            holder.add(&mut self.state, s, delta, user, site);
            if user {
                self.shows_scrollbar(frame, i);
            }
        }
    }

    /// The reader scrolled the container at `i` through the UI: the
    /// compositor, which shows its overlay scrollbar, hears of it with the
    /// next commit. What the compositor scrolls itself it knows already.
    fn shows_scrollbar(&mut self, frame: &Frame, i: usize) {
        if let Some(id) = frame.node(i).map(|n| n.id)
            && !self.reader_scrolled.contains(&id)
        {
            self.reader_scrolled.push(id);
        }
    }

    /// The containers the reader scrolled through the UI since the last
    /// call, for the commit of this frame.
    pub(crate) fn take_reader_scrolled(&mut self) -> std::vec::Drain<'_, NodeId> {
        self.reader_scrolled.drain(..)
    }

    /// The device pixels per logical pixel the next frame is drawn at.
    pub fn set_scale(&mut self, scale: f32) {
        self.state.scale = scale;
    }

    /// What the system draws over each edge of the next frame's window.
    pub(crate) fn set_safe_area(&mut self, edges: crate::Edges<f32>) {
        self.state.safe_area = edges;
    }

    /// The platform told how soon a press follows the last to be a double
    /// click.
    pub(crate) fn set_double_click_time(&mut self, time: std::time::Duration) {
        self.double_click_time = Some(time);
    }

    /// Record the modifiers held for subsequent input events.
    pub fn set_modifiers(&mut self, m: Modifiers) {
        self.modifiers = m;
    }

    pub(crate) fn modifiers(&self) -> Modifiers {
        self.modifiers
    }

    /// Refresh the focus part of the state from the focus signals, and,
    /// when focus moved or came to show or hide since, the focus flags of
    /// the [`Interaction`]s of the nodes of `tree`'s frame (the frame the
    /// next is built over; the layout tree writes those of the nodes it
    /// builds): the nodes that held focus or focus within and those that
    /// hold it now.
    pub fn sync_focus(&mut self, tree: &LayoutTree) {
        self.state.focused = focus::focused();
        self.state.focus_visible = focus::focus_visible();
        // Where the focused node lies, as the last pass found it
        // ([`LayoutTree::focus_location`]): a pass reads it before it
        // descends, so an ancestor built before the focused node (a cold
        // frame's are all built so) is told focus is within it as the live
        // one is. A pass that finds it elsewhere is followed by another
        // ([`LayoutTree::focus_settled`]).
        let frame = tree.frame();
        let found = self.state.focused.and_then(|id| tree.focus_location(id));
        let at = found.map(|(i, _, _)| i);
        let moved = !crate::layout::FocusAt::same(self.state.focus_at.as_ref(), frame, at);
        if moved {
            self.state.focus_at = at.and_then(|i| crate::layout::FocusAt::of(frame, i));
        }
        let focus_at = self.state.focus_at.clone();
        // What layout freed is let go of (ADR-0026: one id never names
        // another node, so what a gone container held is garbage).
        if tree.freed() != self.freed_seen {
            self.freed_seen = tree.freed();
            self.state.scroll.retain(|id| tree.holds_id(id));
            self.state.scroll_generation.retain(|id| tree.holds_id(id));
        }
        let now = (self.state.focused, self.state.focus_visible);
        if self.shown_focus == Some(now) && !moved {
            return;
        }
        self.shown_focus = Some(now);
        let (mut chain, mut was) = (std::mem::take(&mut self.chain), std::mem::take(&mut self.was));
        chain.clear();
        chain.extend(at.into_iter().flat_map(|at| frame.ancestors(at)));
        // Rebuilt since: every node with an `Interaction` may hold focus.
        self.focus_marks.take(frame, &mut was, |i| {
            frame.behaviour(i).is_some_and(|b| b.interaction.is_some())
        });
        let keyboard = self.state.focus_visible;
        let write = |i: usize, c: &Commit| {
            let (Some(b), Some(node)) = (frame.behaviour(i), frame.node(i)) else {
                return;
            };
            let Some(it) = &b.interaction else { return };
            let (focused, visible, within) = focus_flags(
                node.id,
                frame.layer_identity(i),
                at == Some(i),
                b.field.is_some(),
                focus_at.as_ref(),
                keyboard,
            );
            it.set_focus(focused, visible, within, c);
        };
        // One step: effects reading the flags run once all are written,
        // and the marks with them (the hover transaction, ADR-0015).
        let marks = &mut self.focus_marks;
        crate::engine::commit_here(|c| {
            for &i in &was {
                if !chain.contains(&i) {
                    write(i, c);
                }
            }
            // Whether focus shows may have changed without it moving.
            for &i in &chain {
                write(i, c);
            }
            marks.mark(frame, &chain);
            // Kept inside: an effect that panics as the batch ends finds
            // the chain and the marks as one.
            (self.chain, self.was) = (chain, was);
        });
    }

    /// The chain of nodes from `h` up, in `self.chain`.
    fn chain_from(&mut self, frame: &Frame, h: Option<usize>) {
        self.chain.clear();
        self.chain.extend(h.into_iter().flat_map(|h| frame.ancestors(h)));
    }

    /// Whether `self.chain` holds other nodes than `paths` names.
    fn chain_differs(&self, frame: &Frame, marks: &Marked, paths: &Set<NodeId>) -> bool {
        if marks.epoch == Some(frame.epoch()) {
            return marks.nodes != self.chain;
        }
        self.chain.len() != paths.len()
            || self
                .chain
                .iter()
                .any(|&i| frame.node(i).is_none_or(|n| !paths.contains(&n.id)))
    }

    /// `paths` as the nodes of `self.chain` (kept, so a change allocates
    /// nothing once it has held as many).
    fn set_paths(frame: &Frame, chain: &[usize], paths: &mut Set<NodeId>) {
        paths.clear();
        paths.extend(chain.iter().filter_map(|&i| frame.node(i).map(|n| n.id)));
    }

    /// Write the nodes pressed: those any pointer presses ([`Pointer::pressed`]
    /// and the nodes above it), as a node is `:active` while one pointer is
    /// down on it whatever the others do; and of those a finger presses, the
    /// ones it lights up ([`touch::lit`]). Each as its press shows ([`look`]).
    /// The flags of those that left them or came to them, and the paths the
    /// next frame is built with.
    fn write_pressed(&mut self, frame: &Frame) {
        self.chain.clear();
        self.lit.clear();
        let shows = |p: &&Pointer| p.pressing && matches!(p.shows, look::Shows::Since(_));
        let down = self.pointers.iter().filter(shows);
        let down = down.filter_map(|p| Some((p.pressed(frame)?, p.kind != PointerKind::Mouse)));
        let kept = self.kept.iter().filter_map(|k| Some((k.node.find(frame)?, true)));
        for (h, finger) in down.chain(kept) {
            self.chain.extend(frame.ancestors(h));
            if finger && let Some(control) = touch::lit(frame, h) {
                self.lit.push(control);
                self.lit.extend(frame.ancestors(h).take_while(|&i| i != control));
            }
        }
        // One step: the flags, the paths and the marks, effects reading
        // the flags run after all of them (the hover transaction, ADR-0015).
        crate::engine::commit_here(|c| {
            let was = &mut self.was;
            let (marks, paths) = (&mut self.press_marks, &mut self.state.active);
            write_change(frame, &mut self.chain, was, marks, paths, |it, on| {
                it.set_pressed(on, c)
            });
            let (marks, paths) = (&mut self.touch_marks, &mut self.state.touched);
            write_change(frame, &mut self.lit, was, marks, paths, |it, on| it.set_touched(on, c));
        });
    }

    /// The pointer's position, if it is over the window.
    #[must_use]
    pub fn pointer(&self) -> Option<(f32, f32)> {
        self.pointer
    }

    /// The cursor the pointer should show. While a press drags a node, the
    /// cursor of that node (or the nearest ancestor with one) shows
    /// wherever the pointer is, as a captured pointer keeps it: a splitter
    /// dragged past its handle keeps its resize cursor. Otherwise the one
    /// the frame on screen shows under the pointer (`Shown::cursor_at`),
    /// a value of that frame: a node removed since shows its cursor until
    /// a frame without it does.
    #[must_use]
    pub fn cursor(&self, frame: &Frame) -> Cursor {
        let shown = self.shown(frame);
        if let Some(i) = self
            .pointers
            .iter()
            .find(|p| p.id == PointerId::Mouse)
            .and_then(|p| p.drag.as_ref())
            .and_then(|g| g.node.find(frame))
            && let Some(c) = shown.cursor_of(i)
        {
            return c;
        }
        // Selecting text, wherever it goes.
        let selecting = |p: &Pointer| p.id == PointerId::Mouse && p.selecting.is_some();
        if self.pointers.iter().any(selecting) || self.selecting_area(PointerId::Mouse).is_some() {
            return Cursor::Text;
        }
        self.pointer.map_or(Cursor::Default, |p| shown.cursor_at(p))
    }

    /// The pointer is at `(x, y)`, from input that is routed nowhere (made
    /// under a frame no longer kept): its place is taken, nothing is done,
    /// and the next hover check works it out there ([`Self::rehover`]).
    pub(crate) fn pointer_at(&mut self, x: f32, y: f32) {
        self.resting_tree = None;
        self.pointer = Some((x, y));
        track_pointer(self.pointer);
    }

    /// Publish the latest frame for cursor and subsequent input even when
    /// the live tree and the inputs to the presented hit test stayed equal.
    pub(crate) fn rehover_presented(
        &mut self,
        frame: &Frame,
        text: &mut TextSystem,
        presented: std::sync::Arc<crate::compositor::Presented>,
    ) -> Outcome {
        let tree = RestingHover {
            epoch: frame.epoch(),
            revision: frame.focus_revision,
            pointer: self.pointer,
        };
        let reuse = self.pointers.is_empty()
            && self.resting_tree == Some(tree)
            && self.shown.as_ref().is_some_and(|p| p.same_hover_geometry(&presented));
        self.show(Some(presented));
        let out = if reuse {
            Outcome::default()
        } else {
            #[cfg(feature = "testing")]
            crate::testing::phase::mark("rehover_run");
            self.rehover(frame, text)
        };
        self.resting_tree = Some(tree);
        out
    }

    /// Re-run hover against a new frame (the pointer has not moved but the
    /// boxes under it may have), and move each drag whose node moved under
    /// its resting pointer.
    pub fn rehover(&mut self, frame: &Frame, text: &mut TextSystem) -> Outcome {
        match self.pointer {
            Some((x, y)) => self.hover_at(frame, text, x, y, false),
            None => {
                self.take_in(frame);
                self.cancel_lost(frame).merge(self.follow_drags(frame, None))
            }
        }
    }

    /// The pointer moved to `(x, y)`: the user acts by pointer now.
    pub fn pointer_moved(&mut self, frame: &Frame, text: &mut TextSystem, x: f32, y: f32) -> Outcome {
        acts_by(Modality::Pointer);
        self.hover_at(frame, text, x, y, true)
    }

    /// Hover at `(x, y)`, where the mouse `moved` to or (a rehover) rests.
    fn hover_at(&mut self, frame: &Frame, text: &mut TextSystem, x: f32, y: f32, moved: bool) -> Outcome {
        self.resting_tree = None;
        #[cfg(feature = "testing")]
        crate::testing::phase::mark("hover_at");
        self.take_in(frame);
        let mut out = self.cancel_lost(frame);
        self.pointer = Some((x, y));
        track_pointer(self.pointer);
        if let Some(p) = self.pointers.iter_mut().find(|p| p.id == PointerId::Mouse) {
            p.last = (x, y);
            p.dragged_label |= (x - p.start.0).hypot(y - p.start.1) > crate::gesture::SLOP;
        }
        let (h, ..) = self.locate(frame, x, y);
        let drawing = h.and_then(|i| self.plot_hover(frame, i, (x, y)));
        self.chain_from(frame, h);
        let boundary = self.chain_differs(frame, &self.hover_marks, &self.state.hovered);
        if boundary || drawing.is_some() || self.drawing_hover.is_some() {
            let mut was = std::mem::take(&mut self.was);
            let hovered = &self.state.hovered;
            self.hover_marks.take(frame, &mut was, |i| {
                frame.node(i).is_some_and(|n| hovered.contains(&n.id))
            });
            self.commit_hover(frame, was, drawing);
            if boundary || !self.told.is_empty() {
                out = out.merge(Outcome::redraw());
            }
            self.tell_hover();
        } else {
            self.hover_marks.mark(frame, &self.chain);
        }
        // Only a move the pointer made is a pointer move, as Chrome's
        // `pointermove`: boxes moving under a resting pointer change what
        // it hovers (above), nothing more.
        // Every handler up the chain is told, though one panics (the
        // dispatch keeps its panic for its end), as Chrome still
        // dispatches to the next.
        if moved && let Some(h) = h {
            let shown = self.shown(frame);
            for i in frame.ancestors(h) {
                if let Some(f) = frame.behaviour(i).and_then(|b| b.handlers.pointer.clone()) {
                    let window_position = (x, y);
                    let ((x, y), bounds) = shown.event(i, window_position);
                    f(&crate::events::PointerEvent {
                        x,
                        y,
                        window_position,
                        bounds,
                    });
                }
            }
        }
        if moved {
            out = out.merge(self.carry_selected(frame, text, (x, y)));
        }
        // The mouse's selection follows it (lost since: stopped above).
        let selecting = self
            .pointers
            .iter()
            .find(|p| p.id == PointerId::Mouse)
            .and_then(|p| p.selecting.as_ref())
            .and_then(|s| s.find(frame));
        // Only as it moves, as Chrome extends a selection: boxes moving under
        // a resting pointer (a field's focus frame expanding its text)
        // extend nothing.
        if moved && let Some(i) = selecting {
            let at = self.shown(frame).to_node(i, (x, y));
            self.extend_field(frame, text, i, at);
            out = out.merge(Outcome::redraw());
        }
        if moved && self.selecting_area(PointerId::Mouse).is_some() {
            self.extend_area(frame, text, (x, y));
            out = out.merge(Outcome::redraw());
        }
        out.merge(self.follow_drags(frame, moved.then_some(PointerId::Mouse)))
    }

    /// The hit has already won the shown frame's occlusion and clip tests.
    fn plot_hover(&self, frame: &Frame, i: usize, pointer: (f32, f32)) -> Option<HoveredDrawing> {
        let shown = self.shown(frame);
        let (entry, scale) = shown.drawing(i)?;
        let (picture, area) = (&entry.picture, entry.area);
        let handler = frame.behaviour(i)?.handlers.hover.as_ref()?;
        let node = ClickNode::at(frame, i)?;
        let owner = owner_of(frame, i);
        let at = shown.local(i, pointer)?;
        let at = (at.0 + entry.origin.0, at.1 + entry.origin.1);
        // The reach is window pixels, as the pointer is: its preimage in the
        // plot's space is an ellipse (a circle under a uniform scale or turn,
        // squashed under a non-uniform one). The plot walks the dots within
        // its widest extent and keeps the nearest by window distance.
        let (plot, radius) = crate::chunk::plot::PlotPicture::interactive(picture)?;
        let reach = plot_reach(&shown, i, pointer, radius)?;
        #[cfg(test)]
        let mut queries = self.drawing_hover.as_ref().map_or(0, |d| d.queries);
        let local = if let Some(last) = &self.drawing_hover
            && last.node.id == node.id
            && last.owner == owner
            && last.event.picture.same_picture(picture)
            && last.reach == reach.key()
            && (last.event.at, last.event.area, last.event.scale) == (at, area, scale)
        {
            last.local
        } else {
            #[cfg(test)]
            {
                queries = queries.saturating_add(1);
            }
            plot.hit(at.0, at.1, area, scale, reach)
        };
        let result = local.and_then(|mut h| {
            h.at = shown.local_to_screen(i, (h.at.0 - entry.origin.0, h.at.1 - entry.origin.1))?;
            Some(h)
        });
        Some(HoveredDrawing {
            node,
            owner,
            local,
            result,
            reach: reach.key(),
            handler: handler.clone(),
            #[cfg(test)]
            queries,
            event: crate::events::DrawingHoverEvent {
                at,
                area,
                scale,
                picture: picture.clone(),
            },
        })
    }

    /// Move each pointer's drag to where the pointer is in the dragged
    /// node's own space as this frame has it, when that changed since its
    /// drag last saw it (the node moved, scrolled, scaled or turned under a
    /// resting pointer), or when the pointer itself `moved`. Its box and
    /// the point are read off this frame, every time.
    fn follow_drags(&mut self, frame: &Frame, moved: Option<PointerId>) -> Outcome {
        let mut out = Outcome::default();
        for k in 0..self.pointers.len() {
            let Some(p) = self.pointers.get_mut(k) else { break };
            let (id, kind, on_control, at) = (p.id, p.kind, p.on_control, p.last);
            // Lost since (gone or disabled): cancelled before this.
            let shown = Shown::new(frame, self.shown.as_deref(), &self.hit_keys);
            let Some((i, f, bounds)) = p.drag.as_mut().and_then(|g| {
                let i = g.live(frame, &shown, drag_of)?;
                Some((i, std::rc::Rc::clone(&g.handler), g.shown_box))
            }) else {
                continue;
            };
            // Under a scale of 0 it lies nowhere in the node: no frame
            // moves it until it shows again.
            let local = shown.local(i, at);
            let Some(p) = self.pointers.get_mut(k) else { break };
            let seen = std::mem::replace(&mut p.seen, local);
            if moved == Some(id) || (local.is_some() && seen != local) {
                let (x, y) = self.shown(frame).to_node(i, at);
                let ev = DragEvent {
                    x,
                    y,
                    window_position: at,
                    bounds,
                    phase: DragPhase::Move,
                    pointer: id,
                    kind,
                    on_control,
                    count: self.clicks_of(id),
                };
                if claiming(|| f(&ev))
                    && let Some(p) = self.pointers.get_mut(k)
                {
                    p.claimed = true;
                }
                out = out.merge(Outcome::redraw());
            }
        }
        out
    }

    /// Clear the pointer position and deliver hover changes when the pointer leaves the window.
    pub fn pointer_left(&mut self, frame: &Frame) -> Outcome {
        self.resting_tree = None;
        self.pointer = None;
        track_pointer(None);
        if self.state.hovered.is_empty() {
            return Outcome::default();
        }
        let mut was = std::mem::take(&mut self.was);
        let hovered = &self.state.hovered;
        self.hover_marks.take(frame, &mut was, |i| {
            frame.node(i).is_some_and(|n| hovered.contains(&n.id))
        });
        self.chain.clear();
        self.commit_hover(frame, was, None);
        self.tell_hover();
        Outcome::redraw()
    }

    /// Hover moves from the nodes `was` to [`Self::chain`]: everything it
    /// keeps is written here, as one step, before any handler runs — the
    /// nodes' hovered flags, the hovered paths, the marks the next change
    /// is found by — and the handlers that change tells are gathered
    /// ([`Self::told`]) for [`Self::tell_hover`] to run after. The one
    /// rule of hover (ADR-0015): no user code runs between steps that must
    /// agree, so a handler that panics leaves hover whole, as it was
    /// written, and the next check (the key it is worked out by,
    /// `app::Pipeline::checked`, is written by its caller before this too)
    /// starts from it.
    fn commit_hover(&mut self, frame: &Frame, was: Vec<usize>, drawing: Option<HoveredDrawing>) {
        let mut told = std::mem::take(&mut self.told);
        told.clear();
        // A flag is a signal: writing it runs the effects reading it. In
        // one batch, they run once every write below is done, so none sees
        // part of the chain, and one that panics finds hover whole.
        crate::engine::commit_here(|c| {
            each_change(&was, &self.chain, |i, on| {
                let Some(b) = frame.behaviour(i) else { return };
                if let Some(it) = &b.interaction {
                    it.set_hovered(on && !b.disabled, c);
                }
                if let Some(f) = &b.handlers.hover {
                    told.push((std::rc::Rc::clone(f), crate::events::HoverEvent::Boundary(on)));
                }
            });
            let same = self
                .drawing_hover
                .as_ref()
                .zip(drawing.as_ref())
                .is_some_and(|(a, b)| a.node.id == b.node.id && a.owner == b.owner);
            let old = self.drawing_hover.as_ref().and_then(|d| d.result);
            if !same
                && old.is_some()
                && let Some(d) = &self.drawing_hover
                && d.node.find(frame).is_some_and(|i| owner_of(frame, i) == d.owner)
            {
                told.push((d.handler.clone(), crate::events::HoverEvent::Plot(None)));
            }
            if let Some(d) = &drawing
                && d.result != if same { old } else { None }
            {
                told.push((d.handler.clone(), crate::events::HoverEvent::Plot(d.result)));
            }
            self.drawing_hover = drawing;
            Self::set_paths(frame, &self.chain, &mut self.state.hovered);
            self.hover_marks.mark(frame, &self.chain);
            self.was = was;
            self.told = told;
        });
    }

    /// Run the hover handlers [`Self::commit_hover`] gathered, in order: the
    /// state they may read is written already. Every one is told, though
    /// one panics: inside the dispatch ([`crate::engine::dispatch`]) a
    /// handler's panic is kept for its end, as Chrome reports a listener's
    /// exception and still dispatches to the next element.
    fn tell_hover(&mut self) {
        let told = std::mem::take(&mut self.told);
        for (f, on) in &told {
            f(*on);
        }
        self.told = told;
    }

    /// Whether `i` is `ancestor` or below it.
    fn within(frame: &Frame, i: usize, ancestor: usize) -> bool {
        frame.ancestors(i).any(|a| a == ancestor)
    }

    /// Ask every layer that takes input and that a press at `h` is outside
    /// of to close, top first: at or above the top modal layer, as the
    /// frame was when the press came (a layer its handlers open is not
    /// asked). What they answered.
    ///
    /// What the press is inside is decided by the frame it landed in, as a
    /// DOM event's composed path is: a node removed since was in what it was
    /// in then, so the press counts as one on the innermost of those that is
    /// left. With none left, no layer is known to be outside it.
    fn dismiss_outside(&mut self, frame: &Frame, h: Option<usize>, press: PointerOutside) -> Outcome {
        self.dismiss_outside_closing(frame, h, press).0
    }

    /// [`Self::dismiss_outside`], and whether the top modal layer answered
    /// that it closes.
    fn dismiss_outside_closing(&mut self, frame: &Frame, h: Option<usize>, press: PointerOutside) -> (Outcome, bool) {
        let h = match self.gone_at(frame, h, (press.x, press.y)) {
            Some(gone) if gone.within.is_none() => return (Outcome::default(), false),
            Some(gone) => gone.within,
            None => h,
        };
        let top_modal = self
            .layers
            .modal
            .and_then(|m| self.layers.entries.get(m))
            .map(|e| e.node);
        let mut closed_modal = false;
        let asked: Vec<_> = self
            .layers
            .live()
            .filter(|e| e.spec.policy.pointer_outside && h.is_none_or(|h| !self.layers.inside(frame, e, h)))
            .map(|e| (std::rc::Rc::clone(&e.spec), e.node))
            .collect();
        let mut out = Outcome::default();
        // Only a primary press, without Control (a secondary click on a
        // Mac), outside a modal layer gives focus back as it closes it
        // (reka's dialogs, popovers and menus alike).
        let gives_back = press.button == PointerButton::Primary && !press.modifiers.control;
        for (spec, node) in asked {
            if let Some(answer) = spec.ask(&DismissReason::PointerOutside(press)) {
                if answer == Dismiss::Close && !(spec.modal && gives_back) {
                    self.focus.pressed_outside(frame, node);
                }
                closed_modal |= answer == Dismiss::Close && Some(node) == top_modal;
                out = out.merge(Outcome::by(format!(
                    "{:?} press outside ({:.0},{:.0}) -> {answer:?} {}",
                    press.button,
                    press.x,
                    press.y,
                    label(frame, node)
                )));
            }
        }
        (out, closed_modal)
    }

    /// Ask the layers whose owner is inside scroll container `i` and that
    /// take scrolls to close (a tooltip whose trigger scrolled away).
    fn dismiss_scrolled(&mut self, frame: &Frame, i: usize) -> Outcome {
        let asked: Vec<_> = self
            .layers
            .live()
            .filter(|e| e.spec.policy.scroll && e.owner.is_some_and(|o| Self::within(frame, o, i)))
            .map(|e| std::rc::Rc::clone(&e.spec))
            .collect();
        // So does the menu of a text in it, or the input's own: a right
        // click's for good, a bar until the scroll rests.
        if let Some(menu) = crate::text_menu::open().or(self.away.map(|(menu, _)| menu)) {
            let text = match menu.of {
                MenuOf::Field(f) => focused_node(frame, f.field.focus.id()),
                MenuOf::Area(a) => self.area_text(frame, a.area),
            };
            if text.is_none_or(|t| Self::within(frame, t, i)) {
                menu.close();
                self.away = menu.pointer.is_none().then(|| (menu, clock_now()));
                if self.away.is_some() {
                    // Wake the frame clock for it.
                    crate::clock::after(MENU_RESTS, || {});
                }
            }
        }
        let mut out = Outcome::default();
        for spec in asked {
            let site = frame.node(i).map_or_default(|node| node.charged.site);
            let _scroll = crate::profile::wire::enter(site, crate::profile::Cause::scroll(site));
            if spec.ask(&DismissReason::Scroll).is_some() {
                out = out.merge(Outcome::by(format!("scroll of {} -> dismiss", label(frame, i))));
            }
        }
        out
    }

    fn apply_press_focus(&self, frame: &Frame, chain: &[usize]) {
        // The press locates the node it hits (D332, rule 1): the user is
        // there before the press's own focus write, which the scopes above
        // the hit admit, and after it, which the write must not override
        // (a press in a preview that focuses a control around it).
        let scopes = chain
            .first()
            .and_then(|&i| frame.behaviour(i))
            .map_or_default(|b| b.keyboard_scope.clone());
        focus::pointer_entry(scopes.clone(), None);
        // A press that focuses nothing is where Tab goes on from (rule 7).
        let mut tab_from = None;
        if !chain.first().is_some_and(|&i| disabled(frame, i))
            && let Ok(to) = self.focus_on_press(frame, chain)
        {
            focus::set_focus(to, false);
            if to.is_none() {
                tab_from = chain.first().and_then(|&i| frame.node(i)).map(|n| n.id);
            }
        }
        focus::pointer_entry(scopes, tab_from);
    }

    /// The node focus goes to on a press of chain `chain` (innermost
    /// first): the nearest focusable or what the nearest node handing on a
    /// press focuses, or nothing; `Err` when focus stays (the top focus
    /// scope is trapped and the press is outside it, a node handing on a
    /// press hands on none, or its `focus_on_press` refuses).
    fn focus_on_press(&self, frame: &Frame, chain: &[usize]) -> Result<Option<FocusId>, ()> {
        // The nearest node that takes focus, or that hands a press on it to
        // another's focus ([`crate::Div::press_focuses`]): focus, not an
        // action, so an unavailable node's runs too.
        let at = match chain.iter().find_map(|&i| {
            let b = frame.behaviour(i)?;
            if let Some(f) = b.focus {
                return Some(Some((i, f.id())));
            }
            if let Some(name) = b.handlers.label_for
                && chain
                    .first()
                    .is_some_and(|&h| Self::label_origin(frame, i, frame.ref_index(name), h))
            {
                // Label focus is decided on release, after a drag can cancel it.
                return Some(None);
            }
            let to = b.handlers.press_focuses.clone()?;
            Some(to().and_then(|h| Some((focused_node(frame, h.id())?, h.id()))))
        }) {
            Some(None) => return Err(()),
            Some(at) => at,
            None => None,
        };
        if let Some(top) = self.layers.top_scope()
            && top.spec.scope.is_some_and(|s| s.trapped)
            && at.is_none_or(|(i, _)| !self.layers.in_scope(frame, top, i))
        {
            return Err(());
        }
        if let Some((i, _)) = at
            && let Some(f) = frame.behaviour(i).and_then(|b| b.handlers.press_focus.clone())
            && !f(&self.modifiers)
        {
            return Err(());
        }
        Ok(at.map(|(_, id)| id))
    }

    /// The count of pointer `id`'s press in its run of clicks; 1 once it is
    /// gone.
    fn clicks_of(&self, id: PointerId) -> u32 {
        self.pointers.iter().find(|p| p.id == id).map_or(1, |p| p.clicks)
    }

    /// The mouse's primary button went down at `(x, y)`. With Control held it
    /// is a right click on macOS, as AppKit has it: no press starts, so its
    /// release clicks nothing.
    pub fn mouse_down(&mut self, frame: &Frame, text: &mut TextSystem, x: f32, y: f32) -> Outcome {
        self.take_in(frame);
        acts_by(Modality::Pointer);
        self.pointer = Some((x, y));
        // A press while the button is held (its release never came) ends
        // that press first, as lost.
        let ended = self.let_go(frame, |p| p.id == PointerId::Mouse);
        if cfg!(target_os = "macos") && self.modifiers.control {
            return ended.merge(self.button_down(frame, text, x, y, PointerButton::Secondary));
        }
        let (h, ..) = self.locate(frame, x, y);
        // A mouse dismisses as it goes down, as menus of the OS do (a pen
        // too, in `touch`).
        let outside = self.dismiss_outside(
            frame,
            h,
            self.outside_at(x, y, PointerKind::Mouse, PointerButton::Primary),
        );
        let now = crate::clock::current_nanos();
        let time = self.double_click_time.unwrap_or(crate::gesture::MULTI_CLICK);
        let count = crate::gesture::click_count(self.click_run, (x, y), now, time);
        self.click_run = Some(crate::gesture::ClickRun {
            at: now,
            point: (x, y),
            count,
        });
        let mut pointer = Pointer::new(PointerId::Mouse, PointerKind::Mouse, (x, y));
        pointer.clicks = count;
        self.pointers.push(pointer);
        ended
            .merge(self.press_primary(frame, text, PointerId::Mouse, x, y))
            .merge(outside)
    }

    /// What a press at `(x, y)` of `button` is to a layer it is outside of.
    fn outside_at(&self, x: f32, y: f32, kind: PointerKind, button: PointerButton) -> PointerOutside {
        PointerOutside {
            x,
            y,
            kind,
            button,
            modifiers: self.modifiers,
        }
    }

    /// Press pointer `id` (the mouse's primary button, or a contact's tap)
    /// at `(x, y)` on screen: focus, its pressed state, the caret,
    /// `on_mouse_down` and a drag, all its own.
    fn press_primary(&mut self, frame: &Frame, text: &mut TextSystem, id: PointerId, x: f32, y: f32) -> Outcome {
        let (h, ..) = self.locate(frame, x, y);
        let mut out = Outcome::redraw();
        let chain: Vec<usize> = h.map(|i| frame.ancestors(i).collect()).unwrap_or_default();
        // A press inside a disabled subtree moves no focus and places no
        // caret; its gestures pass the subtree by (`Reach::Gesture`).
        let disabled = h.is_some_and(|h| disabled(frame, h));
        // A press on a node that is gone does nothing: what is composed, the
        // focus and the selection stay as they are.
        let gone = self.gone_at(frame, h, (x, y)).is_some();
        if !gone {
            self.finish_composition();
            self.apply_press_focus(frame, &chain);
        }
        let hit_box = h.map(|h| self.box_on_screen(frame, h));
        let Some(p) = self.pointers.iter_mut().find(|p| p.id == id) else {
            return out;
        };
        p.hit = h.and_then(|i| Held::of(frame, i));
        p.hit_box = hit_box;
        p.down = p.hit.as_ref().map(|h| std::rc::Rc::clone(&h.above));
        p.pressing = true;
        p.start = (x, y);
        p.last = (x, y);
        p.claimed = false;
        let kind = p.kind;
        self.write_pressed(frame);
        if !gone && !disabled && !self.holds_selected(frame, text, id, &chain, (x, y)) {
            self.press_text(frame, text, id, &chain, (x, y));
        }
        // A press and a drag are gestures: they pass a disabled or
        // unavailable node by to the ancestor that owns them
        // (`Reach::Gesture`).
        let gesture = |has: fn(&Behaviour) -> bool| h.and_then(|h| Reach::Gesture.target(frame, h, has));
        if let Some(i) = gesture(|b| b.handlers.mouse_down.is_some())
            && let Some(f) = frame.behaviour(i).and_then(|b| b.handlers.mouse_down.clone())
        {
            let ((fx, fy), bounds) = self.shown(frame).event(i, (x, y));
            let count = self.pointers.iter().find(|p| p.id == id).map_or(1, |p| p.clicks);
            f(&ClickEvent {
                x: fx,
                y: fy,
                window_position: (x, y),
                bounds,
                modifiers: self.modifiers,
                count,
            });
            out = out.merge(Outcome::by(format!("mouse down -> {}", label(frame, i))));
        }
        // A finger's press here is a tap: no drag where one starts by holding.
        if let Some(i) = gesture(drags_anywhere)
            && !(kind == PointerKind::Touch && drags_after_long_press(frame, i))
            && !self.captured(frame, i, id)
            && let Some(grip) = Grip::of(frame, &self.shown(frame), i, drag_of)
        {
            let on_control = on_control(frame, chain.iter().copied(), i);
            // Where the frame has the press for the node it drags (which
            // the compositor may show otherwise than the node hit), as its
            // moves will have it.
            let (dx, dy) = self.shown(frame).to_node(i, (x, y));
            let ev = DragEvent {
                x: dx,
                y: dy,
                window_position: (x, y),
                bounds: grip.shown_box,
                phase: DragPhase::Start,
                pointer: id,
                kind,
                on_control,
                count: self.clicks_of(id),
            };
            let claimed = claiming(|| (grip.handler)(&ev));
            let seen = self.shown(frame).local(i, (x, y));
            if let Some(p) = self.pointers.iter_mut().find(|p| p.id == id) {
                p.on_control = on_control;
                p.drag = Some(grip);
                p.seen = seen;
                p.claimed |= claimed;
            }
            out = out.merge(Outcome::by(format!("drag start -> {}", label(frame, i))));
        }
        out
    }

    /// The press of `id` at `at` on screen, on `chain`, on the text there: it
    /// places the caret of an input, or selects in an area.
    fn press_text(&mut self, frame: &Frame, text: &mut TextSystem, id: PointerId, chain: &[usize], at: (f32, f32)) {
        let mark_click = chain.iter().any(|&i| {
            frame
                .node(i)
                .and_then(|node| node.span.as_ref())
                .is_some_and(|span| span.mark.is_some())
                && frame.behaviour(i).is_some_and(|b| b.handlers.click.is_some())
        });
        if !mark_click
            && let Some(i) = chain
                .iter()
                .copied()
                .find(|&i| frame.behaviour(i).is_some_and(|b| b.field.is_some()))
        {
            let on = self.shown(frame).to_node(i, at);
            self.leave_area(None);
            self.press_field(frame, text, i, on, self.clicks_of(id));
            if let Some(p) = self.pointers.iter_mut().find(|p| p.id == id) {
                p.selecting = Held::of(frame, i);
            }
        }
        // A finger's press scrolls or taps; it selects by being held.
        if self.pointers.iter().any(|p| p.id == id && p.kind == PointerKind::Mouse) {
            self.press_area(frame, text, id, chain, at);
        } else {
            self.tap_area(frame, chain);
        }
    }

    pub(crate) fn mouse_up(&mut self, frame: &Frame, x: f32, y: f32) -> Outcome {
        self.take_in(frame);
        let cancelled = self.cancel_lost(frame);
        if let Some(p) = self.pointers.iter_mut().find(|p| p.id == PointerId::Mouse) {
            p.last = (x, y);
        }
        cancelled.merge(self.release(frame, PointerId::Mouse, x, y))
    }

    /// [`Self::mouse_up`], and the commands an area's app has for what the
    /// mouse selected there open over it.
    pub(crate) fn mouse_released(&mut self, frame: &Frame, text: &mut TextSystem, x: f32, y: f32) -> Outcome {
        self.click_selected(frame, text);
        let area = self.selecting_area(PointerId::Mouse);
        let out = self.mouse_up(frame, x, y);
        if let Some(area) = area.filter(|a| a.is_alive() && a.has_actions() && !a.is_empty()) {
            crate::text_menu::set(
                self.area_menu(frame, text, area)
                    .map(|menu| crate::text_menu::TextMenu { by_mouse: true, ..menu }),
            );
        }
        out
    }

    /// Pointer `id` comes up at `(x, y)` on screen (the mouse's primary
    /// button, a contact's tap): it ends its drag there, and clicks the
    /// node under it if it went down on it or below it and no drag of its
    /// claimed it, else releases there. Nothing of it is left.
    fn release(&mut self, frame: &Frame, id: PointerId, x: f32, y: f32) -> Outcome {
        let Some(k) = self.pointers.iter().position(|p| p.id == id) else {
            return Outcome::default();
        };
        let mut p = self.pointers.remove(k);
        if p.selecting.is_some() {
            self.stop_autoscroll();
        }
        self.end_area_press(id);
        self.write_pressed(frame);
        let mut out = Outcome::redraw();
        // Lost since (gone or disabled): cancelled before this.
        if let Some(grip) = p.drag.as_mut()
            && let Some(i) = grip.live(frame, &self.shown(frame), drag_of)
        {
            let (fx, fy) = self.shown(frame).to_node(i, (x, y));
            let ev = DragEvent {
                x: fx,
                y: fy,
                window_position: (x, y),
                bounds: grip.shown_box,
                phase: DragPhase::End,
                pointer: p.id,
                kind: p.kind,
                on_control: p.on_control,
                count: p.clicks,
            };
            p.claimed |= claiming(|| (grip.handler)(&ev));
        }
        if p.claimed {
            return out;
        }
        let (x, y) = self.carried(frame, &p, (x, y));
        let (Some(h), ..) = self.locate(frame, x, y) else {
            return out;
        };
        let pressed_at = p.hit.and_then(|p| p.find(frame));
        // Gone since it went down (a node made again at its path is
        // another), it clicks nothing, as Blink forgets the mouse down
        // node once it is removed; a contact's tap lifting on what is left
        // above it presses that instead ([`Self::tap`]).
        if let Some(down) = pressed_at
            && let Some((i, forward)) = click_target(frame, down, h, |i, b| {
                !p.dragged_label
                    && (x - p.start.0).hypot(y - p.start.1) <= crate::gesture::SLOP
                    && self.forwards_label(frame, i, b, down, h)
            })
        {
            out = self.activate_click(frame, i, (x, y), forward, p.clicks);
        }
        out.merge(self.release_at(frame, h, x, y, pressed_at))
    }

    fn activate_click(&self, frame: &Frame, i: usize, point: (f32, f32), forward: bool, count: u32) -> Outcome {
        let mut out = self
            .click_at(frame, i, point, count)
            .map_or_else(Outcome::redraw, Outcome::by);
        if forward {
            out.label_click = ClickNode::at(frame, i).map(LabelAction::Clicked);
        }
        out
    }

    /// Run the click handler of node `i` for a click at `point` on screen,
    /// the `count`th of its run ([`ClickEvent::count`]).
    fn click_at(&self, frame: &Frame, i: usize, point: (f32, f32), count: u32) -> Option<String> {
        let f = frame.behaviour(i)?.handlers.click.as_ref()?;
        let ((x, y), bounds) = self.shown(frame).event(i, point);
        f(&ClickEvent {
            x,
            y,
            window_position: point,
            bounds,
            modifiers: self.modifiers,
            count,
        });
        Some(format!("click ({x:.0},{y:.0}) -> {}", label(frame, i)))
    }

    pub(crate) fn advance_label(&mut self, frame: &Frame, next: LabelAction) -> Outcome {
        match next {
            LabelAction::Pressed(label) => {
                self.take_in(frame);
                if let Some(i) = label.find(frame)
                    && let Some(b) = frame.behaviour(i)
                    && frame.shown(i)
                    && !self.layers.blocked(frame, i)
                    && self.forwards_label(frame, i, b, i, i)
                {
                    let shown = self.shown(frame);
                    let bounds = shown.rect_on_screen(i, shown.bounds(i));
                    return self.activate_click(
                        frame,
                        i,
                        (bounds.x + bounds.width / 2.0, bounds.y + bounds.height / 2.0),
                        true,
                        1,
                    );
                }
                Outcome::default()
            }
            LabelAction::Clicked(label) => Outcome {
                label_click: self
                    .focus_label_control(frame, label)
                    .map(|(node, focused)| LabelAction::Focused(node, focused)),
                ..Outcome::default()
            },
            LabelAction::Focused(control, focused) => self
                .finish_label_click(frame, (control, focused))
                .map_or_else(Outcome::default, Outcome::by),
        }
    }

    fn label_origin(frame: &Frame, label: usize, control: Option<usize>, hit: usize) -> bool {
        !control.is_some_and(|c| frame.is_below(c, label) && frame.is_below(hit, c))
            && !frame
                .ancestors(hit)
                .take_while(|&k| k != label)
                .any(|k| frame.behaviour(k).is_some_and(interactive))
    }

    fn forwards_label(&self, frame: &Frame, i: usize, b: &Behaviour, down: usize, up: usize) -> bool {
        let control = b.handlers.label_for.and_then(|name| frame.ref_index(name));
        // Its own callback can create, enable or replace the carrier.
        has_click_action(frame, i, b, self.layers.floor_layer)
            && Self::label_origin(frame, i, control, down)
            && (down == up || Self::label_origin(frame, i, control, up))
    }

    pub(crate) fn focus_label_control(&mut self, frame: &Frame, label: ClickNode) -> Option<(ClickNode, bool)> {
        self.take_in(frame);
        let i = label.find(frame)?;
        let b = frame.behaviour(i)?;
        let control = frame.ref_index(b.handlers.label_for?)?;
        if !b.takes_clicks()
            || !frame.shown(i)
            || self.layers.blocked(frame, i)
            || i == control
            || !label_control_is_live(frame, control, self.layers.floor_layer)
        {
            return None;
        }
        let chain: Vec<_> = frame.ancestors(control).collect();
        let focus = self.focus_on_press(frame, &chain);
        if let Ok(to) = focus {
            focus::set_focus(to, false);
        }
        Some((ClickNode::at(frame, control)?, matches!(focus, Ok(Some(_)))))
    }

    pub(crate) fn finish_label_click(
        &mut self,
        frame: &Frame,
        (control, focused): (ClickNode, bool),
    ) -> Option<String> {
        self.take_in(frame);
        let i = control.find(frame)?;
        if !label_control_is_live(frame, i, self.layers.floor_layer) {
            return None;
        }
        if let Some((target, _)) = click_target(frame, i, i, |label, b| self.forwards_label(frame, label, b, i, i)) {
            let shown = self.shown(frame);
            let b = shown.rect_on_screen(i, shown.bounds(i));
            return self.click_at(frame, target, (b.x + b.width / 2.0, b.y + b.height / 2.0), 1);
        }
        focused.then(|| format!("label focus -> {}", label(frame, i)))
    }

    /// Run the nearest `on_release` of node `h`'s chain for a press that
    /// went down outside it (`pressed_at`), released at `(x, y)` on screen:
    /// a menu item picked by a press elsewhere dragged onto it.
    fn release_at(&self, frame: &Frame, h: usize, x: f32, y: f32, pressed_at: Option<usize>) -> Outcome {
        let target = Reach::Activation.target(frame, h, |b| b.handlers.release.is_some());
        if let Some(i) = target
            && !pressed_at.is_some_and(|p| Self::within(frame, p, i))
            && let Some(f) = frame.behaviour(i).and_then(|b| b.handlers.release.clone())
        {
            let window_position = (x, y);
            let ((x, y), bounds) = self.shown(frame).event(i, (x, y));
            f(&ClickEvent {
                x,
                y,
                window_position,
                bounds,
                modifiers: self.modifiers,
                count: 1,
            });
            return Outcome::by(format!("release ({x:.0},{y:.0}) -> {}", label(frame, i)));
        }
        Outcome::default()
    }

    /// A mouse button other than the primary went down at `(x, y)`: it
    /// dismisses a layer it is outside of, whichever button it is (ADR-0024);
    /// the secondary one also opens the menu of the text input under it
    /// (`press_text_menu`), else runs `on_secondary_click`.
    pub fn button_down(
        &mut self,
        frame: &Frame,
        text: &mut TextSystem,
        x: f32,
        y: f32,
        button: PointerButton,
    ) -> Outcome {
        self.take_in(frame);
        acts_by(Modality::Pointer);
        self.pointer = Some((x, y));
        // This press is on the selection as it stands: the primary button's,
        // which waited, does nothing to it any more.
        for p in &mut self.pointers {
            p.holds_selected = None;
        }
        let (h, ..) = self.locate(frame, x, y);
        let (outside, closed_modal) =
            self.dismiss_outside_closing(frame, h, self.outside_at(x, y, PointerKind::Mouse, button));
        match button {
            // A secondary press that closes the top modal layer reaches what
            // is under it, as a platform's context menu hands a right-click
            // outside it to what is below: another context menu's area opens
            // its menu in the same press (reka's `ContextMenu` test).
            PointerButton::Secondary if closed_modal => {
                let below = self.layers.modal.map_or(0, |m| {
                    self.layers
                        .entries
                        .get(..m)
                        .and_then(|under| under.iter().rposition(|e| e.spec.modal))
                        .and_then(|i| self.layers.entries.get(i))
                        .map_or(0, |e| e.layer)
                });
                let h = self.shown(frame).hit(below, true, (x, y));
                self.secondary_press(frame, text, h, (x, y)).merge(outside)
            }
            PointerButton::Secondary => self.secondary_press(frame, text, h, (x, y)).merge(outside),
            _ => outside,
        }
    }

    /// Files dropped at `(x, y)`: to the nearest `on_drop_files` of the
    /// chain of the node under it.
    pub fn drop_files(&mut self, frame: &Frame, x: f32, y: f32, paths: Vec<std::path::PathBuf>) -> Outcome {
        self.take_in(frame);
        self.pointer = Some((x, y));
        let (h, ..) = self.locate(frame, x, y);
        let mut out = Outcome::redraw();
        let Some(h) = h else { return out };
        let target = Reach::Gesture.target(frame, h, |b| b.handlers.drop_files.is_some());
        if let Some(i) = target
            && let Some(f) = frame.behaviour(i).and_then(|b| b.handlers.drop_files.clone())
        {
            f(&crate::events::FileDrop {
                paths,
                window_position: (x, y),
            });
            out = Outcome::by(format!("drop ({x:.0},{y:.0}) -> {}", label(frame, i)));
        }
        out
    }

    /// A secondary press on node `h` at `at` on screen: the menu of the text
    /// input or the area there, else the nearest `on_secondary_click`; before
    /// them all, the nearest node around it that takes one first
    /// ([`crate::Div::takes_secondary_first`]).
    fn secondary_press(&mut self, frame: &Frame, text: &mut TextSystem, h: Option<usize>, at: (f32, f32)) -> Outcome {
        let first = h.and_then(|h| {
            Reach::Gesture.target(frame, h, |b| b.secondary_first && b.handlers.secondary_click.is_some())
        });
        if first.is_some() {
            return self.secondary_at(frame, first, at.0, at.1);
        }
        h.and_then(|h| {
            self.press_text_menu(frame, text, h, at)
                .or_else(|| self.press_area_menu(frame, text, h, at))
        })
        .unwrap_or_else(|| self.secondary_at(frame, h, at.0, at.1))
    }

    /// The text input whose menu a secondary press on node `h` opens: the
    /// nearest one, unless it or a node inside it has a secondary click of
    /// its own.
    fn menu_input(frame: &Frame, h: usize) -> Option<usize> {
        if disabled(frame, h) {
            return None;
        }
        for i in frame.ancestors(h) {
            let Some(b) = frame.behaviour(i) else { continue };
            if b.handlers.secondary_click.is_some() && !b.passes_secondary {
                return None;
            }
            if b.field.is_some() {
                return Some(i);
            }
        }
        None
    }

    /// Open the menu of the text input under a secondary press on node `h`
    /// at `at` on screen, the input focused and its selection as the
    /// platform's own fields leave it: a press inside the selection of a
    /// focused input keeps it; else on macOS and iOS it selects the word
    /// there, or puts the caret where there is none, and elsewhere it
    /// places the caret of an input that had no focus. A password's
    /// selection is left alone, so where its words end is not told. `None`
    /// when there is no input or it does not take focus.
    fn press_text_menu(&mut self, frame: &Frame, text: &mut TextSystem, h: usize, at: (f32, f32)) -> Option<Outcome> {
        let i = Self::menu_input(frame, h)?;
        let field = frame.behaviour(i)?.field?;
        let (mode, _) = Self::input_mode(frame, i)?;
        let had_focus = focus::focused() == Some(field.focus.id());
        let chain: Vec<usize> = frame.ancestors(h).collect();
        self.apply_press_focus(frame, &chain);
        if focus::focused() != Some(field.focus.id()) {
            return None;
        }
        self.leave_area(None);
        // What is being composed is typed: the menu is for a selection, and
        // a composition stands in for one. The value is then the text shown.
        self.finish_composition();
        let shown = self.shown(frame);
        let (x, y) = shown.to_node(i, at);
        let mut line = None;
        if let Some(f) = shown.field(i) {
            let it = input_text(text, &f.content, &f.text, f.area, f.multiline, f.focused, f.scrolled);
            let local = (x - it.origin.0, y - it.origin.1);
            let hit = text.hit(&f.content, &it.t, it.width, local.0, local.1);
            let caret = text.caret(&f.content, &it.t, it.width, hit);
            if (caret.y..=caret.y + caret.height).contains(&local.1) {
                line = Some(shown.rect_on_screen(
                    i,
                    Bounds {
                        x,
                        y: it.origin.1 + caret.y,
                        width: 0.0,
                        height: caret.height,
                    },
                ));
            }
            let value = |at| {
                field
                    .edit
                    .with_untracked(|e| offsets_now(e, &f).value_offset(e.text(), at))
            };
            let hit = value(hit);
            let (from, to) = field.edit.with_untracked(crate::edit::TextEdit::selection);
            // Beside or below the text the nearest offset is far from the
            // press, so a selection ending there is not what was pressed.
            let on_text = line.is_some() && (local.0 - caret.x).abs() <= caret.height;
            let inside = had_focus && on_text && from < to && (from..=to).contains(&hit);
            if crate::text_menu::copyable(mode) && !inside {
                let word = cfg!(any(target_os = "macos", target_os = "ios"))
                    .then(|| text.word_at(&f.content, &it.t, it.width, local.0, local.1))
                    .flatten()
                    .map(|(from, to)| (value(from), value(to)))
                    .filter(|(from, to)| from < to);
                match word {
                    Some((from, to)) => field.edit.update(|e| e.begin(Unit::Word, from..to)),
                    None if !had_focus || cfg!(any(target_os = "macos", target_os = "ios")) => {
                        field.edit.update(|e| e.place(hit, false));
                    }
                    None => {}
                }
            }
        }
        let pointer = line.unwrap_or(Bounds {
            x: at.0,
            y: at.1,
            width: 0.0,
            height: 0.0,
        });
        let menu = self.text_menu_of(frame, text, field)?;
        crate::text_menu::set(Some(crate::text_menu::TextMenu {
            pointer: Some(pointer),
            ..menu
        }));
        Some(Outcome::by(format!(
            "secondary press ({:.0},{:.0}) -> text menu of {}",
            at.0,
            at.1,
            label(frame, i)
        )))
    }

    /// The nearest node from `h` up whose `on_secondary_click` runs for it.
    fn secondary(frame: &Frame, h: usize) -> Option<usize> {
        Reach::Gesture.target(frame, h, |b| {
            b.handlers.secondary_click.is_some() && !b.passes_secondary
        })
    }

    /// Run the nearest `on_secondary_click` of node `h`'s chain, a press at
    /// `(x, y)` on screen.
    fn secondary_at(&self, frame: &Frame, h: Option<usize>, x: f32, y: f32) -> Outcome {
        focus::pointer_entry(
            h.and_then(|i| frame.behaviour(i))
                .map_or_default(|b| b.keyboard_scope.clone()),
            None,
        );
        let mut out = Outcome::redraw();
        let Some(h) = h else { return out };
        if let Some(i) = Self::secondary(frame, h)
            && let Some(f) = frame.behaviour(i).and_then(|b| b.handlers.secondary_click.clone())
        {
            let window_position = (x, y);
            let ((x, y), bounds) = self.shown(frame).event(i, (x, y));
            f(&ClickEvent {
                x,
                y,
                window_position,
                bounds,
                modifiers: self.modifiers,
                count: 1,
            });
            out = Outcome::by(format!("secondary click ({x:.0},{y:.0}) -> {}", label(frame, i)));
        }
        out
    }

    /// The wheel turned by `(dx, dy)` at the pointer (the devtools'); below
    /// a modal layer nothing scrolls.
    pub fn wheel(&mut self, frame: &Frame, dx: f32, dy: f32) -> Outcome {
        match self.pointer {
            Some(point) => {
                let step = crate::compositor::WheelStep {
                    point,
                    // The frame clock's now: a notched turn's latch times
                    // turns of this one source alone.
                    time: crate::clock::current_nanos(),
                    ..crate::compositor::WheelStep::default()
                };
                self.wheel_at(frame, step, (dx, dy), None)
            }
            None => Outcome::default(),
        }
    }

    /// The wheel turned by `(dx, dy)` at `(x, y)` on screen (the platform's,
    /// handed on by the render thread, under the frame shown as it came):
    /// routed from `target`, the node the render thread found it over in
    /// that frame, while it is there by identity (its key and the instance
    /// that made it, as every latch is checked); gone, or without one,
    /// from what is at `(x, y)` now, wherever the mouse is.
    pub fn wheel_at(
        &mut self,
        frame: &Frame,
        step: crate::compositor::WheelStep,
        (dx, dy): (f32, f32),
        target: Option<crate::compositor::HitTarget>,
    ) -> Outcome {
        self.take_in(frame);
        let (x, y) = step.point;
        // A node no longer shown (hidden, inert since), or under a modal
        // layer opened since, takes no wheel, as it takes no other input:
        // the target is gone, and what is at the point now takes it.
        let reaches = |h: &usize| frame.shown(*h) && !self.layers.blocked(frame, *h);
        let h = target
            .and_then(|t| node_of(frame, t))
            .filter(reaches)
            .or_else(|| self.locate(frame, x, y).0.filter(reaches))
            .or_else(|| self.scroller_at(frame, (x, y)).filter(reaches));
        let Some(h) = h else {
            return Outcome::default();
        };
        if let Some(out) = self.wheel_drag_step(frame, h, step, (dx, dy)) {
            return out;
        }
        self.scroll_from(frame, h, step, dx, dy, PointerId::Mouse)
    }

    /// A trackpad gesture as an edge drag ([`crate::Div::edge_drag`]), as a
    /// browser takes a two-finger swipe past a page's start as its back
    /// swipe: its first move, sideways away from the node's edge (a pull
    /// toward the start for a left edge, `dx < 0`; with macOS's natural
    /// scrolling, the fingers moving right) over content that cannot
    /// scroll that way, drags the nearest edge-drag node from `h` up. The
    /// pointer follows the fingers (by the content's motion: `-dx`,
    /// `-dy`), each move is the drag's, the lift (`Ended`, `Cancelled`)
    /// its end, and the momentum after it goes nowhere. The compositor
    /// hands such a gesture to the UI (its `route`). `None`: the step is
    /// not one, and scrolls.
    fn wheel_drag_step(
        &mut self,
        frame: &Frame,
        h: usize,
        step: crate::compositor::WheelStep,
        (dx, dy): (f32, f32),
    ) -> Option<Outcome> {
        use crate::compositor::WheelPhase as W;
        if let Some(mut d) = self.wheel_drag.take() {
            if d.gesture == step.gesture {
                if d.lifted {
                    // Its momentum: nothing, to its end.
                    if step.phase != W::MomentumEnded {
                        self.wheel_drag = Some(d);
                    }
                    return Some(Outcome::default());
                }
                let lifts = matches!(
                    step.phase,
                    W::Ended | W::Cancelled | W::MomentumBegan | W::Momentum | W::MomentumEnded
                );
                d.at = (d.at.0 - dx, d.at.1 - dy);
                let phase = if lifts { DragPhase::End } else { DragPhase::Move };
                let out = self.fire_wheel_drag(frame, &mut d, phase);
                d.lifted = lifts;
                if !(lifts && step.phase == W::MomentumEnded) {
                    self.wheel_drag = Some(d);
                }
                return Some(out);
            }
            if !d.lifted {
                // Its lift never came: another gesture began.
                self.fire_wheel_drag(frame, &mut d, DragPhase::Cancel);
            }
        }
        if !(step.precise && step.phase == W::Began && dx.abs() > dy.abs()) {
            return None;
        }
        let i = Reach::Gesture.target(frame, h, |b| {
            b.handlers.drag.is_some() && b.handlers.edge_drag.is_some()
        })?;
        let away = match frame.behaviour(i)?.handlers.edge_drag? {
            crate::Side::Left => dx < 0.0,
            crate::Side::Right => dx > 0.0,
            crate::Side::Top | crate::Side::Bottom => false,
        };
        let scrolls = frame
            .ancestors(h)
            .take_while(|&a| a != i)
            .any(|a| can_scroll_toward(frame, a, (dx, 0.0)));
        if !away || scrolls || self.captured(frame, i, PointerId::Mouse) {
            return None;
        }
        let grip = Grip::of(frame, &self.shown(frame), i, drag_of)?;
        let mut d = WheelDrag {
            gesture: step.gesture,
            grip,
            at: step.point,
            lifted: false,
        };
        let mut out = self.fire_wheel_drag(frame, &mut d, DragPhase::Start);
        d.at = (d.at.0 - dx, d.at.1 - dy);
        out = out.merge(self.fire_wheel_drag(frame, &mut d, DragPhase::Move));
        self.wheel_drag = Some(d);
        Some(out)
    }

    /// Tells `d`'s node its drag is at `phase`, the pointer where `d` has it.
    fn fire_wheel_drag(&self, frame: &Frame, d: &mut WheelDrag, phase: DragPhase) -> Outcome {
        let shown = self.shown(frame);
        let Some(i) = d.grip.live(frame, &shown, drag_of) else {
            return Outcome::default();
        };
        let (x, y) = shown.to_node(i, d.at);
        let ev = DragEvent {
            x,
            y,
            window_position: d.at,
            bounds: d.grip.shown_box,
            phase,
            pointer: PointerId::Mouse,
            kind: PointerKind::Mouse,
            on_control: false,
            count: 1,
        };
        claiming(|| (d.grip.handler)(&ev));
        Outcome::redraw()
    }

    /// The wheel gesture the compositor latched to a container goes on
    /// here (ADR-0033: input goes straight to the UI from now on): the
    /// wheel's latch is that gesture, latched to that container as `frame`
    /// holds it, so the rest of it scrolls there and passes nothing on.
    /// A container `frame` no longer holds leaves the latch as it was.
    pub(crate) fn take_gesture(&mut self, frame: &Frame, gesture: crate::compositor::HandedGesture) {
        let held = gesture
            .0
            .map(|t| node_of(frame, *t).and_then(|i| Held::of(frame, i)), Some);
        if let Some(held) = held {
            self.scroll_latch = held;
            // Its motion goes on here: the rest of its events and its lift.
            self.scroll_motion = gesture.2.unwrap_or_default();
        } else if let Some(lifted) = gesture.2.filter(|m| m.lifted.is_some()) {
            // A lift with no latch left (its own handed back to it, on its
            // way when input was diverted again): kept to go back again.
            self.scroll_motion = lifted;
        }
    }

    /// The wheel's gesture it latched, by identity (tests: one side holds
    /// a gesture at a time).
    #[cfg(test)]
    pub(crate) fn holds_gesture(&self) -> Option<u64> {
        self.scroll_latch.holds().map(|(id, _)| id)
    }

    /// The wheel's gesture under way, handed back to the compositor as
    /// input comes through it again (ADR-0033, Codex r12 1): its latch from
    /// then on, so the rest of the gesture stays on its container. One
    /// side latches a gesture at a time: the UI keeps none it hands, unless
    /// the compositor would route the gesture to it anyway (a wheel handler
    /// on the container or any ancestor, the paint's
    /// `ScrollNode::wheel` and `wheel_above`), where it keeps it (`.1`).
    pub(crate) fn hand_gesture(&mut self, frame: &Frame) -> Option<crate::compositor::HandedGesture> {
        let mut keeps = false;
        let handed = self.scroll_latch.map(
            |held| {
                let i = held.find(frame)?;
                keeps = frame
                    .ancestors(i)
                    .any(|a| frame.behaviour(a).is_some_and(|b| b.handlers.wheel.is_some()));
                Some(crate::compositor::HitTarget {
                    key: crate::compositor::NodeKey::of(held.id),
                    slot: frame.address(i),
                    owner: held.owner,
                })
            },
            Some,
        );
        if !keeps {
            self.scroll_latch.end();
        }
        // Its motion with it, for the compositor to fling from (none it
        // keeps: the UI routes that gesture on). A lift whose latch ended
        // here since (the platform's momentum over, or a latch the frame
        // no longer holds) still flings, and goes back alone, to the
        // container it moved, unless another gesture is latched since
        // (fingers down, a notched wheel), which stopped its fling.
        let motion = std::mem::take(&mut self.scroll_motion);
        match handed {
            Some(g) if g.holds().is_some() => {
                let mine = g.holds().is_some_and(|(began, _)| began == motion.began);
                Some(crate::compositor::HandedGesture(
                    g,
                    keeps,
                    (mine && !keeps).then_some(motion),
                ))
            }
            other if motion.lifted.is_some() && motion.to.is_some() => Some(crate::compositor::HandedGesture(
                other.unwrap_or_default(),
                false,
                Some(motion),
            )),
            other => other.map(|g| crate::compositor::HandedGesture(g, keeps, None)),
        }
    }

    /// Whether a scroll gesture may reach node `i` now, by one rule for
    /// what it latched to and what it walks up to: shown, not below the
    /// top modal layer, and passing a gesture on.
    fn reaches_scroll(&self, frame: &Frame, i: usize) -> bool {
        frame.shown(i) && !self.layers.blocked(frame, i) && frame.behaviour(i).is_none_or(|b| Reach::Gesture.passes(b))
    }

    /// Whether a gesture latched to node `i` goes on there: reached, and
    /// still a container a user scrolls.
    fn keeps_latch(&self, frame: &Frame, i: usize) -> bool {
        self.reaches_scroll(frame, i)
            && frame
                .node(i)
                .and_then(laid_scroll)
                .is_some_and(|s| s.user_scroll() != (false, false))
    }

    /// The scroll gesture `whose` latches: the wheel's, or a contact's pan's.
    fn latch_of(&mut self, whose: PointerId) -> Option<&mut crate::compositor::WheelGesture<Held>> {
        match whose {
            PointerId::Mouse => Some(&mut self.scroll_latch),
            PointerId::Contact(_) => self.pointers.iter_mut().find(|p| p.id == whose).map(|p| &mut p.latch),
        }
    }

    /// Scroll by `(dx, dy)` what takes it from node `h` up, the pointer at
    /// `step.point` on screen: a wheel handler, else a container, as Chrome
    /// scrolls. A gesture stays latched to the container that took its
    /// first event, even once it cannot go on, by the rules the compositor
    /// latches by ([`crate::compositor::WheelGesture`]), each in `whose`
    /// gesture; a pan is one gesture from its contact down. A new one starts at the innermost container that can
    /// still scroll that way, passing those at their end to the one around
    /// them. Layers whose owner it holds and that take scrolls are asked
    /// to close.
    fn scroll_from(
        &mut self,
        frame: &Frame,
        h: usize,
        step: crate::compositor::WheelStep,
        dx: f32,
        dy: f32,
        whose: PointerId,
    ) -> Outcome {
        let at = step.point;
        // The compositor's rules, the same functions: what can move that
        // way, and what takes it at all (held against its edge).
        let along_of = |n: &crate::layout::FrameNode| {
            if n.look.text.direction == crate::style::Direction::Rtl {
                -dx
            } else {
                dx
            }
        };
        let all = |n: &crate::layout::FrameNode| motion::units2((along_of(n), dy));
        // Asked the way it mostly goes first, then all of it.
        let main = |n: &crate::layout::FrameNode| crate::compositor::main_way(all(n));
        let can_scroll = |i: usize, way: &dyn Fn(&crate::layout::FrameNode) -> motion::Exact| {
            frame.node(i).is_some_and(|n| {
                laid_scroll(n).is_some_and(|s| crate::compositor::wheel_moves(s.pos, s.user_range(), way(n)))
            })
        };
        let takes = |i: usize, way: &dyn Fn(&crate::layout::FrameNode) -> motion::Exact| {
            frame
                .node(i)
                .is_some_and(|n| laid_scroll(n).is_some_and(|s| crate::compositor::wheel_takes(s.user_range(), way(n))))
        };
        // The innermost container under it: moved onto another, a notched
        // wheel's turns are a new gesture.
        let under = frame
            .ancestors(h)
            .filter_map(|i| frame.node(i))
            .find(|n| laid_scroll(n).is_some_and(|s| s.user_scroll() != (false, false)))
            .map(|n| crate::compositor::NodeKey::of(n.id));
        let held = self
            .latch_of(whose)
            .and_then(|l| l.held(&step, || Some(under)))
            .map(|held| held.find(frame));
        // What it latched to takes it while input could still reach it
        // ([`Self::reaches_scroll`]): a modal opened over a list mid-gesture
        // ends its gesture there.
        let latched = held.flatten().filter(|&i| self.keeps_latch(frame, i));
        if held.is_some()
            && latched.is_none()
            && let Some(l) = self.latch_of(whose)
        {
            l.end();
        }
        // A gesture's reach: a disabled or unavailable node's own handler
        // does not run (a number field disabled since the frame it came
        // under), and it passes the wheel on up.
        let wheel = |i: usize| {
            frame
                .behaviour(i)
                .filter(|b| Reach::Gesture.runs_on(b))
                .and_then(|b| b.handlers.wheel.clone())
        };
        // Remember the first container that can scroll, then keep bubbling
        // the wheel before applying that default. An ancestor can consume
        // the event even when the container can move.
        let mut target = latched;
        // By the same rule: what went down before a modal opened (a pan's
        // contact) finds nothing below it.
        for i in frame.ancestors(h).filter(|&i| self.reaches_scroll(frame, i)) {
            if let Some(f) = wheel(i) {
                let ((x, y), bounds) = self.shown(frame).event(i, at);
                let consumed = f(&crate::events::WheelEvent {
                    x,
                    y,
                    dx,
                    dy,
                    bounds,
                    modifiers: self.modifiers,
                });
                if consumed {
                    return Outcome::redraw();
                }
            }
            if target.is_none() && can_scroll(i, &main) {
                target = Some(i);
                if whose != PointerId::Mouse {
                    break;
                }
            }
        }
        // None can move that way: the innermost that scrolls along that
        // axis takes it against its edge, as the compositor's route has it;
        // where none does, what moves the way it goes least.
        if target.is_none() {
            let over = || frame.ancestors(h).filter(|&i| self.reaches_scroll(frame, i));
            target = over()
                .find(|&i| takes(i, &main))
                .or_else(|| over().find(|&i| can_scroll(i, &all)))
                .or_else(|| over().find(|&i| takes(i, &all)));
        }
        let Some((i, node)) = target.and_then(|i| Some((i, frame.node(i)?))) else {
            return Outcome::default();
        };
        // What the user scrolls again no longer glides by itself.
        if self.glides(frame, i) {
            self.stop_glide();
        }
        let to = Held::of(frame, i);
        if let Some(l) = self.latch_of(whose) {
            l.went(&step, under, to, latched.is_some());
        }
        let Some(scroll) = laid_scroll(node) else {
            return Outcome::default();
        };
        let range = scroll.user_range();
        // A precise gesture's motion, as the compositor keeps it: its fling
        // at the lift is the same whichever side took the lift.
        if whose == PointerId::Mouse
            && step.precise
            && let Some((began, _)) = self.scroll_latch.holds()
        {
            let to = crate::compositor::HitTarget {
                key: crate::compositor::NodeKey::of(node.id),
                slot: frame.address(i),
                owner: owner_of(frame, i),
            };
            self.scroll_motion.record(
                began,
                step.time,
                range.admitted(motion::units2((dx, dy))),
                step.phase.lifted(),
                to,
            );
        }
        // Offsets run from the inline start: a right-to-left container
        // scrolls further as the content moves right.
        let along = if node.look.text.direction == crate::style::Direction::Rtl {
            -dx
        } else {
            dx
        };
        // Exactly ([`crate::compositor::motion`]): the router handed the
        // step on in whole units.
        let step = motion::units2((along, dy));
        let next = range.clamp(motion::add2(scroll.pos, step));
        if next == scroll.pos {
            // Against its edge: along an axis it scrolls it took the wheel
            // all the same, so a handle's overlay scrollbar shows, but
            // nothing moves, so nothing is dismissed; along one it does not
            // scroll (a latched list's sideways step) it took nothing.
            if !takes(i, &all) {
                return Outcome::default();
            }
            if let Some(Holder::Handle(h)) = Holder::of(frame, i) {
                h.wheel((0, 0));
            }
            self.shows_scrollbar(frame, i);
            return Outcome::redraw();
        }
        // Its own scroll: a displacement on where the UI holds it.
        self.scroll_by(frame, i, motion::sub2(next, scroll.pos), true);
        Outcome::redraw().merge(self.dismiss_scrolled(frame, i))
    }

    /// A finger or a pen touched, moved, lifted or was taken away
    /// ([`crate::gesture`]); each contact is a pointer of its own, as
    /// Chrome's pointer events have them, with its own press, capture and
    /// gesture. A tap presses and clicks, as it lifts, the node under where
    /// it went down in the frame as it is then (one target for all of it,
    /// as Chrome's `GestureTap`), after asking the layers it is outside of
    /// to close (a finger dismisses once it is a tap, so a pan or a long
    /// press does not; a pen as it goes down, as a mouse does); a long
    /// press runs the nearest `on_long_press`, else `on_secondary_click`, and
    /// on a text input or an area's text nearer than those selects in it
    /// ([`Self::hold_text`], [`Self::hold_area`]); a
    /// pan drags a node that takes drags, else scrolls. A contact that goes
    /// down beside another makes neither a tap nor a long press (Chrome's
    /// `CancelTaps`); each may still drag, and the first to pan scrolls.
    pub(crate) fn touch(&mut self, frame: &Frame, text: &mut TextSystem, ev: &TouchEvent) -> Outcome {
        self.take_in(frame);
        let cancelled = self.cancel_lost(frame);
        acts_by(Modality::Pointer);
        let out = match ev.phase {
            TouchPhase::Started => self.contact_down(frame, ev),
            TouchPhase::Moved => match self
                .held_moved(frame, text, ev)
                .or_else(|| self.area_moved(frame, text, ev))
                .or_else(|| self.handle_moved(frame, text, ev))
            {
                Some(out) => out,
                None => self.contact_moved(frame, ev),
            },
            TouchPhase::Ended => self.contact_up(frame, text, ev),
            TouchPhase::Cancelled => self.contact_cancelled(frame, ev),
        };
        cancelled.merge(out)
    }

    /// The raw touch handler contact `id` captured, as the frame has it
    /// now (lost since, it was cancelled before this).
    fn raw_of(&mut self, frame: &Frame, id: PointerId) -> Option<crate::element::Handler<TouchEvent>> {
        let shown = Shown::new(frame, self.shown.as_deref(), &self.hit_keys);
        let p = self.pointers.iter_mut().find(|p| p.id == id)?;
        let g = p.raw.as_mut()?;
        g.live(frame, &shown, touch_of)?;
        Some(std::rc::Rc::clone(&g.handler))
    }

    /// Cancel what any pointer holds on a node that has gone since (the
    /// frame was rebuilt without it), been disabled, by itself or by an
    /// ancestor, been made unavailable, or lost its handler: its drag gets
    /// [`DragPhase::Cancel`] and its raw touch handler
    /// [`TouchPhase::Cancelled`], once, through the handler it was last
    /// found with, so that it lets go; nothing reaches either after. Each
    /// pointer is cancelled only for what it held. A node a pointer went
    /// down on that has gone is no longer pressed nor clicked by it, though
    /// one made again with the same key comes; a text selection in a field
    /// gone or disabled stops.
    fn cancel_lost(&mut self, frame: &Frame) -> Outcome {
        self.keep_area(frame);
        let mut out = Outcome::default();
        let mut unpressed = self.unkeep(|k| k.node.find(frame).is_none_or(|i| disabled(frame, i)));
        for k in 0..self.pointers.len() {
            let Some(p) = self.pointers.get_mut(k) else { break };
            if p.selecting
                .as_ref()
                .is_some_and(|s| s.find(frame).is_none_or(|i| disabled(frame, i)))
            {
                p.selecting = None;
            }
            if p.hit
                .as_ref()
                .and_then(|h| h.find(frame))
                .is_none_or(|i| disabled(frame, i))
            {
                p.holds_selected = None;
            }
            unpressed |= p.lose(|h| h.find(frame).is_none());
            let shown = Shown::new(frame, self.shown.as_deref(), &self.hit_keys);
            let drag = p.drag.take_if(|g| g.live(frame, &shown, drag_of).is_none());
            let raw = p.raw.take_if(|g| g.live(frame, &shown, touch_of).is_none());
            let (id, contact, kind, last, on_control) = (p.id, p.contact(), p.kind, p.last, p.on_control);
            if let Some(mut grip) = drag {
                out = out.merge(self.cancel_drag(frame, &mut grip, last, id, kind, on_control));
            }
            if let Some(grip) = raw {
                (grip.handler)(&TouchEvent {
                    id: contact,
                    kind,
                    phase: TouchPhase::Cancelled,
                    x: last.0,
                    y: last.1,
                });
                out = out.merge(Outcome::by(format!("touch cancel -> {}", grip.label(frame))));
            }
        }
        if unpressed {
            self.write_pressed(frame);
            out = out.merge(Outcome::redraw());
        }
        out
    }

    /// The pointers `which` picks let go of all they hold, as Chrome's
    /// `pointercancel` and `lostpointercapture`: each drag gets
    /// [`DragPhase::Cancel`] and each raw touch handler
    /// [`TouchPhase::Cancelled`], once, where the pointer was last; they
    /// show pressed no more, and their releases do nothing.
    fn let_go(&mut self, frame: &Frame, which: impl Fn(&Pointer) -> bool) -> Outcome {
        if !self.pointers.iter().any(&which) {
            return Outcome::default();
        }
        let (gone, kept): (Vec<Pointer>, Vec<Pointer>) =
            std::mem::take(&mut self.pointers).into_iter().partition(which);
        self.pointers = kept;
        self.write_pressed(frame);
        let mut out = Outcome::redraw();
        for mut p in gone {
            self.end_area_press(p.id);
            if let Some(grip) = p.drag.as_mut() {
                out = out.merge(self.cancel_drag(frame, grip, p.last, p.id, p.kind, p.on_control));
            }
            let contact = p.contact();
            if let Some(grip) = p.raw.as_mut() {
                grip.live(frame, &self.shown(frame), touch_of);
                (grip.handler)(&TouchEvent {
                    id: contact,
                    kind: p.kind,
                    phase: TouchPhase::Cancelled,
                    x: p.last.0,
                    y: p.last.1,
                });
                out = out.merge(Outcome::by(format!("touch cancel -> {}", grip.label(frame))));
            }
        }
        out
    }

    /// Whether a pointer, a finger or a trackpad drags or touches a node of
    /// the owners `picked` picks.
    pub(crate) fn drags_in(&self, picked: &dyn Fn(crate::reactive::OwnerId) -> bool) -> bool {
        let held = |node: &Held| node.owner.is_some_and(picked);
        self.pointers
            .iter()
            .any(|p| p.drag.as_ref().is_some_and(|g| held(&g.node)) || p.raw.as_ref().is_some_and(|g| held(&g.node)))
            || self
                .wheel_drag
                .as_ref()
                .is_some_and(|w| !w.lifted && held(&w.grip.node))
    }

    /// The component instances `leaving` picks are about to be disposed
    /// (unmounted by the resolve that ran): each capture a node of theirs
    /// holds, a drag or a raw touch, gets its cancel now, its handler run
    /// while its instance is alive (it may let go of what it shares with
    /// others, a splitter's partner handle), in `frame`, the last that held
    /// those nodes. Their nodes are no longer pressed, clicked nor
    /// selected in; the pointers stay down.
    pub(crate) fn release_owned(
        &mut self,
        frame: &Frame,
        leaving: &dyn Fn(crate::reactive::OwnerId) -> bool,
    ) -> Outcome {
        let gone = |h: &Held| h.owner.is_some_and(leaving);
        let mut out = Outcome::default();
        let mut unpressed = self.unkeep(|k| gone(&k.node));
        for k in 0..self.pointers.len() {
            let Some(p) = self.pointers.get_mut(k) else { break };
            if p.selecting.as_ref().is_some_and(gone) {
                p.selecting = None;
            }
            unpressed |= p.lose(gone);
            let drag = p.drag.take_if(|g| gone(&g.node));
            let raw = p.raw.take_if(|g| gone(&g.node));
            let (id, contact, kind, last, on_control) = (p.id, p.contact(), p.kind, p.last, p.on_control);
            if let Some(mut grip) = drag {
                out = out.merge(self.cancel_drag(frame, &mut grip, last, id, kind, on_control));
            }
            if let Some(grip) = raw {
                (grip.handler)(&TouchEvent {
                    id: contact,
                    kind,
                    phase: TouchPhase::Cancelled,
                    x: last.0,
                    y: last.1,
                });
                out = out.merge(Outcome::by(format!("touch cancel -> {}", grip.label(frame))));
            }
        }
        if unpressed {
            self.write_pressed(frame);
            out = out.merge(Outcome::redraw());
        }
        out
    }

    /// Whether node `i` of `frame` is captured by a pointer other than
    /// `id`: another pointer's drag or raw touch holds it or a node of its
    /// capture group, whichever this one would take of it. One pointer
    /// captures a node at a time, as Chrome's pointer capture: another
    /// pressing it meanwhile gets nothing of it, its drag nor its touch,
    /// unless it takes several ([`crate::Div::multi_pointer`]).
    fn captured(&self, frame: &Frame, i: usize, id: PointerId) -> bool {
        let Some(b) = frame.behaviour(i) else {
            return false;
        };
        if b.handlers.multi_pointer {
            return false;
        }
        let group = b.handlers.capture_group;
        self.pointers.iter().filter(|p| p.id != id).any(|p| {
            p.drag.as_ref().is_some_and(|g| g.holds(frame, i, group))
                || p.raw.as_ref().is_some_and(|g| g.holds(frame, i, group))
        })
    }

    /// The window lost the keyboard focus: every pointer down lets go of
    /// all it holds, once (`Self::let_go`), as Chrome cancels pointers
    /// (`pointercancel`, `lostpointercapture`) when its window loses focus
    /// or capture; nothing shows pressed, and a release after clicks
    /// nothing.
    pub fn blur(&mut self, frame: &Frame) -> Outcome {
        self.take_in(frame);
        self.let_go(frame, |_| true)
    }

    /// Give the drag `grip` holds its [`DragPhase::Cancel`] at screen point
    /// `at`, with its node's box as the frame has it now (gone, as it last
    /// was), at the point where the frame has it for that node.
    fn cancel_drag(
        &self,
        frame: &Frame,
        grip: &mut Grip<DragEvent>,
        at: (f32, f32),
        pointer: PointerId,
        kind: PointerKind,
        on_control: bool,
    ) -> Outcome {
        let shown = self.shown(frame);
        let bounds = grip.bounds_in(frame, &shown);
        let (x, y) = match grip.node.find(frame) {
            Some(i) => shown.to_node(i, at),
            None => at,
        };
        (grip.handler)(&DragEvent {
            x,
            y,
            window_position: at,
            bounds,
            phase: DragPhase::Cancel,
            pointer,
            kind,
            on_control,
            count: self.clicks_of(pointer),
        });
        Outcome::by(format!("drag cancel -> {}", grip.label(frame)))
    }

    fn modal_id(&self, frame: &Frame) -> Option<NodeId> {
        let entry = self.layers.entries.get(self.layers.modal?)?;
        Some(frame.node(entry.node)?.id)
    }

    /// A contact went down: a pointer of its own, pressing what is under
    /// it, its raw phases captured by the nearest `on_touch` there.
    fn contact_down(&mut self, frame: &Frame, ev: &TouchEvent) -> Outcome {
        let id = PointerId::Contact(ev.id);
        if self.pointers.iter().any(|p| p.id == id) {
            return Outcome::default();
        }
        let (x, y) = (ev.x, ev.y);
        let (h, ..) = self.locate(frame, x, y);
        // Its raw phases go to the nearest `on_touch` where it went down,
        // found now and kept for its later phases whatever is under it
        // then (a captured pointer); `Ended` once what it turned out to be
        // has run.
        let raw = h
            .and_then(|h| Reach::Gesture.target(frame, h, |b| b.handlers.touch.is_some()))
            .filter(|&i| !self.captured(frame, i, id))
            .and_then(|i| Grip::of(frame, &self.shown(frame), i, touch_of));
        if let Some(g) = &raw {
            (g.handler)(ev);
        }
        let menu = crate::text_menu::open().is_some() || self.away.is_some();
        // A pen dismisses as it goes down, as a mouse does; a finger only
        // once it is a tap (a pan or a long press does not).
        let outside = if ev.kind == PointerKind::Pen {
            self.dismiss_outside(frame, h, self.outside_at(x, y, ev.kind, PointerButton::Primary))
        } else {
            Outcome::default()
        };
        let mut gesture = crate::gesture::Press::down(ev.kind, x, y, clock_now());
        let grab = self.handle_at(frame, h, (x, y));
        // A mouse and a pen point; a finger beside a small control is on it.
        let aim = h
            .filter(|_| ev.kind == PointerKind::Touch && grab.is_none())
            .and_then(|h| self.beside(frame, h, (x, y)));
        // Beside another contact, none of them is a tap or a long press,
        // but for contacts on controls of their own.
        let on = aim.or(h).and_then(|h| touch::control(frame, h));
        let mut beside = false;
        for p in &mut self.pointers {
            let its = p.pressed(frame).and_then(|h| touch::control(frame, h));
            let Some(g) = p.gesture.as_mut() else { continue };
            if on.is_some() && its.is_some() && on != its {
                continue;
            }
            g.not_single();
            p.slides = false;
            beside = true;
        }
        // One that stops what glided under it is no tap either.
        let pans = h.or_else(|| self.scroller_at(frame, (x, y)));
        let caught = pans.is_some_and(|h| self.catch_glide(frame, h));
        if beside || caught {
            gesture.not_single();
        }
        // The long press's own delay, if its node asks for one.
        let after = h
            .filter(|&h| Self::held_input(frame, h).is_none())
            .and_then(|h| Reach::Gesture.target(frame, h, |b| b.handlers.long_press.is_some()))
            .and_then(|i| frame.behaviour(i)?.handlers.long_press_after)
            .unwrap_or(crate::gesture::LONG_PRESS);
        gesture.long_after(after);
        if gesture.waiting() {
            // Wake the frame clock when it would be long.
            crate::clock::after(after, || {});
        }
        let mut p = Pointer::new(id, ev.kind, (x, y));
        p.hit = h.and_then(|h| Held::of(frame, h));
        p.hit_box = h.map(|h| self.box_on_screen(frame, h));
        p.down = p.hit.as_ref().map(|h| std::rc::Rc::clone(&h.above));
        p.pans = p.down.clone().or_else(|| Some(Held::of(frame, pans?)?.above));
        p.grab = grab;
        if let Some(control) = aim.and_then(|i| Held::of(frame, i)) {
            p.aim = touch::Aim::At(control);
        }
        p.pressing = !caught;
        p.shows = self.shows(frame, h);
        match self.gone_at(frame, h, (x, y)) {
            Some(gone) => p.gone_in = gone.within.and_then(|i| frame.node(i)).map(|n| n.id),
            None if pans.is_none() && ev.kind == PointerKind::Touch => p.outside_modal = self.modal_id(frame),
            None => {}
        }
        p.raw = raw;
        p.gesture = Some(gesture);
        p.menu = menu;
        self.pointers.push(p);
        self.write_pressed(frame);
        Outcome::redraw().merge(outside)
    }

    /// The text input a long press on node `h` selects in: the nearest one,
    /// unless a node from `h` up to it has a long press, a secondary click or
    /// a held drag of its own, or an input method is composing in it: what is
    /// composed would take the place of the word.
    fn held_input(frame: &Frame, h: usize) -> Option<usize> {
        if disabled(frame, h) {
            return None;
        }
        for i in frame.ancestors(h) {
            let Some(b) = frame.behaviour(i) else { continue };
            let h = &b.handlers;
            if h.long_press.is_some() || h.secondary_click.is_some() || h.drag_after_long_press {
                return None;
            }
            if let Some(field) = &b.field {
                return field.edit.with_untracked(|e| e.preedit().is_none()).then_some(i);
            }
        }
        None
    }

    /// What a contact held on the text input `i` selects by: the word, and on
    /// macOS and iOS, in one that takes edits, nothing. It holds the caret
    /// there, as UIKit's own fields have it, and two taps select the word.
    fn held_unit(frame: &Frame, i: usize) -> Unit {
        match Self::input_mode(frame, i) {
            Some((mode, _)) if APPLE && !mode.read_only => Unit::Character,
            _ => Unit::Word,
        }
    }

    /// Pointer `k`, held on `h` at `at` on screen into a long press, selects
    /// the `unit` there (a word, or a paragraph) in the text input `i`, or
    /// puts the caret there: by the character, or where there is no word. Its
    /// moves extend it by that, or bring the caret along ([`Self::held_moved`]),
    /// and its lift opens the menu ([`crate::text_menu`]). A password is one
    /// word, so where its words end is not told. `None` when the input does not
    /// take focus.
    fn hold_text(
        &mut self,
        frame: &Frame,
        text: &mut TextSystem,
        (k, h, i): (usize, usize, usize),
        at: (f32, f32),
        unit: Unit,
    ) -> Option<Outcome> {
        let field = frame.behaviour(i)?.field?;
        crate::text_menu::set(None);
        let chain: Vec<usize> = frame.ancestors(h).collect();
        self.apply_press_focus(frame, &chain);
        if focus::focused() != Some(field.focus.id()) {
            return None;
        }
        self.leave_area(None);
        let shown = self.shown(frame);
        let (x, y) = shown.to_node(i, at);
        let unit = match unit {
            Unit::Word if Self::is_secret(frame, i) => Unit::Paragraph,
            unit => unit,
        };
        let whole = (unit == Unit::Paragraph)
            .then(|| self.place_at(frame, text, i, x, y))
            .flatten();
        let selects = shown.field(i).filter(|_| unit != Unit::Character);
        let word = selects.and_then(|f| {
            if let Some(at) = whole {
                let range = field.edit.with_untracked(|e| unit.around(e.text(), at));
                return Some((range.start, range.end));
            }
            let it = input_text(text, &f.content, &f.text, f.area, f.multiline, f.focused, f.scrolled);
            let (from, to) = text.word_at(&f.content, &it.t, it.width, x - it.origin.0, y - it.origin.1)?;
            field.edit.with_untracked(|e| {
                let value = |at| f.offsets.value_offset(e.text(), at);
                Some((value(from), value(to)))
            })
        });
        match word.filter(|(from, to)| from < to) {
            Some((from, to)) => field.edit.update(|e| {
                e.begin(unit, from..to);
                e.give_handles();
            }),
            None => self.place_caret(frame, text, i, x, y),
        }
        let p = self.pointers.get_mut(k)?;
        p.selecting = Held::of(frame, i);
        let holds = match unit {
            Unit::Character => Holds::Caret,
            Unit::Word | Unit::Paragraph => Holds::Selection,
        };
        p.word = Some((field.edit.with_untracked(crate::edit::TextEdit::revision), holds));
        Some(Outcome::by(format!(
            "long press ({:.0},{:.0}) selects in {}",
            at.0,
            at.1,
            label(frame, i)
        )))
    }

    /// A contact that was held on a text input ([`Self::hold_text`]) or took
    /// a handle there moved: the selection follows it. `None` for any other
    /// contact.
    fn held_moved(&mut self, frame: &Frame, text: &mut TextSystem, ev: &TouchEvent) -> Option<Outcome> {
        let id = PointerId::Contact(ev.id);
        let p = self.pointers.iter_mut().find(|p| p.id == id)?;
        p.word?;
        p.last = (ev.x, ev.y);
        if let Some(f) = self.raw_of(frame, id) {
            f(ev);
        }
        let input = self
            .pointers
            .iter()
            .find(|p| p.id == id)
            .and_then(|p| Some((p.selects_in(frame)?, p.selects_at(), p.word?.1)));
        if let Some(((i, field), at, holds)) = input {
            let (x, y) = self.shown(frame).to_node(i, at);
            if let Some(at) = self.place_at(frame, text, i, x, y) {
                reach_held(field, holds, |_| at);
            }
        }
        Some(Outcome::redraw())
    }

    /// The menu for what `field` has selected, where the frame laid out has
    /// it; `None` when it is not a focused input there.
    fn text_menu_of(
        &self,
        frame: &Frame,
        text: &mut TextSystem,
        field: TextField,
    ) -> Option<crate::text_menu::TextMenu> {
        if !field.is_alive() || focus::focused() != Some(field.focus.id()) {
            return None;
        }
        let i = focused_node(frame, field.focus.id()).filter(|&i| !disabled(frame, i))?;
        let (mode, multiline) = Self::input_mode(frame, i)?;
        let f = Shown::new(frame, None, &self.hit_keys).field(i)?;
        let it = input_text(text, &f.content, &f.text, f.area, f.multiline, f.focused, f.scrolled);
        let from = text.caret(&f.content, &it.t, it.width, f.selection.0);
        let to = text.caret(&f.content, &it.t, it.width, f.selection.1);
        // On one line, from one end to the other; on several, the field's width.
        let (left, right) = if (from.y - to.y).abs() < 0.5 {
            (it.origin.0 + from.x.min(to.x), it.origin.0 + from.x.max(to.x))
        } else {
            (f.area.x, f.area.right())
        };
        let (top, bottom) = (it.origin.1 + from.y, it.origin.1 + to.y + to.height);
        let selected = Bounds {
            x: left,
            y: top,
            width: right - left,
            height: bottom - top,
        };
        let window = self.sight(frame);
        let clip = frame.node(i).and_then(|node| frame.window_clip(node));
        let sight = clip.map_or(window, |clip| window.intersect(&clip));
        let seen = area::seen_in(selected, &f.area).and_then(|r| area::seen_in(laid_painted_rect(frame, i, r), &sight));
        let bounds = seen.unwrap_or_default();
        let (revision, selection) = field.edit.with_untracked(|e| (e.revision(), e.selection()));
        Some(crate::text_menu::TextMenu {
            of: MenuOf::Field(FieldMenu {
                field,
                mode,
                multiline,
                revision,
                selection,
            }),
            bounds: match field.edit.with_untracked(crate::edit::TextEdit::has_handles) {
                true => area::within(with_knobs(bounds), &window),
                false => bounds,
            },
            pointer: None,
            by_mouse: false,
            in_sight: seen.is_some(),
        })
    }

    /// Keep the menu open where its selection is laid out, and close it once
    /// the value or the selection it is for is another; whether it changed.
    /// A Select all asked of an area is done first, and the menu is for it.
    /// One put away by a scroll opens again once that rests, no finger on it.
    /// While none of the selection is in sight it is away too, as UIKit's is.
    fn settle_text_menu(&mut self, frame: &Frame, text: &mut TextSystem) -> bool {
        let all = self.select_all_asked(frame);
        let open = crate::text_menu::open();
        if open.is_some() {
            self.away = None;
        }
        let touched = self.pointers.iter().any(|p| p.id != PointerId::Mouse);
        let rests = |since| !touched && clock_now().saturating_sub(since) >= MENU_RESTS;
        let back = self.away.filter(|&(_, since)| rests(since));
        if back.is_some() {
            self.away = None;
        }
        let Some((menu, since)) = open.map(|menu| (menu, clock_now())).or(back) else {
            return all;
        };
        let now = match menu.of {
            MenuOf::Field(f) => self.text_menu_of(frame, text, f.field),
            MenuOf::Area(a) => self.area_menu(frame, text, a.area),
        };
        let now = now
            .filter(|m| all || m.of.is_for(&menu.of))
            .map(|m| crate::text_menu::TextMenu {
                pointer: menu.pointer,
                by_mouse: menu.by_mouse,
                ..m
            });
        // A right click's is where the pointer was, whatever shows.
        let hidden = |m: &crate::text_menu::TextMenu| !m.in_sight && m.pointer.is_none();
        self.away = now.filter(hidden).map(|m| (m, since));
        let now = now.filter(|m| !hidden(m));
        if now == open {
            return false;
        }
        crate::text_menu::set(now);
        true
    }

    /// The node a pan of a contact of `kind` drags, `pan` the way its content
    /// would move, having gone down on `h`; none where something inside it
    /// scrolls that way.
    fn drag_for_pan(&self, frame: &Frame, h: usize, kind: PointerKind, pan: (f32, f32)) -> Option<usize> {
        // A scroll container inside the dragged node that can still scroll
        // the way the finger goes takes the pan first (a list in a drawer
        // scrolls until its edge).
        self.drag_over(frame, h, kind, pan).filter(|&d| {
            !frame
                .ancestors(h)
                .take_while(|&i| i != d)
                .any(|i| can_scroll_toward(frame, i, pan))
        })
    }

    /// The drag node from `h` up that does not leave such a pan to what
    /// scrolls, whatever scrolls inside it.
    fn drag_over(&self, frame: &Frame, h: usize, kind: PointerKind, pan: (f32, f32)) -> Option<usize> {
        // A drag along one axis leaves a pan across it to what scrolls.
        let across = |d: usize| {
            use crate::style::Axis;
            let along = frame.behaviour(d).and_then(|b| b.handlers.drag_along.clone());
            let across = match along.and_then(|along| crate::untracked(|| along(&()))) {
                Some(Axis::Horizontal) => pan.1.abs() >= pan.0.abs(),
                Some(Axis::Vertical) => pan.0.abs() > pan.1.abs(),
                None => false,
            };
            across && self.pan_scrolls(frame, h, pan)
        };
        Reach::Gesture
            .target(frame, h, drags_anywhere)
            .filter(|&d| kind != PointerKind::Touch || !(drags_after_long_press(frame, d) || across(d)))
    }

    /// The node that takes over contact `id`'s pan, going on by `way` from
    /// `h`, where it went down: what the pan latched to can scroll no
    /// farther that way, and nothing else gets this pan, so the drag node
    /// around it, if it takes a pan past that way
    /// ([`crate::Div::takes_pan_past`]).
    fn handover(&self, frame: &Frame, id: PointerId, h: usize, way: (f32, f32)) -> Option<usize> {
        let p = self.pointers.iter().find(|p| p.id == id)?;
        let latched = p.latch.holds()?.1?.find(frame)?;
        if !self.keeps_latch(frame, latched) || self.scrolls_on(frame, latched, way) {
            return None;
        }
        // Only what a pan begun under the finger would drag may take it: a
        // drag node inside what scrolls (a region that never swipes) keeps
        // it there.
        let d = self.drag_over(frame, latched, p.kind, way)?;
        if self.drag_over(frame, h, p.kind, way) != Some(d) {
            return None;
        }
        (takes_past(frame, d, way) && self.reaches_scroll(frame, d) && !self.captured(frame, d, id)).then_some(d)
    }

    /// Whether scroll container `i` can scroll by `way` from where its
    /// holder has it now, what it took in since it was laid out included.
    fn scrolls_on(&self, frame: &Frame, i: usize, way: (f32, f32)) -> bool {
        frame.node(i).is_some_and(|n| {
            laid_scroll(n).is_some_and(|laid| {
                let pos = Holder::of(frame, i).map_or(laid.pos, |holder| holder.now(&self.state, laid));
                let range = crate::layout::Scroll { pos, ..laid }.user_range();
                let along = if n.look.text.direction == crate::style::Direction::Rtl {
                    -way.0
                } else {
                    way.0
                };
                crate::compositor::wheel_moves(range.clamp(pos), range, motion::units2((along, way.1)))
            })
        })
    }

    /// Pointer `id` drags node `i` from `from` on screen, having gone down on
    /// `hit`.
    fn start_drag(
        &mut self,
        frame: &Frame,
        i: usize,
        grip: Grip<DragEvent>,
        (id, kind): (PointerId, PointerKind),
        hit: Option<usize>,
        from: (f32, f32),
    ) {
        let on_control = hit.is_some_and(|h| {
            let chain: Vec<usize> = frame.ancestors(h).collect();
            on_control(frame, chain.iter().copied(), i)
        });
        let (x, y) = self.shown(frame).to_node(i, from);
        let ev = DragEvent {
            x,
            y,
            window_position: from,
            bounds: grip.shown_box,
            phase: DragPhase::Start,
            pointer: id,
            kind,
            on_control,
            count: self.clicks_of(id),
        };
        let claimed = claiming(|| (grip.handler)(&ev));
        if let Some(p) = self.pointers.iter_mut().find(|p| p.id == id) {
            p.on_control = on_control;
            p.drag = Some(grip);
            p.claimed |= claimed;
        }
    }

    /// A contact moved: its raw phase, then its pan (a drag, else a
    /// scroll) once past the slop.
    fn contact_moved(&mut self, frame: &Frame, ev: &TouchEvent) -> Outcome {
        let id = PointerId::Contact(ev.id);
        if let Some(f) = self.raw_of(frame, id) {
            f(ev);
        }
        let (x, y) = (ev.x, ev.y);
        let others_pan = self.pointers.iter().any(|p| p.id != id && p.panning.is_some());
        let Some(k) = self.pointers.iter().position(|p| p.id == id) else {
            return Outcome::default();
        };
        let Some(p) = self.pointers.get_mut(k) else {
            return Outcome::default();
        };
        let past = p.gesture.as_mut().and_then(|g| g.moved(x, y)) == Some(Gesture::PanStart);
        let began = (past || p.slides) && p.drag.is_none();
        let mut delta = (p.last.0 - x, p.last.1 - y);
        p.last = (x, y);
        if p.long {
            // Held into a long press: it slides to where it lifts.
            let (dx, dy) = (x - p.start.0, y - p.start.1);
            if p.over.is_none() && dx.hypot(dy) <= crate::gesture::SLOP {
                return Outcome::default();
            }
            return self.slide(frame, k, (x, y));
        }
        let (start, kind) = (p.start, p.kind);
        let hit = p.from(frame);
        let mut out = Outcome::default();
        if began {
            let pan = (start.0 - x, start.1 - y);
            let drags = hit.and_then(|h| self.drag_for_pan(frame, h, kind, pan));
            // A finger from a node's edge away from it drags that node's
            // edge drag ahead of everything inside.
            let edge = (kind == PointerKind::Touch)
                .then(|| {
                    hit.and_then(|h| edge_drag_at(frame, &self.shown(frame), h, start, (x - start.0, y - start.1)))
                })
                .flatten();
            let drags = edge.or(drags);
            // On a control, with nothing to scroll or drag that way: it
            // presses that still, while it is near it.
            let pressed = self.pointers.get(k).and_then(|p| p.pressed(frame));
            let slides = drags.is_none()
                && pressed.is_some_and(|h| touch::control(frame, h).is_some())
                && hit.is_some_and(|h| !self.pan_scrolls(frame, h, pan));
            let near = slides && self.pointers.get(k).is_some_and(|p| self.presses(frame, p, (x, y)));
            // Captured by another pointer: it drags nothing there.
            let free = drags.filter(|&d| !self.captured(frame, d, id));
            // What it drags by a part that is a control, a slider by its
            // thumb, stays pressed until it is let go; not when what is
            // around it takes the drag from its edge.
            let grips = free
                .filter(|_| edge.is_none())
                .zip(pressed)
                .is_some_and(|(d, h)| touch::drags_control(frame, h, d));
            if let Some(p) = self.pointers.get_mut(k) {
                let one = p.gesture.is_some_and(|g| g.single);
                p.slides = slides && one;
                p.pressing = near && one || p.pressing && grips;
                if p.pressing {
                    p.shows.now();
                }
            }
            self.write_pressed(frame);
            if slides {
                return Outcome::redraw();
            }
            if drags.is_some() && free.is_none() {
                return Outcome::redraw();
            }
            match free.and_then(|i| Some((i, Grip::of(frame, &self.shown(frame), i, drag_of)?))) {
                Some((i, grip)) => self.start_drag(frame, i, grip, (id, kind), hit, start),
                // The first contact to pan scrolls; one beside it does not
                // scroll the same content again.
                None if !others_pan => {
                    if let Some(p) = self.pointers.iter_mut().find(|p| p.id == id) {
                        p.panning = Some(main_axis(pan));
                    }
                    // The pan scrolls from where it went down.
                    delta = (start.0 - x, start.1 - y);
                }
                None => {}
            }
            out = Outcome::redraw();
        }
        // What a finger scrolls can go no farther the way it goes: a node
        // around it that takes a pan past that way ([`Self::handover`])
        // drags from where the finger was, until it lifts.
        let along = self.pointers.iter().find(|p| p.id == id).and_then(|p| p.panning);
        if let (Some(along), Some(h), PointerKind::Touch) = (along, hit, kind) {
            let way = match along {
                crate::style::Axis::Horizontal => (delta.0, 0.0),
                crate::style::Axis::Vertical => (0.0, delta.1),
            };
            if way != (0.0, 0.0)
                && let Some((i, grip)) = self
                    .handover(frame, id, h, way)
                    .and_then(|i| Some((i, Grip::of(frame, &self.shown(frame), i, drag_of)?)))
            {
                if let Some(p) = self.pointers.iter_mut().find(|p| p.id == id) {
                    p.panning = None;
                    p.latch.end();
                }
                self.start_drag(frame, i, grip, (id, kind), hit, (x + delta.0, y + delta.1));
                out = out.merge(Outcome::redraw());
            }
        }
        let Some(p) = self.pointers.iter_mut().find(|p| p.id == id) else {
            return out;
        };
        let on_control = p.on_control;
        let panning = p.panning.is_some();
        let press = p.press;
        if panning {
            p.pulled.record(crate::clock::current_nanos(), delta);
        }
        // Lost since (gone or disabled): cancelled before this.
        let shown = Shown::new(frame, self.shown.as_deref(), &self.hit_keys);
        let drag = p.drag.as_mut().and_then(|g| {
            let i = g.live(frame, &shown, drag_of)?;
            Some((i, std::rc::Rc::clone(&g.handler), g.shown_box))
        });
        if let Some((i, f, bounds)) = drag {
            let shown = self.shown(frame);
            let (fx, fy) = shown.to_node(i, (x, y));
            let seen = shown.local(i, (x, y));
            let ev = DragEvent {
                x: fx,
                y: fy,
                window_position: (x, y),
                bounds,
                phase: DragPhase::Move,
                pointer: id,
                kind,
                on_control,
                count: self.clicks_of(id),
            };
            let claimed = claiming(|| f(&ev));
            if let Some(p) = self.pointers.iter_mut().find(|p| p.id == id) {
                p.seen = seen;
                p.claimed |= claimed;
            }
            out = out.merge(Outcome::redraw());
        } else if panning && let Some(h) = hit {
            // A pan is one gesture from its contact down to its lift: its
            // moves are the fingers', the press its identity.
            let step = crate::compositor::WheelStep {
                point: (x, y),
                time: crate::clock::current_nanos(),
                precise: true,
                phase: crate::compositor::WheelPhase::Changed,
                gesture: Some(press),
            };
            out = out.merge(self.scroll_from(frame, h, step, delta.0, delta.1, id));
        }
        out
    }

    /// A contact lifted: what it turned out to be (the end of its drag, a
    /// release after its long press, a tap), then its raw `Ended`.
    fn contact_up(&mut self, frame: &Frame, text: &mut TextSystem, ev: &TouchEvent) -> Outcome {
        let id = PointerId::Contact(ev.id);
        let raw = self.raw_of(frame, id);
        let Some(k) = self.pointers.iter().position(|p| p.id == id) else {
            return Outcome::default();
        };
        let mut p = self.pointers.remove(k);
        let (x, y) = (ev.x, ev.y);
        let gesture = p.gesture.as_mut().map(|g| g.up(x, y));
        let slid = p.slides && self.presses(frame, &p, (x, y));
        if let Some(Gesture::Tap { x, y }) = gesture {
            self.keep_press(frame, &p, (x, y));
        } else if slid {
            self.keep_press(frame, &p, p.start);
        }
        self.write_pressed(frame);
        let out = if let Some(grip) = p.drag.as_mut() {
            if let Some(i) = grip.live(frame, &self.shown(frame), drag_of) {
                let (fx, fy) = self.shown(frame).to_node(i, (x, y));
                (grip.handler)(&DragEvent {
                    x: fx,
                    y: fy,
                    window_position: (x, y),
                    bounds: grip.shown_box,
                    phase: DragPhase::End,
                    pointer: p.id,
                    kind: p.kind,
                    on_control: p.on_control,
                    count: p.clicks,
                });
            }
            Outcome::redraw()
        } else if let Some((_, holds)) = p.word {
            self.stop_autoscroll();
            // The caret put somewhere is for typing: a tap at it opens the
            // menu. In an empty input there is only something to paste.
            let offered = |f: &TextField| holds != Holds::Caret || f.edit.with_untracked(|e| e.text().is_empty());
            let field = p.selects_in(frame).map(|(_, f)| f).filter(offered);
            crate::text_menu::set(field.and_then(|f| self.text_menu_of(frame, text, f)));
            Outcome::redraw()
        } else if let Some(area) = self.selecting_area(id) {
            self.end_area_press(id);
            crate::text_menu::set(self.area_menu(frame, text, area));
            Outcome::redraw()
        } else if p.long {
            // A long press lifted elsewhere: a release there (a context
            // menu's item picked by the same contact). Not where it was
            // held: a menu opens under the finger at the window's edges.
            let pressed_at = p.hit.as_ref().and_then(|h| h.find(frame));
            let slid = p.over.is_some() || (x - p.start.0).hypot(y - p.start.1) > crate::gesture::SLOP;
            match self.locate(frame, x, y) {
                (Some(h), ..) if slid => Outcome::redraw().merge(self.release_at(frame, h, x, y, pressed_at)),
                _ => Outcome::redraw(),
            }
        } else if let Some(Gesture::Tap { x, y }) = gesture {
            let h = self.locate(frame, x, y).0;
            match self.tap_handle(frame, text, h, (p.grab, p.menu)) {
                Some(out) => out,
                None => self.tap(frame, text, ev, (x, y), &p),
            }
        } else if slid {
            self.tap(frame, text, ev, p.start, &p)
        } else if p.panning.is_some() {
            self.glide_from(frame, &p);
            Outcome::redraw()
        } else {
            Outcome::redraw()
        };
        if let Some(f) = raw {
            f(ev);
        }
        out
    }

    /// The contact of `ev` tapped at `at`, having gone down on the node at
    /// `down` (gone since, or not). A tap is one gesture, recognised as it
    /// lifts and hit tested once, as Chrome's `GestureTap`: its focus,
    /// caret, mouse down, drag start and end, and click all go to the node
    /// under the tap point in the frame as it is now (above the top modal
    /// layer, by the reach rules), when that is the node it went down on or
    /// one above it: one that took the place of what it went down on, or
    /// came over it, gets nothing (Chrome sends the tap's click to what
    /// the down and up targets share; a child removed under the finger
    /// leaves the tap to its parent). It is a press and release of that
    /// contact's own: no other pointer's press, drag or claim is touched.
    ///
    /// A finger that went down beside a control taps that, at a point in it,
    /// or nothing once it is out of reach ([`touch`]).
    fn tap(
        &mut self,
        frame: &Frame,
        text: &mut TextSystem,
        ev: &TouchEvent,
        at: (f32, f32),
        contact: &Pointer,
    ) -> Outcome {
        let (x, y) = match &contact.aim {
            touch::Aim::Exact => self.carried(frame, contact, at),
            touch::Aim::At(control) => {
                let point = control.find(frame).and_then(|i| self.tap_beside(frame, i, at));
                let Some(point) = point else { return Outcome::redraw() };
                point
            }
            touch::Aim::Gone => return Outcome::redraw(),
        };
        let exact = matches!(contact.aim, touch::Aim::Exact);
        let (down, held) = (contact.down.as_ref(), contact.hit.as_ref());
        let gone = held.is_none();
        let (h, ..) = self.locate(frame, x, y);
        // No target to press or click. A tap in the blocked area still
        // requests dismissal, unless a different modal took its place.
        if h.is_none() && contact.outside_modal.is_some() && contact.outside_modal == self.modal_id(frame) {
            let press = self.outside_at(x, y, ev.kind, PointerButton::Primary);
            return Outcome::redraw().merge(self.dismiss_outside(frame, None, press));
        }
        let on_its_own = h
            .and_then(|h| frame.node(h))
            .is_some_and(|n| down.is_some_and(|d| covers(n.id, d, gone)));
        if exact && !on_its_own {
            // What it went down on is gone: nothing is tapped, and the
            // innermost node left of those that was in says which layers the
            // tap is outside of. One below the top modal layer says nothing:
            // that layer opened after the finger went down.
            let lost = held.and_then(|held| held.find(frame)).is_none();
            let left = contact
                .gone_in
                .or_else(|| down?.iter().copied().find(|&id| frame.index_of(id).is_some()))
                .and_then(|id| frame.index_of(id))
                .filter(|&i| lost && ev.kind == PointerKind::Touch && !self.layers.blocked(frame, i));
            let Some(left) = left else { return Outcome::redraw() };
            let press = self.outside_at(x, y, ev.kind, PointerButton::Primary);
            return Outcome::redraw().merge(self.dismiss_outside(frame, Some(left), press));
        }
        let id = PointerId::Contact(ev.id);
        let count = self.count_tap(contact, (x, y));
        let selected = h.and_then(|h| self.menu_of_tapped(frame, text, h, (x, y)));
        // A pen was asked as it went down.
        let outside = if ev.kind == PointerKind::Pen {
            Outcome::default()
        } else {
            self.dismiss_outside(frame, h, self.outside_at(x, y, ev.kind, PointerButton::Primary))
        };
        if count > 1
            && let Some(h) = h
            && let Some(out) = self.select_tapped(frame, text, h, (id, ev.kind), (x, y), Unit::of_clicks(count))
        {
            return out.merge(outside);
        }
        // A tap on what is selected leaves it, and shows its menu or puts
        // that away.
        if let Some(menu) = selected {
            self.away = None;
            crate::text_menu::set((!contact.menu).then_some(menu));
            return Outcome::by(format!("tap ({x:.0},{y:.0}) on the selection")).merge(outside);
        }
        self.pointers.push(Pointer::new(id, ev.kind, (x, y)));
        let pressed = self.press_primary(frame, text, id, x, y);
        // Its click is the contact's: from where it went down, while that
        // is there; gone, from what is left above it, under the tap.
        if exact && let Some(p) = self.pointers.iter_mut().find(|p| p.id == id) {
            p.down = down.cloned();
            if let Some(held) = held {
                p.hit = Some(held.clone());
            }
        }
        let up = self.release(frame, id, x, y);
        up.merge(outside).merge(pressed)
    }

    /// The count of `contact`'s tap at `at` in a run of taps
    /// ([`crate::gesture::DOUBLE_TAP`]).
    fn count_tap(&mut self, contact: &Pointer, at: (f32, f32)) -> u32 {
        use crate::gesture::{DOUBLE_TAP, DOUBLE_TAP_RADIUS};
        let count = match (self.tapped, contact.gesture) {
            (Some((lifted, was, count)), Some(g))
                if g.since.saturating_sub(lifted) <= DOUBLE_TAP
                    && (at.0 - was.0).hypot(at.1 - was.1) <= DOUBLE_TAP_RADIUS =>
            {
                count.saturating_add(1)
            }
            _ => 1,
        };
        self.tapped = Some((clock_now(), at, count));
        count
    }

    /// The menu for what is selected, when a tap on node `h` at `at` on
    /// screen is on that: inside the selection of a text input that has the
    /// focus or of an area, or at the input's caret.
    fn menu_of_tapped(
        &self,
        frame: &Frame,
        text: &mut TextSystem,
        h: usize,
        at: (f32, f32),
    ) -> Option<crate::text_menu::TextMenu> {
        let Some(i) = Self::held_input(frame, h) else {
            let area = self.tap_is_on_selection(frame, text, h, at)?;
            return self.area_menu(frame, text, area);
        };
        let field = frame.behaviour(i)?.field?;
        if focus::focused() != Some(field.focus.id()) {
            return None;
        }
        let (x, y) = self.shown(frame).to_node(i, at);
        let caret = self.place_at(frame, text, i, x, y)?.caret;
        let (from, to) = field.edit.with_untracked(crate::edit::TextEdit::selection);
        let on = (from < caret && caret < to) || (from == to && caret == from);
        on.then(|| self.text_menu_of(frame, text, field)).flatten()
    }

    /// A second tap in a run, on node `h` at `at` on screen, selects the word
    /// there and a third the paragraph, in a text input or an area, and the
    /// menu opens. `None` where the tap is a control's or there is no text.
    fn select_tapped(
        &mut self,
        frame: &Frame,
        text: &mut TextSystem,
        h: usize,
        (id, kind): (PointerId, PointerKind),
        at: (f32, f32),
        unit: Unit,
    ) -> Option<Outcome> {
        if let Some(i) = Self::held_input(frame, h) {
            let field = frame.behaviour(i)?.field?;
            let k = self.pointers.len();
            self.pointers.push(Pointer::new(id, kind, at));
            let held = self.hold_text(frame, text, (k, h, i), at, unit);
            self.pointers.retain(|p| p.id != id);
            held?;
            crate::text_menu::set(self.text_menu_of(frame, text, field));
        } else {
            let clicks = frame
                .ancestors(h)
                .filter_map(|i| frame.behaviour(i))
                .any(|b| b.handlers.click.is_some());
            if clicks {
                return None;
            }
            self.hold_area(frame, text, h, id, at, unit)?;
            let area = self.selecting_area(id)?;
            self.end_area_press(id);
            crate::text_menu::set(self.area_menu(frame, text, area));
        }
        Some(Outcome::by(format!("tap ({:.0},{:.0}) selects a {unit:?}", at.0, at.1)))
    }

    /// The system took a contact away: its raw phase, and what it dragged
    /// lets go, with its box as the frame has it now.
    fn contact_cancelled(&mut self, frame: &Frame, ev: &TouchEvent) -> Outcome {
        let id = PointerId::Contact(ev.id);
        if let Some(f) = self.raw_of(frame, id) {
            f(ev);
        }
        let Some(k) = self.pointers.iter().position(|p| p.id == id) else {
            return Outcome::default();
        };
        let mut p = self.pointers.remove(k);
        if p.word.is_some() {
            self.stop_autoscroll();
        }
        self.end_area_press(id);
        self.write_pressed(frame);
        match p.drag.as_mut() {
            Some(grip) => self
                .cancel_drag(frame, grip, (ev.x, ev.y), p.id, p.kind, p.on_control)
                .merge(Outcome::redraw()),
            None => Outcome::redraw(),
        }
    }

    /// Start the drag of `d` for pointer `k` (`id`, of `kind`), held still
    /// on `h` at `at` into a long press ([`crate::Div::drag_after_long_press`]).
    /// Captured by another pointer, nothing starts.
    #[expect(clippy::too_many_arguments, reason = "one pointer's press, as long_presses holds it")]
    fn start_held_drag(
        &mut self,
        frame: &Frame,
        k: usize,
        h: usize,
        d: usize,
        at: (f32, f32),
        id: PointerId,
        kind: PointerKind,
    ) -> Outcome {
        if self.captured(frame, d, id) {
            return Outcome::default();
        }
        let Some(grip) = Grip::of(frame, &self.shown(frame), d, drag_of) else {
            return Outcome::default();
        };
        let chain: Vec<usize> = frame.ancestors(h).collect();
        let on_control = on_control(frame, chain.iter().copied(), d);
        let (x, y) = self.shown(frame).to_node(d, at);
        let ev = DragEvent {
            x,
            y,
            window_position: at,
            bounds: grip.shown_box,
            phase: DragPhase::Start,
            pointer: id,
            kind,
            on_control,
            count: self.clicks_of(id),
        };
        let claimed = claiming(|| (grip.handler)(&ev));
        if let Some(p) = self.pointers.get_mut(k) {
            p.on_control = on_control;
            p.drag = Some(grip);
            p.claimed |= claimed;
        }
        Outcome::by(format!("long press drag ({x:.0},{y:.0}) -> {}", label(frame, d)))
    }

    /// Pointer `k` shows nothing pressed any more.
    fn end_press(&mut self, frame: &Frame, k: usize) {
        if let Some(p) = self.pointers.get_mut(k) {
            p.pressing = false;
        }
        self.write_pressed(frame);
    }

    /// Run the long presses due by now: on each contact still down whose
    /// press is, the nearest `on_long_press` where it went down, else
    /// `on_secondary_click`; on a text input nearer than those, the word
    /// there is selected.
    fn long_presses(&mut self, frame: &Frame, text: &mut TextSystem) -> Outcome {
        if !self.pointers.iter().any(|p| p.gesture.is_some_and(|g| g.waiting())) {
            return Outcome::default();
        }
        let now = clock_now();
        let mut out = Outcome::default();
        for k in 0..self.pointers.len() {
            let Some(p) = self.pointers.get_mut(k) else { break };
            let Some(Gesture::LongPress { x, y }) = p.gesture.as_mut().and_then(|g| g.due(now)) else {
                continue;
            };
            let (id, kind) = (p.id, p.kind);
            let hit = p.hit.as_ref().and_then(|h| h.find(frame));
            // Held on a handle, it moves that end from here on.
            if self.take_handle(frame, k) {
                crate::haptic::selection();
                out = out.merge(Outcome::by("long press on a selection's handle".to_owned()));
                continue;
            }
            // The node it went down on, as the frame has it now: gone
            // since, or below a modal layer opened since, nothing runs,
            // and its lift is no release (an item of that modal layer
            // under it then is not picked by a contact it never saw).
            let h = hit.filter(|&h| !self.layers.blocked(frame, h));
            if let Some(h) = h
                && let Some(i) = Self::held_input(frame, h)
                && let Some(held) = self.hold_text(frame, text, (k, h, i), (x, y), Self::held_unit(frame, i))
            {
                self.end_press(frame, k);
                crate::haptic::selection();
                out = out.merge(held);
                continue;
            }
            if let Some(h) = h
                && let Some(held) = self.hold_area(frame, text, h, id, (x, y), Unit::Word)
            {
                self.end_press(frame, k);
                crate::haptic::selection();
                out = out.merge(held);
                continue;
            }
            // A finger held on a node that drags after a long press starts
            // that drag, where it was held, in place of the long press.
            if kind == PointerKind::Touch
                && let Some(h) = h
                && let Some(d) = Reach::Gesture.target(frame, h, drags_anywhere)
                && drags_after_long_press(frame, d)
            {
                self.end_press(frame, k);
                out = out.merge(self.start_held_drag(frame, k, h, d, (x, y), id, kind));
                continue;
            }
            let long = h.and_then(|h| {
                let i = Reach::Gesture.target(frame, h, |b| b.handlers.long_press.is_some())?;
                Some((i, frame.behaviour(i)?.handlers.long_press.clone()?))
            });
            // Nothing there takes a long press: it is a tap still, however
            // long it is held.
            if long.is_none() && h.is_some_and(|h| Self::secondary(frame, h).is_none()) {
                if let Some(g) = self.pointers.get_mut(k).and_then(|p| p.gesture.as_mut()) {
                    g.not_long();
                }
                continue;
            }
            self.end_press(frame, k);
            let ran = match long {
                Some((i, f)) => {
                    let ((fx, fy), bounds) = self.shown(frame).event(i, (x, y));
                    f(&ClickEvent {
                        x: fx,
                        y: fy,
                        window_position: (x, y),
                        bounds,
                        modifiers: self.modifiers,
                        count: 1,
                    });
                    Outcome::by(format!("long press ({fx:.0},{fy:.0}) -> {}", label(frame, i)))
                }
                None => self.secondary_at(frame, h, x, y),
            };
            // Held into a long press only when one ran (its own handler or
            // the secondary click it falls back to): then its lift is a
            // release, as an item of the menu that opened is picked.
            if ran.handled_by.is_some()
                && let Some(p) = self.pointers.get_mut(k)
            {
                p.long = true;
            }
            out = out.merge(ran);
        }
        out
    }

    /// After a layout pass (ADR-0024): read the frame's layers, apply the
    /// focus scopes' rules (focus back to where it was as a layer closes,
    /// into one that opens, kept in a trapped one), ask the layers focus
    /// came outside of to close, run due long presses, and bring the nodes'
    /// focus flags up to date. Whether anything moved or ran: another pass
    /// is due.
    pub fn settle(&mut self, tree: &LayoutTree, text: &mut TextSystem) -> bool {
        let frame = tree.frame();
        self.take_in(frame);
        let fields = self.settle_fields(tree);
        self.layers.publish();
        let settled = self.focus.settle(frame, &self.layers);
        let mut ran = fields;
        for spec in settled.outside {
            ran |= spec.ask(&DismissReason::FocusOutside).is_some();
        }
        ran |= self.long_presses(frame, text).redraw;
        ran |= self.time_presses(frame);
        ran |= self.keep_focus_in_view(frame, text);
        ran |= self.settle_text_menu(frame, text);
        // A node disabled by this pass lets go of the drag or the touch it
        // held, now rather than at the next move.
        ran |= self.cancel_lost(frame).redraw;
        // Focus a layer rule or a post hook moved (a menu stepping to its
        // first item once laid out) shows in this frame (unchanged: no-op).
        self.sync_focus(tree);
        settled.moved || ran
    }

    /// Take what placing text fields said: the offsets they were laid out
    /// at, where clamped or moved to show their caret, and the reveals
    /// they took, kept by each field's handle (its scroll lives as long as
    /// it does). Whether any.
    /// What it keeps for text fields (room to settle them).
    #[cfg(test)]
    pub(crate) fn field_bookkeeping(&self) -> usize {
        self.fields.capacity()
    }

    fn settle_fields(&mut self, tree: &LayoutTree) -> bool {
        tree.swap_fields(&mut self.fields);
        for f in &self.fields {
            f.field.settled(f.pos, f.applied);
        }
        !self.fields.is_empty()
    }

    /// What the input at `i` shows (its text, shared with the frame, and
    /// its caret there), its text style and box, and how it takes edits.
    fn input_geometry(
        frame: &Frame,
        i: usize,
    ) -> Option<(std::sync::Arc<str>, ResolvedText, Bounds, usize, InputMode, bool)> {
        let node = frame.node(i)?;
        match &node.content {
            Content::Input {
                edit,
                text,
                multiline,
                mode,
                ..
            } => Some((
                std::sync::Arc::clone(&edit.text),
                text.clone(),
                laid_content_box(node),
                edit.caret,
                *mode,
                *multiline,
            )),
            _ => None,
        }
    }

    /// How the input at `i` takes edits, and whether it takes lines: what
    /// it does, none of where it is.
    fn input_mode(frame: &Frame, i: usize) -> Option<(InputMode, bool)> {
        match &frame.node(i)?.content {
            Content::Input { mode, multiline, .. } => Some((*mode, *multiline)),
            _ => None,
        }
    }

    /// The scroll model of field `i` (where the UI holds its offset, and
    /// how far it goes), which autoscroll steps: the scroll machinery's
    /// state, not where anything shows.
    fn field_scroll(frame: &Frame, i: usize) -> Option<crate::layout::Scroll> {
        laid_scroll(frame.node(i)?)
    }

    /// Queue autoscroll's next step a frame from now, in place of any queued.
    fn queue_autoscroll(&mut self) {
        if let Some(t) = self.autoscroll_timer.take() {
            crate::clock::cancel(t);
        }
        self.autoscroll_timer = Some(crate::clock::after(AUTOSCROLL_TICK, || {}));
    }

    /// Stop autoscrolling: the press released, the field blurred or the
    /// pointer back inside; its queued wakeup cancelled.
    fn stop_autoscroll(&mut self) {
        self.autoscrolled = None;
        if let Some(t) = self.autoscroll_timer.take() {
            crate::clock::cancel(t);
        }
    }

    /// How far autoscroll moves `scroll` now, pulled by `pull` past its
    /// edges: faster the farther past, by the time since its last step.
    /// `None` at its first tick, whose step comes in a frame's time, and at
    /// its limit.
    fn autoscroll_step(&mut self, scroll: &crate::layout::Scroll, pull: (f32, f32)) -> Option<motion::Exact> {
        let now = clock_now();
        let Some(dt) = self
            .autoscrolled
            .replace(now)
            .map(|t| now.saturating_sub(t).as_secs_f32().min(0.25))
        else {
            self.queue_autoscroll();
            return None;
        };
        let step = |d: f32| sign(d) * (AUTOSCROLL_BASE + d.abs() * AUTOSCROLL_PER_PX) * dt;
        // Exactly ([`crate::compositor::motion`]), on the grid.
        let to = motion::add2(scroll.pos, motion::units2((step(pull.0), step(pull.1))));
        let next = scroll.user_range().clamp(to);
        if next == scroll.pos {
            // At its limit that way: no wakeup until something moves.
            if let Some(t) = self.autoscroll_timer.take() {
                crate::clock::cancel(t);
            }
            return None;
        }
        Some(motion::sub2(next, scroll.pos))
    }

    /// Whether autoscroll has a wakeup queued.
    #[cfg(test)]
    pub(crate) fn autoscroll_queued(&self) -> bool {
        self.autoscroll_timer.is_some_and(crate::clock::is_pending)
    }

    /// A drag selecting in a text field, held with the pointer past its
    /// edge, scrolls it that way on a timer, faster the farther past, and
    /// extends the selection to what comes under the pointer, as Chrome
    /// autoscrolls; whether it did. Run as each frame starts.
    pub fn autoscroll(&mut self, frame: &Frame, text: &mut TextSystem) -> bool {
        if let Some(scrolled) = self.autoscroll_area(frame, text) {
            return scrolled;
        }
        let held = self.pointers.iter().find_map(|p| {
            let at = match p.id {
                PointerId::Mouse => self.pointer.filter(|_| p.pressing),
                PointerId::Contact(_) => p.word.map(|_| p.selects_at()),
            }?;
            Some((p.selects_in(frame)?.0, at, p.word.map(|(_, holds)| holds)))
        });
        let Some((i, (x, y), holds)) = held else {
            self.stop_autoscroll();
            return false;
        };
        let (Some(node), Some(true)) = (
            frame.node(i),
            frame
                .behaviour(i)
                .and_then(|b| b.field)
                .map(|f| Some(f.focus.id()) == focus::focused()),
        ) else {
            // Blurred under the drag: it stops.
            self.stop_autoscroll();
            return false;
        };
        let Some(scroll) = Self::field_scroll(frame, i) else {
            return false;
        };
        // Past the edge of the field as the frame on screen shows it, and
        // the text the selection reaches into scrolled as it shows: what
        // the compositor scrolled since the commit included.
        let shown = self.shown(frame);
        let (px, py) = shown.to_node(i, (x, y));
        let Some(field) = shown.field(i) else {
            self.stop_autoscroll();
            return false;
        };
        let a = field.area;
        let (dx, dy) = (past(px, a.x, a.right()), past(py, a.y, a.bottom()));
        if (dx, dy) == (0.0, 0.0) {
            self.stop_autoscroll();
            return false;
        }
        let along = if node.look.text.direction == crate::style::Direction::Rtl {
            -dx
        } else {
            dx
        };
        // At its limit every way it is pulled: no wakeup until something
        // moves, from the first tick on.
        if !pulls(&scroll, (along, dy)) {
            self.stop_autoscroll();
            return false;
        }
        let Some(by) = self.autoscroll_step(&scroll, (along, dy)) else {
            return false;
        };
        // The selection reaches what the scroll brings under the pointer,
        // kept in the box: the text as shown, moved by the step.
        let moved = motion::px2(by);
        let rtl = node.look.text.direction == crate::style::Direction::Rtl;
        let scroll_by = (
            field.scrolled.0 + if rtl { moved.0 } else { -moved.0 },
            field.scrolled.1 - moved.1,
        );
        let it = input_text(
            text,
            &field.content,
            &field.text,
            a,
            field.multiline,
            field.focused,
            scroll_by,
        );
        let (hx, hy) = (px.clamp(a.x, a.right()), py.clamp(a.y, a.bottom()));
        let content = field.content.as_ref();
        let at = text.place_in(content.into(), &it.t, it.width, hx - it.origin.0, hy - it.origin.1);
        let offsets = field.offsets;
        // Again in a frame's time.
        self.queue_autoscroll();
        self.scroll_by(frame, i, by, true);
        let Some(f) = frame.behaviour(i).and_then(|b| b.field) else {
            return true;
        };
        match holds {
            Some(holds) => reach_held(f, holds, |e| value_place(e, offsets, at)),
            None => f.edit.update(|e| {
                let at = value_place(e, offsets, at);
                e.reach(at);
            }),
        }
        true
    }

    /// Put the caret of the input at `i` at `(x, y)` in its space.
    fn place_caret(&self, frame: &Frame, text: &mut TextSystem, i: usize, x: f32, y: f32) {
        if let Some(field) = frame.behaviour(i).and_then(|b| b.field)
            && let Some(at) = self.place_at(frame, text, i, x, y)
        {
            field.edit.update(|e| e.begin(Unit::Character, at.caret..at.caret));
        }
    }

    /// A press at `(x, y)` in the space of the input at `i`, the `clicks`th
    /// of a run: the caret goes there, or the word or the paragraph there is
    /// selected, and with Shift held what is selected extends to there.
    fn press_field(&self, frame: &Frame, text: &mut TextSystem, i: usize, (x, y): (f32, f32), clicks: u32) {
        let Some(field) = frame.behaviour(i).and_then(|b| b.field) else {
            return;
        };
        let Some(at) = self.place_at(frame, text, i, x, y) else {
            return;
        };
        let (shift, secret) = (self.modifiers.shift, Self::is_secret(frame, i));
        field.edit.update(|e| {
            if shift {
                return e.reach_pressed(at);
            }
            let unit = match Unit::of_clicks(clicks) {
                Unit::Word if secret => Unit::Paragraph,
                unit => unit,
            };
            let range = unit.around(e.text(), at);
            e.begin(unit, range);
        });
    }

    /// Extend the selection of the input at `i` to `(x, y)` in its space, by
    /// the unit it was begun with.
    fn extend_field(&self, frame: &Frame, text: &mut TextSystem, i: usize, (x, y): (f32, f32)) {
        if let Some(field) = frame.behaviour(i).and_then(|b| b.field)
            && let Some(at) = self.place_at(frame, text, i, x, y)
        {
            field.edit.update(|e| e.reach(at));
        }
    }

    /// Whether the input at `i` hides its value: it is one word, so where its
    /// words end is not told.
    fn is_secret(frame: &Frame, i: usize) -> bool {
        Self::input_mode(frame, i).is_some_and(|(mode, _)| !crate::text_menu::copyable(mode))
    }

    /// Where `(x, y)` in the space of the input at `i` falls in its value.
    fn place_at(&self, frame: &Frame, text: &mut TextSystem, i: usize, x: f32, y: f32) -> Option<Place> {
        self.letter_at(frame, text, i, x, y).map(|(place, _)| place)
    }

    /// [`Self::place_at`], and whether that point is on the letters, not in
    /// the room beside them.
    fn letter_at(&self, frame: &Frame, text: &mut TextSystem, i: usize, x: f32, y: f32) -> Option<(Place, bool)> {
        let field = frame.behaviour(i)?.field?;
        // Hit what the frame the event was routed in showed ([`Shown::field`]):
        // its text, its type and its box as that frame showed them, not as
        // laid out since; a press on a field not yet focused finds its
        // text as cut short (over its ellipsis: the end), not the text its
        // focus will expand to; scrolled as it shows, the compositor's
        // scroll since the commit included. A field that frame showed no
        // text of (made since) is placed nothing. The offset hit falls in
        // the value as that frame showed it too (masked, a composition in
        // it: [`crate::edit::Offsets`]).
        let shown = self.shown(frame).field(i)?;
        let it = input_text(
            text,
            &shown.content,
            &shown.text,
            shown.area,
            shown.multiline,
            shown.focused,
            shown.scrolled,
        );
        let content = shown.content.as_ref();
        let (x, y) = (x - it.origin.0, y - it.origin.1);
        let at = text.place_in(content.into(), &it.t, it.width, x, y);
        let over = text
            .caret_in_paragraph(content.into(), &it.t, it.width, at.caret)
            .is_beside(x, y);
        let place = field
            .edit
            .with_untracked(|e| value_place(e, offsets_now(e, &shown), at));
        Some((place, over))
    }

    // For unit fixtures with an already laid-out frame. Production keys
    // go through Pipeline::route_key, which owns the layout refresh.
    #[cfg(test)]
    fn key(&mut self, frame: &Frame, text: &mut TextSystem, ev: &KeyEvent) -> Outcome {
        match self.begin_key(frame, ev) {
            Ok(target) => self.finish_key(frame, text, ev, target),
            Err(handled) => handled,
        }
    }

    pub(crate) fn begin_key(&mut self, frame: &Frame, ev: &KeyEvent) -> Result<KeyTarget, Outcome> {
        self.take_in(frame);
        acts_by(Modality::Keyboard);
        self.modifiers = ev.modifiers;
        if !ev.repeat && !self.held_keys.contains(&ev.key) {
            self.held_keys.push(ev.key.clone());
        }
        if let Some(e) = self.layers.takes_keys()
            && let Some((kept, f)) = &e.spec.keys
            && kept.call(|| f(ev)) == Some(true)
        {
            return Err(Outcome::by(format!(
                "key {:?} -> layer {}",
                ev.key,
                label(frame, e.node)
            )));
        }
        let focused = focus::focused().and_then(|id| {
            let i = focused_node(frame, id).filter(|&i| !self.layers.blocked(frame, i))?;
            Some((i, frame.node(i)?.id, id))
        });
        let path = focused
            .into_iter()
            .flat_map(|(i, _, _)| frame.ancestors(i))
            .filter_map(|i| Some((Some(i), frame.node(i)?.id)))
            .collect();
        let own = focused.and_then(|(i, _, _)| Some((i, frame.behaviour(i)?.handlers.key_down.as_ref()?)));
        if let Some((i, f)) = own
            && f(ev)
        {
            return Err(Outcome::by(format!("key {:?} -> {}", ev.key, label(frame, i))));
        }
        Ok(KeyTarget {
            focus: focused.map(|(_, _, id)| id),
            path,
            handler_ran: own.is_some(),
        })
    }

    pub(crate) fn finish_key(
        &mut self,
        frame: &Frame,
        text: &mut TextSystem,
        ev: &KeyEvent,
        mut target: KeyTarget,
    ) -> Outcome {
        if target.handler_ran {
            self.take_in(frame);
            repair_key_path(frame, &mut target.path);
        }
        let live = |layers: &Stack, i| frame.shown(i) && !disabled(frame, i) && !layers.blocked(frame, i);
        let focused = target.path.first().and_then(|(at, _)| *at).filter(|&i| {
            live(&self.layers, i)
                && target.focus == focus::focused()
                && frame.behaviour(i).and_then(|b| b.focus).map(|h| h.id()) == target.focus
        });
        if ev.is(NamedKey::Tab) {
            return self.tab(frame, ev.modifiers.shift);
        }
        if let Some(i) = focused
            && let Some(out) = self.edit(frame, text, i, ev)
        {
            if let Some(f) = frame.behaviour(i).and_then(|b| b.field) {
                f.reveal();
            }
            return out;
        }
        if focused.is_none_or(|i| frame.behaviour(i).is_none_or(|b| b.field.is_none()))
            && let Some(out) = self.area_key(frame, text, ev)
        {
            return out;
        }
        let ask = |i| -> Option<Outcome> {
            let handler = frame.behaviour(i)?.handlers.key_down.as_ref()?;
            handler(ev).then(|| Outcome::by(format!("key {:?} -> {}", ev.key, label(frame, i))))
        };
        // A control inside that takes Escape (a filter clearing its text)
        // keeps it from the layer.
        if let Some(out) = target
            .path
            .iter()
            .skip(1)
            .filter_map(|(at, _)| *at)
            .filter(|&i| live(&self.layers, i))
            .find_map(ask)
        {
            return out;
        }
        if ev.is(NamedKey::Escape)
            && !self.composing_now()
            && let Some(out) = self.escape(frame).or_else(|| self.escape_area(frame))
        {
            return out;
        }
        // Then the floor, as a browser's key goes on to the document: the
        // page's root, or the top modal layer's, everything below that
        // being inert (issue 113). A layer that is not modal and holds no
        // focus (a toaster, a tooltip, a popover focus left) takes no key;
        // reka's toast viewport listens on the document for its hotkey
        // only. A chain that climbed through the floor already asked it;
        // a floor not shown takes no key.
        let floor = crate::layer::layer_start(frame, self.layers.floor_layer);
        if let Some(out) = frame
            .ancestors(floor)
            .filter(|&i| live(&self.layers, i))
            .filter(|&i| !target.path.iter().any(|(at, _)| *at == Some(i)))
            .find_map(ask)
        {
            return out;
        }
        // A key no one on the way took goes to the window's listeners.
        let user = focus::active_scopes();
        for &slot in &frame.window_keys {
            let Some(i) = frame.at_address(slot) else { continue };
            #[cfg(test)]
            {
                self.window_key_visits = self.window_key_visits.saturating_add(1);
            }
            if let Some(b) = frame.behaviour(i)
                && let Some(f) = &b.handlers.window_key
                && frame.shown(i)
                && !b.disabled
                && !self.layers.blocked(frame, i)
                && b.keyboard_scope.open_to(&user)
                && f(ev)
            {
                return Outcome::by(format!("window key {:?} -> {}", ev.key, label(frame, i)));
            }
        }
        // Enter and Space press the focused control; a held Space only
        // once (a browser presses a button on Space's release). Only alone
        // or with Shift: with Alt, Control or the system key held the key
        // is a shortcut or the system's (Alt+Space opens the window menu on
        // Windows), and pressing the control too would run it unasked.
        let space = ev.is(NamedKey::Space) || ev.text.as_deref() == Some(" ");
        let activates = ev.is(NamedKey::Enter) || (space && !ev.repeat);
        let chord = ev.modifiers.alt || ev.modifiers.control || ev.modifiers.command;
        if activates
            && !chord
            && let Some(i) = focused
            && self.press(frame, i, ev.modifiers)
        {
            return Outcome::by(format!("key {:?} pressed {}", ev.key, label(frame, i)));
        }
        Outcome::default()
    }

    pub(crate) fn release_key(&mut self, key: &Key) -> bool {
        let Some(i) = self.held_keys.iter().position(|k| k == key) else {
            return false;
        };
        self.held_keys.remove(i);
        true
    }

    pub(crate) fn take_held_keys(&mut self) -> smallvec::SmallVec<[Key; 8]> {
        std::mem::take(&mut self.held_keys)
    }

    pub(crate) fn key_up_path(&mut self, frame: &Frame, floor: bool) -> KeyPath {
        self.take_in(frame);
        let start = if floor {
            Some(crate::layer::layer_start(frame, self.layers.floor_layer))
        } else {
            focus::focused().and_then(|id| focused_node(frame, id).filter(|&i| !self.layers.blocked(frame, i)))
        };
        start
            .into_iter()
            .flat_map(|i| frame.ancestors(i))
            .filter_map(|i| Some((Some(i), frame.node(i)?.id)))
            .collect()
    }

    pub(crate) fn key_up_at(&mut self, frame: &Frame, ev: &KeyEvent, i: usize) -> Option<Outcome> {
        self.take_in(frame);
        if !frame.shown(i) || disabled(frame, i) || self.layers.blocked(frame, i) {
            return None;
        }
        let handler = frame.behaviour(i)?.handlers.key_up.as_ref()?;
        Some(if handler(ev) {
            Outcome::by(format!("key up {:?} -> {}", ev.key, label(frame, i)))
        } else {
            Outcome::default()
        })
    }

    /// Run the click handler of the node at `i` as a click at its centre
    /// does, for a press that is not the pointer's; whether it had one (an
    /// unavailable node's does not run).
    fn press(&self, frame: &Frame, i: usize, modifiers: Modifiers) -> bool {
        let Some(f) = frame
            .behaviour(i)
            .filter(|b| Reach::Activation.runs_on(b))
            .and_then(|b| b.handlers.click.clone())
        else {
            return false;
        };
        // At the middle of its box as the frame on screen shows it.
        let shown = self.shown(frame);
        let b = shown.bounds(i);
        let screen = shown.rect_on_screen(i, b);
        f(&ClickEvent {
            x: b.x + b.width / 2.0,
            y: b.y + b.height / 2.0,
            window_position: (screen.x + screen.width / 2.0, screen.y + screen.height / 2.0),
            bounds: b,
            modifiers,
            count: 0,
        });
        true
    }

    /// Do what assistive technology asks of a node: press it, focus it, or
    /// set a text input's value.
    pub fn act(&mut self, frame: &Frame, text: &mut TextSystem, request: &ActionRequest) -> Outcome {
        self.take_in(frame);
        let Some(i) = access::target(frame, request.target_node).filter(|&i| !self.layers.blocked(frame, i)) else {
            return Outcome::default();
        };
        if request.action == Action::ScrollIntoView {
            return if self.scroll_into_view(frame, i) {
                Outcome::by(format!("ScrollIntoView -> {}", label(frame, i)))
            } else {
                Outcome::default()
            };
        }
        if disabled(frame, i) {
            return Outcome::default();
        }
        let Some(b) = frame.behaviour(i) else {
            return Outcome::default();
        };
        let done = match (request.action, &request.data) {
            (Action::Click, _) if has_click_action(frame, i, b, self.layers.floor_layer) => {
                if b.handlers.label_for.is_some() {
                    let chain: Vec<_> = frame.ancestors(i).collect();
                    self.apply_press_focus(frame, &chain);
                    return Outcome {
                        label_click: ClickNode::at(frame, i).map(LabelAction::Pressed),
                        ..Outcome::redraw()
                    };
                }
                self.press(frame, i, Modifiers::default())
            }
            (Action::Focus, _) => b.focus.is_some_and(|h| {
                // The user located this node (D332, rule 1), as a press does.
                focus::pointer_entry(b.keyboard_scope.clone(), None);
                focus::set_focus(Some(h.id()), true);
                self.state.focused = Some(h.id());
                true
            }),
            // A value in a range steps as its keys step it.
            (Action::Increment | Action::Decrement, _) if b.semantics.range.is_some() => {
                let key = if request.action == Action::Increment {
                    crate::events::NamedKey::ArrowUp
                } else {
                    crate::events::NamedKey::ArrowDown
                };
                b.handlers.key_down.as_ref().is_some_and(|h| {
                    h(&KeyEvent {
                        key: crate::events::Key::Named(key),
                        repeat: false,
                        text: None,
                        modifiers: Modifiers::default(),
                    })
                })
            }
            (Action::SetValue, Some(ActionData::Value(v))) => b.field.as_ref().is_some_and(|f| {
                if Self::input_mode(frame, i).is_none_or(|(mode, _)| mode.read_only) {
                    return false;
                }
                f.set_text(v.as_ref());
                f.reveal();
                true
            }),
            (Action::SetTextSelection, Some(ActionData::SetTextSelection(sel))) => {
                let shown = access::selection_in(frame, i, sel, text);
                let mode = Self::input_mode(frame, i).map(|g| g.0);
                match (b.field.as_ref(), shown, mode) {
                    (Some(f), Some((anchor, caret)), Some(mode)) => {
                        f.edit.update(|e| {
                            let (anchor, caret) = (mode.value_offset(e, anchor), mode.value_offset(e, caret));
                            e.end_composition();
                            e.anchor = anchor;
                            e.caret = caret;
                        });
                        f.reveal();
                        true
                    }
                    (None, Some(range), None) => self.select_said(frame, i, range),
                    _ => false,
                }
            }
            _ => false,
        };
        if done {
            Outcome::by(format!("{:?} -> {}", request.action, label(frame, i)))
        } else {
            Outcome::default()
        }
    }

    /// Scroll the containers around node `i` until it shows, as a screen
    /// reader asks (`ScrollIntoView`): a virtual list moves to the row it
    /// is in (built or only pinned); any other container by as little as
    /// shows it. Whether anything scrolled.
    fn scroll_into_view(&mut self, frame: &Frame, i: usize) -> bool {
        let Some(b) = frame.node(i).map(laid_bounds) else {
            return false;
        };
        self.scroll_to_show(frame, i, b, ScrollFor::Reader)
    }

    /// Scroll the containers around node `i` until `b`, a part of it as laid
    /// out, shows, as far as `why` asks. Whether anything scrolled.
    fn scroll_to_show(&mut self, frame: &Frame, i: usize, mut b: Bounds, why: ScrollFor) -> bool {
        let mut child = i;
        let mut scrolled = false;
        for a in frame.ancestors(i).skip(1) {
            let Some(node) = frame.node(a) else { break };
            let (Some(scroll), handle) = (laid_scroll(node), frame.behaviour(a).and_then(|b| b.scroll.as_ref())) else {
                child = a;
                continue;
            };
            let key = frame.node(child).and_then(|c| c.seg.element_key());
            if why == ScrollFor::Reader
                && let (Some(h), Some(k)) = (handle, key)
                && let Some(moved) = h.reveal(k)
            {
                scrolled |= moved;
                b = laid_content_box(node);
                child = a;
                continue;
            }
            let c = laid_content_box(node);
            let on = why == ScrollFor::Focus;
            let users = scroll.user_scroll();
            let delta = |user: bool, lo: f32, hi: f32, start: f32, end: f32| {
                if on && (!user || (start <= lo && end >= hi)) {
                    0.0
                } else if end - start > hi - lo || start < lo {
                    start - lo
                } else if end > hi {
                    end - hi
                } else {
                    0.0
                }
            };
            // Exactly ([`crate::compositor::motion`]): by what it is off by,
            // on the grid, so an axis it is not off along does not move.
            let rtl = node.look.text.direction == crate::style::Direction::Rtl;
            let shown = b.translated(scroll.applied.0, scroll.applied.1);
            let dx = delta(users.0, c.x, c.right(), shown.x, shown.right());
            let by = motion::units2((
                if rtl { -dx } else { dx },
                delta(users.1, c.y, c.bottom(), shown.y, shown.bottom()),
            ));
            let next = scroll.program_range().clamp(motion::add2(scroll.pos, by));
            b = shown;
            if next != scroll.pos {
                let (x, y) = motion::px2(motion::sub2(next, scroll.pos));
                b = b.translated(if rtl { x } else { -x }, -y);
                self.scroll_by(frame, a, motion::sub2(next, scroll.pos), false);
                scrolled = true;
            }
            child = a;
        }
        scrolled
    }

    /// Apply what an input method did to the focused text input.
    pub fn ime(&mut self, frame: &Frame, ev: &ImeEvent) -> Outcome {
        let Some(i) = focus::focused().and_then(|id| focused_node(frame, id)) else {
            return Outcome::default();
        };
        let Some((mode, multiline)) = Self::input_mode(frame, i) else {
            // Not a text input: the nearest `on_ime` takes it.
            if let Some((at, f)) = Self::ime_handler(frame, i) {
                f(ev);
                return Outcome::by(format!("ime -> {}", label(frame, at)));
            }
            return Outcome::default();
        };
        let Some(field) = frame.behaviour(i).and_then(|b| b.field).filter(|_| mode.composes()) else {
            return Outcome::default();
        };
        // In place: the value is not copied to apply it.
        let _input = crate::profile::wire::handler(owner_of(frame, i));
        let mut composing = false;
        field.edit.update(|e| {
            match ev {
                ImeEvent::Preedit(p) => e.compose(p.clone()),
                ImeEvent::Commit(s) if multiline => e.commit(s),
                ImeEvent::Commit(s) => e.commit(&s.replace(['\n', '\r'], " ")),
            }
            composing = e.preedit().is_some();
        });
        self.composing = composing.then_some(field);
        field.reveal();
        Outcome::by(format!("ime -> edit {}", label(frame, i)))
    }

    /// Where the user types now: the focused input's caret, unless it is
    /// read-only ([`ImeTarget::composes`] says whether an input method may
    /// type there, or only keys). A composition left in an input that
    /// lost focus is typed there. While a contact is held on an input that took focus by it, the answer stays the last
    /// one: a phone's keyboard comes up as the finger lifts, not under it,
    /// where it would move the text being selected.
    pub fn ime_target(&mut self, frame: &Frame, text: &mut TextSystem) -> Option<ImeTarget> {
        let now = self.ime_target_now(frame, text);
        let field = |t: Option<ImeTarget>| t.map(|t| t.field);
        if field(now) == field(self.ime_told) || !self.pointers.iter().any(|p| p.word.is_some()) {
            self.ime_told = now;
        }
        self.ime_told
    }

    fn ime_target_now(&mut self, frame: &Frame, text: &mut TextSystem) -> Option<ImeTarget> {
        let focused = focus::focused();
        if self
            .composing
            .is_some_and(|f| !f.is_alive() || Some(f.focus.id()) != focused)
        {
            self.finish_composition();
        }
        if self.layers.takes_keys().is_some() {
            return None;
        }
        let id = focused?;
        let i = focused_node(frame, id)?;
        // Borrowed apart from the kept text below.
        let shown = Shown::new(frame, self.shown.as_deref(), &self.hit_keys);
        let Some((mode, _)) = Self::input_mode(frame, i) else {
            // A node an input method types into through `on_ime`: its
            // candidates go by the part of it its `ime_area` names, else by
            // the focused node.
            let (at, _) = Self::ime_handler(frame, i)?;
            let area = match frame.behaviour(at).and_then(|b| b.handlers.ime_area.clone()) {
                Some(f) => {
                    let whole = shown.bounds(at);
                    shown.rect_on_screen(at, f(&whole).unwrap_or(whole))
                }
                None => shown.rect_on_screen(i, shown.bounds(i)),
            };
            return Some(ImeTarget {
                field: id,
                area,
                composes: true,
                run: self.ime_run,
            });
        };
        if mode.read_only {
            return None;
        }
        let composes = mode.composes();
        // The caret the frame on screen shows, in its text as it shows it,
        // scrolled as it shows (the compositor's scroll included): the
        // candidate window goes where the caret is drawn, and moves when a
        // frame that moved it does. A field focused since that frame,
        // which showed none of its text, has it by the field's box.
        let Some(field) = shown.field(i) else {
            let area = shown.rect_on_screen(i, shown.bounds(i));
            return Some(ImeTarget {
                field: id,
                area,
                composes,
                run: self.ime_run,
            });
        };
        let area = field.area;
        // What its text alone decides (where the text sits in the box,
        // the caret and its selection or composition in the text) is the
        // record's, kept while the screen shows that record: an unchanged
        // field is not laid out again on each wake (ADR-0015). Where the
        // box is and how far it scrolled come from the frame each time.
        let kept = self
            .ime_text
            .as_ref()
            .filter(|k| k.focus == id && field.record.as_ref().is_some_and(|r| r.ptr_eq(&k.record)));
        let (rel, bounds) = match kept {
            Some(k) => (k.rel, k.caret),
            None => {
                let (rel, caret) = ime_text_of(text, &field);
                self.ime_text = field.record.clone().map(|record| ImeText {
                    record,
                    focus: id,
                    rel,
                    caret,
                });
                (rel, caret)
            }
        };
        let origin = (area.x + field.scrolled.0 + rel.0, area.y + field.scrolled.1 + rel.1);
        let inflate = 3.0 * 0.6 * field.text.size;
        let left = (origin.0 + bounds.x - inflate).max(area.x);
        let right = (origin.0 + bounds.right() + inflate).min(area.right()).max(left);
        let laid = Bounds {
            x: left,
            y: origin.1 + bounds.y,
            width: right - left,
            height: bounds.height,
        };
        Some(ImeTarget {
            field: id,
            area: shown.rect_on_screen(i, laid),
            composes,
            run: self.ime_run,
        })
    }

    /// Type what is being composed, where it stands: the user pressed
    /// somewhere, or focus left the input. The input method lets go of it
    /// too ([`ImeTarget::run`]).
    fn finish_composition(&mut self) {
        // A field gone (its scope disposed) is dropped, never touched.
        let Some(field) = self.composing.take().filter(|f| f.is_alive()) else {
            return;
        };
        if field.edit.with_untracked(|e| e.preedit().is_some()) {
            field.edit.update(|e| {
                e.finish_composition();
            });
            self.ime_run = self.ime_run.wrapping_add(1);
        }
    }

    /// The nearest `on_ime` of the focused node `i` (itself first).
    fn ime_handler(frame: &Frame, i: usize) -> Option<(usize, crate::element::Handler<ImeEvent>)> {
        frame
            .ancestors(i)
            .find_map(|a| frame.behaviour(a).and_then(|b| b.handlers.ime.clone()).map(|f| (a, f)))
    }

    /// Move focus by Tab (Shift+Tab when `back`) through the focus scopes
    /// ([`FocusManager::tab`]).
    fn tab(&mut self, frame: &Frame, back: bool) -> Outcome {
        let Some(id) = self.focus.tab(frame, &self.layers, back) else {
            return Outcome::default();
        };
        focus::set_focus(Some(id), true);
        self.state.focused = Some(id);
        let node = focused_node(frame, id);
        // Tab into a field of one line selects its text, to be typed over.
        if let Some(i) = node
            && Self::input_mode(frame, i).is_some_and(|(_, multiline)| !multiline)
            && let Some(field) = frame.behaviour(i).and_then(|b| b.field)
            && field
                .edit
                .with_untracked(|e| e.anchor != 0 || e.caret != e.text().len())
        {
            field.edit.update(crate::edit::TextEdit::select_all);
        }
        let at = node.map(|i| label(frame, i)).unwrap_or_default();
        Outcome::by(format!("tab -> focus {at}"))
    }

    /// Whether an input method is composing in the focused field.
    fn composing_now(&self) -> bool {
        self.composing.is_some_and(|f| {
            f.is_alive() && Some(f.focus.id()) == focus::focused() && f.edit.with_untracked(|e| e.preedit().is_some())
        })
    }

    /// Escape to the top layer that takes it (above the top modal one):
    /// it alone is asked, whatever it answers. One in the main tree belongs
    /// to a part of the page, as what a presentation context presents
    /// ([`crate::component::present`]) does, not to the window: it takes
    /// Escape only while focus is inside it.
    fn escape(&mut self, frame: &Frame) -> Option<Outcome> {
        let focused = self.state.focused.and_then(|id| focus::node_of(frame, id));
        let e = self.layers.live().find(|e| {
            e.spec.policy.escape && (e.layer != 0 || focused.is_some_and(|h| self.layers.in_scope(frame, e, h)))
        })?;
        let (spec, node) = (std::rc::Rc::clone(&e.spec), e.node);
        let answer = spec.ask(&DismissReason::Escape).unwrap_or(Dismiss::Veto);
        Some(Outcome::by(format!("Escape -> {answer:?} {}", label(frame, node))))
    }

    /// Apply `ev` to the text input at `i`; `None` when the input does not take this key.
    fn edit(&mut self, frame: &Frame, text: &mut TextSystem, i: usize, ev: &KeyEvent) -> Option<Outcome> {
        let field = frame.behaviour(i).and_then(|b| b.field)?;
        let (content, t, area, caret_at, mode, multiline) = Self::input_geometry(frame, i)?;
        let named = control_key(ev).and_then(|c| named_by_control(ev, c));
        let ev = named.as_ref().unwrap_or(ev);
        let shift = ev.modifiers.shift;
        if mode.read_only && Self::changes_value(ev, multiline) {
            return None;
        }
        let copyable = crate::text_menu::copyable(mode);
        // The end of the selection the key moves.
        let flips = shift && moves_back(ev).is_some_and(|back| field.edit.with_untracked(|e| e.turns(back)));
        let caret_at = match frame.node(i).map(|n| &n.content) {
            Some(Content::Input { edit, .. }) if flips => edit.anchor,
            _ => caret_at,
        };
        // Where the caret goes by `step` through the text as shown (a
        // password's bullets, a composition), by its graphemes, words and
        // lines as laid out, in the value's offsets.
        let it = input_text(text, &content, &t, area, multiline, true, (0.0, 0.0));
        let word = ev.modifiers.word();
        // ⌘ with an arrow goes to the line's or the text's end on macOS.
        let line = cfg!(target_os = "macos") && ev.modifiers.command;
        // What the key does, read off the edit as it is (borrowed, its text
        // never copied), then done to it in place: a caret moved writes
        // the caret alone. A copy, or a cut (`true`), takes the selection out
        // once the edit is let go of.
        let mut copies: Option<bool> = None;
        let op = field.edit.with_untracked(|e| {
            let mut to = |s: Step| {
                let at = text.step(&content, &it.t, it.width, caret_at, s);
                if mode.input_type == crate::InputType::Text {
                    e.displayed_offset(at, Some(e.caret))
                } else {
                    mode.value_offset(e, at)
                }
            };
            let collapse = !shift && !word && !line && e.has_selection();
            Some(match &ev.key {
                Key::Named(NamedKey::Backspace) | Key::Named(NamedKey::Delete) if e.has_selection() => {
                    EditOp::Insert(Cow::Borrowed(""))
                }
                Key::Named(NamedKey::Backspace) => EditOp::DeleteTo(to(if line {
                    Step::LineStart
                } else if word {
                    Step::DeleteWordBack
                } else {
                    Step::DeleteBack
                })),
                Key::Named(NamedKey::Delete) => EditOp::DeleteTo(to(if line {
                    Step::LineEnd
                } else if word {
                    Step::DeleteWordForward
                } else {
                    Step::DeleteForward
                })),
                Key::Named(NamedKey::ArrowLeft) if collapse => EditOp::Place(e.selection().0, false),
                Key::Named(NamedKey::ArrowRight) if collapse => EditOp::Place(e.selection().1, false),
                Key::Named(NamedKey::ArrowLeft) => EditOp::Place(
                    to(if line {
                        Step::LineStart
                    } else if word {
                        Step::WordLeft
                    } else {
                        Step::Left
                    }),
                    shift,
                ),
                Key::Named(NamedKey::ArrowRight) => EditOp::Place(
                    to(if line {
                        Step::LineEnd
                    } else if word {
                        Step::WordRight
                    } else {
                        Step::Right
                    }),
                    shift,
                ),
                Key::Named(NamedKey::Home) if ev.modifiers.primary() => EditOp::Place(0, shift),
                Key::Named(NamedKey::End) if ev.modifiers.primary() => EditOp::Place(e.text().len(), shift),
                Key::Named(NamedKey::Home) => EditOp::Place(to(Step::LineStart), shift),
                Key::Named(NamedKey::End) => EditOp::Place(to(Step::LineEnd), shift),
                Key::Named(NamedKey::ArrowUp) if multiline && line => EditOp::Place(0, shift),
                Key::Named(NamedKey::ArrowDown) if multiline && line => EditOp::Place(e.text().len(), shift),
                Key::Named(NamedKey::ArrowUp) if multiline => EditOp::Place(to(Step::Up), shift),
                Key::Named(NamedKey::ArrowDown) if multiline => EditOp::Place(to(Step::Down), shift),
                Key::Named(NamedKey::Enter) if multiline => EditOp::Insert(Cow::Borrowed("\n")),
                _ if control_key(ev) == Some('a') => EditOp::Place(e.paragraph().0, shift),
                _ if control_key(ev) == Some('e') => EditOp::Place(e.paragraph().1, shift),
                _ if control_key(ev) == Some('k') && e.has_selection() => EditOp::Insert(Cow::Borrowed("")),
                _ if control_key(ev) == Some('k') => {
                    let end = e.paragraph().1;
                    // At the end of its paragraph, the line break goes.
                    EditOp::DeleteTo(if end == e.caret { to(Step::DeleteForward) } else { end })
                }
                Key::Character(c) if ev.modifiers.primary() && c.eq_ignore_ascii_case("a") => EditOp::SelectAll,
                Key::Character(c) if ev.modifiers.primary() && c.eq_ignore_ascii_case("c") => {
                    copies = Some(false);
                    EditOp::Keep
                }
                Key::Character(c) if ev.modifiers.primary() && c.eq_ignore_ascii_case("x") => {
                    copies = Some(true);
                    EditOp::Keep
                }
                Key::Character(c) if ev.modifiers.primary() && c.eq_ignore_ascii_case("v") => {
                    EditOp::Paste(crate::text_menu::pasted(multiline))
                }
                _ if undoes(ev).is_some() => EditOp::Undo {
                    redo: undoes(ev) == Some(true),
                },
                _ => EditOp::Insert(Cow::Borrowed(typed(ev)?)),
            })
        })?;
        let _input = crate::profile::wire::handler(owner_of(frame, i));
        if let Some(cut) = copies {
            crate::text_menu::copy_selection(field, mode, cut);
        }
        let changes = field.edit.with_untracked(|e| match &op {
            EditOp::Keep => false,
            EditOp::Place(at, extend) => *at != e.caret || (!extend && *at != e.anchor),
            EditOp::SelectAll => e.anchor != 0 || e.caret != e.text().len(),
            EditOp::DeleteTo(at) => e.has_selection() || *at != e.caret,
            EditOp::Insert(s) => !s.is_empty() || e.has_selection(),
            EditOp::Paste(s) => !s.is_empty() || e.has_selection(),
            EditOp::Undo { redo } => e.preedit().is_none() && if *redo { e.can_redo() } else { e.can_undo() },
        });
        if changes {
            field.edit.update(|e| {
                if flips {
                    e.flip();
                }
                match op {
                    EditOp::Keep => {}
                    EditOp::Place(at, extend) => e.place(at, extend),
                    EditOp::SelectAll => e.select_all(),
                    EditOp::DeleteTo(at) => e.delete_to(at),
                    EditOp::Insert(s) => e.insert(&s),
                    EditOp::Paste(s) => e.paste(&s),
                    EditOp::Undo { redo: true } => drop(e.redo()),
                    EditOp::Undo { redo: false } => drop(e.undo()),
                }
                // A password deleted is not kept to be brought back.
                if !copyable {
                    e.clear_history();
                }
            });
        }
        Some(Outcome::by(format!("key {:?} -> edit {}", ev.key, label(frame, i))))
    }

    /// Whether `ev` would change an input's value (which a read-only one
    /// leaves to its ancestors) rather than move its caret or copy.
    fn changes_value(ev: &KeyEvent, multiline: bool) -> bool {
        match &ev.key {
            Key::Named(NamedKey::Backspace | NamedKey::Delete) => true,
            Key::Named(NamedKey::Enter) => multiline,
            Key::Character(c) if ev.modifiers.primary() => {
                c.eq_ignore_ascii_case("x") || c.eq_ignore_ascii_case("v") || undoes(ev).is_some()
            }
            _ => typed(ev).is_some() || control_key(ev) == Some('k'),
        }
    }
}

/// Whether `ev` moves a caret back (`true`) or on; `None` for a key that
/// moves none.
fn moves_back(ev: &KeyEvent) -> Option<bool> {
    match ev.key {
        Key::Named(NamedKey::ArrowLeft | NamedKey::ArrowUp | NamedKey::Home) => Some(true),
        Key::Named(NamedKey::ArrowRight | NamedKey::ArrowDown | NamedKey::End) => Some(false),
        _ => match control_key(ev)? {
            'a' => Some(true),
            'e' => Some(false),
            _ => None,
        },
    }
}

/// The letter `ev` types with Control alone (and Shift) held on a Mac, in
/// lowercase: the editing keys every text field has there, as AppKit's
/// `StandardKeyBinding.dict` lists them.
fn control_key(ev: &KeyEvent) -> Option<char> {
    let m = ev.modifiers;
    if !cfg!(target_os = "macos") || !m.control || m.command || m.alt {
        return None;
    }
    let Key::Character(c) = &ev.key else { return None };
    let mut chars = c.chars();
    let one = chars.next().filter(|_| chars.next().is_none())?;
    Some(one.to_ascii_lowercase())
}

/// The key that does what Control and `c` do (⌃B is the left arrow), if one
/// does.
fn named_by_control(ev: &KeyEvent, c: char) -> Option<KeyEvent> {
    let key = match c {
        'b' => NamedKey::ArrowLeft,
        'f' => NamedKey::ArrowRight,
        'p' => NamedKey::ArrowUp,
        'n' => NamedKey::ArrowDown,
        'h' => NamedKey::Backspace,
        'd' => NamedKey::Delete,
        _ => return None,
    };
    Some(KeyEvent {
        key: Key::Named(key),
        text: None,
        modifiers: Modifiers {
            control: false,
            ..ev.modifiers
        },
        ..ev.clone()
    })
}

/// How an offset in what `shown` shows falls in the value now: a composition
/// it showed and that was typed since is the value's own text.
fn offsets_now(e: &crate::edit::TextEdit, shown: &ShownField) -> crate::edit::Offsets {
    use crate::edit::Offsets;
    match shown.offsets.clone() {
        Offsets::Composed { .. } if e.preedit().is_none() && e.text() == &*shown.content => Offsets::Plain,
        offsets => offsets,
    }
}

/// Where a place in what an input showed falls in its value.
fn value_place(e: &crate::edit::TextEdit, offsets: crate::edit::Offsets, at: Place) -> Place {
    Place {
        caret: offsets.value_offset(e.text(), at.caret),
        on: offsets.value_offset(e.text(), at.on),
    }
}

/// Bring what a contact `holds` in `field` to `at`; the phone ticks as what is
/// selected changes.
fn reach_held(field: TextField, holds: Holds, at: impl FnOnce(&crate::edit::TextEdit) -> Place) {
    let mut changed = false;
    field.edit.update(|e| {
        let at = at(e);
        changed = e.reach_held(at, holds);
    });
    if changed {
        crate::haptic::selection();
    }
}

/// What a key does to a text input's edit ([`InputState::edit`]).
enum EditOp<'k> {
    /// Nothing (a copy).
    Keep,
    /// The caret to a byte, the selection extended or not.
    Place(usize, bool),
    SelectAll,
    /// The selection, or from the caret to a byte, deleted.
    DeleteTo(usize),
    /// The selection replaced by this.
    Insert(Cow<'k, str>),
    /// The same, undone at once.
    Paste(String),
    /// The last step taken back, or the one undone last done again.
    Undo {
        redo: bool,
    },
}

/// Whether `ev` undoes (`Some(false)`) or does again (`Some(true)`): ⌘Z and
/// ⇧⌘Z on macOS; Ctrl+Z, and Ctrl+Shift+Z or Ctrl+Y, elsewhere.
pub(crate) fn undoes(ev: &KeyEvent) -> Option<bool> {
    let Key::Character(c) = &ev.key else { return None };
    if !ev.modifiers.primary() || ev.modifiers.alt {
        return None;
    }
    if c.eq_ignore_ascii_case("z") {
        return Some(ev.modifiers.shift);
    }
    (!cfg!(target_os = "macos") && c.eq_ignore_ascii_case("y")).then_some(true)
}

/// The text `ev` types into an input, if it types any.
pub(crate) fn typed(ev: &KeyEvent) -> Option<&str> {
    ev.text
        .as_deref()
        .filter(|s| !s.is_empty() && !s.chars().any(char::is_control))
        .filter(|_| !ev.modifiers.primary() && !ev.modifiers.control)
}

/// The smallest box holding `a` and `b`.
fn union(a: Bounds, b: Bounds) -> Bounds {
    let (x, y) = (a.x.min(b.x), a.y.min(b.y));
    Bounds {
        x,
        y,
        width: a.right().max(b.right()) - x,
        height: a.bottom().max(b.bottom()) - y,
    }
}

/// The frame node holding focus `id`.
fn focused_node(frame: &Frame, id: FocusId) -> Option<usize> {
    focus::node_of(frame, id)
}

/// How often a drag held past a text field's edge scrolls it: a frame.
const AUTOSCROLL_TICK: std::time::Duration = std::time::Duration::from_millis(16);
/// How fast it scrolls (logical pixels a second): a base, and more for
/// each pixel the pointer is past the edge, as Chrome speeds up.
const AUTOSCROLL_BASE: f32 = 60.0;
const AUTOSCROLL_PER_PX: f32 = 12.0;

/// Now on the frame clock.
fn clock_now() -> std::time::Duration {
    std::time::Duration::try_from_secs_f32(crate::clock::current_seconds().max(0.0)).unwrap_or_default()
}

#[cfg(test)]
#[path = "interact_early_tests.rs"]
mod early_tests;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::edit::TextField;
    use crate::element::{IntoElement, text_input};
    use crate::inspect::OUTSIDE;
    use crate::layout::layout;
    use crate::styled::Styled;

    /// A dot at the plot's local (200, 100) under an ancestor scaled
    /// `(sx, sy)` about its corner; whether a pointer `(dx, dy)` window
    /// pixels from the dot hovers it (reach 24 window pixels).
    fn dot_hovered_under(sx: f32, sy: f32, (dx, dy): (f32, f32)) -> bool {
        dots_hovered_under(sx, sy, (dx, dy), &[(50, 0.0)])
    }

    /// As [`dot_hovered_under`], over the given dots (data `x`, `y`).
    fn dots_hovered_under(sx: f32, sy: f32, (dx, dy): (f32, f32), points: &[(i64, f64)]) -> bool {
        use crate::chunk::plot::{Hover, plot, scatter, series};
        use crate::element::div;
        use crate::prelude::*;
        use crate::reactive::Signal;
        let dots = series();
        for &(x, y) in points {
            dots.append(&[x], &[y]);
        }
        let hovered: Signal<Option<Hover>> = Signal::new(None);
        let mut sc = crate::Scenario::measuring(
            move || {
                div()
                    .size(400.0)
                    .origin(crate::Origin::At([crate::Calc::px(0.0); 2]))
                    .scale_x(sx)
                    .scale_y(sy)
                    .child(
                        plot()
                            .x(0, 100)
                            .y(-1.0, 1.0)
                            .mark(scatter(dots).radius(2.0))
                            .hover_radius(24.0)
                            .on_hover(move |h| hovered.set(h))
                            .build()
                            .width(400.0)
                            .height(200.0),
                    )
                    .into_element()
            },
            900,
            500,
            1.0,
        )
        .expect("mounts");
        sc.settle().expect("settles");
        sc.hover(200.0 * sx + dx, 100.0 * sy + dy);
        sc.settle().expect("settles");
        hovered.get_untracked().is_some()
    }

    #[test]
    fn a_dots_reach_is_window_pixels_under_a_non_uniform_scale() {
        // Stretched to (2, 0.5): the dot's local reach is an ellipse of
        // 12 by 48 around it.
        assert!(dot_hovered_under(2.0, 0.5, (20.0, 0.0)), "20 px across is inside 24");
        assert!(!dot_hovered_under(2.0, 0.5, (30.0, 0.0)), "30 px across is outside 24");
        assert!(dot_hovered_under(2.0, 0.5, (0.0, 20.0)), "20 px down is inside 24");
        assert!(!dot_hovered_under(2.0, 0.5, (0.0, 30.0)), "30 px down is outside 24");
    }

    #[test]
    fn a_dot_inside_the_window_reach_is_not_hidden_by_a_nearer_one_outside() {
        // Scale (2, 0.5), pointer 2 px right of the first dot's x: the dot at
        // x 54 is 15 local and 30 window px away (outside 24); the dot at
        // (50, -0.4) is 40 local and 20 window px away (inside).
        let dots = [(50, -0.4), (54, 0.0)];
        assert!(dots_hovered_under(2.0, 0.5, (2.0, 0.0), &dots));
    }

    #[test]
    fn steady_plot_hover_skips_the_query_and_paint() -> Result<(), crate::ScenarioError> {
        use crate::chunk::plot::{line, plot, series};
        let s = series();
        s.push(1, 1.);
        let mut scene = crate::Scenario::measuring(
            move || plot().mark(line(s)).on_hover(|_| {}).build().size(100.).into_element(),
            100,
            100,
            1.,
        )?;
        scene.settle()?;
        scene.hover(60., 55.);
        scene.settle()?;
        let count = |scene: &crate::Scenario| scene.pipeline().input_state().drawing_hover.as_ref().map(|d| d.queries);
        assert_eq!(count(&scene), Some(1));
        assert_eq!(scene.frame("steady plot")?.paint.recorded, 0);
        assert_eq!(count(&scene), Some(1));
        Ok(())
    }

    /// Review N2 (class 5): the judged reach is keyed by its bits, so a NaN
    /// hover radius, which never equals itself, still reuses the judgement
    /// when the pointer comes back to the same place.
    #[test]
    fn a_nan_hover_radius_reuses_the_judgement_of_a_steady_pointer() -> Result<(), crate::ScenarioError> {
        use crate::chunk::plot::{line, plot, series};
        let s = series();
        s.push(1, 1.);
        let mut scene = crate::Scenario::measuring(
            move || {
                plot()
                    .mark(line(s))
                    .hover_radius(f32::NAN)
                    .on_hover(|_| {})
                    .build()
                    .size(100.)
                    .into_element()
            },
            100,
            100,
            1.,
        )?;
        scene.settle()?;
        scene.hover(60., 55.);
        scene.settle()?;
        let count = |scene: &crate::Scenario| scene.pipeline().input_state().drawing_hover.as_ref().map(|d| d.queries);
        assert_eq!(count(&scene), Some(1));
        scene.hover(60., 55.);
        scene.settle()?;
        assert_eq!(count(&scene), Some(1), "the same pointer, the same reach bits");
        Ok(())
    }

    fn key(c: &str, primary: bool) -> KeyEvent {
        KeyEvent {
            key: Key::Character(c.into()),
            repeat: false,
            text: Some(c.to_owned()),
            modifiers: Modifiers {
                command: primary,
                control: primary,
                ..Modifiers::default()
            },
        }
    }

    fn named(k: NamedKey, word: bool, shift: bool) -> KeyEvent {
        KeyEvent {
            key: Key::Named(k),
            repeat: false,
            text: None,
            modifiers: Modifiers {
                shift,
                alt: word && cfg!(target_os = "macos"),
                control: word && !cfg!(target_os = "macos"),
                ..Modifiers::default()
            },
        }
    }

    type Log = std::rc::Rc<std::cell::RefCell<Vec<String>>>;

    /// `d` with a handler of every kind the pointer and the keyboard run,
    /// each writing `who` and the kind to `log`.
    fn every_handler(d: crate::element::Div, who: &'static str, log: &Log) -> crate::element::Div {
        let put = |what: &'static str| {
            let log = log.clone();
            move || log.borrow_mut().push(format!("{who} {what}"))
        };
        let (click, down, drag, touch, long, secondary) = (
            put("click"),
            put("mouse down"),
            put("drag"),
            put("touch"),
            put("long press"),
            put("secondary click"),
        );
        d.on_click(move |_| click())
            .on_mouse_down(move |_| down())
            .on_drag(move |e| {
                if e.phase == DragPhase::Start {
                    drag();
                }
            })
            .on_touch(move |e| {
                if e.phase == TouchPhase::Started {
                    touch();
                }
            })
            .on_long_press(move |_| long())
            .on_secondary_click(move |_| secondary())
    }

    fn taken(log: &Log) -> Vec<String> {
        std::mem::take(&mut *log.borrow_mut())
    }

    fn finger(phase: TouchPhase, x: f32, y: f32) -> TouchEvent {
        TouchEvent {
            id: 1,
            kind: PointerKind::Touch,
            phase,
            x,
            y,
        }
    }

    /// Hold a finger at `(x, y)` past the long-press time and lift it.
    fn hold(ui: &mut InputState, frame: &Frame, text: &mut TextSystem, x: f32, y: f32) {
        ui.touch(frame, text, &finger(TouchPhase::Started, x, y));
        let later = crate::clock::current_seconds() + crate::gesture::LONG_PRESS.as_secs_f32() + 0.1;
        crate::clock::advance_to(std::time::Duration::from_secs_f32(later));
        ui.long_presses(frame, text);
        ui.touch(frame, text, &finger(TouchPhase::Ended, x, y));
    }

    /// The root owns every gesture; an unavailable child (with a child of
    /// its own) at y 0..40, a disabled one at 40..80, the root's own box at
    /// 80..100. Each child has every handler too.
    fn blocked_tree(log: &Log, focus: crate::focus::FocusHandle) -> crate::element::Element {
        let unavailable = every_handler(crate::element::div(), "unavailable", log)
            .unavailable(true)
            .track_focus(focus)
            .width(100.0)
            .height(40.0)
            .child(crate::element::div().width(100.0).height(20.0));
        let disabled = every_handler(crate::element::div(), "disabled", log)
            .disabled(true)
            .width(100.0)
            .height(40.0)
            .child(crate::element::div().width(100.0).height(20.0));
        every_handler(crate::element::div(), "root", log)
            .width(400.0)
            .height(100.0)
            .child(unavailable)
            .child(disabled)
            .into_element()
    }

    #[test]
    fn an_unavailable_node_blocks_activation_but_passes_gestures_to_its_ancestors() {
        let log = Log::default();
        let focus = crate::focus::FocusHandle::new();
        let root = blocked_tree(&log, focus);
        let mut text = TextSystem::new();
        let mut ui = InputState::default();
        let frame = layout(
            &root,
            400.0,
            100.0,
            ui.state(),
            &mut crate::motion::Motion::default(),
            &mut text,
        );

        // A press and a click inside it: the root's press and drag run, as
        // gestures; no click, on it or through it; its own press handlers
        // do not, but the press focuses it.
        ui.mouse_down(&frame, &mut text, 10.0, 10.0);
        ui.mouse_up(&frame, 10.0, 10.0);
        assert_eq!(taken(&log), ["root mouse down", "root drag"]);
        assert_eq!(focus::focused(), Some(focus.id()), "a press focuses it");
        // On itself, beside its child: the same.
        ui.mouse_down(&frame, &mut text, 10.0, 30.0);
        ui.mouse_up(&frame, 10.0, 30.0);
        assert_eq!(taken(&log), ["root mouse down", "root drag"]);

        // A secondary click opens the root's context menu.
        ui.button_down(&frame, &mut text, 10.0, 10.0, PointerButton::Secondary);
        assert_eq!(taken(&log), ["root secondary click"]);

        // A tap: the root's touch, press and drag; still no click.
        ui.touch(&frame, &mut text, &finger(TouchPhase::Started, 10.0, 10.0));
        ui.touch(&frame, &mut text, &finger(TouchPhase::Ended, 10.0, 10.0));
        assert_eq!(taken(&log), ["root touch", "root mouse down", "root drag"]);

        // A long press: the root's, as its secondary click is.
        hold(&mut ui, &frame, &mut text, 10.0, 10.0);
        assert_eq!(taken(&log), ["root touch", "root long press"]);

        // A pan drags the root from it.
        ui.touch(&frame, &mut text, &finger(TouchPhase::Started, 10.0, 10.0));
        ui.touch(&frame, &mut text, &finger(TouchPhase::Moved, 60.0, 10.0));
        ui.touch(&frame, &mut text, &finger(TouchPhase::Ended, 60.0, 10.0));
        assert_eq!(taken(&log), ["root touch", "root drag"]);

        // Enter, Space and a screen reader's Click activate nothing.
        focus.focus();
        ui.sync_focus(&crate::layout::LayoutTree::default());
        for k in [NamedKey::Enter, NamedKey::Space] {
            ui.key(&frame, &mut text, &named(k, false, false));
        }
        let i = focused_node(&frame, focus.id()).expect("the unavailable node");
        let id = access::id_of(frame.node(i).expect("laid-out node").id);
        ui.act(
            &frame,
            &mut text,
            &ActionRequest {
                action: Action::Click,
                target_tree: accesskit::TreeId::ROOT,
                target_node: id,
                data: None,
            },
        );
        assert_eq!(
            taken(&log),
            Vec::<String>::new(),
            "no activation on an unavailable node"
        );

        // Beside it, the root takes all of it, its click too.
        ui.mouse_down(&frame, &mut text, 10.0, 90.0);
        ui.mouse_up(&frame, 10.0, 90.0);
        assert_eq!(taken(&log), ["root mouse down", "root drag", "root click"]);
    }

    #[test]
    fn enter_and_space_with_alt_control_or_the_system_key_press_nothing() {
        let log = Log::default();
        let focus = crate::focus::FocusHandle::new();
        let root = every_handler(
            crate::element::div().track_focus(focus).width(100.0).height(40.0),
            "button",
            &log,
        )
        .into_element();
        let mut text = TextSystem::new();
        let mut ui = InputState::default();
        let frame = laid_out(&root, &ui, &mut text);
        focus.focus();
        ui.sync_focus(&crate::layout::LayoutTree::default());
        let held = |shift, alt, control, command| Modifiers {
            shift,
            alt,
            control,
            command,
        };
        let cases = [
            ("alone", held(false, false, false, false), true),
            ("Shift", held(true, false, false, false), true),
            ("Alt", held(false, true, false, false), false),
            ("Control", held(false, false, true, false), false),
            ("the system key", held(false, false, false, true), false),
            ("Shift+Alt", held(true, true, false, false), false),
        ];
        for k in [NamedKey::Enter, NamedKey::Space] {
            for (name, modifiers, presses) in cases {
                let ev = KeyEvent {
                    key: Key::Named(k),
                    text: None,
                    modifiers,
                    repeat: false,
                };
                ui.key(&frame, &mut text, &ev);
                let want: Vec<String> = if presses {
                    vec!["button click".to_owned()]
                } else {
                    Vec::new()
                };
                assert_eq!(taken(&log), want, "{k:?} {name}");
            }
        }
        // A space typed with Alt held, as a layout that does not name it
        // Space sends it, is a chord too.
        let typed = KeyEvent {
            key: Key::Character(" ".into()),
            text: Some(" ".into()),
            modifiers: held(false, true, false, false),
            repeat: false,
        };
        ui.key(&frame, &mut text, &typed);
        assert_eq!(taken(&log), Vec::<String>::new(), "typed space with Alt");
    }

    #[test]
    fn a_disabled_node_runs_nothing_but_passes_gestures_to_its_ancestors() {
        let log = Log::default();
        let root = blocked_tree(&log, crate::focus::FocusHandle::new());
        let mut text = TextSystem::new();
        let mut ui = InputState::default();
        let frame = laid_out(&root, &ui, &mut text);
        focus::set_focus(None, false);
        // On it (y 50) and on its child, disabled with it (y 70).
        for y in [50.0, 70.0] {
            ui.mouse_down(&frame, &mut text, 10.0, y);
            ui.mouse_up(&frame, 10.0, y);
            assert_eq!(
                taken(&log),
                ["root mouse down", "root drag"],
                "a press, no click, at y {y}"
            );
            ui.button_down(&frame, &mut text, 10.0, y, PointerButton::Secondary);
            assert_eq!(taken(&log), ["root secondary click"]);
            ui.touch(&frame, &mut text, &finger(TouchPhase::Started, 10.0, y));
            ui.touch(&frame, &mut text, &finger(TouchPhase::Ended, 10.0, y));
            assert_eq!(
                taken(&log),
                ["root touch", "root mouse down", "root drag"],
                "a tap, no click"
            );
            hold(&mut ui, &frame, &mut text, 10.0, y);
            assert_eq!(taken(&log), ["root touch", "root long press"]);
            ui.touch(&frame, &mut text, &finger(TouchPhase::Started, 10.0, y));
            ui.touch(&frame, &mut text, &finger(TouchPhase::Moved, 60.0, y));
            ui.touch(&frame, &mut text, &finger(TouchPhase::Ended, 60.0, y));
            assert_eq!(taken(&log), ["root touch", "root drag"], "a pan drags the root");
        }
        assert_eq!(focus::focused(), None, "a press on a disabled node moves no focus");
    }

    /// A notched wheel's turn at `point`, now.
    fn notched(point: (f32, f32)) -> crate::compositor::WheelStep {
        crate::compositor::WheelStep {
            point,
            time: crate::clock::current_nanos(),
            ..crate::compositor::WheelStep::default()
        }
    }

    crate::engine::engine_local! {
        /// The test's window tree: each test runs on a thread of its own,
        /// so the frames it lays out are passes of one retained tree, whose
        /// nodes keep their ids from frame to frame as a window's do
        /// (ADR-0026, "Node identity").
        [Fresh] static TREE: std::cell::RefCell<Option<Box<crate::layout::LayoutTree>>> =
            const { std::cell::RefCell::new(None) };
    }

    /// The frame `root` lays out to in 400 by 100, a pass of the test's
    /// retained tree.
    fn laid_out(root: &crate::element::Element, ui: &InputState, text: &mut TextSystem) -> Frame {
        TREE.with_borrow_mut(|t| {
            t.get_or_insert_with(Box::default)
                .layout(
                    root,
                    400.0,
                    100.0,
                    ui.state(),
                    &mut crate::motion::Motion::default(),
                    text,
                )
                .clone()
        })
    }

    fn click_of(frame: &Frame, i: usize) -> ActionRequest {
        ActionRequest {
            action: Action::Click,
            target_tree: accesskit::TreeId::ROOT,
            target_node: access::id_of(frame.node(i).expect("laid-out node").id),
            data: None,
        }
    }

    #[test]
    fn disabled_is_inherited_by_the_subtree_as_a_disabled_fieldset_disables_its_controls() {
        let log = Log::default();
        let (first, inner, last) = (
            crate::focus::FocusHandle::new(),
            crate::focus::FocusHandle::new(),
            crate::focus::FocusHandle::new(),
        );
        let put = |what: &'static str| {
            let log = log.clone();
            move || log.borrow_mut().push(what.to_owned())
        };
        let (click, key, window_key) = (put("click"), put("key"), put("window key"));
        let control = crate::element::div()
            .role(accesskit::Role::Button)
            .track_focus(inner)
            .on_click(move |_| click())
            .on_key_down(move |_| {
                key();
                true
            })
            .on_window_key(move |_| {
                window_key();
                true
            })
            .width(100.0)
            .height(40.0)
            .child(crate::element::div().width(50.0).height(20.0));
        let root = crate::element::div()
            .display(crate::style::Display::Flex)
            .width(400.0)
            .height(100.0)
            .child(crate::element::div().track_focus(first).width(50.0).height(40.0))
            .child(
                crate::element::div()
                    .disabled(true)
                    .width(100.0)
                    .height(40.0)
                    .child(control),
            )
            .child(crate::element::div().track_focus(last).width(50.0).height(40.0))
            .into_element();
        let mut text = TextSystem::new();
        let mut ui = InputState::default();
        let frame = laid_out(&root, &ui, &mut text);
        let control = hit(&frame, 60.0, 30.0).expect("the control's child");
        let control = frame.node(control).expect("laid-out node").parent.expect("the control");

        // Tab goes past it.
        focus::set_focus(Some(first.id()), true);
        ui.key(&frame, &mut text, &named(NamedKey::Tab, false, false));
        assert_eq!(
            focus::focused(),
            Some(last.id()),
            "Tab skips a control in a disabled subtree"
        );
        // It takes no focus, so no keys; Enter, Space and its window key run nothing.
        inner.focus();
        ui.sync_focus(&crate::layout::LayoutTree::default());
        assert_eq!(focused_node(&frame, inner.id()), None, "it holds no focus");
        for k in [NamedKey::Enter, NamedKey::Space, NamedKey::ArrowDown] {
            ui.key(&frame, &mut text, &named(k, false, false));
        }
        // A screen reader's Click and Focus do nothing; a press clicks nothing.
        ui.act(&frame, &mut text, &click_of(&frame, control));
        ui.act(
            &frame,
            &mut text,
            &ActionRequest {
                action: Action::Focus,
                ..click_of(&frame, control)
            },
        );
        ui.mouse_down(&frame, &mut text, 60.0, 30.0);
        ui.mouse_up(&frame, 60.0, 30.0);
        assert_eq!(
            taken(&log),
            Vec::<String>::new(),
            "nothing runs inside a disabled subtree"
        );

        // AccessKit reads it and what it holds as disabled, and offers no Click.
        let tree = access::tree(&frame, None, 1.0, "test", &mut text);
        let node = |i: usize| {
            let id = access::id_of(frame.node(i).expect("laid-out node").id);
            tree.nodes.iter().find(|(n, _)| *n == id).map(|(_, n)| n.clone())
        };
        let c = node(control).expect("the control in the tree");
        assert!(c.is_disabled(), "the control is read as disabled");
        assert!(!c.supports_action(Action::Click), "and offers no Click");
        assert!(!c.supports_action(Action::Focus), "nor Focus");
        let behaviour = frame
            .behaviour(hit(&frame, 60.0, 30.0).expect("its child"))
            .expect("behaviour");
        assert!(behaviour.disabled, "its child is disabled too");
    }

    #[test]
    fn a_drag_from_a_disabled_button_inside_a_drawer_still_drags_the_drawer() {
        let log = Log::default();
        let phases = |who: &'static str| {
            let log = log.clone();
            move |e: &DragEvent| log.borrow_mut().push(format!("{who} {:?}", e.phase))
        };
        let own = log.clone();
        let button = crate::element::div()
            .role(accesskit::Role::Button)
            .disabled(true)
            .on_click(move |_| own.borrow_mut().push("button click".to_owned()))
            .on_drag(phases("button"))
            .width(100.0)
            .height(40.0);
        let root = crate::element::div()
            .on_drag(phases("drawer"))
            .width(400.0)
            .height(100.0)
            .child(button)
            .into_element();
        let mut text = TextSystem::new();
        let mut ui = InputState::default();
        let frame = laid_out(&root, &ui, &mut text);
        ui.mouse_down(&frame, &mut text, 10.0, 10.0);
        ui.pointer_moved(&frame, &mut text, 10.0, 60.0);
        ui.mouse_up(&frame, 10.0, 60.0);
        assert_eq!(
            taken(&log),
            ["drawer Start", "drawer Move", "drawer End"],
            "by the mouse"
        );
        ui.touch(&frame, &mut text, &finger(TouchPhase::Started, 10.0, 10.0));
        ui.touch(&frame, &mut text, &finger(TouchPhase::Moved, 10.0, 60.0));
        ui.touch(&frame, &mut text, &finger(TouchPhase::Ended, 10.0, 60.0));
        assert_eq!(
            taken(&log),
            ["drawer Start", "drawer Move", "drawer End"],
            "by a finger"
        );
    }

    /// An `on_touch` box at 0..100 by 0..40, disabled or not, inside a root
    /// with an `on_touch` of its own; each writes the phases it gets.
    fn touched(log: &Log, disabled: bool) -> crate::element::Element {
        let phases = |who: &'static str| {
            let log = log.clone();
            move |e: &TouchEvent| log.borrow_mut().push(format!("{who} {:?}", e.phase))
        };
        crate::element::div()
            .on_touch(phases("root"))
            .width(400.0)
            .height(100.0)
            .child(
                crate::element::div()
                    .disabled(disabled)
                    .on_touch(phases("box"))
                    .width(100.0)
                    .height(40.0),
            )
            .into_element()
    }

    #[test]
    fn a_contact_keeps_its_touch_target_and_cancels_it_once_when_it_is_disabled() {
        let log = Log::default();
        let mut text = TextSystem::new();
        let mut ui = InputState::default();
        let enabled = laid_out(&touched(&log, false), &ui, &mut text);
        let disabled = laid_out(&touched(&log, true), &ui, &mut text);

        // Captured: moved off the box, the box still gets its phases.
        ui.touch(&enabled, &mut text, &finger(TouchPhase::Started, 10.0, 10.0));
        ui.touch(&enabled, &mut text, &finger(TouchPhase::Moved, 10.0, 80.0));
        ui.touch(&enabled, &mut text, &finger(TouchPhase::Ended, 10.0, 80.0));
        assert_eq!(taken(&log), ["box Started", "box Moved", "box Ended"]);

        // Disabled while held (a number field's button held to its max):
        // the box gets `Cancelled` once, then nothing, and the root, which
        // never saw it start, gets nothing either.
        ui.touch(&enabled, &mut text, &finger(TouchPhase::Started, 10.0, 10.0));
        ui.touch(&disabled, &mut text, &finger(TouchPhase::Moved, 12.0, 10.0));
        ui.touch(&disabled, &mut text, &finger(TouchPhase::Moved, 14.0, 10.0));
        ui.touch(&disabled, &mut text, &finger(TouchPhase::Ended, 14.0, 10.0));
        assert_eq!(taken(&log), ["box Started", "box Cancelled"]);

        // The next contact goes down as if none had been.
        ui.touch(&enabled, &mut text, &finger(TouchPhase::Started, 10.0, 10.0));
        ui.touch(&enabled, &mut text, &finger(TouchPhase::Ended, 10.0, 10.0));
        assert_eq!(taken(&log), ["box Started", "box Ended"]);
    }

    /// A box at 0..100 by 0..40 taking drags, disabled or not.
    fn dragged(log: &Log, disabled: bool) -> crate::element::Element {
        let log = log.clone();
        crate::element::div()
            .width(400.0)
            .height(100.0)
            .child(
                crate::element::div()
                    .disabled(disabled)
                    .on_drag(move |e| log.borrow_mut().push(format!("{:?}", e.phase)))
                    .width(100.0)
                    .height(40.0),
            )
            .into_element()
    }

    #[test]
    fn a_drag_whose_node_is_disabled_mid_gesture_is_cancelled_once() {
        let log = Log::default();
        let mut text = TextSystem::new();
        let mut ui = InputState::default();
        let enabled = laid_out(&dragged(&log, false), &ui, &mut text);
        let disabled = laid_out(&dragged(&log, true), &ui, &mut text);

        ui.mouse_down(&enabled, &mut text, 10.0, 10.0);
        ui.pointer_moved(&enabled, &mut text, 20.0, 10.0);
        ui.pointer_moved(&disabled, &mut text, 30.0, 10.0);
        ui.pointer_moved(&disabled, &mut text, 40.0, 10.0);
        ui.mouse_up(&disabled, 40.0, 10.0);
        assert_eq!(taken(&log), ["Start", "Move", "Cancel"], "by the mouse");

        ui.touch(&enabled, &mut text, &finger(TouchPhase::Started, 10.0, 10.0));
        ui.touch(&enabled, &mut text, &finger(TouchPhase::Moved, 60.0, 10.0));
        ui.touch(&disabled, &mut text, &finger(TouchPhase::Moved, 70.0, 10.0));
        ui.touch(&disabled, &mut text, &finger(TouchPhase::Ended, 70.0, 10.0));
        assert_eq!(taken(&log), ["Start", "Move", "Cancel"], "by a finger");
    }

    /// `d` writing `who` and what it gets to `log`: clicks, drag and touch
    /// phases, long presses.
    fn logging(d: crate::element::Div, who: &'static str, log: &Log) -> crate::element::Div {
        let (click, drag, touch, long) = (log.clone(), log.clone(), log.clone(), log.clone());
        d.on_click(move |_| click.borrow_mut().push(format!("{who} click")))
            .on_drag(move |e| drag.borrow_mut().push(format!("{who} {:?}", e.phase)))
            .on_touch(move |e| touch.borrow_mut().push(format!("{who} touch {:?}", e.phase)))
            .on_long_press(move |_| long.borrow_mut().push(format!("{who} long press")))
    }

    /// How [`shifting`] has its target.
    #[derive(Clone, Copy, PartialEq)]
    enum Target {
        Shown,
        /// Hidden: the same node, out of the frame (its slot freed).
        Hidden,
        Gone,
    }

    /// A keyed box at 0..100 by 0..40 that logs as "target", after `before`
    /// keyed boxes of no size that log as "other"; hidden or without it
    /// as `target` says.
    fn shifting(log: &Log, before: u64, target: Target) -> crate::element::Element {
        let mut root = crate::element::div().width(400.0).height(100.0);
        for k in 100..100_u64.saturating_add(before) {
            root = root.child(
                logging(crate::element::div().key(k), "other", log)
                    .width(0.0)
                    .height(0.0),
            );
        }
        if target != Target::Gone {
            root = root.child(
                logging(crate::element::div().key(1), "target", log)
                    .width(100.0)
                    .height(40.0)
                    .display(if target == Target::Hidden {
                        crate::style::Display::None
                    } else {
                        crate::style::Display::Block
                    }),
            );
        }
        root.into_element()
    }

    /// The frame index of the box [`shifting`] keys 1.
    fn target_at(frame: &Frame) -> usize {
        let key = crate::geometry::PathSeg::Key(1);
        frame
            .entries()
            .find_map(|(i, n)| (n.seg == key).then_some(i))
            .expect("the target")
    }

    /// Three frames of [`shifting`]: the target first, after it moved to
    /// another index in the frame with another node at its old one, and
    /// gone. A frame entry keeps its slot while its node is in the frame
    /// (ADR-0046), so an insert before it no longer moves it: the target
    /// is hidden (its slot freed), a sibling inserted takes that slot, and
    /// the target shown again takes another, unseen by input in between.
    fn shifted(log: &Log, ui: &InputState, text: &mut TextSystem) -> (Frame, Frame, Frame) {
        let first = laid_out(&shifting(log, 0, Target::Shown), ui, text);
        laid_out(&shifting(log, 0, Target::Hidden), ui, text);
        laid_out(&shifting(log, 1, Target::Hidden), ui, text);
        let moved = laid_out(&shifting(log, 1, Target::Shown), ui, text);
        let gone = laid_out(&shifting(log, 1, Target::Gone), ui, text);
        assert_eq!(
            moved.node(target_at(&moved)).map(|n| n.id),
            first.node(target_at(&first)).map(|n| n.id),
            "the same node"
        );
        let (was, now) = (target_at(&first), target_at(&moved));
        assert_ne!(was, now, "the target moved in the frame");
        assert_eq!(
            moved.node(was).expect("laid-out node").seg,
            crate::geometry::PathSeg::Key(100),
            "where it was is another node that takes every gesture"
        );
        (first, moved, gone)
    }

    #[test]
    fn a_drag_follows_its_node_when_a_rebuild_moves_it_in_the_frame() {
        let log = Log::default();
        let mut text = TextSystem::new();
        let mut ui = InputState::default();
        let (first, moved, _) = shifted(&log, &ui, &mut text);

        ui.mouse_down(&first, &mut text, 10.0, 10.0);
        ui.pointer_moved(&first, &mut text, 20.0, 10.0);
        ui.pointer_moved(&moved, &mut text, 30.0, 10.0);
        ui.mouse_up(&moved, 30.0, 10.0);
        assert_eq!(
            taken(&log),
            [
                "target Start",
                "target Move",
                "target Move",
                "target End",
                "target click"
            ],
            "by the mouse"
        );

        ui.touch(&first, &mut text, &finger(TouchPhase::Started, 10.0, 10.0));
        ui.touch(&first, &mut text, &finger(TouchPhase::Moved, 60.0, 10.0));
        ui.touch(&moved, &mut text, &finger(TouchPhase::Moved, 70.0, 10.0));
        ui.touch(&moved, &mut text, &finger(TouchPhase::Ended, 70.0, 10.0));
        assert_eq!(
            taken(&log),
            [
                "target touch Started",
                "target touch Moved",
                "target Start",
                "target Move",
                "target touch Moved",
                "target Move",
                "target End",
                "target touch Ended",
            ],
            "by a finger"
        );
    }

    #[test]
    fn a_drag_whose_node_goes_mid_gesture_is_cancelled_once_through_the_handler_it_had() {
        let log = Log::default();
        let mut text = TextSystem::new();
        let mut ui = InputState::default();
        let (first, _, gone) = shifted(&log, &ui, &mut text);

        ui.mouse_down(&first, &mut text, 10.0, 10.0);
        ui.pointer_moved(&first, &mut text, 20.0, 10.0);
        ui.pointer_moved(&gone, &mut text, 30.0, 10.0);
        ui.pointer_moved(&gone, &mut text, 40.0, 10.0);
        ui.mouse_up(&gone, 40.0, 10.0);
        assert_eq!(
            taken(&log),
            ["target Start", "target Move", "target Cancel"],
            "by the mouse"
        );

        ui.touch(&first, &mut text, &finger(TouchPhase::Started, 10.0, 10.0));
        ui.touch(&first, &mut text, &finger(TouchPhase::Moved, 60.0, 10.0));
        ui.touch(&gone, &mut text, &finger(TouchPhase::Moved, 70.0, 10.0));
        ui.touch(&gone, &mut text, &finger(TouchPhase::Moved, 80.0, 10.0));
        ui.touch(&gone, &mut text, &finger(TouchPhase::Ended, 80.0, 10.0));
        assert_eq!(
            taken(&log),
            [
                "target touch Started",
                "target touch Moved",
                "target Start",
                "target Move",
                "target Cancel",
                "target touch Cancelled",
            ],
            "by a finger"
        );

        // The next gesture starts as if none had been.
        ui.mouse_down(&first, &mut text, 10.0, 10.0);
        ui.mouse_up(&first, 10.0, 10.0);
        assert_eq!(taken(&log), ["target Start", "target End", "target click"]);
    }

    #[test]
    fn a_press_clicks_and_holds_the_node_it_went_down_on_when_a_rebuild_moves_it() {
        let log = Log::default();
        let mut text = TextSystem::new();
        let mut ui = InputState::default();
        let (first, moved, gone) = shifted(&log, &ui, &mut text);

        ui.mouse_down(&first, &mut text, 10.0, 10.0);
        ui.mouse_up(&moved, 10.0, 10.0);
        assert_eq!(taken(&log), ["target Start", "target End", "target click"], "a click");

        // A tap: the touch went down on the target, which moved in the
        // frame before it lifted.
        ui.touch(&first, &mut text, &finger(TouchPhase::Started, 10.0, 10.0));
        ui.touch(&moved, &mut text, &finger(TouchPhase::Ended, 10.0, 10.0));
        assert_eq!(
            taken(&log),
            [
                "target touch Started",
                "target Start",
                "target End",
                "target click",
                "target touch Ended"
            ],
            "a tap"
        );

        // A long press runs on the node the finger went down on.
        ui.touch(&first, &mut text, &finger(TouchPhase::Started, 10.0, 10.0));
        let later = crate::clock::current_seconds() + crate::gesture::LONG_PRESS.as_secs_f32() + 0.1;
        crate::clock::advance_to(std::time::Duration::from_secs_f32(later));
        ui.long_presses(&moved, &mut text);
        ui.touch(&moved, &mut text, &finger(TouchPhase::Ended, 10.0, 10.0));
        assert_eq!(
            taken(&log),
            ["target touch Started", "target long press", "target touch Ended"],
            "a long press"
        );

        // Pressed, then gone: the release over where it was clicks nothing.
        ui.mouse_down(&first, &mut text, 10.0, 10.0);
        ui.mouse_up(&gone, 10.0, 10.0);
        assert_eq!(taken(&log), ["target Start", "target Cancel"], "gone");
    }

    #[test]
    fn a_press_on_an_unavailable_box_focuses_what_it_hands_focus_to() {
        let (first, second) = (crate::focus::FocusHandle::new(), crate::focus::FocusHandle::new());
        let ran = std::rc::Rc::new(std::cell::Cell::new(false));
        let own = ran.clone();
        let root = crate::element::div()
            .width(400.0)
            .height(100.0)
            .child(
                crate::element::div()
                    .unavailable(true)
                    .press_focuses(move || (!second.is_focused()).then_some(first))
                    .on_mouse_down(move |_| own.set(true))
                    .display(crate::style::Display::Flex)
                    .width(300.0)
                    .height(40.0)
                    .child(crate::element::div().track_focus(first).width(50.0).height(40.0))
                    .child(crate::element::div().track_focus(second).width(50.0).height(40.0)),
            )
            .into_element();
        let mut text = TextSystem::new();
        let mut ui = InputState::default();
        let frame = layout(
            &root,
            400.0,
            100.0,
            ui.state(),
            &mut crate::motion::Motion::default(),
            &mut text,
        );
        focus::set_focus(None, false);
        ui.mouse_down(&frame, &mut text, 200.0, 20.0);
        ui.mouse_up(&frame, 200.0, 20.0);
        assert_eq!(focus::focused(), Some(first.id()), "beside its parts, the first");
        assert!(!ran.get(), "its own press handler does not run");
        ui.mouse_down(&frame, &mut text, 75.0, 20.0);
        ui.mouse_up(&frame, 75.0, 20.0);
        assert_eq!(focus::focused(), Some(second.id()), "on a part, that part");
        ui.mouse_down(&frame, &mut text, 200.0, 20.0);
        assert_eq!(focus::focused(), Some(second.id()), "handed none, focus stays");
    }

    /// `d` writing `who` and what it gets to `log`: a mouse down, clicks,
    /// drag and touch phases, long presses.
    fn tapped(d: crate::element::Div, who: &'static str, log: &Log) -> crate::element::Div {
        let down = log.clone();
        logging(d, who, log).on_mouse_down(move |_| down.borrow_mut().push(format!("{who} mouse down")))
    }

    /// Boxes of 100 by 40 stacked from the top, keyed and focusable, each
    /// [`tapped`] as its name.
    fn column(log: &Log, boxes: &[(u64, &'static str, crate::focus::FocusHandle)]) -> crate::element::Element {
        let mut root = crate::element::div().width(400.0).height(100.0);
        for &(k, who, f) in boxes {
            root = root.child(
                tapped(crate::element::div().key(k), who, log)
                    .track_focus(f)
                    .width(100.0)
                    .height(40.0),
            );
        }
        root.into_element()
    }

    #[test]
    fn a_tap_goes_whole_to_the_node_under_it_as_it_lifts_when_it_went_down_there() {
        let log = Log::default();
        let mut text = TextSystem::new();
        let mut ui = InputState::default();
        let (a, b) = (crate::focus::FocusHandle::new(), crate::focus::FocusHandle::new());
        // Passes of one tree: A kept as B comes to the top, then gone.
        let first = laid_out(&column(&log, &[(1, "A", a)]), &ui, &mut text);
        // B came to the top and A moved below it.
        let swapped = laid_out(&column(&log, &[(2, "B", b), (1, "A", a)]), &ui, &mut text);
        // A replaced by B before the finger lifts.
        let replaced = laid_out(&column(&log, &[(2, "B", b)]), &ui, &mut text);
        let path_a = first
            .node(hit(&first, 10.0, 10.0).expect("A"))
            .expect("laid-out node")
            .id;

        // Replaced: what the finger went down on has gone, so its lift is
        // no tap, and B, made in its place, takes nothing of it. A gets
        // only the cancel of the raw touch it captured as the finger went
        // down, once it has gone.
        focus::set_focus(None, false);
        ui.touch(&first, &mut text, &finger(TouchPhase::Started, 10.0, 10.0));
        assert!(
            ui.state().active.contains(&path_a),
            "the touch presses A as it goes down"
        );
        ui.touch(&replaced, &mut text, &finger(TouchPhase::Ended, 10.0, 10.0));
        assert_eq!(taken(&log), ["A touch Started", "A touch Cancelled"], "replaced");
        assert_eq!(focus::focused(), None, "no tap focuses B");
        assert!(ui.state().active.is_empty(), "nothing is left pressed");

        // Swapped: B came over A, which is still there below it. B is
        // neither A nor above it, so it takes nothing of the tap; A keeps
        // its captured raw touch phases (Chrome's `touchend` goes where
        // `touchstart` went), and its pressed look ends.
        focus::set_focus(None, false);
        ui.touch(&first, &mut text, &finger(TouchPhase::Started, 10.0, 10.0));
        ui.touch(&swapped, &mut text, &finger(TouchPhase::Ended, 10.0, 10.0));
        assert_eq!(taken(&log), ["A touch Started", "A touch Ended"], "swapped");
        assert_eq!(focus::focused(), None, "B is not focused");
        assert!(ui.state().active.is_empty(), "A's pressed look ended");

        // The mouse keeps its rule: a click only when released over the
        // node pressed.
        ui.mouse_down(&first, &mut text, 10.0, 10.0);
        ui.mouse_up(&replaced, 10.0, 10.0);
        assert_eq!(
            taken(&log),
            ["A mouse down", "A Start", "A Cancel"],
            "replaced, by the mouse"
        );
        ui.mouse_down(&first, &mut text, 10.0, 10.0);
        ui.mouse_up(&swapped, 10.0, 10.0);
        assert_eq!(
            taken(&log),
            ["A mouse down", "A Start", "A End"],
            "swapped, by the mouse"
        );
    }

    /// A keyed slider of 100 by 40 at the top logging its drag phases and
    /// where they are, as `who`, after `before` keyed boxes of no size.
    fn slider_at(log: &Log, key: u64, who: &'static str, before: u64) -> crate::element::Element {
        let mut root = crate::element::div().width(400.0).height(100.0);
        for k in 100..100_u64.saturating_add(before) {
            root = root.child(crate::element::div().key(k).width(0.0).height(0.0));
        }
        let log = log.clone();
        root.child(
            crate::element::div()
                .key(key)
                .role(accesskit::Role::Slider)
                .on_drag(move |e| {
                    log.borrow_mut()
                        .push(format!("{who} {:?} {:.0},{:.0}", e.phase, e.x, e.y));
                })
                .width(100.0)
                .height(40.0),
        )
        .into_element()
    }

    #[test]
    fn a_slider_under_a_tap_as_it_lifts_gets_one_start_and_end_there() {
        let log = Log::default();
        let mut text = TextSystem::new();
        let mut ui = InputState::default();
        // Passes of one tree: the old slider kept as it moves, then gone.
        let old = laid_out(&slider_at(&log, 1, "old", 0), &ui, &mut text);
        let moved = laid_out(&slider_at(&log, 1, "old", 1), &ui, &mut text);
        let new = laid_out(&slider_at(&log, 2, "new", 0), &ui, &mut text);

        // Replaced: what the finger went down on has gone, so its lift is
        // no tap, and the new slider takes nothing of it.
        ui.touch(&old, &mut text, &finger(TouchPhase::Started, 30.0, 10.0));
        ui.touch(&new, &mut text, &finger(TouchPhase::Ended, 32.0, 11.0));
        assert!(taken(&log).is_empty(), "no tap");

        // The same slider, moved in the frame: it takes it.
        ui.touch(&old, &mut text, &finger(TouchPhase::Started, 30.0, 10.0));
        ui.touch(&moved, &mut text, &finger(TouchPhase::Ended, 30.0, 10.0));
        assert_eq!(taken(&log), ["old Start 30,10", "old End 30,10"]);
    }

    #[test]
    fn a_frame_that_places_a_held_drag_again_is_no_move() {
        let log = Log::default();
        let mut text = TextSystem::new();
        let mut ui = InputState::default();
        let first = laid_out(&slider_at(&log, 1, "s", 0), &ui, &mut text);
        // The same slider in the same place, its frame laid out anew.
        let again = laid_out(&slider_at(&log, 1, "s", 1), &ui, &mut text);

        ui.mouse_down(&first, &mut text, 30.0, 10.0);
        ui.rehover(&first, &mut text);
        ui.pointer_moved(&first, &mut text, 40.0, 10.0);
        ui.rehover(&again, &mut text);
        ui.rehover(&again, &mut text);
        // A move the pointer made is one, even to where it was.
        ui.pointer_moved(&again, &mut text, 40.0, 10.0);
        ui.mouse_up(&again, 40.0, 10.0);
        assert_eq!(
            taken(&log),
            ["s Start 30,10", "s Move 40,10", "s Move 40,10", "s End 40,10"]
        );
    }

    /// A keyed slider of 100 by 40 at the top of a keyed container 100 tall
    /// that scrolls (200 more below the slider), logging its drag phases
    /// and where they are in its own box.
    fn scrolled_slider(log: &Log) -> crate::element::Element {
        let log = log.clone();
        crate::element::div()
            .width(400.0)
            .height(100.0)
            .child(
                crate::element::div()
                    .key(9)
                    .width(100.0)
                    .height(100.0)
                    .overflow_y(crate::style::Overflow::Scroll)
                    .child(
                        crate::element::div()
                            .key(1)
                            .role(accesskit::Role::Slider)
                            .on_drag(move |e| {
                                log.borrow_mut().push(format!(
                                    "{:?} {:.0},{:.0}",
                                    e.phase,
                                    e.x - e.bounds.x,
                                    e.y - e.bounds.y
                                ));
                            })
                            .width(100.0)
                            .height(40.0),
                    )
                    .child(crate::element::div().width(100.0).height(200.0)),
            )
            .into_element()
    }

    #[test]
    fn a_held_slider_scrolled_under_a_resting_pointer_moves_once_to_where_it_is_in_it() {
        let log = Log::default();
        let mut text = TextSystem::new();
        let mut ui = InputState::default();
        let first = laid_out(&scrolled_slider(&log), &ui, &mut text);
        let container = first
            .walk()
            .find(|n| n.seg == crate::geometry::PathSeg::Key(9))
            .expect("the container")
            .id;

        ui.mouse_down(&first, &mut text, 30.0, 10.0);
        ui.rehover(&first, &mut text);
        assert_eq!(taken(&log), ["Start 30,10"]);

        // The wheel scrolls the container under the pointer: the frame that
        // places the slider 5 higher moves it once, 5 further down in it.
        assert!(ui.wheel(&first, 0.0, 5.0).redraw, "the wheel scrolls");
        ui.rehover(&first, &mut text);
        let scrolled = laid_out(&scrolled_slider(&log), &ui, &mut text);
        ui.rehover(&scrolled, &mut text);
        ui.rehover(&scrolled, &mut text);
        // Laid out anew, not moved: no move.
        let again = laid_out(&scrolled_slider(&log), &ui, &mut text);
        ui.rehover(&again, &mut text);
        assert_eq!(taken(&log), ["Move 30,15"], "by the wheel");

        // Scrolled by the program: the same.
        ui.state.scroll.insert(container, motion::units2((0.0, 12.0)));
        let jumped = laid_out(&scrolled_slider(&log), &ui, &mut text);
        ui.rehover(&jumped, &mut text);
        ui.rehover(&jumped, &mut text);
        ui.mouse_up(&jumped, 30.0, 10.0);
        assert_eq!(taken(&log), ["Move 30,22", "End 30,22"], "by the program");
    }

    /// The frame index of the node keyed `k`.
    fn keyed(frame: &Frame, k: u64) -> usize {
        let key = crate::geometry::PathSeg::Key(k);
        frame
            .entries()
            .find_map(|(i, n)| (n.seg == key).then_some(i))
            .expect("the keyed node")
    }

    /// A container scrolling down (key 9) holding a box that takes drags
    /// (key 2, logging where they are in its own box), which holds a
    /// container of its own scrolling down (key 3) with a plain box at its
    /// top (key 4): what the compositor scrolls moves the plain box by
    /// both scrolls and the dragged box by the outer one alone.
    fn nested_scrolls(log: &Log) -> crate::element::Element {
        let log = log.clone();
        let inner = crate::element::div()
            .key(3)
            .width(100.0)
            .height(60.0)
            .overflow_y(crate::style::Overflow::Scroll)
            .child(crate::element::div().key(4).width(100.0).height(40.0))
            .child(crate::element::div().width(100.0).height(200.0));
        let dragged = crate::element::div()
            .key(2)
            .on_drag(move |e| {
                log.borrow_mut()
                    .push(format!("{:?} {:.0},{:.0}", e.phase, e.x - e.bounds.x, e.y - e.bounds.y));
            })
            .width(100.0)
            .height(300.0)
            .child(inner);
        crate::element::div()
            .width(400.0)
            .height(100.0)
            .child(
                crate::element::div()
                    .key(9)
                    .width(100.0)
                    .height(100.0)
                    .overflow_y(crate::style::Overflow::Scroll)
                    .child(dragged),
            )
            .into_element()
    }

    /// What the compositor showed of `frame`'s scroll containers.
    fn presented(frame: &Frame, text: &mut TextSystem) -> std::sync::Arc<crate::compositor::Presented> {
        let scroll = frame
            .entries()
            .filter_map(|(i, n)| {
                let s = n.scroll(OUTSIDE)?;
                Some(crate::compositor::ShownScroll {
                    key: crate::compositor::NodeKey::of(n.id),
                    owner: owner_of(frame, i),
                    pos: s.pos,
                    offset: s.offset,
                    applied: s.applied,
                })
            })
            .collect();
        showing(
            frame,
            text,
            crate::compositor::Presented {
                scroll,
                ..crate::compositor::Presented::default()
            },
        )
    }

    /// `shown`, with what `frame` (the frame as the compositor showed it)
    /// gives input to hit: its boxes and property trees, painted.
    fn showing(
        frame: &Frame,
        text: &mut TextSystem,
        shown: crate::compositor::Presented,
    ) -> std::sync::Arc<crate::compositor::Presented> {
        let size = (400, 400);
        let scene = crate::paint::Painter::fresh(frame, text, size, 1.0);
        // The scroll lives on the content transforms' `scroll`, which the
        // compositor resolves into what it presents as it applies a
        // commit (ADR-0048 §2-3, D272): the properties input hits through
        // are the resolved ones, not the layout-space ones paint wrote.
        let scene = crate::compositor::resolve_layout_scene(&scene);
        let mut p = crate::compositor::Presented {
            hits: std::sync::Arc::clone(&scene.compositing.hits),
            scrollers: std::sync::Arc::clone(&scene.compositing.scrollers),
            texts: std::sync::Arc::clone(&scene.compositing.texts),
            properties: scene.properties.clone(),
            scale: scene.scale,
            ..shown
        };
        // Indexed once with its table, as its producer does: every hit
        // after reads that index, none builds one of its own.
        p.index_hits();
        std::sync::Arc::new(p)
    }

    #[test]
    fn a_press_on_a_node_the_compositor_scrolled_is_no_move_until_the_pointer_moves() {
        let log = Log::default();
        let mut text = TextSystem::new();
        let mut ui = InputState::default();
        // What the compositor scrolled to and shows: the outer container 10
        // down, the inner one 5 more; the UI has not taken it in yet.
        let laid = laid_out(&nested_scrolls(&log), &ui, &mut text);
        let (outer, inner) = (
            laid.node(keyed(&laid, 9)).expect("laid-out node").id,
            laid.node(keyed(&laid, 3)).expect("laid-out node").id,
        );
        ui.state.scroll.insert(outer, motion::units2((0.0, 10.0)));
        ui.state.scroll.insert(inner, motion::units2((0.0, 5.0)));
        let scrolled = laid_out(&nested_scrolls(&log), &ui, &mut text);
        let shown = presented(&scrolled, &mut text);
        ui.state.scroll.clear();
        let frame = laid_out(&nested_scrolls(&log), &ui, &mut text);

        // As the window does: the screen showed `shown` when the press came.
        ui.show(Some(shown.clone()));
        ui.take_in(&frame);
        let (hit, owner) = (keyed(&frame, 4), keyed(&frame, 2));
        assert_ne!(
            ui.shown(&frame).to_node(hit, (30.0, 20.0)),
            ui.shown(&frame).to_node(owner, (30.0, 20.0)),
            "the node hit and the drag's owner show shifted apart"
        );
        assert_eq!(
            ui.locate(&frame, 30.0, 20.0).0,
            Some(hit),
            "the press lands on the plain box"
        );
        ui.mouse_down(&frame, &mut text, 30.0, 20.0);
        // The frames after, as the window draws them: each compares with
        // what the screen shows then, here still `shown`.
        ui.show(Some(shown.clone()));
        ui.rehover(&frame, &mut text);
        // A layout of nothing that moves it, before the UI takes the scroll in.
        let again = laid_out(&nested_scrolls(&log), &ui, &mut text);
        ui.show(Some(shown.clone()));
        ui.rehover(&again, &mut text);
        assert_eq!(taken(&log), ["Start 30,30"], "no move until the pointer moves");
        ui.show(Some(shown.clone()));
        ui.pointer_moved(&again, &mut text, 40.0, 20.0);
        assert_eq!(taken(&log), ["Move 40,30"]);

        // The UI takes the scroll in: laid out where the screen showed it,
        // nothing moved under the pointer.
        ui.state.scroll.insert(outer, motion::units2((0.0, 10.0)));
        ui.state.scroll.insert(inner, motion::units2((0.0, 5.0)));
        let caught_up = laid_out(&nested_scrolls(&log), &ui, &mut text);
        ui.show(Some(shown.clone()));
        ui.rehover(&caught_up, &mut text);
        ui.show(Some(shown));
        ui.mouse_up(&caught_up, 40.0, 20.0);
        assert_eq!(taken(&log), ["End 40,30"], "taken in, it is where it showed");
    }

    /// A container the compositor scrolled, of 20,000 rows that each take
    /// the pointer: a hover, a click and a rehover under a frame the
    /// compositor scrolled further (the same hit table) each look at a few
    /// frame nodes and compose a few transform chains, not one per row or
    /// node. The per-frame facts a hit reads (a node's scroll shift, a
    /// turn above it) are found up its ancestor chain, and the hit table's
    /// boxes are found through a grid made once per table (RC5).
    #[test]
    fn a_hit_among_twenty_thousand_rows_visits_a_few_nodes_and_composes_a_few_chains() {
        const ROWS: u64 = 20_000;
        let clicked = std::rc::Rc::new(std::cell::Cell::new(None::<u64>));
        let rows = |clicked: &std::rc::Rc<std::cell::Cell<Option<u64>>>| {
            crate::element::div()
                .width(400.0)
                .height(100.0)
                .child(
                    crate::element::div()
                        .key(9)
                        .width(400.0)
                        .height(100.0)
                        .overflow_y(crate::style::Overflow::Scroll)
                        .children((0..ROWS).map(|k| {
                            let clicked = std::rc::Rc::clone(clicked);
                            crate::element::div()
                                .key(100 + k)
                                .width(400.0)
                                .height(1.0)
                                .on_click(move |_| clicked.set(Some(k)))
                        })),
                )
                .into_element()
        };
        let mut text = TextSystem::new();
        let mut ui = InputState::default();
        let at = |frame: &Frame| {
            let list = keyed(frame, 9);
            (frame.node(list).expect("laid-out node").id, owner_of(frame, list))
        };
        // What the compositor scrolled to and shows: the list 10 down.
        let frame = laid_out(&rows(&clicked), &ui, &mut text);
        let (list, _) = at(&frame);
        ui.state.scroll.insert(list, motion::units2((0.0, 10.0)));
        let scrolled = laid_out(&rows(&clicked), &ui, &mut text);
        let shown = presented(&scrolled, &mut text);
        assert!(
            shown.hits.len() >= 20_000,
            "every row is a hit box: {}",
            shown.hits.len()
        );
        ui.state.scroll.clear();
        let frame = laid_out(&rows(&clicked), &ui, &mut text);
        ui.show(Some(shown.clone()));
        // The hit table's grid, made once for the table at its first hit.
        ui.pointer_moved(&frame, &mut text, 200.0, 5.5);

        let cost = || (index_visits(), crate::clip::composed());
        let since = |(v, c): (u64, u64)| (index_visits() - v, crate::clip::composed() - c);
        let (visits, composed) = {
            let before = cost();
            let candidates = crate::clip::candidates();
            ui.show(Some(shown.clone()));
            ui.pointer_moved(&frame, &mut text, 200.0, 50.5);
            // Every box and index node the hit weighed, not only the frame
            // nodes it read: the logarithm of the 20,000 rows, not a walk.
            let weighed = crate::clip::candidates() - candidates;
            assert!(weighed <= 128, "a hover weighed {weighed} candidates");
            since(before)
        };
        assert!(
            visits <= 16 && composed <= 8,
            "a hover: {visits} nodes, {composed} chains"
        );

        let (visits, composed) = {
            let before = cost();
            ui.show(Some(shown.clone()));
            ui.mouse_down(&frame, &mut text, 200.0, 50.5);
            ui.show(Some(shown.clone()));
            ui.mouse_up(&frame, 200.0, 50.5);
            since(before)
        };
        assert_eq!(clicked.get(), Some(60), "the row the screen shows under the pointer");
        assert!(
            visits <= 32 && composed <= 16,
            "a click: {visits} nodes, {composed} chains"
        );

        // The compositor scrolls on, 5 more: the same hit table, another
        // frame on screen; the pointer rests.
        let further = std::sync::Arc::new(crate::compositor::Presented {
            scroll: shown
                .scroll
                .iter()
                .map(|s| crate::compositor::ShownScroll {
                    offset: (s.offset.0, s.offset.1 + 5.0),
                    applied: (s.applied.0, s.applied.1 + 5.0),
                    ..*s
                })
                .collect(),
            frame: shown.frame + 1,
            ..(*shown).clone()
        });
        let (visits, composed) = {
            let before = cost();
            ui.show(Some(further));
            ui.rehover(&frame, &mut text);
            since(before)
        };
        assert!(
            visits <= 16 && composed <= 8,
            "a rehover: {visits} nodes, {composed} chains"
        );
    }

    /// A box at 0..100 by 0..40 taking drags, logging where they are in its
    /// own box, scaled `scale` about its top-left corner.
    fn scaled(log: &Log, scale: f32) -> crate::element::Element {
        let log = log.clone();
        crate::element::div()
            .width(400.0)
            .height(100.0)
            .child(
                crate::element::div()
                    .key(1)
                    .on_drag(move |e| {
                        log.borrow_mut()
                            .push(format!("{:?} {:.0},{:.0}", e.phase, e.x - e.bounds.x, e.y - e.bounds.y));
                    })
                    .scale(scale)
                    .origin(crate::style::Origin::At([
                        crate::style::Calc::fraction(0.0),
                        crate::style::Calc::fraction(0.0),
                    ]))
                    .width(100.0)
                    .height(40.0),
            )
            .into_element()
    }

    #[test]
    fn a_held_box_scaled_under_a_resting_pointer_moves_once_to_where_it_is_in_it() {
        let log = Log::default();
        let mut text = TextSystem::new();
        let mut ui = InputState::default();
        let plain = laid_out(&scaled(&log, 1.0), &ui, &mut text);
        let doubled = laid_out(&scaled(&log, 2.0), &ui, &mut text);

        ui.mouse_down(&plain, &mut text, 30.0, 10.0);
        ui.rehover(&plain, &mut text);
        // Scaled 2x about its corner: the point under the pointer is half
        // as far into it. One move, then nothing for a frame that places
        // it again.
        ui.rehover(&doubled, &mut text);
        ui.rehover(&doubled, &mut text);
        ui.pointer_moved(&doubled, &mut text, 50.0, 30.0);
        ui.mouse_up(&doubled, 50.0, 30.0);
        assert_eq!(taken(&log), ["Start 30,10", "Move 15,5", "Move 25,15", "End 25,15"]);
    }

    /// A paragraph of two spans, "aaaa" and "bbbb", each logging its
    /// clicks, scaled `scale` about its top-left corner.
    fn two_spans(log: &Log, scale: f32) -> crate::element::Element {
        let (a, b) = (log.clone(), log.clone());
        crate::element::div()
            .width(400.0)
            .height(100.0)
            .child(
                crate::element::text("")
                    .key(1)
                    .span(crate::element::span("aaaa").on_click(move |_| a.borrow_mut().push("a".to_owned())))
                    .span(crate::element::span("bbbb").on_click(move |_| b.borrow_mut().push("b".to_owned())))
                    .scale(scale)
                    .origin(crate::style::Origin::At([
                        crate::style::Calc::fraction(0.0),
                        crate::style::Calc::fraction(0.0),
                    ])),
            )
            .into_element()
    }

    /// A click routed in frame A, where a paragraph shows unscaled, lands
    /// on the span A showed under it, though the frame laid out since (B)
    /// scales the paragraph twice: the point is mapped into the node by
    /// A's property trees, the frame it was hit in, never by B's
    /// transform (which would put it half as far in, on the other span).
    #[test]
    fn gui_span_click_routes_to_the_node_the_frame_showed() {
        let log = Log::default();
        let mut text = TextSystem::new();
        let mut ui = InputState::default();
        let plain = laid_out(&two_spans(&log, 1.0), &ui, &mut text);
        let doubled = laid_out(&two_spans(&log, 2.0), &ui, &mut text);
        let b = plain.span_bounds("bbbb").expect("the second link's first fragment");
        let (x, y) = (b.x + b.width / 2.0, b.y + b.height / 2.0);
        assert!(
            plain
                .span_bounds("aaaa")
                .expect("the first link")
                .contains(x / 2.0, y / 2.0),
            "B's scale would put the point on the first span"
        );
        // The screen showed A as the press came; the UI laid out B since.
        ui.show(Some(presented(&plain, &mut text)));
        ui.take_in(&doubled);
        ui.mouse_down(&doubled, &mut text, x, y);
        ui.mouse_up(&doubled, x, y);
        assert_eq!(taken(&log), ["b"], "the span A showed under the click");
    }

    #[test]
    fn text_range_acting_mark_scrolls_with_the_field_and_preserves_its_key() {
        crate::testing::run_seeded(6, &[], |seed| {
            let mut rng = crate::testing::Rng::new(seed);
            let target_y = rng.pick(&[12.0, 16.0, 20.0, 24.0]).copied().unwrap_or(14.0);
            let into_mark = rng.pick(&[2.0, 5.0, 8.0, 12.0]).copied().unwrap_or(2.0);
            check_acting_mark_scroll(target_y, into_mark).expect("acting mark dispatch scenario");
        });
    }

    fn check_acting_mark_scroll(target_y: f32, into_mark: f32) -> Result<(), crate::ScenarioError> {
        use crate::{TextMark, TextRange, TextRef};
        let value = "first line\nsecond line\nlook at this mark\nfourth line\nfifth line\nsixth line\nlast line";
        let field = TextField::new(value);
        let start = value.find("this mark").expect("marked text");
        let end = start.saturating_add("this mark".len());
        let marked = TextRange::at(field.revision(), start..end);
        let reference = TextRef::new();
        let hover = crate::Signal::new(false);
        let mut s = crate::Scenario::measuring(
            move || {
                text_input(&field)
                    .multiline()
                    .width(180.0)
                    .height(45.0)
                    .text_ref(&reference)
                    .marks(vec![
                        TextMark::new(1, marked).acts(|a| a.on_hover(move |on| hover.set(on))),
                    ])
            },
            180,
            45,
            1.0,
        )?;
        s.frame("mount")?;
        let (field_node, mark_id) = {
            let field_node = s.last().walk().next().expect("field").id;
            let mark_id = s
                .last()
                .walk()
                .find(|node| node.span.as_ref().is_some_and(|span| span.mark == Some(1)))
                .expect("mark attached")
                .id;
            (field_node, mark_id)
        };
        let b = reference.rects(marked).first().expect("fragment").bounds;
        let x = b.x + into_mark;
        let y = b.y + b.height / 2.0;
        s.hover(x, 12.0);
        assert!(!hover.get());
        assert!(s.wheel(y - target_y));
        let crate::compositor::Shown::Frame(shown) = s.shown() else {
            panic!("the compositor presented the scroll")
        };
        let scroll = shown
            .scroll
            .iter()
            .find(|scroll| scroll.key == crate::compositor::NodeKey::of(field_node))
            .expect("field was scrolled by compositor")
            .applied
            .1;
        s.hover(x, y + scroll);
        assert!(hover.get(), "hover routes against the compositor's scroll");
        s.click(x, y + scroll);
        let caret = field.edit.with_untracked(|edit| edit.caret);
        assert!(
            (start..end).contains(&caret),
            "a hover-only mark passes presses to the field"
        );
        field.edit.update(|edit| {
            edit.place(0, false);
            edit.insert("ok ");
        });
        s.frame("shift the mark")?;
        assert!(
            s.last().index_of(mark_id).is_some(),
            "the same key retained the acting node"
        );
        field.edit.update(|edit| {
            edit.place(start.saturating_add(3), false);
            edit.insert("x");
        });
        s.frame("touch the mark")?;
        assert!(s.last().index_of(mark_id).is_none(), "touch makes the mark stale");
        Ok(())
    }

    /// A keyed button of 100 by 40 at the top, scaled by `scale` about its
    /// left edge, logging its drag phases (where they are in it, and which
    /// pointer) and its clicks.
    fn scaled_button(log: &Log, scale: f32) -> crate::element::Element {
        let (dragged, clicked) = (log.clone(), log.clone());
        crate::element::div()
            .width(400.0)
            .height(100.0)
            .child(
                crate::element::div()
                    .key(1)
                    .on_drag(move |e| {
                        dragged.borrow_mut().push(format!(
                            "{:?} {:.0},{:.0}",
                            e.phase,
                            e.x - e.bounds.x,
                            e.y - e.bounds.y
                        ));
                    })
                    .on_click(move |_| clicked.borrow_mut().push("click".to_owned()))
                    .scale(scale)
                    .origin(crate::style::Origin::At([
                        crate::style::Calc::fraction(0.0),
                        crate::style::Calc::fraction(0.0),
                    ]))
                    .width(100.0)
                    .height(40.0),
            )
            .into_element()
    }

    #[test]
    fn a_press_lands_where_the_scale_shows_the_node_and_a_scale_of_0_takes_none() {
        let log = Log::default();
        let mut text = TextSystem::new();
        let mut ui = InputState::default();
        let doubled = laid_out(&scaled_button(&log, 2.0), &ui, &mut text);
        let folded = laid_out(&scaled_button(&log, 0.0), &ui, &mut text);

        // Scaled 2x about its left edge it shows 200 wide: a press 150 in,
        // past the box as laid out, is on it, 75 into it, as its events say.
        ui.mouse_down(&doubled, &mut text, 150.0, 10.0);
        ui.mouse_up(&doubled, 150.0, 10.0);
        assert_eq!(taken(&log), ["Start 75,5", "End 75,5", "click"]);

        // Scaled to nothing, where it was laid out takes no press.
        ui.mouse_down(&folded, &mut text, 30.0, 10.0);
        ui.mouse_up(&folded, 30.0, 10.0);
        assert!(taken(&log).is_empty(), "a node scaled to 0 is hit by nothing");
        let free = hit(&folded, 30.0, 10.0).and_then(|i| folded.node(i)).map(|n| n.id);
        assert_ne!(free, Some(path_at(&doubled, 10.0, 10.0)), "nor by the free hit test");
    }

    /// Two keyed boxes, one above the other, 200 by 50 each, logging their drag
    /// phases and raw touches with the pointer: taking several pointers
    /// when `multi`, captured together when `group` is given.
    fn captures(log: &Log, multi: bool, group: Option<crate::events::CaptureGroup>) -> crate::element::Element {
        let boxed = |k: u64, who: &'static str| {
            let (dragged, touched) = (log.clone(), log.clone());
            let d = crate::element::div()
                .key(k)
                .on_drag(move |e| {
                    dragged
                        .borrow_mut()
                        .push(format!("{who} {:?} {:?}", e.pointer, e.phase));
                })
                .on_touch(move |e| touched.borrow_mut().push(format!("{who} touch {} {:?}", e.id, e.phase)))
                .width(200.0)
                .height(50.0);
            let d = if multi { d.multi_pointer() } else { d };
            match group {
                Some(g) => d.capture_group(g),
                None => d,
            }
        };
        crate::element::div()
            .width(400.0)
            .height(100.0)
            .child(boxed(1, "A"))
            .child(boxed(2, "B"))
            .into_element()
    }

    #[test]
    fn a_wheel_at_a_point_goes_to_what_is_there_wherever_the_mouse_is() {
        let log = Log::default();
        let mut text = TextSystem::new();
        let mut ui = InputState::default();
        let wheeled = |who: &'static str| {
            let log = log.clone();
            crate::element::div()
                .on_wheel(move |e| {
                    log.borrow_mut().push(format!("{who} {:.0}", e.dy));
                    true
                })
                .width(200.0)
                .height(50.0)
        };
        let root = crate::element::div()
            .width(400.0)
            .height(100.0)
            .child(wheeled("A"))
            .child(wheeled("B"))
            .into_element();
        let frame = laid_out(&root, &ui, &mut text);
        // The mouse rests on A; the platform's wheel came at B.
        ui.pointer_moved(&frame, &mut text, 10.0, 10.0);
        ui.wheel_at(&frame, notched((10.0, 60.0)), (0.0, 40.0), None);
        ui.wheel(&frame, 0.0, 5.0);
        assert_eq!(taken(&log), ["B 40", "A 5"]);
    }

    #[test]
    fn a_raw_touch_and_a_drag_of_a_node_are_one_capture_whoever_takes_it_first() {
        let log = Log::default();
        let mut text = TextSystem::new();
        let mut ui = InputState::default();
        let lone = laid_out(&captures(&log, false, None), &ui, &mut text);
        // A finger rests on A (its raw touch, no drag yet, not moved): the
        // mouse pressing A drags nothing.
        ui.touch(&lone, &mut text, &contact(1, TouchPhase::Started, 10.0, 10.0));
        ui.mouse_down(&lone, &mut text, 20.0, 10.0);
        ui.mouse_up(&lone, 20.0, 10.0);
        ui.touch(&lone, &mut text, &contact(1, TouchPhase::Cancelled, 10.0, 10.0));
        assert_eq!(taken(&log), ["A touch 1 Started", "A touch 1 Cancelled"]);
        // The mouse drags A: a finger pressing it gets no raw touch.
        ui.mouse_down(&lone, &mut text, 20.0, 10.0);
        ui.touch(&lone, &mut text, &contact(2, TouchPhase::Started, 10.0, 10.0));
        ui.touch(&lone, &mut text, &contact(2, TouchPhase::Cancelled, 10.0, 10.0));
        ui.mouse_up(&lone, 20.0, 10.0);
        assert_eq!(taken(&log), ["A Mouse Start", "A Mouse End"]);
        // Across a capture group: a finger on A, the mouse on B.
        let grouped = laid_out(
            &captures(&log, false, Some(crate::events::CaptureGroup::new())),
            &ui,
            &mut text,
        );
        ui.touch(&grouped, &mut text, &contact(3, TouchPhase::Started, 10.0, 10.0));
        ui.mouse_down(&grouped, &mut text, 20.0, 60.0);
        ui.mouse_up(&grouped, 20.0, 60.0);
        ui.touch(&grouped, &mut text, &contact(3, TouchPhase::Cancelled, 10.0, 10.0));
        assert_eq!(taken(&log), ["A touch 3 Started", "A touch 3 Cancelled"]);
    }

    #[test]
    fn a_late_wheel_skips_a_node_disabled_or_hidden_since_the_frame_it_came_under() {
        let log = Log::default();
        let mut text = TextSystem::new();
        let mut ui = InputState::default();
        // A focused number field's input steps on the wheel.
        let field = |disabled: bool, hidden: bool| {
            let log = log.clone();
            crate::element::div()
                .width(400.0)
                .height(100.0)
                .child(
                    crate::element::div()
                        .key(1)
                        .disabled(disabled)
                        .invisible(hidden)
                        .on_wheel(move |_| {
                            log.borrow_mut().push("step".to_owned());
                            true
                        })
                        .width(200.0)
                        .height(50.0),
                )
                .into_element()
        };
        let shown = laid_out(&field(false, false), &ui, &mut text);
        let target = crate::compositor::HitTarget {
            key: crate::compositor::NodeKey::of(path_at(&shown, 10.0, 10.0)),
            slot: None,
            owner: None,
        };
        ui.wheel_at(&shown, notched((10.0, 10.0)), (0.0, 40.0), Some(target));
        assert_eq!(taken(&log), ["step"], "enabled, it steps");
        for (disabled, hidden) in [(true, false), (false, true)] {
            let now = laid_out(&field(disabled, hidden), &ui, &mut text);
            ui.wheel_at(&now, notched((10.0, 10.0)), (0.0, 40.0), Some(target));
            assert!(taken(&log).is_empty(), "disabled {disabled}, hidden {hidden}: no step");
        }
    }

    /// What the screen shows under a finger or a wheel was made again since
    /// (an answer being written): the page it is in still scrolls, and the
    /// new words, which nobody has seen, are not clicked.
    #[test]
    fn a_page_scrolls_from_what_it_shows_though_that_was_made_again_since() {
        let log = Log::default();
        let mut text = TextSystem::new();
        let page = |n: u64| {
            let log = log.clone();
            crate::element::div()
                .key(1)
                .width(400.0)
                .height(100.0)
                .overflow_y(crate::style::Overflow::Scroll)
                .on_click({
                    let log = log.clone();
                    move |_| log.borrow_mut().push("page".to_owned())
                })
                .child(
                    crate::element::div()
                        .key(10 + n)
                        .on_click(move |_| log.borrow_mut().push(format!("words {n}")))
                        .width(400.0)
                        .height(500.0),
                )
                .into_element()
        };
        for wheel in [false, true] {
            let mut ui = InputState::default();
            let old = laid_out(&page(0), &ui, &mut text);
            let shown = presented(&old, &mut text);
            let now = laid_out(&page(1), &ui, &mut text);
            ui.show(Some(shown));
            ui.take_in(&now);
            assert_eq!(ui.locate(&now, 10.0, 60.0).0, None, "what was shown is gone");
            assert_eq!(ui.scroller_at(&now, (10.0, 60.0)), Some(keyed(&now, 1)));
            if wheel {
                ui.wheel_at(&now, notched((10.0, 60.0)), (0.0, 40.0), None);
            } else {
                ui.touch(&now, &mut text, &finger(TouchPhase::Started, 10.0, 60.0));
                ui.touch(&now, &mut text, &finger(TouchPhase::Ended, 10.0, 60.0));
                assert!(taken(&log).is_empty(), "a tap there clicks nothing");
                ui.touch(&now, &mut text, &finger(TouchPhase::Started, 10.0, 60.0));
                ui.touch(&now, &mut text, &finger(TouchPhase::Moved, 10.0, 20.0));
            }
            let page = now.node(keyed(&now, 1)).expect("the page").id;
            assert_eq!(
                ui.state.scroll.get(&page).copied(),
                Some(motion::units2((0.0, 40.0))),
                "wheel {wheel}"
            );
        }
    }

    /// A wheel the render thread found over a control, dispatched once a
    /// modal layer opened over it: the control below the modal takes
    /// nothing, as it takes no other input.
    #[test]
    fn a_late_wheel_skips_a_node_a_modal_layer_opened_over_since() {
        let log = Log::default();
        let mut text = TextSystem::new();
        let mut ui = InputState::default();
        let page = |modal: bool| {
            let log = log.clone();
            let root = crate::element::div().width(400.0).height(100.0).child(
                crate::element::div()
                    .key(1)
                    .on_wheel(move |_| {
                        log.borrow_mut().push("step".to_owned());
                        true
                    })
                    .width(200.0)
                    .height(50.0),
            );
            if modal {
                root.child(crate::element::deferred(
                    crate::element::Positioning::At { x: 300.0, y: 0.0 },
                    crate::element::div()
                        .layer(crate::layer::Layer::new().modal(true))
                        .width(100.0)
                        .height(100.0),
                ))
            } else {
                root
            }
            .into_element()
        };
        let shown = laid_out(&page(false), &ui, &mut text);
        let target = crate::compositor::HitTarget {
            key: crate::compositor::NodeKey::of(path_at(&shown, 10.0, 10.0)),
            slot: None,
            owner: None,
        };
        let now = laid_out(&page(true), &ui, &mut text);
        ui.wheel_at(&now, notched((10.0, 10.0)), (0.0, 40.0), Some(target));
        assert!(taken(&log).is_empty(), "below the modal: no step");
    }

    /// A trackpad's gesture latched to a list, going on over a modal layer
    /// opened since: the list below the modal no longer takes it.
    #[test]
    fn a_gesture_latched_to_a_list_a_modal_opened_over_scrolls_it_no_more() {
        let mut text = TextSystem::new();
        let mut ui = InputState::default();
        crate::clock::script(std::time::Duration::from_secs(10));
        let page = |modal: bool| {
            let root = crate::element::div().width(400.0).height(100.0).child(
                crate::element::div()
                    .key(2)
                    .width(100.0)
                    .height(60.0)
                    .overflow_y(crate::style::Overflow::Scroll)
                    .child(crate::element::div().width(100.0).height(200.0)),
            );
            if modal {
                root.child(crate::element::deferred(
                    crate::element::Positioning::At { x: 200.0, y: 0.0 },
                    crate::element::div()
                        .layer(crate::layer::Layer::new().modal(true))
                        .width(100.0)
                        .height(100.0),
                ))
            } else {
                root
            }
            .into_element()
        };
        let laid = laid_out(&page(false), &ui, &mut text);
        let list = laid.node(keyed(&laid, 2)).expect("laid-out node").id;
        let offset = |ui: &InputState| ui.state.scroll.get(&list).map_or(0.0, |o| motion::px(o.1));
        let pad = |point: (f32, f32), began: bool| crate::compositor::WheelStep {
            point,
            time: crate::clock::current_nanos(),
            precise: true,
            phase: if began {
                crate::compositor::WheelPhase::Began
            } else {
                crate::compositor::WheelPhase::Changed
            },
            gesture: None,
        };
        ui.wheel_at(&laid, pad((50.0, 20.0), true), (0.0, 30.0), None);
        assert_eq!(offset(&ui), 30.0, "the list took the gesture");
        let modal = laid_out(&page(true), &ui, &mut text);
        ui.wheel_at(&modal, pad((250.0, 50.0), false), (0.0, 30.0), None);
        assert_eq!(offset(&ui), 30.0, "below the modal: no further");
    }

    /// The compositor's scroll of list A arriving after B replaced it at
    /// the same path (another instance) is A's: B takes none of it; a
    /// delta naming B is B's.
    #[test]
    fn a_scroll_delta_for_a_list_another_instance_replaced_moves_nothing() {
        let log = Log::default();
        let mut text = TextSystem::new();
        let mut ui = InputState::default();
        let list = |who: &'static str| {
            crate::element::div()
                .width(400.0)
                .height(100.0)
                .child(
                    tapped(crate::element::div().key(2), who, &log)
                        .width(100.0)
                        .height(60.0)
                        .overflow_y(crate::style::Overflow::Scroll)
                        .child(crate::element::div().width(100.0).height(200.0)),
                )
                .into_element()
        };
        let (a, b) = (crate::reactive::Scope::new(), crate::reactive::Scope::new());
        // One retained tree: what replaces a node at its place is another
        // node, with an id of its own (ADR-0026, "As built (K4e)").
        let mut tree = crate::layout::LayoutTree::new();
        let mut motion = crate::motion::Motion::default();
        let mut lay = |el: &crate::element::Element, ui: &InputState, text: &mut TextSystem| {
            tree.layout(el, 400.0, 100.0, ui.state(), &mut motion, text).clone()
        };
        let first = lay(&made_by(a, || list("A")), &ui, &mut text);
        let i = keyed(&first, 2);
        let (id_a, owner_a) = (first.node(i).expect("laid-out node").id, owner_of(&first, i));
        let replaced = lay(&made_by(b, || list("B")), &ui, &mut text);
        let j = keyed(&replaced, 2);
        let (id_b, owner_b) = (replaced.node(j).expect("laid-out node").id, owner_of(&replaced, j));
        assert!(owner_a.is_some() && owner_a != owner_b, "two instances at one place");
        assert_ne!(id_a, id_b, "two nodes, two ids");
        let delta = |id, owner| crate::compositor::ScrollDelta {
            key: crate::compositor::NodeKey::of(id),
            owner,
            delta: motion::units2((0.0, 30.0)),
            reach: (0.0, 0.0),
            steps: 1,
            ..Default::default()
        };
        ui.take_scroll(&replaced, &[delta(id_a, owner_a)]);
        assert_eq!(ui.state.scroll.get(&id_b), None, "B took none of A's");
        ui.take_scroll(&replaced, &[delta(id_b, owner_b)]);
        assert_eq!(
            ui.state.scroll.get(&id_b),
            Some(&motion::units2((0.0, 30.0))),
            "B's is B's"
        );
    }

    /// The last frame showed a list at 0 and the compositor scrolled it 30
    /// on from there; the program scrolls it to 200 before the UI takes
    /// that in (ADR-0032: the UI took in before the input that jumped
    /// whatever wheels came before it, so this is of wheels after the
    /// jump). The jump is an assignment, the take a displacement on it:
    /// the list is at 230, from the jump, not 30 nor 200.
    #[test]
    fn the_compositors_scroll_taken_after_a_jump_moves_from_it() {
        let mut text = TextSystem::new();
        let mut ui = InputState::default();
        let list = |h: &ScrollHandle| {
            crate::element::div()
                .child(
                    crate::element::div()
                        .key(2)
                        .width(100.0)
                        .height(60.0)
                        .overflow_y(crate::style::Overflow::Scroll)
                        .track_scroll(h)
                        .child(crate::element::div().width(100.0).height(400.0)),
                )
                .into_element()
        };
        // The compositor's scroll of the list `handle` shows in `frame`.
        let scrolled = |frame: &Frame| {
            let i = keyed(frame, 2);
            let s = frame
                .node(i)
                .expect("laid-out node")
                .scroll(OUTSIDE)
                .expect("a scroll container");
            assert_eq!(s.offset, (0.0, 0.0), "shown at 0");
            crate::compositor::ScrollDelta {
                key: crate::compositor::NodeKey::of(frame.node(i).expect("laid-out node").id),
                owner: owner_of(frame, i),
                delta: motion::units2((0.0, 30.0)),
                reach: (0.0, 0.0),
                steps: 1,
                ..Default::default()
            }
        };
        // Alone, it moves the list.
        let handle = ScrollHandle::new();
        let frame = laid_out(&list(&handle), &ui, &mut text);
        let delta = scrolled(&frame);
        ui.take_scroll(&frame, &[delta]);
        assert_eq!(
            motion::px2(handle.wanted()),
            (0.0, 30.0),
            "the compositor's scroll is taken"
        );
        // After the jump, it moves from it.
        let handle = ScrollHandle::new();
        let frame = laid_out(&list(&handle), &ui, &mut text);
        let delta = scrolled(&frame);
        handle.scroll_to((0.0, 200.0));
        ui.take_scroll(&frame, &[delta]);
        assert_eq!(motion::px2(handle.wanted()), (0.0, 230.0), "from the jump");
        let next = laid_out(&list(&handle), &ui, &mut text);
        let s = next
            .node(keyed(&next, 2))
            .expect("laid-out node")
            .scroll(OUTSIDE)
            .expect("a scroll container");
        assert_eq!(s.offset, (0.0, 230.0), "and is laid out");
        // Taken twice before a layout: each lands once, in order.
        ui.take_scroll(&next, &[scrolled_from(&next, 2, 10.0)]);
        ui.take_scroll(&next, &[scrolled_from(&next, 2, 10.0)]);
        assert_eq!(motion::px2(handle.wanted()), (0.0, 250.0), "two takes, each once");
    }

    /// The compositor's scroll of the container keyed `key` in `frame`, by
    /// `dy`.
    fn scrolled_from(frame: &Frame, key: u64, dy: f32) -> crate::compositor::ScrollDelta {
        let i = keyed(frame, key);
        crate::compositor::ScrollDelta {
            key: crate::compositor::NodeKey::of(frame.node(i).expect("laid-out node").id),
            owner: owner_of(frame, i),
            delta: motion::units2((0.0, dy)),
            reach: (0.0, 0.0),
            steps: 0,
            ..Default::default()
        }
    }

    /// The last frame showed a text field at 0 and the compositor scrolled
    /// it 30 on from there; before the UI takes that in, an edit brought
    /// the field's caret into view (a jump, the UI's own write, an
    /// assignment). What the UI takes after lands on top of it, as on a
    /// program's scroll (ADR-0032); an offset only clamped is no jump.
    #[test]
    fn the_compositors_scroll_taken_after_a_reveal_moves_from_it() {
        let mut text = TextSystem::new();
        let mut ui = InputState::default();
        let field = TextField::new("a long value that runs well past the end of its narrow box, and on");
        let root = crate::element::div()
            .child(text_input(&field).width(60.0))
            .into_element();
        let delta = |frame: &Frame| {
            let i = frame
                .entries()
                .find_map(|(i, n)| (matches!(n.content, Content::Input { .. })).then_some(i))
                .expect("the field");
            let s = frame
                .node(i)
                .expect("laid-out node")
                .scroll(OUTSIDE)
                .expect("a field scrolls");
            assert!(s.max.0 > 100.0, "its text runs past its box");
            crate::compositor::ScrollDelta {
                key: crate::compositor::NodeKey::of(frame.node(i).expect("laid-out node").id),
                owner: owner_of(frame, i),
                delta: motion::units2((30.0, 0.0)),
                reach: (0.0, 0.0),
                steps: 1,
                ..Default::default()
            }
        };
        let frame = laid_out(&root, &ui, &mut text);
        let d = delta(&frame);
        let before = field.scroll_generation();
        field.reveal();
        let asked = field.view.with_untracked(|v| v.reveal);
        field.settled(motion::units2((12.0, 0.0)), asked);
        assert_eq!(
            field.scroll_generation(),
            before.wrapping_add(1),
            "the reveal is a jump"
        );
        ui.take_scroll(&frame, &[d]);
        assert_eq!(field.offset(), (42.0, 0.0), "from the reveal");
        // Only clamped (no reveal): no jump, and a take lands from there.
        let frame = laid_out(&root, &ui, &mut text);
        let d = delta(&frame);
        let before = field.scroll_generation();
        field.settled(motion::units2((10.0, 0.0)), asked);
        assert_eq!(field.scroll_generation(), before, "a clamp is no jump");
        ui.take_scroll(&frame, &[d]);
        assert_eq!(field.offset(), (40.0, 0.0), "the delta lands");
    }

    /// A notched wheel's gesture that took a list to its end turns on
    /// against it, through the UI's own wheel: nothing moves, but the list
    /// was scrolled (its overlay scrollbar shows, [`ScrollHandle::wheels`]).
    #[test]
    fn the_uis_wheel_against_an_edge_counts_as_a_scroll() {
        let mut text = TextSystem::new();
        let mut ui = InputState::default();
        crate::clock::script(std::time::Duration::from_secs(10));
        let handle = ScrollHandle::new();
        let list = crate::element::div()
            .child(
                crate::element::div()
                    .width(100.0)
                    .height(60.0)
                    .overflow_y(crate::style::Overflow::Scroll)
                    .track_scroll(&handle)
                    .child(crate::element::div().width(100.0).height(400.0)),
            )
            .into_element();
        let frame = laid_out(&list, &ui, &mut text);
        assert!(ui.wheel_at(&frame, notched((10.0, 10.0)), (0.0, 500.0), None).redraw);
        assert_eq!(handle.offset(), (0.0, 0.0), "still unpublished");
        let frame = laid_out(&list, &ui, &mut text);
        publish_wheel_steps(handle);
        assert_eq!(handle.offset(), (0.0, 340.0), "at its end");
        let wheels = handle.wheels();
        let out = ui.wheel_at(&frame, notched((10.0, 10.0)), (0.0, 40.0), None);
        assert!(out.redraw, "taken");
        assert_eq!(handle.offset(), (0.0, 340.0), "nothing moved");
        assert_eq!(handle.wheels(), wheels, "pending until feedback");
        publish_wheel_steps(handle);
        assert_eq!(handle.wheels(), wheels + 1, "but it was scrolled");
    }

    // These input fixtures lay out directly, without the pipeline's feedback walk.
    fn publish_wheel_steps(handle: ScrollHandle) {
        let feedback = crate::reactive::LayoutFeedback::begin(crate::reactive::Round::Open, false);
        assert!(!handle.after_layout(None));
        assert!(feedback.finish().is_empty());
    }

    /// The edge rule the compositor's route has, through the UI's own
    /// wheel: a fresh gesture against the end of a lone list (no container
    /// around it can move that way) is the list's, held against its edge,
    /// and counts as a scroll; a sideways step of a gesture latched to it,
    /// along the axis it does not scroll, is not its and counts for
    /// nothing.
    #[test]
    fn the_uis_wheel_takes_an_edge_by_the_compositors_rule() {
        let mut text = TextSystem::new();
        let mut ui = InputState::default();
        crate::clock::script(std::time::Duration::from_secs(10));
        let handle = ScrollHandle::new();
        handle.scroll_to((0.0, f32::MAX));
        let list = crate::element::div()
            .child(
                crate::element::div()
                    .width(100.0)
                    .height(60.0)
                    .overflow_y(crate::style::Overflow::Scroll)
                    .track_scroll(&handle)
                    .child(crate::element::div().width(100.0).height(400.0)),
            )
            .into_element();
        let frame = laid_out(&list, &ui, &mut text);
        let offset = |frame: &Frame| frame.walk().find_map(|n| n.scroll(OUTSIDE)).map(|s| s.offset);
        assert_eq!(offset(&frame), Some((0.0, 340.0)), "at its end");
        let wheels = handle.wheels();
        let out = ui.wheel_at(&frame, notched((10.0, 10.0)), (0.0, 40.0), None);
        assert!(out.redraw, "a fresh wheel against the end is taken");
        assert_eq!(
            offset(&laid_out(&list, &ui, &mut text)),
            Some((0.0, 340.0)),
            "nothing moved"
        );
        assert_eq!(handle.wheels(), wheels, "pending until feedback");
        publish_wheel_steps(handle);
        assert_eq!(handle.wheels(), wheels + 1, "but it was scrolled");
        let frame = laid_out(&list, &ui, &mut text);
        let out = ui.wheel_at(&frame, notched((10.0, 10.0)), (40.0, 0.0), None);
        assert!(!out.redraw, "a sideways step is not the list's");
        publish_wheel_steps(handle);
        assert_eq!(handle.wheels(), wheels + 1, "and counts for nothing");
    }

    /// Taking in the compositor's deltas finds each container by its key:
    /// over a frame of 2,000 nodes with one list, the first delta builds
    /// its index from the scrollers the frame published (ADR-0046: the
    /// frame's one publication walk orders them, so the index reads the
    /// list alone, not the frame), and every later one, the frame
    /// unchanged, looks at the list's node alone and allocates nothing.
    #[test]
    fn a_compositor_delta_costs_its_container_not_the_frame() {
        let mut text = TextSystem::new();
        let mut ui = InputState::default();
        let handle = ScrollHandle::new();
        let root = crate::element::div()
            .child(
                crate::element::div()
                    .width(100.0)
                    .height(60.0)
                    .overflow_y(crate::style::Overflow::Scroll)
                    .track_scroll(&handle)
                    .child(crate::element::div().width(100.0).height(40_000.0)),
            )
            .children((0..2_000).map(|_| crate::element::div().width(1.0).height(1.0)))
            .into_element();
        let frame = laid_out(&root, &ui, &mut text);
        assert!(frame.len() > 2_000);
        let i = frame
            .entries()
            .find_map(|(i, n)| (laid_scroll(n).is_some()).then_some(i))
            .expect("the list");
        let delta = crate::compositor::ScrollDelta {
            key: crate::compositor::NodeKey::of(frame.node(i).expect("laid-out node").id),
            owner: owner_of(&frame, i),
            delta: motion::units2((0.0, 1.0)),
            reach: (0.0, 0.0),
            steps: 1,
            ..Default::default()
        };
        let visits = || SCROLL_INDEX_VISITS.with(std::cell::Cell::get);
        let scrollers = u64::try_from(frame.published_scrollers().count()).unwrap_or(u64::MAX);
        assert_eq!(scrollers, 1, "the frame published its one list");
        let before = visits();
        assert!(ui.take_scroll(&frame, &[delta]));
        assert_eq!(
            visits() - before,
            scrollers + 1,
            "the first reads the published scrollers into the index, then finds the list, not the frame"
        );
        // Warm: what it keeps has grown.
        ui.take_scroll(&frame, &[delta]);
        for k in 0..100 {
            let before = visits();
            let (moved, allocations) = crate::heap::allocations(|| ui.take_scroll(&frame, &[delta]));
            assert!(moved, "delta {k} moves the list");
            assert_eq!(visits() - before, 1, "delta {k} looks at the list alone");
            assert_eq!(allocations, 0, "delta {k} allocates nothing");
        }
        // Each added once to where the UI holds it, no layout between.
        assert_eq!(motion::px2(handle.wanted()), (0.0, 102.0));
        // A pass wrote a node in place since (the frame's log has news no
        // reader of it read): every reader on the delta's path, the
        // layers' stack and the containers' index, reads that node alone.
        let mut frame = frame;
        frame.changed(crate::layout::Changed {
            index: u32::try_from(i).unwrap_or(0),
            before: frame.node(i).expect("laid-out node").bounds(OUTSIDE),
            repainted: true,
            scroll_only: false,
            interest_changed: false,
        });
        let before = visits();
        assert!(ui.take_scroll(&frame, &[delta]));
        let read = visits() - before;
        assert!(
            read <= 3,
            "a change logged costs its node, not the frame: {read} visits"
        );
    }

    /// A box that clicks ahead of 20,000 others, on the frame the screen
    /// shows: once the frame's key index is read, each press, release and
    /// move finds the node the screen shows by a lookup, not a walk of the
    /// frame (a walk from the end visits all 20,000 to find the first).
    #[test]
    fn a_click_and_a_hover_over_a_large_page_cost_a_lookup() {
        let mut text = TextSystem::new();
        let log = Log::default();
        let l = log.clone();
        let root = crate::element::div()
            .child(
                crate::element::div()
                    .width(200.0)
                    .height(60.0)
                    .on_click(move |_| l.borrow_mut().push("click".to_owned())),
            )
            .children((0..20_000).map(|_| crate::element::div().width(1.0).height(1.0)))
            .into_element();
        let frame = laid_out(&root, &InputState::default(), &mut text);
        assert!(frame.len() > 20_000);
        let mut ui = InputState::showing(&frame, std::sync::Arc::new(painted(&frame)));
        let visits = || SCROLL_INDEX_VISITS.with(std::cell::Cell::get);
        // Warm: the first reads the frame into the index.
        ui.pointer_moved(&frame, &mut text, 20.0, 15.0);
        assert!(ui.hit_shown(&frame, 20.0, 15.0).is_some(), "the box is shown");
        for k in 0..20_u8 {
            let (x, y) = (20.0 + f32::from(k), 15.0);
            let before = visits();
            ui.pointer_moved(&frame, &mut text, x, y);
            ui.mouse_down(&frame, &mut text, x, y);
            ui.mouse_up(&frame, x, y);
            let read = visits() - before;
            assert!(read <= 16, "click {k} costs lookups, not the frame: {read} visits");
        }
        assert_eq!(taken(&log).len(), 20, "each click reached the box");
    }

    /// A menu open over a page of 20,000 nodes: the layer stack reads the
    /// layer policies the frame published once (ADR-0046: the frame's one
    /// publication walk orders them, so the stack reads the menu, not the
    /// frame); a write in place since, of a node no layer is, costs
    /// that node (and the layers' roots it may be), not the frame nor a
    /// walk for each layer's owner; one of the menu's root, its Tab owner
    /// asked for unchanged, costs no walk either.
    #[test]
    fn a_write_in_place_under_an_open_menu_costs_what_was_written() {
        let mut text = TextSystem::new();
        let mut ui = InputState::default();
        let root = crate::element::div()
            .children((0..20_000).map(|_| crate::element::div().width(1.0).height(1.0)))
            .child(crate::element::deferred(
                crate::element::Positioning::At { x: 10.0, y: 10.0 },
                crate::element::div()
                    .layer(crate::layer::Layer::new())
                    .width(100.0)
                    .height(100.0),
            ))
            .into_element();
        let frame = laid_out(&root, &ui, &mut text);
        assert!(frame.len() > 20_000);
        assert_eq!(frame.layers.len(), 1, "the menu");
        let visits = || SCROLL_INDEX_VISITS.with(std::cell::Cell::get);
        let policies = u64::try_from(frame.published_policies().count()).unwrap_or(u64::MAX);
        assert_eq!(policies, 1, "the frame published the menu's policy");
        let before = visits();
        ui.layers.refresh(&frame);
        assert_eq!(
            visits() - before,
            policies,
            "the first reads the published layer policies, not the frame"
        );
        assert_eq!(ui.layers.entries.len(), 1, "the menu is read");
        let mut frame = frame;
        for (what, index) in [
            ("an unrelated node", 5_usize),
            ("the menu's root", frame.layers[0].root),
        ] {
            frame.changed(crate::layout::Changed {
                index: u32::try_from(index).unwrap_or(0),
                before: frame.node(index).expect("laid-out node").bounds(OUTSIDE),
                repainted: true,
                scroll_only: false,
                interest_changed: false,
            });
            let before = visits();
            ui.layers.refresh(&frame);
            let read = visits() - before;
            assert!(read <= 2, "{what} written costs what was written: {read} visits");
            assert_eq!(ui.layers.entries.len(), 1, "the menu still open ({what})");
        }
    }

    /// A trackpad gesture the compositor hands on over a wheel handler on
    /// a page of 20,000 nodes: every event, the first included, looks at a
    /// constant number of nodes, not the frame.
    #[test]
    fn a_wheel_handed_on_over_a_large_frame_finds_its_node_by_an_index() {
        let mut text = TextSystem::new();
        let mut ui = InputState::default();
        // The handler last in the frame: no walk from its start finds it
        // cheaply.
        let root = crate::element::div()
            .width(400.0)
            .children((0..20_000).map(|_| crate::element::div().width(1.0).height(1.0)))
            .child(
                crate::element::div()
                    .key(1)
                    .on_wheel(|_| true)
                    .width(200.0)
                    .height(50.0),
            )
            .into_element();
        let frame = laid_out(&root, &ui, &mut text);
        assert!(frame.len() > 20_000);
        let at = frame
            .walk()
            .next_back()
            .map(|n| (n.bounds(OUTSIDE).x + 10.0, n.bounds(OUTSIDE).y + 10.0))
            .unwrap_or_default();
        let target = crate::compositor::HitTarget {
            key: crate::compositor::NodeKey::of(path_at(&frame, at.0, at.1)),
            slot: None,
            owner: None,
        };
        let sample = |k: u64| crate::compositor::WheelStep {
            point: at,
            time: crate::clock::current_nanos().saturating_add(k),
            precise: true,
            phase: if k == 0 {
                crate::compositor::WheelPhase::Began
            } else {
                crate::compositor::WheelPhase::Changed
            },
            gesture: Some(1),
        };
        let visits = || SCROLL_INDEX_VISITS.with(std::cell::Cell::get);
        let before = visits();
        assert!(ui.wheel_at(&frame, sample(0), (0.0, 4.0), Some(target)).redraw);
        // Not the frame either: the node by the frame's id-to-slot index
        // (ADR-0046) and the scroll index from the published scrollers
        // (ADR-0048, D273: taking a wheel in walks no frame).
        let read = visits() - before;
        assert!(read <= 2, "the first looks at {read} nodes, not the frame");
        for k in 1..20 {
            let before = visits();
            let out = ui.wheel_at(&frame, sample(k), (0.0, 4.0), Some(target));
            assert!(out.redraw, "sample {k} reaches the handler");
            let read = visits() - before;
            assert!(read <= 2, "sample {k} looks at {read} nodes, not the frame");
        }
    }

    /// A wheel gesture over a list when a modal layer opens over it, with
    /// a scroller of its own under the pointer: the gesture's next events,
    /// still naming the list, find it gone (below the modal) and go to
    /// what is at the pointer now, the modal's scroller.
    #[test]
    fn a_gesture_whose_target_a_modal_covered_goes_on_in_the_modals_scroller() {
        let mut text = TextSystem::new();
        let mut ui = InputState::default();
        crate::clock::script(std::time::Duration::from_secs(10));
        let scroller = |key: u64| {
            crate::element::div()
                .key(key)
                .width(100.0)
                .height(60.0)
                .overflow_y(crate::style::Overflow::Scroll)
                .child(crate::element::div().width(100.0).height(200.0))
        };
        let page = |modal: bool| {
            let root = crate::element::div().width(400.0).height(100.0).child(scroller(2));
            if modal {
                root.child(crate::element::deferred(
                    crate::element::Positioning::At { x: 0.0, y: 0.0 },
                    crate::element::div()
                        .layer(crate::layer::Layer::new().modal(true))
                        .width(400.0)
                        .height(100.0)
                        .child(scroller(3)),
                ))
            } else {
                root
            }
            .into_element()
        };
        let laid = laid_out(&page(false), &ui, &mut text);
        let i = keyed(&laid, 2);
        let list = crate::compositor::HitTarget {
            key: crate::compositor::NodeKey::of(laid.node(i).expect("laid-out node").id),
            slot: laid.address(i),
            owner: owner_of(&laid, i),
        };
        let pad = |began: bool| crate::compositor::WheelStep {
            point: (50.0, 20.0),
            time: crate::clock::current_nanos(),
            precise: true,
            phase: if began {
                crate::compositor::WheelPhase::Began
            } else {
                crate::compositor::WheelPhase::Changed
            },
            gesture: None,
        };
        ui.wheel_at(&laid, pad(true), (0.0, 30.0), Some(list));
        let modal = laid_out(&page(true), &ui, &mut text);
        let inner = modal.node(keyed(&modal, 3)).expect("laid-out node").id;
        ui.wheel_at(&modal, pad(false), (0.0, 30.0), Some(list));
        let offset = ui.state.scroll.get(&inner).map_or(0.0, |o| motion::px(o.1));
        assert_eq!(offset, 30.0, "the modal's scroller took the gesture on");
    }

    /// A finger panning a list when a modal layer opens over it: its next
    /// moves, captured by the contact that went down on the list, scroll
    /// nothing below the modal, neither the list it latched to nor one
    /// walked up to from where it went down.
    #[test]
    fn a_finger_pan_under_a_modal_opened_mid_gesture_scrolls_nothing() {
        let mut text = TextSystem::new();
        let mut ui = InputState::default();
        crate::clock::script(std::time::Duration::from_secs(10));
        let page = |modal: bool| {
            let root = crate::element::div().width(400.0).height(100.0).child(
                crate::element::div()
                    .key(2)
                    .width(100.0)
                    .height(60.0)
                    .overflow_y(crate::style::Overflow::Scroll)
                    .child(crate::element::div().width(100.0).height(200.0)),
            );
            if modal {
                root.child(crate::element::deferred(
                    crate::element::Positioning::At { x: 200.0, y: 0.0 },
                    crate::element::div()
                        .layer(crate::layer::Layer::new().modal(true))
                        .width(100.0)
                        .height(100.0),
                ))
            } else {
                root
            }
            .into_element()
        };
        let laid = laid_out(&page(false), &ui, &mut text);
        let list = laid.node(keyed(&laid, 2)).expect("laid-out node").id;
        let offset = |ui: &InputState| ui.state.scroll.get(&list).map_or(0.0, |o| motion::px(o.1));
        ui.touch(&laid, &mut text, &contact(1, TouchPhase::Started, 50.0, 50.0));
        ui.touch(&laid, &mut text, &contact(1, TouchPhase::Moved, 50.0, 20.0));
        let panned = offset(&ui);
        assert!(panned > 0.0, "the pan scrolled the list");
        let modal = laid_out(&page(true), &ui, &mut text);
        ui.touch(&modal, &mut text, &contact(1, TouchPhase::Moved, 50.0, -10.0));
        assert_eq!(offset(&ui), panned, "below the modal: no further");
    }

    /// A sheet that takes a pull past its list's top, the list 100 high over
    /// 400; with `modal`, a modal layer over it all.
    fn sheet_and_list(log: &Log, modal: bool) -> crate::element::Element {
        let log = log.clone();
        let list = crate::element::div()
            .key(2)
            .width(100.0)
            .height(100.0)
            .overflow_y(crate::style::Overflow::Scroll)
            .child(crate::element::div().width(100.0).height(400.0));
        let sheet = crate::element::div()
            .width(400.0)
            .height(200.0)
            .on_drag(move |e| log.borrow_mut().push(format!("{:?}", e.phase)))
            .takes_pan_past(crate::Side::Bottom)
            .child(list);
        let root = crate::element::div().width(400.0).height(200.0).child(sheet);
        if modal {
            root.child(crate::element::deferred(
                crate::element::Positioning::At { x: 200.0, y: 0.0 },
                crate::element::div()
                    .layer(crate::layer::Layer::new().modal(true))
                    .width(100.0)
                    .height(100.0),
            ))
        } else {
            root
        }
        .into_element()
    }

    /// The list of `laid` scrolled to `y`, and the frame laid out with it.
    fn scrolled_to(
        ui: &mut InputState,
        text: &mut TextSystem,
        page: &crate::element::Element,
        y: f32,
    ) -> (Frame, NodeId) {
        let laid = laid_out(page, ui, text);
        let list = laid.node(keyed(&laid, 2)).expect("laid-out node").id;
        ui.state.set_scroll(list, motion::units2((0.0, y)));
        (laid_out(page, ui, text), list)
    }

    #[test]
    fn a_pan_is_handed_over_by_where_the_list_is_now_not_where_it_was_last_laid_out() {
        let mut text = TextSystem::new();
        crate::clock::script(std::time::Duration::from_secs(10));
        // From the top: 40 pushed up, then 10 back down, no frame between:
        // the list is 30 from its top and keeps the finger.
        let (log, mut ui) = (Log::default(), InputState::default());
        let (laid, list) = scrolled_to(&mut ui, &mut text, &sheet_and_list(&log, false), 0.0);
        ui.touch(&laid, &mut text, &contact(1, TouchPhase::Started, 50.0, 80.0));
        ui.touch(&laid, &mut text, &contact(1, TouchPhase::Moved, 50.0, 40.0));
        ui.touch(&laid, &mut text, &contact(1, TouchPhase::Moved, 50.0, 50.0));
        assert!(ui.state.scroll.get(&list).is_some_and(|o| o.1 > 0), "off its top");
        assert!(log.borrow().is_empty(), "{:?}", log.borrow());
        // From 30: 40 down reaches the top, then on: the sheet's.
        let (log, mut ui) = (Log::default(), InputState::default());
        let (laid, _) = scrolled_to(&mut ui, &mut text, &sheet_and_list(&log, false), 30.0);
        ui.touch(&laid, &mut text, &contact(1, TouchPhase::Started, 50.0, 20.0));
        ui.touch(&laid, &mut text, &contact(1, TouchPhase::Moved, 50.0, 60.0));
        ui.touch(&laid, &mut text, &contact(1, TouchPhase::Moved, 50.0, 120.0));
        assert_eq!(log.borrow().first().map(String::as_str), Some("Start"));
    }

    #[test]
    fn a_finger_pan_under_a_modal_opened_mid_gesture_drags_no_sheet() {
        let mut text = TextSystem::new();
        crate::clock::script(std::time::Duration::from_secs(10));
        let (log, mut ui) = (Log::default(), InputState::default());
        let (laid, _) = scrolled_to(&mut ui, &mut text, &sheet_and_list(&log, false), 30.0);
        ui.touch(&laid, &mut text, &contact(1, TouchPhase::Started, 50.0, 20.0));
        ui.touch(&laid, &mut text, &contact(1, TouchPhase::Moved, 50.0, 60.0));
        let modal = laid_out(&sheet_and_list(&log, true), &ui, &mut text);
        ui.touch(&modal, &mut text, &contact(1, TouchPhase::Moved, 50.0, 90.0));
        ui.touch(&modal, &mut text, &contact(1, TouchPhase::Moved, 50.0, 120.0));
        assert!(log.borrow().is_empty(), "{:?}", log.borrow());
    }

    /// A sheet that takes a pull past its list's top, around a list
    /// overflowing `overflow` with `inside` atop 400 of content.
    fn sheet_around(
        log: &Log,
        overflow: crate::style::Overflow,
        inside: Option<crate::element::Div>,
    ) -> crate::element::Element {
        let log = log.clone();
        let list = crate::element::div()
            .key(2)
            .width(100.0)
            .height(100.0)
            .overflow_y(overflow)
            .children(inside)
            .child(crate::element::div().width(100.0).height(400.0).flex_shrink(0.0));
        crate::element::div()
            .width(400.0)
            .height(200.0)
            .on_drag(move |e| log.borrow_mut().push(format!("{:?}", e.phase)))
            .takes_pan_past(crate::Side::Bottom)
            .child(list)
            .into_element()
    }

    #[test]
    fn a_list_that_stops_scrolling_under_a_pan_is_not_at_its_top() {
        use crate::style::Overflow;
        let mut text = TextSystem::new();
        crate::clock::script(std::time::Duration::from_secs(10));
        let (log, mut ui) = (Log::default(), InputState::default());
        let (laid, _) = scrolled_to(&mut ui, &mut text, &sheet_around(&log, Overflow::Scroll, None), 30.0);
        ui.touch(&laid, &mut text, &contact(1, TouchPhase::Started, 50.0, 20.0));
        ui.touch(&laid, &mut text, &contact(1, TouchPhase::Moved, 50.0, 40.0));
        let held = laid_out(&sheet_around(&log, Overflow::Hidden, None), &ui, &mut text);
        ui.touch(&held, &mut text, &contact(1, TouchPhase::Moved, 50.0, 90.0));
        ui.touch(&held, &mut text, &contact(1, TouchPhase::Moved, 50.0, 120.0));
        assert!(log.borrow().is_empty(), "{:?}", log.borrow());
    }

    #[test]
    fn a_region_that_never_drags_keeps_a_pan_begun_on_what_it_holds() {
        let mut text = TextSystem::new();
        crate::clock::script(std::time::Duration::from_secs(10));
        let (log, mut ui) = (Log::default(), InputState::default());
        // A card dragged once held, inside a region that never drags.
        let region = crate::element::div()
            .width(100.0)
            .height(80.0)
            .flex_shrink(0.0)
            .on_drag(|_| {})
            .child(
                crate::element::div()
                    .width(100.0)
                    .height(80.0)
                    .on_drag(|_| {})
                    .drag_after_long_press(),
            );
        let page = sheet_around(&log, crate::style::Overflow::Scroll, Some(region));
        let (laid, _) = scrolled_to(&mut ui, &mut text, &page, 30.0);
        ui.touch(&laid, &mut text, &contact(1, TouchPhase::Started, 50.0, 20.0));
        ui.touch(&laid, &mut text, &contact(1, TouchPhase::Moved, 50.0, 60.0));
        ui.touch(&laid, &mut text, &contact(1, TouchPhase::Moved, 50.0, 90.0));
        ui.touch(&laid, &mut text, &contact(1, TouchPhase::Moved, 50.0, 120.0));
        assert!(log.borrow().is_empty(), "{:?}", log.borrow());
    }

    #[test]
    fn a_pan_latched_to_an_inner_list_is_handed_over_at_that_lists_top() {
        let mut text = TextSystem::new();
        crate::clock::script(std::time::Duration::from_secs(10));
        let (log, mut ui) = (Log::default(), InputState::default());
        let scroller = |k: u64, height: f32| {
            crate::element::div()
                .key(k)
                .width(100.0)
                .height(height)
                .overflow_y(crate::style::Overflow::Scroll)
        };
        let filler = || crate::element::div().width(100.0).height(200.0).flex_shrink(0.0);
        let told = log.clone();
        let page = crate::element::div()
            .width(400.0)
            .height(200.0)
            .on_drag(move |e| told.borrow_mut().push(format!("{:?}", e.phase)))
            .takes_pan_past(crate::Side::Bottom)
            .child(
                scroller(2, 100.0)
                    .child(scroller(3, 60.0).flex_shrink(0.0).child(filler()))
                    .child(filler()),
            )
            .into_element();
        let laid = laid_out(&page, &ui, &mut text);
        for k in [2, 3] {
            let id = laid.node(keyed(&laid, k)).expect("laid-out node").id;
            ui.state.set_scroll(id, motion::units2((0.0, 20.0)));
        }
        let laid = laid_out(&page, &ui, &mut text);
        ui.touch(&laid, &mut text, &contact(1, TouchPhase::Started, 50.0, 10.0));
        ui.touch(&laid, &mut text, &contact(1, TouchPhase::Moved, 50.0, 40.0));
        let laid = laid_out(&page, &ui, &mut text);
        ui.touch(&laid, &mut text, &contact(1, TouchPhase::Moved, 50.0, 70.0));
        assert_eq!(log.borrow().first().map(String::as_str), Some("Start"));
    }

    #[test]
    fn a_wheel_handed_on_with_its_node_goes_to_that_node_while_it_is_there_and_else_is_hit_tested_again() {
        let log = Log::default();
        let mut text = TextSystem::new();
        let mut ui = InputState::default();
        let wheeled = |who: &'static str, k: u64| {
            let log = log.clone();
            crate::element::div()
                .key(k)
                .on_wheel(move |_| {
                    log.borrow_mut().push(who.to_owned());
                    true
                })
                .width(200.0)
                .height(50.0)
        };
        let column = |first: (&'static str, u64), second: Option<(&'static str, u64)>| {
            let mut root = crate::element::div()
                .width(400.0)
                .height(100.0)
                .child(wheeled(first.0, first.1));
            if let Some((who, k)) = second {
                root = root.child(wheeled(who, k));
            }
            root.into_element()
        };
        let shown = laid_out(&column(("A", 1), Some(("B", 2))), &ui, &mut text);
        let a = path_at(&shown, 10.0, 10.0);
        let target = crate::compositor::HitTarget {
            key: crate::compositor::NodeKey::of(a),
            slot: None,
            owner: None,
        };
        // The UI's frame now has B above A: the wheel the render thread
        // found over A goes to A.
        let now = laid_out(&column(("B", 2), Some(("A", 1))), &ui, &mut text);
        ui.wheel_at(&now, notched((10.0, 10.0)), (0.0, 40.0), Some(target));
        assert_eq!(taken(&log), ["A"]);
        // A gone: the stale target is dropped, as every latch is, and the
        // wheel hit-tested again: B, under the point now.
        let gone = laid_out(&column(("B", 2), None), &ui, &mut text);
        ui.wheel_at(&gone, notched((10.0, 10.0)), (0.0, 40.0), Some(target));
        assert_eq!(taken(&log), ["B"]);
    }

    /// A container 100 px tall scrolling down (key 9, 400 px of content)
    /// holding at its top another (key 3, 60 px tall, 200 px of content).
    fn nested_lists() -> crate::element::Element {
        let inner = crate::element::div()
            .key(3)
            .width(100.0)
            .height(60.0)
            .overflow_y(crate::style::Overflow::Scroll)
            .child(crate::element::div().width(100.0).height(200.0));
        crate::element::div()
            .width(400.0)
            .height(100.0)
            .child(
                crate::element::div()
                    .key(9)
                    .width(100.0)
                    .height(100.0)
                    .overflow_y(crate::style::Overflow::Scroll)
                    .child(inner)
                    .child(crate::element::div().width(100.0).height(340.0)),
            )
            .into_element()
    }

    #[test]
    fn a_wheel_gesture_stays_on_the_container_it_began_on_and_the_next_passes_one_at_its_end() {
        let mut text = TextSystem::new();
        let mut ui = InputState::default();
        crate::clock::script(std::time::Duration::from_secs(10));
        let laid = laid_out(&nested_lists(), &ui, &mut text);
        let (outer, inner) = (
            laid.node(keyed(&laid, 9)).expect("laid-out node").id,
            laid.node(keyed(&laid, 3)).expect("laid-out node").id,
        );
        let offset = |ui: &InputState, p: &NodeId| ui.state.scroll.get(p).map_or(0.0, |o| motion::px(o.1));
        let wheel = |ui: &mut InputState, text: &mut TextSystem| {
            let frame = laid_out(&nested_lists(), ui, text);
            ui.wheel_at(&frame, notched((20.0, 20.0)), (0.0, 100.0), None);
        };
        // One gesture over the inner list: it scrolls to its end, and the
        // gesture stays on it there; the outer list does not move.
        for _ in 0..3 {
            wheel(&mut ui, &mut text);
        }
        assert_eq!((offset(&ui, &inner), offset(&ui, &outer)), (140.0, 0.0));
        // A new gesture: the inner list is at its end, the outer one scrolls.
        crate::clock::advance_to(std::time::Duration::from_secs(11));
        wheel(&mut ui, &mut text);
        assert_eq!((offset(&ui, &inner), offset(&ui, &outer)), (140.0, 100.0));
    }

    /// A pan is latched per contact: a wheel turned on the outer list, and
    /// a second finger going down, beside a pan that scrolled the inner
    /// list to its end end neither that pan's gesture nor take it over, so
    /// the first finger moving on scrolls nothing.
    #[test]
    fn a_second_contact_leaves_the_first_pans_latch_alone() {
        let mut text = TextSystem::new();
        let mut ui = InputState::default();
        crate::clock::script(std::time::Duration::from_secs(10));
        let laid = laid_out(&nested_lists(), &ui, &mut text);
        let (outer, inner) = (
            laid.node(keyed(&laid, 9)).expect("laid-out node").id,
            laid.node(keyed(&laid, 3)).expect("laid-out node").id,
        );
        let offset = |ui: &InputState, p: &NodeId| ui.state.scroll.get(p).map_or(0.0, |o| motion::px(o.1));
        let touch = |ui: &mut InputState, text: &mut TextSystem, ev: TouchEvent| {
            let frame = laid_out(&nested_lists(), ui, text);
            ui.touch(&frame, text, &ev);
        };
        // The first finger pans the inner list to its end.
        touch(&mut ui, &mut text, contact(1, TouchPhase::Started, 20.0, 50.0));
        touch(&mut ui, &mut text, contact(1, TouchPhase::Moved, 20.0, -100.0));
        assert_eq!((offset(&ui, &inner), offset(&ui, &outer)), (140.0, 0.0));
        // The wheel on the outer list, below the inner one.
        let frame = laid_out(&nested_lists(), &ui, &mut text);
        ui.wheel_at(&frame, notched((20.0, 80.0)), (0.0, 30.0), None);
        assert_eq!((offset(&ui, &inner), offset(&ui, &outer)), (140.0, 30.0));
        // A second finger down; the first moves on: its pan stays on the
        // inner list, at its end, and the outer one where the wheel left it.
        touch(&mut ui, &mut text, contact(2, TouchPhase::Started, 50.0, 80.0));
        touch(&mut ui, &mut text, contact(1, TouchPhase::Moved, 20.0, -200.0));
        assert_eq!((offset(&ui, &inner), offset(&ui, &outer)), (140.0, 30.0));
    }

    /// A finger pan handled after the program's `scroll_to` (queued while
    /// the UI ran it): writes are ordered as the UI makes them (ADR-0032,
    /// I5), no clock between them, so the pan moves the list from where
    /// the jump put it, and the jump refuses nothing.
    #[test]
    fn a_pan_handled_after_a_jump_moves_from_it() {
        let mut text = TextSystem::new();
        let mut ui = InputState::default();
        crate::clock::script(std::time::Duration::from_secs(10));
        let h = ScrollHandle::new();
        let list = |h: &ScrollHandle| {
            crate::element::div()
                .child(
                    crate::element::div()
                        .key(2)
                        .width(100.0)
                        .height(60.0)
                        .overflow_y(crate::style::Overflow::Scroll)
                        .track_scroll(h)
                        .child(crate::element::div().width(100.0).height(400.0)),
                )
                .into_element()
        };
        h.scroll_to((0.0, 100.0));
        for ev in [
            contact(1, TouchPhase::Started, 20.0, 50.0),
            contact(1, TouchPhase::Moved, 20.0, 20.0),
        ] {
            let frame = laid_out(&list(&h), &ui, &mut text);
            ui.touch(&frame, &mut text, &ev);
        }
        assert!(
            crate::compositor::motion::px2(h.wanted()).1 > 100.0,
            "from the pending jump"
        );
    }

    /// Two lists side by side, each 100 px wide and 60 px tall (200 px of
    /// content), keys 1 and 2, whose wheel handlers decline: the UI
    /// scrolls them.
    fn two_declining_lists() -> crate::element::Element {
        let list = |k: u64| {
            crate::element::div()
                .key(k)
                .position(crate::style::Position::Absolute)
                .left(if k == 1 { 0.0 } else { 100.0 })
                .top(0.0)
                .width(100.0)
                .height(60.0)
                .overflow_y(crate::style::Overflow::Scroll)
                .on_wheel(|_| false)
                .child(crate::element::div().width(100.0).height(200.0))
        };
        crate::element::div()
            .width(400.0)
            .height(100.0)
            .child(list(1))
            .child(list(2))
            .into_element()
    }

    /// The UI latches a gesture as the compositor does: a notched wheel
    /// moved onto another list, however soon and however little, begins
    /// another gesture there; a trackpad's, resting past the notched
    /// timeout, is one until its fingers lift.
    #[test]
    fn a_wheel_the_ui_scrolls_is_latched_by_the_compositors_rules() {
        let mut text = TextSystem::new();
        let mut ui = InputState::default();
        crate::clock::script(std::time::Duration::from_secs(10));
        let laid = laid_out(&two_declining_lists(), &ui, &mut text);
        let (a, b) = (
            laid.node(keyed(&laid, 1)).expect("laid-out node").id,
            laid.node(keyed(&laid, 2)).expect("laid-out node").id,
        );
        let offsets = |ui: &InputState| {
            let of = |p: &NodeId| ui.state.scroll.get(p).map_or(0.0, |o| motion::px(o.1));
            (of(&a), of(&b))
        };
        let wheel = |ui: &mut InputState, text: &mut TextSystem, step: crate::compositor::WheelStep| {
            let frame = laid_out(&two_declining_lists(), ui, text);
            ui.wheel_at(&frame, step, (0.0, 30.0), None);
        };
        // A notched wheel on A by its edge, then 10 ms later 8 px on, over B.
        wheel(&mut ui, &mut text, notched((96.0, 20.0)));
        crate::clock::advance_to(std::time::Duration::from_millis(10_010));
        wheel(&mut ui, &mut text, notched((104.0, 20.0)));
        assert_eq!(offsets(&ui), (30.0, 30.0), "(A, B): the second turn scrolls B");
        // A trackpad's fingers down on A, resting 600 ms, moving on over B:
        // A's gesture still.
        let pad = |point: (f32, f32), began: bool| crate::compositor::WheelStep {
            point,
            time: crate::clock::current_nanos(),
            precise: true,
            phase: if began {
                crate::compositor::WheelPhase::Began
            } else {
                crate::compositor::WheelPhase::Changed
            },
            gesture: None,
        };
        crate::clock::advance_to(std::time::Duration::from_secs(12));
        wheel(&mut ui, &mut text, pad((50.0, 20.0), true));
        crate::clock::advance_to(std::time::Duration::from_millis(12_600));
        wheel(&mut ui, &mut text, pad((150.0, 20.0), false));
        assert_eq!(offsets(&ui), (90.0, 30.0), "(A, B): the trackpad's gesture stays on A");
    }

    /// Two contacts and the mouse on box A in turn, as
    /// [`captures`] lays it out.
    fn three_pointers_on_a(ui: &mut InputState, frame: &Frame, text: &mut TextSystem) {
        ui.touch(frame, text, &contact(1, TouchPhase::Started, 10.0, 10.0));
        ui.touch(frame, text, &contact(2, TouchPhase::Started, 10.0, 30.0));
        ui.touch(frame, text, &contact(1, TouchPhase::Moved, 60.0, 10.0));
        ui.touch(frame, text, &contact(2, TouchPhase::Moved, 60.0, 30.0));
        ui.touch(frame, text, &contact(2, TouchPhase::Ended, 60.0, 30.0));
        ui.mouse_down(frame, text, 100.0, 20.0);
        ui.touch(frame, text, &contact(1, TouchPhase::Cancelled, 60.0, 10.0));
        ui.mouse_up(frame, 100.0, 20.0);
    }

    #[test]
    fn a_node_is_captured_by_the_first_pointer_unless_it_takes_several() {
        let log = Log::default();
        let mut text = TextSystem::new();
        let mut ui = InputState::default();

        // One pointer captures A: the second contact and the mouse, which
        // press it while the first holds it, get nothing of it, neither
        // drag nor raw touch.
        let single = laid_out(&captures(&log, false, None), &ui, &mut text);
        three_pointers_on_a(&mut ui, &single, &mut text);
        assert_eq!(
            taken(&log),
            [
                "A touch 1 Started",
                "A touch 1 Moved",
                "A Contact(1) Start",
                "A Contact(1) Move",
                "A touch 1 Cancelled",
                "A Contact(1) Cancel",
            ]
        );

        // Taking several pointers, each gets its own drag and touches.
        let multi = laid_out(&captures(&log, true, None), &ui, &mut text);
        three_pointers_on_a(&mut ui, &multi, &mut text);
        assert_eq!(
            taken(&log),
            [
                "A touch 1 Started",
                "A touch 2 Started",
                "A touch 1 Moved",
                "A Contact(1) Start",
                "A Contact(1) Move",
                "A touch 2 Moved",
                "A Contact(2) Start",
                "A Contact(2) Move",
                "A Contact(2) End",
                "A touch 2 Ended",
                "A Mouse Start",
                "A touch 1 Cancelled",
                "A Contact(1) Cancel",
                "A Mouse End",
            ]
        );
    }

    #[test]
    fn a_pointer_captures_every_node_of_a_capture_group() {
        let log = Log::default();
        let mut text = TextSystem::new();
        let mut ui = InputState::default();
        // A and B are one group: a finger dragging A holds B too, so a
        // second finger on B gets nothing of it; apart, B is its own.
        for (group, b_gets) in [(Some(crate::events::CaptureGroup::new()), false), (None, true)] {
            let frame = laid_out(&captures(&log, false, group), &ui, &mut text);
            ui.touch(&frame, &mut text, &contact(1, TouchPhase::Started, 10.0, 10.0));
            ui.touch(&frame, &mut text, &contact(1, TouchPhase::Moved, 60.0, 10.0));
            ui.touch(&frame, &mut text, &contact(2, TouchPhase::Started, 10.0, 60.0));
            ui.touch(&frame, &mut text, &contact(2, TouchPhase::Moved, 60.0, 60.0));
            ui.touch(&frame, &mut text, &contact(2, TouchPhase::Ended, 60.0, 60.0));
            ui.touch(&frame, &mut text, &contact(1, TouchPhase::Ended, 60.0, 10.0));
            let b = taken(&log).into_iter().filter(|l| l.starts_with('B')).count();
            assert_eq!(b > 0, b_gets, "group {group:?}: B got {b} events");
        }
    }

    #[test]
    fn a_drag_of_a_node_gone_with_its_component_calls_nothing_of_it() {
        let log = Log::default();
        let mut text = TextSystem::new();
        let mut ui = InputState::default();
        // The handler reads a signal its component owns: called once the
        // component is disposed, it would read a disposed signal.
        let scope = crate::reactive::Scope::new();
        let tree = scope.run(|| {
            let held = Signal::new(0_u32);
            let dragged = log.clone();
            crate::element::div()
                .width(400.0)
                .height(100.0)
                .child(
                    crate::element::div()
                        .key(1)
                        .on_drag(move |e| {
                            held.set(held.get_untracked().saturating_add(1));
                            dragged.borrow_mut().push(format!("{:?}", e.phase));
                        })
                        .width(100.0)
                        .height(40.0),
                )
                .into_element()
        });
        let frame = laid_out(&tree, &ui, &mut text);
        let gone = laid_out(
            &crate::element::div().width(400.0).height(100.0).into_element(),
            &ui,
            &mut text,
        );
        ui.mouse_down(&frame, &mut text, 10.0, 10.0);
        assert_eq!(taken(&log), ["Start"]);
        // The component goes, and its node with it: the drag is let go of
        // without calling into it.
        scope.dispose();
        ui.rehover(&gone, &mut text);
        ui.mouse_up(&gone, 10.0, 10.0);
        assert!(taken(&log).is_empty(), "nothing of a disposed component runs");
    }

    /// A box keyed 1 at the top left, 100 by 30, [`tapped`] as `who`.
    fn keyed_one(log: &Log, who: &'static str) -> crate::element::Element {
        crate::element::div()
            .width(400.0)
            .height(100.0)
            .child(tapped(crate::element::div().key(1), who, log).width(100.0).height(30.0))
            .into_element()
    }

    /// `el` as the output of the instance whose scope is `scope`: its root
    /// marked as a component's (`component::marked`).
    fn made_by(scope: crate::reactive::Scope, el: impl FnOnce() -> crate::element::Element) -> crate::element::Element {
        let mut el = scope.run(el);
        if let Some(c) = el.common_mut() {
            c.handlers.instance = Some(scope.id().owner_id());
        }
        el
    }

    #[test]
    fn a_node_another_instance_made_at_its_path_in_one_rebuild_is_another_node() {
        let log = Log::default();
        let mut text = TextSystem::new();
        let mut ui = InputState::default();
        // Two owners, as two components of different types at the same
        // place: the second's box has the first's path.
        let (a, b) = (crate::reactive::Scope::new(), crate::reactive::Scope::new());
        let first = laid_out(&made_by(a, || keyed_one(&log, "A")), &ui, &mut text);
        let replaced = laid_out(&made_by(b, || keyed_one(&log, "B")), &ui, &mut text);
        // Pressed on A, released on B, which replaced it in one rebuild:
        // A's drag is cancelled, and B gets no end, nor a click, nor A's.
        ui.mouse_down(&first, &mut text, 20.0, 15.0);
        ui.mouse_up(&replaced, 20.0, 15.0);
        assert_eq!(taken(&log), ["A mouse down", "A Start", "A Cancel"]);
        // The same by touch: the tap clicks nothing.
        ui.touch(&first, &mut text, &finger(TouchPhase::Started, 20.0, 15.0));
        ui.touch(&replaced, &mut text, &finger(TouchPhase::Ended, 20.0, 15.0));
        assert_eq!(taken(&log), ["A touch Started", "A touch Cancelled"]);
    }

    #[test]
    fn a_mouse_press_whose_node_went_clicks_nothing_where_it_is_released() {
        let log = Log::default();
        let mut text = TextSystem::new();
        let mut ui = InputState::default();
        let both = laid_out(&family(&log, &[1, 2]), &ui, &mut text);
        let without_a = laid_out(&family(&log, &[2]), &ui, &mut text);
        // Down on A, A removed, up on the parent where A was: Blink forgets
        // the mouse down node as it is removed, and clicks nothing (a
        // finger's tap clicks the parent left under it).
        ui.mouse_down(&both, &mut text, 20.0, 15.0);
        ui.rehover(&without_a, &mut text);
        ui.mouse_up(&without_a, 150.0, 60.0);
        assert_eq!(taken(&log), ["A mouse down", "A Start", "A Cancel"]);
    }

    /// A component (by `which`: "A", or "B", a component of another type)
    /// holding the box keyed 1 [`keyed_one`] lays out; each drag event
    /// logs whether the component was alive as it ran, and the drag's
    /// start sets a timer 100 ms out, which logs.
    fn swapped(log: &Log, which: Signal<&'static str>) -> crate::element::Element {
        fn logged(log: &Log, who: &'static str) -> crate::element::Element {
            let (dragged, timed) = (log.clone(), log.clone());
            let mine = Signal::new(0_u32);
            crate::element::div()
                .width(400.0)
                .height(100.0)
                .child(
                    crate::element::div()
                        .key(1)
                        .on_drag(move |e| {
                            if e.phase == DragPhase::Start {
                                let timed = timed.clone();
                                crate::clock::after(std::time::Duration::from_millis(100), move || {
                                    timed.borrow_mut().push(format!("{who} timer"));
                                });
                            }
                            dragged
                                .borrow_mut()
                                .push(format!("{who} {:?} alive {}", e.phase, mine.is_alive()));
                        })
                        .width(100.0)
                        .height(30.0),
                )
                .into_element()
        }
        let log = log.clone();
        crate::component::dynamic_view(
            move || which.get(),
            move |&who| {
                let log = log.clone();
                crate::once::component(move || logged(&log, who))
            },
        )
        .into_element()
    }

    #[test]
    fn a_keyed_component_moved_among_its_siblings_keeps_its_drag() {
        use crate::once::component;
        let log = Log::default();
        let swapped = Signal::new(false);
        let l = log.clone();
        let mut s = crate::app::Scenario::measuring(
            move || {
                let l = l.clone();
                let rows = crate::component::each(
                    move || {
                        if swapped.get() {
                            vec![("B", 2_u64), ("A", 1)]
                        } else {
                            vec![("A", 1), ("B", 2)]
                        }
                    },
                    |&(_, key)| key,
                    move |row| {
                        let (who, key) = row.item_untracked();
                        let l = l.clone();
                        component(move || {
                            crate::element::div()
                                .width(100.0)
                                .height(30.0)
                                .on_drag(move |e| l.borrow_mut().push(format!("{who} {:?}", e.phase)))
                        })
                        .key(key)
                    },
                );
                crate::element::div()
                    .width(400.0)
                    .height(100.0)
                    .display(crate::style::Display::Flex)
                    .flex_direction(crate::style::FlexDirection::Column)
                    .child(rows)
                    .into_element()
            },
            400,
            100,
            1.0,
        )
        .expect("a scenario");
        s.settle().expect("a frame");
        s.hover(20.0, 15.0);
        s.send(crate::window::Input::MouseDown { x: 20.0, y: 15.0 });
        s.hover(30.0, 15.0);
        // B moves above A mid-drag: A is the same node, and keeps it.
        s.act("swap", || swapped.set(true));
        s.settle().expect("a frame");
        s.hover(40.0, 15.0);
        s.send(crate::window::Input::MouseUp { x: 40.0, y: 15.0 });
        let got = taken(&log);
        assert!(!got.contains(&"A Cancel".to_owned()), "{got:?}");
        assert_eq!(got.first().map(String::as_str), Some("A Start"), "{got:?}");
        assert_eq!(got.last().map(String::as_str), Some("A End"), "{got:?}");
        assert!(got.iter().all(|e| e.starts_with('A')), "{got:?}");
    }

    /// A box that clicks, made by component A, is on screen; B, another
    /// component, replaces it at the same path in a commit not yet
    /// presented. A click on what the screen shows is A's: B, which the
    /// screen never showed there, is not clicked.
    #[test]
    fn a_click_on_a_box_another_instance_replaced_since_it_was_shown_reaches_neither() {
        use crate::once::component;
        let log = Log::default();
        let which = Signal::new("A");
        let l = log.clone();
        let mut s = crate::app::Scenario::measuring(
            move || {
                let clickable = |who: &'static str, l: Log| {
                    crate::element::div()
                        .width(200.0)
                        .height(60.0)
                        .on_click(move |_| l.borrow_mut().push(format!("{who} click")))
                        .into_element()
                };
                crate::component::dynamic_view(
                    move || which.get(),
                    move |&who| {
                        let l = l.clone();
                        component(move || clickable(who, l))
                    },
                )
                .into_element()
            },
            400,
            100,
            1.0,
        )
        .expect("a scenario");
        s.settle().expect("A presented");
        s.act("B replaces A", || which.set("B"));
        s.click(20.0, 15.0);
        let got = taken(&log);
        assert!(got.is_empty(), "B is not clicked: {got:?}");
    }

    #[test]
    fn a_press_on_a_bare_node_whose_component_was_replaced_clicks_nothing() {
        use crate::once::component;
        let log = Log::default();
        let which = Signal::new("A");
        let l = log.clone();
        let mut s = crate::app::Scenario::measuring(
            move || {
                // A box that clicks, holding a bare one where it is pressed:
                // the same paths in A and in B, components of two types.
                let clickable = |who: &'static str, l: Log| {
                    crate::element::div()
                        .width(200.0)
                        .height(60.0)
                        .on_click(move |_| l.borrow_mut().push(format!("{who} click")))
                        .child(crate::element::div().width(100.0).height(30.0))
                        .into_element()
                };
                crate::component::dynamic_view(
                    move || which.get(),
                    move |&who| {
                        let l = l.clone();
                        component(move || clickable(who, l))
                    },
                )
                .into_element()
            },
            400,
            100,
            1.0,
        )
        .expect("a scenario");
        s.settle().expect("a frame");
        s.hover(20.0, 15.0);
        s.send(crate::window::Input::MouseDown { x: 20.0, y: 15.0 });
        s.act("replace", || which.set("B"));
        s.settle().expect("a frame");
        s.send(crate::window::Input::MouseUp { x: 20.0, y: 15.0 });
        assert!(taken(&log).is_empty(), "neither A's box nor B's clicks");
    }

    #[test]
    fn a_parents_callback_a_child_calls_runs_in_the_parent_and_outlives_the_child() {
        use crate::component::Callback;
        let log = Log::default();
        let l = log.clone();
        let mut s = crate::app::Scenario::measuring(
            move || {
                let shown = Signal::new(true);
                let timed = l;
                // Made in the parent's render: it sets the parent's
                // timer, and hides the child that calls it.
                let act = Callback::new(move |()| {
                    let timed = timed.clone();
                    crate::clock::after(std::time::Duration::from_millis(100), move || {
                        timed.borrow_mut().push("parent timer".to_owned());
                    });
                    shown.set(false);
                });
                crate::element::div()
                    .width(400.0)
                    .height(100.0)
                    .child(crate::component::show(
                        move || shown.get(),
                        move || {
                            let act = act.clone();
                            crate::once::component(move || {
                                crate::element::div().width(100.0).height(30.0).on_click(move |_| {
                                    act.call(());
                                })
                            })
                        },
                    ))
                    .into_element()
            },
            400,
            100,
            1.0,
        )
        .expect("a scenario");
        s.settle().expect("a frame");
        s.hover(20.0, 15.0);
        s.send(crate::window::Input::MouseDown { x: 20.0, y: 15.0 });
        s.send(crate::window::Input::MouseUp { x: 20.0, y: 15.0 });
        s.settle().expect("a frame");
        // The child that called it is gone; the parent's timer is not.
        s.wait(std::time::Duration::from_millis(200));
        s.settle().expect("a frame");
        assert_eq!(taken(&log), ["parent timer"]);
    }

    #[test]
    fn a_binds_on_change_a_child_writes_runs_in_the_parent_and_outlives_the_child() {
        use crate::component::Bind;
        let log = Log::default();
        let l = log.clone();
        let mut s = crate::app::Scenario::measuring(
            move || {
                let shown = Signal::new(true);
                let timed = l;
                // Given in the parent's render: on a write it sets
                // the parent's timer, and hides the child that wrote.
                let bind = Bind::value(0_i32).on_change(move |v: i32| {
                    let timed = timed.clone();
                    crate::clock::after(std::time::Duration::from_millis(100), move || {
                        timed.borrow_mut().push(format!("parent timer {v}"));
                    });
                    shown.set(false);
                });
                crate::element::div()
                    .width(400.0)
                    .height(100.0)
                    .child(crate::component::show(
                        move || shown.get(),
                        move || {
                            let bind = bind.clone();
                            crate::once::component(move || {
                                crate::element::div().width(100.0).height(30.0).on_click(move |_| {
                                    bind.emit(1);
                                })
                            })
                        },
                    ))
                    .into_element()
            },
            400,
            100,
            1.0,
        )
        .expect("a scenario");
        s.settle().expect("a frame");
        s.hover(20.0, 15.0);
        s.send(crate::window::Input::MouseDown { x: 20.0, y: 15.0 });
        s.send(crate::window::Input::MouseUp { x: 20.0, y: 15.0 });
        s.settle().expect("a frame");
        // The child that wrote is gone; the parent's timer is not.
        s.wait(std::time::Duration::from_millis(200));
        s.settle().expect("a frame");
        assert_eq!(taken(&log), ["parent timer 1"]);
    }

    #[test]
    fn a_drag_whose_component_leaves_is_cancelled_while_it_is_alive_and_what_it_made_goes_with_it() {
        let log = Log::default();
        let which = Signal::new("A");
        let l = log.clone();
        let mut s = crate::app::Scenario::measuring(move || swapped(&l, which), 400, 100, 1.0).expect("a scenario");
        s.settle().expect("a frame");
        s.hover(20.0, 15.0);
        s.send(crate::window::Input::MouseDown { x: 20.0, y: 15.0 });
        s.hover(30.0, 15.0);
        assert_eq!(taken(&log), ["A Start alive true", "A Move alive true"]);
        // Replaced by a component of another type in one rebuild, its box
        // at the same path: A's drag is cancelled before A is disposed, run
        // inside it; B gets nothing of it.
        s.act("swap", || which.set("B"));
        s.settle().expect("a frame");
        s.send(crate::window::Input::MouseUp { x: 30.0, y: 15.0 });
        assert_eq!(taken(&log), ["A Cancel alive true"]);
        // The timer A's drag set went with A.
        s.wait(std::time::Duration::from_millis(200));
        s.settle().expect("a frame");
        assert!(taken(&log).is_empty(), "nothing of A runs once it is gone");
    }

    /// A parent with a click handler holding children keyed 1 and 2 (in
    /// `keys`), each 100 by 30 and clicked by its own handler, one above
    /// the other below 10 px of the parent's padding.
    fn family(log: &Log, keys: &[u64]) -> crate::element::Element {
        let clicked = log.clone();
        let mut parent = crate::element::div()
            .key(9)
            .on_click(move |_| clicked.borrow_mut().push("parent click".to_owned()))
            .padding(10.0)
            .width(200.0)
            .height(90.0);
        for &k in keys {
            parent = parent.child(
                tapped(crate::element::div().key(k), if k == 1 { "A" } else { "B" }, log)
                    .width(100.0)
                    .height(30.0),
            );
        }
        crate::element::div()
            .width(400.0)
            .height(100.0)
            .child(parent)
            .into_element()
    }

    #[test]
    fn input_lands_where_its_frame_showed_a_scale_the_ui_has_since_ended() {
        let log = Log::default();
        let mut text = TextSystem::new();
        let mut ui = InputState::default();
        // The UI's frame now: the animation ended, the button at 1x and no
        // longer moving. The frame the press came under showed it at 2x.
        let rested = laid_out(&scaled_button(&log, 1.0), &ui, &mut text);
        let key = crate::compositor::NodeKey::of(path_at(&rested, 10.0, 10.0));
        let turned = crate::style::Painted {
            scale: 2.0,
            scale_x: 1.0,
            scale_y: 1.0,
            rotate: 0.0,
            origin: (0.0, 0.0),
        };
        // The frame shown: the button at 2x, as the compositor sampled it.
        let showed = laid_out(&scaled_button(&log, 2.0), &ui, &mut text);
        ui.show(Some(showing(
            &showed,
            &mut text,
            crate::compositor::Presented {
                turned: vec![(key, turned)],
                ..crate::compositor::Presented::default()
            },
        )));
        // 150 in, past the box at 1x, on it as shown: 75 into it.
        ui.mouse_down(&rested, &mut text, 150.0, 10.0);
        ui.mouse_up(&rested, 150.0, 10.0);
        assert_eq!(taken(&log), ["Start 75,5", "End 75,5", "click"]);
    }

    #[test]
    fn a_press_released_on_a_sibling_clicks_what_they_share() {
        let log = Log::default();
        let mut text = TextSystem::new();
        let mut ui = InputState::default();
        let frame = laid_out(&family(&log, &[1, 2]), &ui, &mut text);
        // Down on A, up on B: the click goes to their nearest common
        // ancestor with a click handler, the parent, as in Chrome.
        ui.mouse_down(&frame, &mut text, 20.0, 20.0);
        ui.mouse_up(&frame, 20.0, 50.0);
        assert_eq!(taken(&log), ["A mouse down", "A Start", "A End", "parent click"]);
    }

    #[test]
    fn a_tap_whose_child_went_under_the_finger_clicks_the_parent_left_there() {
        let log = Log::default();
        let mut text = TextSystem::new();
        let mut ui = InputState::default();
        let both = laid_out(&family(&log, &[1, 2]), &ui, &mut text);
        let without_a = laid_out(&family(&log, &[2]), &ui, &mut text);
        // The parent alone: both children gone.
        let a_only_gone = laid_out(
            &{
                let clicked = log.clone();
                crate::element::div()
                    .width(400.0)
                    .height(100.0)
                    .child(
                        crate::element::div()
                            .key(9)
                            .on_click(move |_| clicked.borrow_mut().push("parent click".to_owned()))
                            .padding(10.0)
                            .width(200.0)
                            .height(90.0),
                    )
                    .into_element()
            },
            &ui,
            &mut text,
        );
        // The child the finger went down on is removed and nothing takes
        // its place: the tap clicks the parent under the lift point (WPT's
        // `pointerevent_touch_target_after_pointerdown_target_removed`).
        ui.touch(&both, &mut text, &finger(TouchPhase::Started, 20.0, 20.0));
        ui.touch(&a_only_gone, &mut text, &finger(TouchPhase::Ended, 20.0, 20.0));
        assert_eq!(taken(&log), ["A touch Started", "A touch Cancelled", "parent click"]);
        // B, moved up into A's place, is a sibling that took its place: it
        // gets nothing of the tap.
        ui.touch(&both, &mut text, &finger(TouchPhase::Started, 20.0, 20.0));
        ui.touch(&without_a, &mut text, &finger(TouchPhase::Ended, 20.0, 20.0));
        assert_eq!(taken(&log), ["A touch Started", "A touch Cancelled"]);
        // A removed while the finger rests, then a new A in its place as it
        // lifts: the same path, not the node it went down on; the tap
        // clicks nothing.
        ui.touch(&both, &mut text, &finger(TouchPhase::Started, 20.0, 20.0));
        ui.touch(&a_only_gone, &mut text, &finger(TouchPhase::Moved, 20.0, 20.0));
        ui.touch(&both, &mut text, &finger(TouchPhase::Ended, 20.0, 20.0));
        assert_eq!(taken(&log), ["A touch Started", "A touch Cancelled"]);
    }

    #[test]
    fn a_disabled_press_released_on_its_enabled_parent_clicks_nothing() {
        let log = Log::default();
        let mut text = TextSystem::new();
        let mut ui = InputState::default();
        let tree = |disabled: bool| {
            let clicked = log.clone();
            crate::element::div()
                .width(400.0)
                .height(100.0)
                .child(
                    crate::element::div()
                        .key(1)
                        .on_click(move |_| clicked.borrow_mut().push("parent click".to_owned()))
                        .padding(20.0)
                        .width(200.0)
                        .height(80.0)
                        .child(crate::element::div().key(2).disabled(disabled).width(50.0).height(20.0)),
                )
                .into_element()
        };
        let off = laid_out(&tree(true), &ui, &mut text);
        let on = laid_out(&tree(false), &ui, &mut text);

        // Down on the disabled child, up on the parent's padding: the
        // press reaches nothing, so neither does the click (Chrome clicks
        // the common ancestor of down and up, and a disabled down target
        // suppresses it).
        ui.mouse_down(&off, &mut text, 30.0, 30.0);
        ui.mouse_up(&off, 5.0, 5.0);
        assert!(taken(&log).is_empty(), "a disabled press clicks nothing");

        // The same with the child enabled: both reach the parent, which
        // clicks.
        ui.mouse_down(&on, &mut text, 30.0, 30.0);
        ui.mouse_up(&on, 5.0, 5.0);
        assert_eq!(taken(&log), ["parent click"]);
    }

    #[test]
    fn a_drag_handler_that_panics_leaves_the_outer_claim_as_it_was() {
        let outer = claiming(|| {
            claim_press();
            let unwound = std::panic::catch_unwind(|| claiming(|| panic!("a handler panics")));
            assert!(unwound.is_err());
        });
        assert!(outer, "the outer claim survives a nested handler's panic");
    }

    #[test]
    fn a_drag_event_dispatched_inside_another_keeps_each_ones_claim() {
        // The outer handler claims, then a nested one runs: the outer
        // claim stands, and the nested one's is its own.
        let mut inner = None;
        let outer = claiming(|| {
            claim_press();
            inner = Some(claiming(|| {}));
        });
        assert!(outer, "the outer claim survives the nested dispatch");
        assert_eq!(inner, Some(false), "the nested handler claimed nothing");
        // And a nested claim is not the outer handler's.
        let outer = claiming(|| {
            inner = Some(claiming(claim_press));
        });
        assert!(!outer, "the nested claim is not the outer's");
        assert_eq!(inner, Some(true));
    }

    /// A keyed box of 100 by 40 below `before` px, logging pointer moves
    /// and hover as "A".
    fn pointed(log: &Log, before: f32) -> crate::element::Element {
        let (moved, hovered) = (log.clone(), log.clone());
        crate::element::div()
            .width(400.0)
            .height(100.0)
            .child(crate::element::div().width(100.0).height(before))
            .child(
                crate::element::div()
                    .key(1)
                    .on_pointer_move(move |e| moved.borrow_mut().push(format!("A move {:.0},{:.0}", e.x, e.y)))
                    .on_hover(move |on| hovered.borrow_mut().push(format!("A hover {on}")))
                    .width(100.0)
                    .height(40.0),
            )
            .into_element()
    }

    #[test]
    fn boxes_moving_under_a_resting_pointer_change_hover_but_are_no_pointer_move() {
        let log = Log::default();
        let mut text = TextSystem::new();
        let mut ui = InputState::default();
        let first = laid_out(&pointed(&log, 0.0), &ui, &mut text);

        ui.pointer_moved(&first, &mut text, 30.0, 10.0);
        assert_eq!(taken(&log), ["A hover true", "A move 30,10"]);
        // The frame its handler asked for places it again: nothing.
        ui.rehover(&first, &mut text);
        let again = laid_out(&pointed(&log, 0.0), &ui, &mut text);
        ui.rehover(&again, &mut text);
        assert_eq!(taken(&log), Vec::<String>::new(), "placed again");
        // It moves away from under the pointer and back: hover alone.
        let away = laid_out(&pointed(&log, 50.0), &ui, &mut text);
        ui.rehover(&away, &mut text);
        let back = laid_out(&pointed(&log, 0.0), &ui, &mut text);
        ui.rehover(&back, &mut text);
        assert_eq!(taken(&log), ["A hover false", "A hover true"], "moved under it");
        // A move the pointer makes is one.
        ui.pointer_moved(&back, &mut text, 31.0, 10.0);
        assert_eq!(taken(&log), ["A move 31,10"]);
    }

    #[test]
    fn a_tap_while_the_mouse_drags_leaves_the_mouse_press_whole() {
        let log = Log::default();
        let mut text = TextSystem::new();
        let mut ui = InputState::default();
        let (a, b) = (crate::focus::FocusHandle::new(), crate::focus::FocusHandle::new());
        let frame = laid_out(&column(&log, &[(1, "A", a), (2, "B", b)]), &ui, &mut text);
        let path_a = frame
            .node(hit(&frame, 10.0, 10.0).expect("A"))
            .expect("laid-out node")
            .id;

        ui.mouse_down(&frame, &mut text, 10.0, 10.0);
        assert_eq!(taken(&log), ["A mouse down", "A Start"]);
        // A finger taps B: the tap is whole, and the mouse's press is not
        // touched.
        ui.touch(&frame, &mut text, &finger(TouchPhase::Started, 10.0, 50.0));
        ui.touch(&frame, &mut text, &finger(TouchPhase::Ended, 10.0, 50.0));
        assert_eq!(
            taken(&log),
            [
                "B touch Started",
                "B mouse down",
                "B Start",
                "B End",
                "B click",
                "B touch Ended"
            ]
        );
        assert!(ui.state().active.contains(&path_a), "A shows pressed again");
        // The mouse rests where it was: a frame is no move of A's drag.
        ui.rehover(&frame, &mut text);
        assert_eq!(taken(&log), Vec::<String>::new(), "no move to the tap");
        ui.pointer_moved(&frame, &mut text, 20.0, 10.0);
        ui.mouse_up(&frame, 20.0, 10.0);
        assert_eq!(taken(&log), ["A Move", "A End", "A click"]);
    }

    fn contact(id: u64, phase: TouchPhase, x: f32, y: f32) -> TouchEvent {
        TouchEvent {
            id,
            kind: PointerKind::Touch,
            phase,
            x,
            y,
        }
    }

    /// The path of the node under `(x, y)`.
    fn path_at(frame: &Frame, x: f32, y: f32) -> NodeId {
        frame.node(hit(frame, x, y).expect("a node")).expect("laid-out node").id
    }

    /// A box at 0..100 by 0..40 clicked as "A", and below it at 40..80 a
    /// box "P" whose drag claims its press once it moves, as a carousel
    /// dragged past its slop does.
    fn claimed(log: &Log) -> crate::element::Element {
        let (click, drag) = (log.clone(), log.clone());
        crate::element::div()
            .width(400.0)
            .height(100.0)
            .child(
                crate::element::div()
                    .key(1)
                    .on_click(move |_| click.borrow_mut().push("A click".to_owned()))
                    .width(100.0)
                    .height(40.0),
            )
            .child(
                crate::element::div()
                    .key(2)
                    .on_drag(move |e| {
                        drag.borrow_mut().push(format!("P {:?}", e.phase));
                        if e.phase == DragPhase::Move {
                            claim_press();
                        }
                    })
                    .width(100.0)
                    .height(40.0),
            )
            .into_element()
    }

    #[test]
    fn a_finger_pan_that_claims_its_press_leaves_the_mouse_click_alone() {
        let log = Log::default();
        let mut text = TextSystem::new();
        let mut ui = InputState::default();
        let frame = laid_out(&claimed(&log), &ui, &mut text);

        // The mouse holds A while a finger drags P, which claims the
        // finger's press: the mouse's release on A still clicks it.
        ui.mouse_down(&frame, &mut text, 10.0, 10.0);
        ui.touch(&frame, &mut text, &finger(TouchPhase::Started, 10.0, 50.0));
        ui.touch(&frame, &mut text, &finger(TouchPhase::Moved, 10.0, 80.0));
        ui.touch(&frame, &mut text, &finger(TouchPhase::Ended, 10.0, 80.0));
        ui.mouse_up(&frame, 10.0, 10.0);
        assert_eq!(taken(&log), ["P Start", "P Move", "P End", "A click"]);

        // The finger lifts after the mouse is up: the same.
        ui.touch(&frame, &mut text, &finger(TouchPhase::Started, 10.0, 50.0));
        ui.touch(&frame, &mut text, &finger(TouchPhase::Moved, 10.0, 80.0));
        ui.mouse_down(&frame, &mut text, 10.0, 10.0);
        ui.mouse_up(&frame, 10.0, 10.0);
        ui.touch(&frame, &mut text, &finger(TouchPhase::Ended, 10.0, 80.0));
        assert_eq!(taken(&log), ["P Start", "P Move", "A click", "P End"]);

        // The mouse's own drag claims its own press: no click on release
        // over P, and a finger tapping A meanwhile still clicks it.
        ui.mouse_down(&frame, &mut text, 10.0, 50.0);
        ui.pointer_moved(&frame, &mut text, 10.0, 60.0);
        ui.touch(&frame, &mut text, &finger(TouchPhase::Started, 10.0, 10.0));
        ui.touch(&frame, &mut text, &finger(TouchPhase::Ended, 10.0, 10.0));
        ui.mouse_up(&frame, 10.0, 60.0);
        assert_eq!(taken(&log), ["P Start", "P Move", "A click", "P End"]);
    }

    /// The time a tap shows for passes ([`look`]).
    fn tap_shown(ui: &mut InputState, frame: &Frame) {
        let until = crate::clock::current_seconds() + crate::gesture::PRESS_STAYS.as_secs_f32() + 0.01;
        crate::clock::advance_to(std::time::Duration::from_secs_f32(until));
        ui.time_presses(frame);
    }

    #[test]
    fn each_pointer_shows_its_own_press_whatever_the_others_do() {
        let log = Log::default();
        let mut text = TextSystem::new();
        let mut ui = InputState::default();
        let (a, b) = (crate::focus::FocusHandle::new(), crate::focus::FocusHandle::new());
        let frame = laid_out(&column(&log, &[(1, "A", a), (2, "B", b)]), &ui, &mut text);
        let (path_a, path_b) = (path_at(&frame, 10.0, 10.0), path_at(&frame, 10.0, 50.0));

        // A finger rests on B; the mouse presses A and lets go: B is still
        // pressed by the finger.
        ui.touch(&frame, &mut text, &finger(TouchPhase::Started, 10.0, 50.0));
        ui.mouse_down(&frame, &mut text, 10.0, 10.0);
        assert!(ui.state().active.contains(&path_a) && ui.state().active.contains(&path_b));
        ui.mouse_up(&frame, 10.0, 10.0);
        assert!(!ui.state().active.contains(&path_a), "the mouse let go of A");
        assert!(
            ui.state().active.contains(&path_b),
            "the finger still presses B after the mouse's release"
        );
        ui.touch(&frame, &mut text, &finger(TouchPhase::Ended, 10.0, 50.0));
        assert!(!ui.state().active.contains(&path_a));
        assert!(ui.state().active.contains(&path_b), "a tap shows for a while");
        tap_shown(&mut ui, &frame);
        assert!(ui.state().active.is_empty());
        assert_eq!(
            taken(&log),
            [
                "B touch Started",
                "A mouse down",
                "A Start",
                "A End",
                "A click",
                "B mouse down",
                "B Start",
                "B End",
                "B click",
                "B touch Ended"
            ]
        );

        // The mouse holds A while a finger pans over B: A stays pressed,
        // and the pan scrolls or drags nothing of the mouse's.
        ui.mouse_down(&frame, &mut text, 10.0, 10.0);
        ui.touch(&frame, &mut text, &finger(TouchPhase::Started, 10.0, 50.0));
        ui.touch(&frame, &mut text, &finger(TouchPhase::Moved, 60.0, 50.0));
        assert!(ui.state().active.contains(&path_a), "the mouse still presses A");
        assert!(!ui.state().active.contains(&path_b), "the pan ended B's pressed look");
        ui.touch(&frame, &mut text, &finger(TouchPhase::Ended, 60.0, 50.0));
        assert!(ui.state().active.contains(&path_a));
        ui.mouse_up(&frame, 10.0, 10.0);
        assert_eq!(
            taken(&log),
            [
                "A mouse down",
                "A Start",
                "B touch Started",
                "B touch Moved",
                "B Start",
                "B Move",
                "B End",
                "B touch Ended",
                "A End",
                "A click"
            ]
        );
    }

    #[test]
    fn a_second_finger_is_a_pointer_of_its_own_and_taps_a_control_of_its_own() {
        let log = Log::default();
        let mut text = TextSystem::new();
        let mut ui = InputState::default();
        let (a, b) = (crate::focus::FocusHandle::new(), crate::focus::FocusHandle::new());
        let frame = laid_out(&column(&log, &[(1, "A", a), (2, "B", b)]), &ui, &mut text);
        let (path_a, path_b) = (path_at(&frame, 10.0, 10.0), path_at(&frame, 10.0, 50.0));

        // Two fingers down, on A and on B: each presses its own, each gets
        // its own raw phases, and as one lifts the other is still pressed.
        // Each is a tap of its own, as two thumbs on a keypad.
        ui.touch(&frame, &mut text, &contact(1, TouchPhase::Started, 10.0, 10.0));
        ui.touch(&frame, &mut text, &contact(2, TouchPhase::Started, 10.0, 50.0));
        assert!(ui.state().active.contains(&path_a) && ui.state().active.contains(&path_b));
        ui.touch(&frame, &mut text, &contact(2, TouchPhase::Ended, 10.0, 50.0));
        tap_shown(&mut ui, &frame);
        assert!(ui.state().active.contains(&path_a), "the first finger still presses A");
        assert!(!ui.state().active.contains(&path_b));
        // And the first a long press, held on.
        let hold = |ui: &mut InputState, text: &mut TextSystem| {
            let later = crate::clock::current_seconds() + crate::gesture::LONG_PRESS.as_secs_f32() + 0.1;
            crate::clock::advance_to(std::time::Duration::from_secs_f32(later));
            ui.long_presses(&frame, text);
        };
        hold(&mut ui, &mut text);
        ui.touch(&frame, &mut text, &contact(1, TouchPhase::Ended, 10.0, 10.0));
        assert!(ui.state().active.is_empty());
        assert_eq!(
            taken(&log),
            [
                "A touch Started",
                "B touch Started",
                "B mouse down",
                "B Start",
                "B End",
                "B click",
                "B touch Ended",
                "A long press",
                "A touch Ended"
            ]
        );

        // Two on one control are neither (Chrome's `CancelTaps` on a second
        // pointer).
        ui.touch(&frame, &mut text, &contact(1, TouchPhase::Started, 10.0, 10.0));
        ui.touch(&frame, &mut text, &contact(2, TouchPhase::Started, 20.0, 10.0));
        ui.touch(&frame, &mut text, &contact(2, TouchPhase::Ended, 20.0, 10.0));
        hold(&mut ui, &mut text);
        ui.touch(&frame, &mut text, &contact(1, TouchPhase::Ended, 10.0, 10.0));
        assert_eq!(taken(&log), ["A touch Started", "A touch Ended"]);

        // Each drags its own node at once, its moves its own.
        ui.touch(&frame, &mut text, &contact(1, TouchPhase::Started, 10.0, 10.0));
        ui.touch(&frame, &mut text, &contact(2, TouchPhase::Started, 10.0, 50.0));
        ui.touch(&frame, &mut text, &contact(1, TouchPhase::Moved, 60.0, 10.0));
        ui.touch(&frame, &mut text, &contact(2, TouchPhase::Moved, 60.0, 50.0));
        ui.touch(&frame, &mut text, &contact(1, TouchPhase::Ended, 60.0, 10.0));
        ui.touch(&frame, &mut text, &contact(2, TouchPhase::Ended, 60.0, 50.0));
        assert_eq!(
            taken(&log),
            [
                "A touch Started",
                "B touch Started",
                "A touch Moved",
                "A Start",
                "A Move",
                "B touch Moved",
                "B Start",
                "B Move",
                "A End",
                "A touch Ended",
                "B End",
                "B touch Ended"
            ]
        );

        // After both lifted, a single finger taps again.
        ui.touch(&frame, &mut text, &contact(3, TouchPhase::Started, 10.0, 10.0));
        ui.touch(&frame, &mut text, &contact(3, TouchPhase::Ended, 10.0, 10.0));
        assert_eq!(
            taken(&log),
            [
                "A touch Started",
                "A mouse down",
                "A Start",
                "A End",
                "A click",
                "A touch Ended"
            ]
        );
    }

    #[test]
    fn a_node_removed_and_made_again_mid_contact_cancels_only_its_pointer_once_for_good() {
        let log = Log::default();
        let mut text = TextSystem::new();
        let mut ui = InputState::default();
        let (a, b) = (crate::focus::FocusHandle::new(), crate::focus::FocusHandle::new());
        let both = laid_out(&column(&log, &[(1, "A", a), (2, "B", b)]), &ui, &mut text);
        // A goes (B moves up into its place), then comes back with the same key.
        let without = laid_out(&column(&log, &[(2, "B", b)]), &ui, &mut text);
        let again = laid_out(&column(&log, &[(1, "A", a), (2, "B", b)]), &ui, &mut text);
        let path_a = path_at(&both, 10.0, 10.0);

        // The mouse holds A and a finger drags B; A goes while both are
        // down: the mouse's drag is cancelled once, the finger's goes on.
        ui.mouse_down(&both, &mut text, 10.0, 10.0);
        ui.touch(&both, &mut text, &finger(TouchPhase::Started, 10.0, 50.0));
        ui.touch(&both, &mut text, &finger(TouchPhase::Moved, 60.0, 50.0));
        ui.touch(&without, &mut text, &finger(TouchPhase::Moved, 70.0, 10.0));
        assert!(!ui.state().active.contains(&path_a), "a node gone is pressed no more");
        // A made again with the same key is another node: the mouse does
        // not press it again, drag it, or click it on release.
        ui.touch(&again, &mut text, &finger(TouchPhase::Moved, 80.0, 50.0));
        ui.rehover(&again, &mut text);
        assert!(
            !ui.state().active.contains(&path_a),
            "made again, it is not pressed by the press it lost"
        );
        ui.touch(&again, &mut text, &finger(TouchPhase::Ended, 80.0, 50.0));
        ui.pointer_moved(&again, &mut text, 20.0, 10.0);
        ui.mouse_up(&again, 20.0, 10.0);
        assert_eq!(
            taken(&log),
            [
                "A mouse down",
                "A Start",
                "B touch Started",
                "B touch Moved",
                "B Start",
                "B Move",
                "A Cancel",
                "B touch Moved",
                "B Move",
                "B touch Moved",
                "B Move",
                "B End",
                "B touch Ended"
            ]
        );
        assert!(ui.state().active.is_empty());

        // The same with the finger's: B goes and comes back while the
        // mouse holds A; only the finger's raw touch and drag are cancelled.
        // Passes of the same tree: A (made again above) kept throughout.
        let without_b = laid_out(&column(&log, &[(1, "A", a)]), &ui, &mut text);
        let back = laid_out(&column(&log, &[(1, "A", a), (2, "B", b)]), &ui, &mut text);
        ui.mouse_down(&again, &mut text, 10.0, 10.0);
        ui.touch(&again, &mut text, &finger(TouchPhase::Started, 10.0, 50.0));
        ui.touch(&again, &mut text, &finger(TouchPhase::Moved, 60.0, 50.0));
        ui.rehover(&without_b, &mut text);
        ui.rehover(&back, &mut text);
        ui.touch(&back, &mut text, &finger(TouchPhase::Moved, 70.0, 50.0));
        ui.touch(&back, &mut text, &finger(TouchPhase::Ended, 70.0, 50.0));
        ui.mouse_up(&back, 10.0, 10.0);
        assert_eq!(
            taken(&log),
            [
                "A mouse down",
                "A Start",
                "B touch Started",
                "B touch Moved",
                "B Start",
                "B Move",
                "B Cancel",
                "B touch Cancelled",
                "A End",
                "A click"
            ]
        );
    }

    /// A box taking drags and touches, 40 tall, `before` px down, logging
    /// its drag phases with the top of the box they carry.
    fn moving_box(log: &Log, before: f32) -> crate::element::Element {
        let log = log.clone();
        crate::element::div()
            .width(400.0)
            .height(100.0)
            .child(crate::element::div().width(100.0).height(before))
            .child(
                crate::element::div()
                    .key(1)
                    .on_drag(move |e| log.borrow_mut().push(format!("{:?} {:.0}", e.phase, e.bounds.y)))
                    .width(100.0)
                    .height(40.0),
            )
            .into_element()
    }

    #[test]
    fn a_touch_cancel_carries_the_box_its_node_has_now() {
        let log = Log::default();
        let mut text = TextSystem::new();
        let mut ui = InputState::default();
        let top = laid_out(&moving_box(&log, 0.0), &ui, &mut text);
        let lower = laid_out(&moving_box(&log, 30.0), &ui, &mut text);

        ui.touch(&top, &mut text, &finger(TouchPhase::Started, 10.0, 10.0));
        ui.touch(&top, &mut text, &finger(TouchPhase::Moved, 10.0, 30.0));
        // The box moved under the resting finger (no move of it), then the
        // system took the contact away.
        ui.touch(&lower, &mut text, &finger(TouchPhase::Cancelled, 10.0, 30.0));
        assert_eq!(taken(&log), ["Start 0", "Move 0", "Cancel 30"]);

        // A drag cancelled by its node going reports where it last was.
        let gone = laid_out(
            &crate::element::div().width(400.0).height(100.0).into_element(),
            &ui,
            &mut text,
        );
        ui.touch(&top, &mut text, &finger(TouchPhase::Started, 10.0, 10.0));
        ui.touch(&top, &mut text, &finger(TouchPhase::Moved, 10.0, 30.0));
        ui.rehover(&lower, &mut text);
        ui.rehover(&gone, &mut text);
        ui.touch(&gone, &mut text, &finger(TouchPhase::Ended, 10.0, 30.0));
        assert_eq!(taken(&log), ["Start 0", "Move 0", "Move 30", "Cancel 30"]);
    }

    #[test]
    fn losing_window_focus_cancels_every_pointer_once() {
        let log = Log::default();
        let mut text = TextSystem::new();
        let mut ui = InputState::default();
        let (a, b) = (crate::focus::FocusHandle::new(), crate::focus::FocusHandle::new());
        let frame = laid_out(&column(&log, &[(1, "A", a), (2, "B", b)]), &ui, &mut text);

        ui.mouse_down(&frame, &mut text, 10.0, 10.0);
        ui.pointer_moved(&frame, &mut text, 20.0, 10.0);
        ui.touch(&frame, &mut text, &finger(TouchPhase::Started, 10.0, 50.0));
        ui.touch(&frame, &mut text, &finger(TouchPhase::Moved, 60.0, 50.0));
        assert!(!ui.state().active.is_empty());
        let out = ui.blur(&frame);
        assert!(out.redraw);
        assert!(ui.state().active.is_empty(), "nothing shows pressed");
        // What comes after the loss of capture does nothing.
        ui.pointer_moved(&frame, &mut text, 30.0, 10.0);
        ui.mouse_up(&frame, 30.0, 10.0);
        ui.touch(&frame, &mut text, &finger(TouchPhase::Moved, 70.0, 50.0));
        ui.touch(&frame, &mut text, &finger(TouchPhase::Ended, 70.0, 50.0));
        assert!(!ui.blur(&frame).redraw, "a second loss has nothing to cancel");
        assert_eq!(
            taken(&log),
            [
                "A mouse down",
                "A Start",
                "A Move",
                "B touch Started",
                "B touch Moved",
                "B Start",
                "B Move",
                "A Cancel",
                "B Cancel",
                "B touch Cancelled"
            ]
        );
    }

    /// A box at 0..100 by 0..40 taking drags and touches, unavailable or not.
    fn held_box(log: &Log, unavailable: bool) -> crate::element::Element {
        let (drag, touch) = (log.clone(), log.clone());
        crate::element::div()
            .width(400.0)
            .height(100.0)
            .child(
                crate::element::div()
                    .unavailable(unavailable)
                    .on_drag(move |e| drag.borrow_mut().push(format!("drag {:?}", e.phase)))
                    .on_touch(move |e| touch.borrow_mut().push(format!("touch {:?}", e.phase)))
                    .width(100.0)
                    .height(40.0),
            )
            .into_element()
    }

    #[test]
    fn a_gesture_whose_node_is_made_unavailable_mid_gesture_is_cancelled_once() {
        let log = Log::default();
        let mut text = TextSystem::new();
        let mut ui = InputState::default();
        let available = laid_out(&held_box(&log, false), &ui, &mut text);
        let unavailable = laid_out(&held_box(&log, true), &ui, &mut text);

        ui.mouse_down(&available, &mut text, 10.0, 10.0);
        ui.pointer_moved(&available, &mut text, 20.0, 10.0);
        ui.pointer_moved(&unavailable, &mut text, 30.0, 10.0);
        ui.pointer_moved(&unavailable, &mut text, 40.0, 10.0);
        ui.mouse_up(&unavailable, 40.0, 10.0);
        assert_eq!(taken(&log), ["drag Start", "drag Move", "drag Cancel"], "by the mouse");

        ui.touch(&available, &mut text, &finger(TouchPhase::Started, 10.0, 10.0));
        ui.touch(&available, &mut text, &finger(TouchPhase::Moved, 60.0, 10.0));
        ui.touch(&unavailable, &mut text, &finger(TouchPhase::Moved, 70.0, 10.0));
        ui.touch(&unavailable, &mut text, &finger(TouchPhase::Moved, 80.0, 10.0));
        ui.touch(&unavailable, &mut text, &finger(TouchPhase::Ended, 80.0, 10.0));
        assert_eq!(
            taken(&log),
            [
                "touch Started",
                "touch Moved",
                "drag Start",
                "drag Move",
                "drag Cancel",
                "touch Cancelled"
            ],
            "by a finger"
        );

        // Settling a pass that made it unavailable cancels it then, not at
        // the next move.
        ui.touch(&available, &mut text, &finger(TouchPhase::Started, 10.0, 10.0));
        ui.cancel_lost(&unavailable);
        ui.touch(&unavailable, &mut text, &finger(TouchPhase::Ended, 10.0, 10.0));
        assert_eq!(taken(&log), ["touch Started", "touch Cancelled"]);
    }

    /// A box at 0..100 by 0..40 with a long press, as "A"; below it at
    /// 40..80 an item picked on release, or, with `modal`, a modal layer
    /// over the window whose item at 0..100 by 0..40 is picked on release.
    fn long_pressed(log: &Log, modal: bool) -> crate::element::Element {
        let item = |who: &'static str| {
            let log = log.clone();
            crate::element::div()
                .on_release(move |_| log.borrow_mut().push(format!("{who} release")))
                .width(100.0)
                .height(40.0)
        };
        let root = crate::element::div()
            .width(400.0)
            .height(100.0)
            .child(logging(crate::element::div(), "A", log).width(100.0).height(40.0));
        if modal {
            root.child(crate::element::deferred(
                crate::element::Positioning::At { x: 0.0, y: 0.0 },
                crate::element::div()
                    .layer(crate::layer::Layer::new().modal(true))
                    .width(400.0)
                    .height(100.0)
                    .child(item("modal item")),
            ))
        } else {
            root.child(item("item"))
        }
        .into_element()
    }

    #[test]
    fn a_long_press_that_ran_nothing_does_not_release_where_it_lifts() {
        let log = Log::default();
        let mut text = TextSystem::new();
        let mut ui = InputState::default();
        let plain = laid_out(&long_pressed(&log, false), &ui, &mut text);
        let modal = laid_out(&long_pressed(&log, true), &ui, &mut text);
        let later = || {
            let t = crate::clock::current_seconds() + crate::gesture::LONG_PRESS.as_secs_f32() + 0.1;
            crate::clock::advance_to(std::time::Duration::from_secs_f32(t));
        };

        // A long press that ran: its lift over an item picks it.
        ui.touch(&plain, &mut text, &finger(TouchPhase::Started, 10.0, 10.0));
        later();
        ui.long_presses(&plain, &mut text);
        ui.touch(&plain, &mut text, &finger(TouchPhase::Ended, 10.0, 60.0));
        assert_eq!(
            taken(&log),
            ["A touch Started", "A long press", "item release", "A touch Ended"]
        );

        // A modal layer opened over it meanwhile: the long press runs
        // nothing below it, so its lift over the modal's item picks nothing.
        let over = hit(&modal, 10.0, 10.0).and_then(|i| modal.behaviour(i));
        assert!(
            over.is_some_and(|b| b.handlers.release.is_some()),
            "the modal's item is under it"
        );
        ui.touch(&plain, &mut text, &finger(TouchPhase::Started, 10.0, 10.0));
        later();
        ui.take_in(&modal);
        ui.long_presses(&modal, &mut text);
        ui.touch(&modal, &mut text, &finger(TouchPhase::Ended, 10.0, 10.0));
        assert_eq!(taken(&log), ["A touch Started", "A touch Ended"]);
    }

    #[test]
    fn keys_move_and_delete_by_graphemes_and_words_as_laid_out() {
        let field = TextField::new("hello wide world e\u{301}");
        let root = text_input(&field).width(300.0).into_element();
        let mut text = TextSystem::new();
        let mut ui = InputState::default();
        field.focus.focus();
        let mut press = |k: NamedKey, word: bool, shift: bool| {
            ui.sync_focus(&crate::layout::LayoutTree::default());
            let frame = layout(
                &root,
                400.0,
                100.0,
                ui.state(),
                &mut crate::motion::Motion::default(),
                &mut text,
            );
            ui.key(&frame, &mut text, &named(k, word, shift));
            field.edit.get()
        };
        // Backspace takes the accent alone, as browsers do.
        assert_eq!(press(NamedKey::Backspace, false, false).text(), "hello wide world e");
        assert_eq!(press(NamedKey::ArrowLeft, true, false).caret, 17);
        assert_eq!(press(NamedKey::ArrowLeft, true, false).caret, 11);
        let e = press(NamedKey::ArrowLeft, true, true);
        assert_eq!(e.selected_text(), "wide ");
        assert_eq!(
            press(NamedKey::ArrowRight, false, false).caret,
            11,
            "an arrow collapses a selection"
        );
        assert_eq!(press(NamedKey::Backspace, true, false).text(), "hello world e");
        assert_eq!(press(NamedKey::Home, false, false).caret, 0);
        assert_eq!(press(NamedKey::End, false, false).caret, "hello world e".len());
    }

    #[test]
    fn a_password_shows_bullets_everywhere_and_cannot_be_cut() {
        let field = TextField::new("");
        let root = text_input(&field)
            .input_type(crate::InputType::Password)
            .width(200.0)
            .into_element();
        let mut text = TextSystem::new();
        let mut ui = InputState::default();
        field.focus.focus();
        for c in ["s", "3", "c"] {
            ui.sync_focus(&crate::layout::LayoutTree::default());
            let frame = layout(
                &root,
                400.0,
                100.0,
                ui.state(),
                &mut crate::motion::Motion::default(),
                &mut text,
            );
            ui.key(&frame, &mut text, &key(c, false));
        }
        ui.sync_focus(&crate::layout::LayoutTree::default());
        let frame = layout(
            &root,
            400.0,
            100.0,
            ui.state(),
            &mut crate::motion::Motion::default(),
            &mut text,
        );
        ui.key(&frame, &mut text, &key("a", true));
        ui.key(&frame, &mut text, &key("x", true));
        assert_eq!(field.text(), "s3c", "a cut takes nothing out of a password");
        let frame = layout(
            &root,
            400.0,
            100.0,
            ui.state(),
            &mut crate::motion::Motion::default(),
            &mut text,
        );
        let dump = crate::inspect::dump(&frame.snapshot());
        assert!(dump.contains("•••") && !dump.contains("s3c"), "{dump}");
    }

    #[test]
    fn an_input_method_composes_at_the_caret_and_types_only_what_it_commits() {
        let (field, other) = (TextField::new("xin chào "), TextField::new(""));
        let root = crate::element::div()
            .child(text_input(&field).width(200.0))
            .child(text_input(&other).width(200.0))
            .into_element();
        let mut text = TextSystem::new();
        let mut ui = InputState::default();
        let frame = |ui: &mut InputState, text: &mut TextSystem| {
            ui.sync_focus(&crate::layout::LayoutTree::default());
            layout(
                &root,
                400.0,
                100.0,
                ui.state(),
                &mut crate::motion::Motion::default(),
                text,
            )
        };
        let preedit = |s: &str| {
            ImeEvent::Preedit(crate::edit::Preedit {
                text: s.to_owned(),
                cursor: Some((s.len(), s.len())),
            })
        };
        field.focus.focus();
        let f = frame(&mut ui, &mut text);
        ui.ime(&f, &preedit("viet"));
        let f = frame(&mut ui, &mut text);
        ui.ime(&f, &preedit("việt"));
        assert_eq!(field.text(), "xin chào ", "a composition is not yet the value");
        let f = frame(&mut ui, &mut text);
        let dump = crate::inspect::dump(&f.snapshot());
        assert!(dump.contains("xin chào việt"), "{dump}");
        let target = ui.ime_target(&f, &mut text).expect("a target");
        assert_eq!(target.field, field.focus.id());
        // The area holds the composition and about three characters either
        // side, inside the input (Parley's `PlainEditor::ime_cursor_area`).
        let i = focused_node(&f, field.focus.id()).expect("the input");
        let (_, t, input, ..) = InputState::input_geometry(&f, i).expect("an input");
        let before = text.measure("xin chào ", &t, None).0;
        let whole = text.measure("xin chào việt", &t, None).0;
        let inflate = 3.0 * 0.6 * t.size;
        assert!((target.area.x - (input.x + before - inflate)).abs() < 1.0, "{target:?}");
        assert!(
            (target.area.right() - (input.x + whole + inflate).min(input.right())).abs() < 1.0,
            "{target:?}"
        );
        ui.ime(&f, &ImeEvent::Commit("việt".to_owned()));
        assert_eq!(field.text(), "xin chào việt");

        let f = frame(&mut ui, &mut text);
        ui.ime(&f, &preedit("nam"));
        other.focus.focus();
        let f = frame(&mut ui, &mut text);
        assert_eq!(
            ui.ime_target(&f, &mut text).map(|t| t.field),
            Some(other.focus.id()),
            "the input method follows focus"
        );
        assert_eq!(
            field.edit.with(|e| e.preedit().cloned()),
            None,
            "focus leaving ends the composition"
        );
        assert_eq!(field.text(), "xin chào việtnam", "typed where it was");
    }

    /// The focus rules settle a frame once (by its epoch and change count):
    /// a trim between two settles, which `lay_out` leaves when its last
    /// pass settles nothing, gives the log the length it had at the last
    /// settle, yet the frame changed, and the rules still apply to it.
    #[test]
    fn a_trim_between_settles_hides_no_change_from_the_focus_rules() {
        use crate::element::{Positioning, deferred, div};
        use crate::focus::{FocusHandle, FocusScope};
        use crate::layer::Layer;

        let (held, first) = (FocusHandle::new(), FocusHandle::new());
        // Many boxes on the page that move every pass (an animation), and a
        // trapped layer: `held` is in it until `moved` takes it to the page.
        let build = |step: u16, moved: bool| {
            let stop = |on: bool| {
                let d = div().width(50.0).height(20.0);
                if on { d.track_focus(held) } else { d }
            };
            let boxes = (0..60).map(|_| div().width(10.0 + f32::from(step % 7)).height(4.0));
            let region = div()
                .layer(Layer::new().focus_scope(FocusScope::new().trapped(true)))
                .child(div().track_focus(first).width(50.0).height(20.0))
                .child(stop(!moved));
            div()
                .child(div().children(boxes).child(stop(moved)))
                .child(deferred(Positioning::At { x: 200.0, y: 100.0 }, region))
                .into_element()
        };
        let mut tree = crate::layout::LayoutTree::new();
        let mut text = TextSystem::new();
        let mut motion = crate::motion::Motion::default();
        let mut ui = InputState::default();
        let mut step = 0;
        let mut pass = |tree: &mut crate::layout::LayoutTree, ui: &InputState, moved: bool| {
            step += 1;
            let f = tree.layout(&build(step, moved), 400.0, 300.0, ui.state(), &mut motion, &mut text);
            // The change count and the length of the log a trim leaves (the
            // count less what trims dropped).
            let end = f.slot_changes.end();
            (f.epoch(), end, end.saturating_sub(f.slot_changes.discarded()))
        };
        pass(&mut tree, &ui, false);
        held.focus();
        ui.settle(&tree, &mut TextSystem::new());
        assert_eq!(focus::focused(), Some(held.id()), "held inside the trapped layer");
        // Settle after each pass until one trims: the last settle saw the
        // log as a trim leaves it.
        let mut last = pass(&mut tree, &ui, false);
        ui.settle(&tree, &mut TextSystem::new());
        loop {
            let now = pass(&mut tree, &ui, false);
            ui.settle(&tree, &mut TextSystem::new());
            assert_eq!(now.0, last.0, "the boxes move in place");
            // A trim dropped entries: the count less the log length grew.
            let trimmed = now.1.saturating_sub(now.2) > last.1.saturating_sub(last.2);
            last = now;
            if trimmed {
                break;
            }
        }
        // Two passes, no settle between: the second moves `held` out of the
        // layer, in place, and trims the log back to the same length.
        pass(&mut tree, &ui, false);
        let now = pass(&mut tree, &ui, true);
        assert_eq!((now.0, now.2), (last.0, last.2), "epoch and log length repeat");
        assert!(now.1 > last.1, "the change count does not");
        ui.settle(&tree, &mut TextSystem::new());
        assert_eq!(
            focus::focused(),
            Some(first.id()),
            "focus outside the trapped layer is pulled back in"
        );
    }

    #[test]
    fn an_input_methods_area_under_a_turned_box_is_where_its_caret_is_drawn() {
        // A field in a box turned a quarter about its centre: the area an
        // input method is told is where the caret shows on screen, mapped
        // as everything is: hit testing its centre finds the caret.
        let field = TextField::new("hello");
        let root = crate::element::div()
            .width(400.0)
            .height(100.0)
            .child(
                crate::element::div()
                    .width(200.0)
                    .height(40.0)
                    .rotate(90.0)
                    .child(text_input(&field).width(120.0)),
            )
            .into_element();
        let mut text = TextSystem::new();
        let mut ui = InputState::default();
        field.focus.focus();
        ui.sync_focus(&crate::layout::LayoutTree::default());
        let f = layout(
            &root,
            400.0,
            100.0,
            ui.state(),
            &mut crate::motion::Motion::default(),
            &mut text,
        );
        ui.take_in(&f);
        let i = focused_node(&f, field.focus.id()).expect("the input");
        let target = ui.ime_target(&f, &mut text).expect("a target");
        let (content, t, area, caret, _, multiline) = InputState::input_geometry(&f, i).expect("an input");
        let it = input_text(&mut text, &content, &t, area, multiline, true, (0.0, 0.0));
        let c = text.caret(&content, &it.t, it.width, caret);
        let (cx, cy) = (it.origin.0 + c.x, it.origin.1 + c.y + c.height / 2.0);
        let mid = (
            target.area.x + target.area.width / 2.0,
            target.area.y + target.area.height / 2.0,
        );
        let (hx, hy) = ui.shown(&f).to_node(i, mid);
        assert!(
            (hy - cy).abs() < 1.5 && hx >= area.x - 1.0 && hx <= cx + 1.0,
            "the area {target:?} maps back to ({hx}, {hy}), the caret at ({cx}, {cy})"
        );
        assert!(target.area.height > target.area.width, "turned: {target:?}");
    }

    /// A node that logs `who` for every key it is asked and takes it.
    fn takes_keys(d: crate::element::Div, who: &'static str, log: &Log) -> crate::element::Div {
        let log = log.clone();
        d.on_key_down(move |_| {
            log.borrow_mut().push(who.to_owned());
            true
        })
    }

    /// A page whose root takes every key (an app shortcut), with a
    /// non-modal popover holding `field` (taking no key), a toaster (a non-modal layer,
    /// a branch, holding no focus) above it, and a modal dialog when asked.
    fn shortcut_page(log: &Log, field: crate::focus::FocusHandle, modal: bool) -> crate::element::Element {
        let layer = |x: f32, spec: crate::layer::Layer, d: crate::element::Div| {
            crate::element::deferred(
                crate::element::Positioning::At { x, y: 0.0 },
                d.layer(spec).width(50.0).height(50.0),
            )
        };
        let page = takes_keys(crate::element::div(), "app", log)
            .width(400.0)
            .height(100.0)
            .child(layer(
                0.0,
                crate::layer::Layer::new(),
                crate::element::div().child(crate::element::div().track_focus(field).width(10.0).height(10.0)),
            ));
        let page = if modal {
            page.child(layer(
                100.0,
                crate::layer::Layer::new().modal(true),
                takes_keys(crate::element::div(), "dialog", log),
            ))
        } else {
            page
        };
        page.child(layer(
            300.0,
            crate::layer::Layer::new()
                .branch()
                .dismiss(crate::layer::DismissPolicy::NONE),
            takes_keys(crate::element::div(), "toaster", log),
        ))
        .into_element()
    }

    /// Issue 113 (failure class 7, a rule inside a layer): a key no focused
    /// node takes goes where a browser sends it, the document, which here
    /// is the floor (the page's root, or the top modal layer's): a layer
    /// that is not modal and holds no focus (a toaster, as reka's toast
    /// viewport takes only its hotkey, on the document) never takes it.
    #[test]
    fn a_key_no_focused_node_takes_skips_a_layer_holding_no_focus() {
        let log = Log::default();
        let mut text = TextSystem::new();
        let mut ui = InputState::default();
        let field = crate::focus::FocusHandle::new();
        let frame = laid_out(&shortcut_page(&log, field, false), &ui, &mut text);
        assert_eq!(frame.layers.len(), 2, "the popover and the toaster");

        // Nothing focused: the app's shortcut, not the toaster.
        focus::set_focus(None, false);
        ui.sync_focus(&crate::layout::LayoutTree::default());
        let out = ui.key(&frame, &mut text, &key("k", true));
        assert_eq!(taken(&log), ["app"], "{out:?}");

        // Focus in the popover, whose chain does not take it: on to the
        // document (the floor), as a key from a portal bubbles to it, and
        // still not to the toaster.
        field.focus();
        ui.sync_focus(&crate::layout::LayoutTree::default());
        assert!(focus::focused().is_some_and(|id| focused_node(&frame, id).is_some()));
        ui.key(&frame, &mut text, &key("k", true));
        assert_eq!(taken(&log), ["app"], "past the popover's chain to the floor");
        focus::set_focus(None, false);
    }

    /// The same page under a modal dialog: a key with nothing focused goes
    /// to the dialog's root (the floor), never to the page below it, nor to
    /// the toaster above it.
    #[test]
    fn a_key_no_focused_node_takes_goes_to_the_top_modal_layer() {
        let log = Log::default();
        let mut text = TextSystem::new();
        let mut ui = InputState::default();
        let field = crate::focus::FocusHandle::new();
        let frame = laid_out(&shortcut_page(&log, field, true), &ui, &mut text);
        assert_eq!(frame.layers.len(), 3, "the popover, the dialog and the toaster");
        focus::set_focus(None, false);
        ui.sync_focus(&crate::layout::LayoutTree::default());
        ui.key(&frame, &mut text, &key("k", true));
        assert_eq!(taken(&log), ["dialog"]);
    }
}
