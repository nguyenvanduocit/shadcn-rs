//! The element tree a component returns each frame.
//!
//! Every node kind shares [`Common`]: its style and bound properties, the
//! [`Interaction`] its bindings read, its event handlers and its focus
//! handle. What
//! differs is what it holds: children ([`Div`]), a paragraph ([`Text`],
//! whose [`Span`]s style parts of it inline), an
//! [`Icon`], or an editable [`TextField`] ([`TextInput`]). [`Deferred`]
//! lifts a subtree onto a layer above the rest (popovers, dialogs, menus).

use std::ops::Range;
use std::rc::Rc;

use crate::color::Color;
use crate::edit::{TextEdit, TextField, TextRange};
use crate::engine::Site;
use crate::events::{ClickEvent, DragEvent, KeyEvent};
use crate::figure::Figure;
use crate::focus::FocusHandle;
use crate::icon::Icon;
use crate::image::ImageSource;
use crate::interact::Interaction;
use crate::scroll::ScrollHandle;
use crate::style::Style;
use crate::styled::Styled;

/// Stable identity for a node inside a dynamic sibling list.
pub type ElementKey = u64;

/// A key from any string, for lists keyed by name.
#[must_use]
pub fn key_of(s: &str) -> ElementKey {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    s.hash(&mut h);
    h.finish()
}

/// A handler for an event of type `E`.
pub type Handler<E> = Rc<dyn Fn(&E)>;

/// A key handler: returns whether it handled the key; unhandled keys go to the parent.
pub type KeyHandler = Rc<dyn Fn(&KeyEvent) -> bool>;

/// A wheel handler: returns whether it consumed the wheel.
pub type WheelHandler = Rc<dyn Fn(&crate::events::WheelEvent) -> bool>;

/// Whether a press with these modifiers focuses a node.
pub type PressFocus = Rc<dyn Fn(&crate::events::Modifiers) -> bool>;

/// Which focus a press on a node hands to another node's, when it is
/// pressed itself rather than on a node inside it that takes focus.
pub type PressFocuses = Rc<dyn Fn() -> Option<crate::focus::FocusHandle>>;

/// The part of a node's box an input method's candidates go by, given the
/// box; `None`: it has no answer (it panicked, its owner is gone or
/// leaving, or a fork refused it).
type ImeArea = Rc<dyn Fn(&crate::Bounds) -> Option<crate::Bounds>>;

/// The axis a finger drags a node along; `None`: it has no answer, as
/// [`ImeArea`] has none.
type DragAlong = Rc<dyn Fn(&()) -> Option<crate::style::Axis>>;

/// What a node does when the pointer or keyboard acts on it.
#[derive(Clone, Default)]
pub struct Handlers {
    pub(crate) click: Option<Handler<ClickEvent>>,
    pub(crate) label_for: Option<crate::NodeRef>,
    pub(crate) mouse_down: Option<Handler<ClickEvent>>,
    pub(crate) drag: Option<Handler<DragEvent>>,
    pub(crate) key_down: Option<KeyHandler>,
    pub(crate) key_up: Option<KeyHandler>,
    /// Told each key nothing on the focused node's way up took, wherever
    /// focus is ([`Div::on_window_key`]).
    pub(crate) window_key: Option<KeyHandler>,
    pub(crate) secondary_click: Option<Handler<ClickEvent>>,
    /// Files the platform dropped on it ([`Div::on_drop_files`]).
    pub(crate) drop_files: Option<Handler<crate::events::FileDrop>>,
    pub(crate) hover: Option<Rc<dyn Fn(crate::events::HoverEvent)>>,
    /// Told each move of the pointer over the node, where it is.
    pub(crate) pointer: Option<Handler<crate::events::PointerEvent>>,
    /// Takes the wheel over it before any scroll container above it;
    /// returns whether it consumed it.
    pub(crate) wheel: Option<WheelHandler>,
    /// Whether a primary press with these modifiers focuses the node
    /// (none: every press does); asked of the node a press would focus.
    pub(crate) press_focus: Option<PressFocus>,
    /// The focus a press on the node itself hands on ([`Div::press_focuses`]).
    pub(crate) press_focuses: Option<PressFocuses>,
    /// A touch or pen held on it ([`crate::gesture`]).
    pub(crate) long_press: Option<Handler<ClickEvent>>,
    /// How long a touch or pen is held before `long_press` runs (none:
    /// [`crate::gesture::LONG_PRESS`]).
    pub(crate) long_press_after: Option<std::time::Duration>,
    /// A press that went down outside it released over it.
    pub(crate) release: Option<Handler<ClickEvent>>,
    /// The raw contact of a touch or pen that went down on it.
    pub(crate) touch: Option<Handler<crate::events::TouchEvent>>,
    /// What an input method does while focus is on it (or inside it) and
    /// it is not a text input.
    pub(crate) ime: Option<Handler<crate::events::ImeEvent>>,
    /// Where in its box an input method's candidates go, given the box
    /// ([`Div::ime_area`]); none, or no answer: the whole box.
    pub(crate) ime_area: Option<ImeArea>,
    /// The floating layer whose region it is ([`crate::layer`]).
    pub(crate) layer: Option<Rc<crate::layer::Layer>>,
    /// Told the node's box in window pixels after each layout.
    pub(crate) measured: Option<Handler<crate::Placed>>,
    /// The nodes captured with it ([`Div::capture_group`]).
    pub(crate) capture_group: Option<crate::events::CaptureGroup>,
    /// Each pointer pressing it drags and touches it, not only the first
    /// ([`Div::multi_pointer`]).
    pub(crate) multi_pointer: bool,
    /// A finger drags it only once held into a long press; its quicker
    /// pans scroll ([`Div::drag_after_long_press`]).
    pub(crate) drag_after_long_press: bool,
    /// The axis a finger drags it along ([`Div::drag_along`]); none, or no
    /// answer: whichever way it goes.
    pub(crate) drag_along: Option<DragAlong>,
    /// Its drag starts only from a finger at this edge ([`Div::edge_drag`]).
    pub(crate) edge_drag: Option<Side>,
    /// The side toward which a finger's pan past the end of what scrolls
    /// inside drags it ([`Div::takes_pan_past`]).
    pub(crate) pan_past: Option<Side>,
    /// The component instance whose render made it: its handlers run
    /// there, and a node another instance makes at its path is another
    /// node (a drag, a press, a click it held does not pass to it).
    pub(crate) owner: Option<crate::reactive::OwnerId>,
    /// The component instance whose output it is the root of (its scope):
    /// each node is made by the nearest such above it (itself included).
    pub(crate) instance: Option<crate::reactive::OwnerId>,
}

/// Handlers a node is given add up, as the DOM's `addEventListener`:
/// each one registered runs, in the order registered. A primitive that
/// adds its own to a node a caller made (a tooltip's trigger around a
/// button) keeps the caller's.
fn then<E: ?Sized + 'static>(before: Option<Handler<E>>, f: Handler<E>) -> Handler<E> {
    match before {
        Some(b) => Rc::new(move |e: &E| {
            b(e);
            f(e);
        }),
        None => f,
    }
}

/// A handler that returns whether it consumed its event.
type Consumes<E> = Rc<dyn Fn(&E) -> bool>;

/// Handlers that consume or pass add up as [`then`] does, stopping at
/// the first that consumes: a later one is asked only what the earlier
/// ones passed.
fn or_consumed<E: ?Sized + 'static>(before: Option<Consumes<E>>, f: Consumes<E>) -> Consumes<E> {
    match before {
        Some(b) => Rc::new(move |e: &E| b(e) || f(e)),
        None => f,
    }
}

/// `f`, run inside `owner` (the component instance whose render made it,
/// [`crate::component::handler_owner`]): a timer or effect it makes is
/// owned there, and goes with the instance. The engine cancels what a node
/// captured before its instance is disposed; a call that still comes after
/// (a stray one) runs nothing.
fn in_owner<E: ?Sized + 'static, R: Default + Clone + 'static>(
    site: crate::engine::Site,
    owner: Option<crate::reactive::OwnerId>,
    f: impl Fn(&E) -> R + 'static,
    fork: InFork<R>,
) -> Rc<dyn Fn(&E) -> R> {
    // A caller's handler: reached only through the one gate, so a fork
    // (a check, or input replayed in one) never runs it (ADR-0028, rule 5)
    // and takes the answer its site states ([`InFork`]). A stray call after
    // the owner ended is live, and answers as no handler would.
    // Inside a dispatch, one that panics answers as no handler would, and
    // its panic goes on once the dispatch is done (the gate catches it).
    // Its owner gone or leaving, the gate answers as no handler would
    // (ADR-0036).
    // The one closure made per caller's closure, whose body is one call into
    // the gate compiled per event and answer type, `f` behind `&dyn`
    // (GUI-MONO 1d, D264 form D; GPUI's `listener`/`invoke_listener`,
    // zed gpui app/context.rs:240-251, 931-938). Its one allocation, as
    // before.
    let gate = Gate {
        kept: crate::engine::Kept::owned(site, owner),
        owner,
        fork,
    };
    Rc::new(move |e: &E| gate.call(&f, e))
}

/// What a handler is asked through ([`in_owner`]): its kind and owner, kept
/// for the gate, and what it answers in a fork.
struct Gate<R> {
    kept: crate::engine::Kept,
    owner: Option<crate::reactive::OwnerId>,
    fork: InFork<R>,
}

impl<R: Default + Clone + 'static> Gate<R> {
    /// Call `f` with `e` through the gate, in the handler's owner; compiled
    /// once per event and answer type, whatever `f`.
    #[inline(never)]
    fn call<E: ?Sized>(&self, f: &dyn Fn(&E) -> R, e: &E) -> R {
        let owner = self.owner;
        let ran = self.kept.call(|| match owner {
            Some(owner) => crate::reactive::run_owned(Some(owner), || f(e)),
            None => f(e),
        });
        match ran {
            Some(r) => r,
            None if crate::engine::forking() => self.fork.answer(),
            None => R::default(),
        }
    }
}

/// What a handler answers when a fork dispatches to it, stated at each
/// site (Opus nit 2, F1 review 7): never a blanket default, which for a
/// consumed flag would send the fork down the engine's default action
/// while live took the handler's.
#[derive(Clone)]
pub(crate) enum InFork<R> {
    /// The answer under which the engine takes the same path as live,
    /// whatever the handler would have done: a handler with no answer
    /// (`()`), whose effects are the outside world's.
    Same(R),
    /// No answer keeps the fork on live's path (what the engine does next
    /// is the caller's to say: consumed, which node to focus), so a fork
    /// that dispatches here is doomed and dropped (ADR-0028): its result
    /// is thrown away, never taken with a default answer. It runs on to
    /// its end with `inert`, the answer under which the engine does
    /// nothing more (nothing unwinds through the sites that catch a
    /// panic); `site` names where, for whoever asks why it was dropped.
    Refuse { site: &'static str, inert: R },
}

impl<R: Clone> InFork<R> {
    fn answer(&self) -> R {
        match self {
            Self::Same(r) => r.clone(),
            Self::Refuse { site, inert } => {
                crate::engine::drop_fork(site);
                inert.clone()
            }
        }
    }
}

/// Whether a focusable node is a Tab stop while it does not hold focus
/// ([`Div::tab_stop`]): fixed, or a closure read when Tab looks.
#[derive(Clone, Default)]
pub(crate) enum TabStop {
    #[default]
    Always,
    /// `tabindex="-1"`.
    Never,
    Bound(Rc<dyn Fn() -> bool>),
}

impl TabStop {
    /// Whether it is a stop now; a closure runs untracked. One that panics
    /// in a turn (user code, ADR-0015, the turn rule) is to the arbiter and
    /// answers as no closure would, the default: a stop (outside a turn,
    /// its panic goes on).
    pub(crate) fn get(&self) -> bool {
        match self {
            Self::Always => true,
            Self::Never => false,
            Self::Bound(f) => match crate::engine::attempt(|| crate::untracked(|| f())) {
                Ok(on) => on,
                Err(failed) => {
                    crate::component::contain_binding(failed);
                    true
                }
            },
        }
    }
}

/// What every node kind has.
#[derive(Clone, Default)]
pub struct Common {
    /// The write that published this declaration's child range.
    pub(crate) range_cause: crate::profile::Cause,
    pub(crate) width_ignores_content: bool,
    pub(crate) text_ref: Option<crate::TextRef>,
    pub(crate) text_ref_site: Option<&'static std::panic::Location<'static>>,
    pub(crate) marks: Option<Rc<MarkSource>>,
    /// The area its text is selected in ([`Div::selection_area`]).
    pub(crate) selection_area: Option<crate::SelectionArea>,
    /// The group its text is selected with ([`Div::selection_group`]).
    pub(crate) selection_group: Option<crate::SelectionGroup>,
    /// Its texts are the lines of one ([`Div::selection_lines`]).
    pub(crate) selection_lines: bool,
    /// Its children are the cells of one row ([`Div::selection_cells`]).
    pub(crate) selection_cells: bool,
    /// An acting span, placed by its paragraph.
    pub(crate) span: Option<Rc<SpanNode>>,
    /// Layout's in-flow projection of a deferred declaration.
    pub(crate) docked: bool,
    /// The row declared at this wrapper, used after component and control ranges have resolved.
    pub(crate) virtual_row: Option<crate::access::RowSource>,
    pub(crate) key: Option<ElementKey>,
    /// The key of the component whose output's root it is, when that
    /// component is keyed: its path segment is the component's
    /// ([`crate::geometry::PathSeg::Component`]).
    pub(crate) component_key: Option<ElementKey>,
    /// Its static place among its parent's elements, when it is unkeyed
    /// beside a range: its path segment is that place
    /// ([`crate::geometry::PathSeg::Index`]), the one it had before any
    /// range, whatever the ranges before it hold (ADR-0026, K4e).
    pub(crate) place: Option<u32>,
    /// A name the debug tools show for this node.
    pub(crate) name: Option<&'static str>,
    pub(crate) style: Style,
    /// Its bound properties (ADR-0013's bindings by phase): replayed over
    /// `style` where the node resolves, under a tracker of the node's own,
    /// so a signal they read resolves the node again without rendering the
    /// instance that built it.
    pub(crate) bindings: crate::value::Bindings,
    /// Where hit testing and focus write what they do to the node, for
    /// its bindings (and its children's) to read.
    pub(crate) interaction: Option<Interaction>,
    pub(crate) handlers: Handlers,
    pub(crate) layer_read: Option<Rc<crate::layer::BoundLayer>>,
    pub(crate) focus: Option<FocusHandle>,
    /// Focusable by its place in the tree, as a `<button>` is.
    pub(crate) focusable: bool,
    /// Whether it is a Tab stop while it does not hold focus
    /// ([`Div::tab_stop`]).
    pub(crate) tab_stop: TabStop,
    /// Clicks pass through this node to whatever is below it.
    pub(crate) pass_through: bool,
    /// Starts a keyboard scope entered by a pointer press.
    pub(crate) pointer_focus_scope: bool,
    /// What it states beyond its style, as given fixed: what a screen
    /// reader is told and the flags its subtree inherits. Private: a fixed
    /// value read alone misses what a binding writes over it, so only the
    /// node's resolve reads these ([`Self::attrs_to_resolve`]), and code
    /// that decides by one asks in a way that follows a binding
    /// ([`Self::role_given`]).
    attrs: Attrs,
    /// Those of [`Self::attrs`] given bound, each written over the fixed
    /// ones where the node resolves ([`crate::layout`]'s attribute
    /// binding): a signal one reads changing runs that one again, on this
    /// node alone, and renders nothing.
    bound_attrs: Vec<AttrOp>,
    /// Holds this scroll container's offset.
    pub(crate) scroll: Option<ScrollHandle>,
    /// What the render built the container's children from, handed to its
    /// handle's hook after layout ([`Div::track_scroll_built`]).
    pub(crate) scroll_built: Option<Rc<dyn std::any::Any>>,
    /// The lists it joins when laid out ([`crate::Members`]).
    pub(crate) joins: Vec<crate::members::Join>,
    /// The owner whose rows it shows while they leave (a leaving copy's,
    /// K4d): its bindings ask the gate for this owner as they would run
    /// ([`crate::engine::Site::Binding`], ADR-0036).
    pub(crate) held_by: Option<crate::reactive::OwnerId>,
    /// A leaving row's spliced output root (D058). Descendants still
    /// carry `held_by` for bindings, independent of this placement mark.
    pub(crate) exit_root: Option<crate::reactive::OwnerId>,
    /// The leaving row whose own element it is (D486): it plays its exit
    /// as that row leaves, and its exit holds the row. A node a nested
    /// control node's branch made inside the row has none from it.
    pub(crate) exit_of: Option<crate::reactive::OwnerId>,
    /// Its slot in a typed parent (ADR-0027): an item parameter its
    /// parent's `Lay` writes, which no style setter or restyle reaches.
    pub(crate) slot: Option<crate::layout::engine::Item>,
    /// The typed container it is (`row`, `column`, `stack`: ADR-0027),
    /// laid out by `layout::engine::typed` and no other algorithm.
    pub(crate) typed: Option<crate::layout::engine::Typed>,
}

/// What a node states beyond its style: what a screen reader is told
/// (its [`Semantics`]) and the flags its subtree inherits. Each setter of
/// one takes a value or a closure ([`crate::value::IntoValue`]), as a
/// style setter does: a value is written here as the node is described; a
/// closure (or a signal, or any source) is kept on the node as an
/// [`AttrOp`] and written over these where the node resolves, in the
/// accessibility binding phase of ADR-0026.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Attrs {
    /// What a screen reader is told this node is.
    pub(crate) semantics: Semantics,
    /// [`Div::disabled`].
    pub(crate) disabled: bool,
    /// It and its subtree take no input, no focus and no screen reader.
    pub(crate) inert: bool,
    /// It and its subtree are dormant ([`Div::dormant`]).
    dormant: bool,
    /// The component's independent dormancy condition.
    dormant_when: bool,
    /// Clicks pass through it and its subtree ([`Div::pass_through_all`]).
    pub(crate) pass_through_all: bool,
    /// A press on it moves the window ([`Div::window_drag`]).
    pub(crate) window_drag: bool,
    /// A secondary click passes it by to the nearest node around it that
    /// takes one ([`Div::passes_secondary`]).
    pub(crate) passes_secondary: bool,
    /// It takes a secondary click before the nodes in it do
    /// ([`Div::takes_secondary_first`]).
    pub(crate) secondary_first: bool,
    /// Tab visits its children last first ([`Div::tab_children_reversed`]).
    pub(crate) tab_reversed: bool,
    /// Its text joins no selection ([`Div::selectable`]).
    pub(crate) unselectable: bool,
    /// [`Div::aria_pos_in_set`]'s position and size as each was given:
    /// the set is told once both are.
    set_parts: (Option<usize>, Option<usize>),
    /// Which bound membership supplies disabled and unavailable (one-based).
    member_flags: [u8; 2],
}

impl Attrs {
    pub(crate) fn dormant(&self) -> bool {
        self.dormant || self.dormant_when
    }

    /// Authored semantics after attribute bindings. Layout projects a virtual
    /// row's slot onto the resolved item-role node.
    pub(crate) fn told(&self) -> Semantics {
        self.semantics.clone()
    }

    fn row_place(&mut self, (rank, group): VirtualRowPlace) {
        self.semantics.row_index = rank.and_then(|p| p.checked_sub(1));
        self.semantics.row_group = group;
    }

    fn listbox_state(&mut self, (count, active): (usize, Option<crate::access::NodeRef>)) {
        self.semantics.row_count = Some(count);
        self.semantics.relations.active_descendant = active;
    }
}

/// One attribute given bound: which setter (the last setter of an
/// attribute owns it, fixed or bound), and its closure with the write of
/// what it gives, shared by every mount of the node (what it gave is each
/// mount's own: `crate::layout`'s attribute binding).
#[derive(Clone)]
pub(crate) struct AttrOp {
    pub(crate) name: &'static str,
    pub(crate) def: Rc<dyn crate::layout::AttrBound>,
}

impl Common {
    /// Give the attribute `name` (its setter's name) a value, written by
    /// `write`, as its setter given a value does: a closure it was bound to
    /// before is dropped.
    pub(crate) fn fix(&mut self, name: &'static str, write: impl FnOnce(&mut Attrs)) {
        self.unbind(name);
        write(&mut self.attrs);
    }

    /// Bind the attribute `name` to `read`, written by `write`, as its
    /// setter given a closure does: whatever it was given before is
    /// replaced (a fixed value it had stays under it, for as long as the
    /// closure has given nothing).
    pub(crate) fn bind<T: Clone + PartialEq + 'static>(
        &mut self,
        name: &'static str,
        read: Rc<dyn Fn() -> T>,
        write: fn(&mut Attrs, T),
    ) {
        self.unbind(name);
        self.bound_attrs.push(AttrOp {
            name,
            def: crate::layout::attr_def(read, write),
        });
    }

    /// Drop the closure the attribute `name` is bound to, if any.
    fn unbind(&mut self, name: &'static str) {
        match name {
            "disabled" => self.attrs.member_flags[0] = 0,
            "unavailable" => self.attrs.member_flags[1] = 0,
            _ => {}
        }
        if !self.bound_attrs.is_empty() {
            self.bound_attrs.retain(|op| op.name != name);
        }
    }

    /// Its fixed attributes and its bound ones, for the node's resolve to
    /// write the second over the first. The one reader: anything else
    /// that read the fixed ones would miss what a binding gives (a lint
    /// test keeps it so: `access::bound`).
    pub(crate) fn attrs_to_resolve(&self) -> (&Attrs, &[AttrOp]) {
        (&self.attrs, &self.bound_attrs)
    }

    /// The closure the attribute `name` is bound to, if it is bound to one
    /// giving `T`.
    fn bound_read<T: 'static>(&self, name: &str) -> Option<Rc<dyn Fn() -> T>> {
        let op = self.bound_attrs.iter().rev().find(|op| op.name == name)?;
        op.def.read_any().downcast_ref::<Rc<dyn Fn() -> T>>().cloned()
    }
}

/// The name [`Div::role`] binds by.
const ROLE: &str = "role";

/// The targets of a relation ([`Div::labelled_by`] and the like), in order.
pub type Targets = Vec<crate::access::NodeRef>;

/// One target given where a relation's targets are taken.
impl crate::value::Convert<Targets> for crate::access::NodeRef {
    fn convert(self) -> Targets {
        vec![self]
    }
}

/// A `bool` given where a [`Toggled`] is taken: checked or not.
impl crate::value::Convert<Toggled> for bool {
    fn convert(self) -> Toggled {
        self.into()
    }
}

impl crate::value::Convert<Option<Toggled>> for bool {
    fn convert(self) -> Option<Toggled> {
        Some(self.into())
    }
}

impl crate::value::Convert<Option<Toggled>> for Option<bool> {
    fn convert(self) -> Option<Toggled> {
        self.map(Toggled::from)
    }
}

/// Borrowed text for a string-valued attribute.
impl crate::value::Convert<String> for &str {
    fn convert(self) -> String {
        self.to_owned()
    }
}

/// Borrowed text for a string-valued attribute.
impl crate::value::Convert<String> for &String {
    fn convert(self) -> String {
        self.clone()
    }
}

impl<T: AsRef<str> + ?Sized> crate::value::Convert<Option<String>> for &T {
    fn convert(self) -> Option<String> {
        Some(self.as_ref().to_owned())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum RowGroup {
    Member {
        key: ElementKey,
        heading: bool,
    },
    /// A failed read leaves this row bare without ending its neighbours' run.
    Fault,
}

impl RowGroup {
    pub(crate) fn is_heading(self) -> bool {
        matches!(self, Self::Member { heading: true, .. })
    }
}

pub(crate) type VirtualRowPlace = (Option<usize>, Option<RowGroup>);

/// What a node is to assistive technology, as the ARIA attributes say it on
/// the web: its role, its name, and its state. A node that sets no role
/// takes the one its content implies (`crate::access`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct Semantics {
    /// Override the semantic role exposed to assistive technology.
    pub role: Option<Role>,
    /// Supply an accessible name for this node.
    pub label: Option<String>,
    /// Report the current checked or mixed state to assistive technology.
    pub checked: Option<Toggled>,
    /// Report whether this item belongs to the current selection.
    pub selected: Option<bool>,
    /// Report whether this node's controlled content is expanded.
    pub expanded: Option<bool>,
    /// Rows in all, of which only some are built (`aria-rowcount`, `aria-setsize`).
    pub row_count: Option<usize>,
    /// This row's place among them, from 0 (`aria-rowindex`, and
    /// `aria-posinset` unless [`Self::set`] says otherwise).
    pub row_index: Option<usize>,
    pub(crate) row_group: Option<RowGroup>,
    /// Its place in its set, from 1, and the set's size (`aria-posinset`,
    /// `aria-setsize`): an option among the options of a list that holds
    /// headings too.
    pub set: Option<(usize, usize)>,
    /// Which way it runs (`aria-orientation`): a separator, a tab list, a
    /// slider.
    pub orientation: Option<crate::style::Axis>,
    /// The value it holds in a range (`aria-valuenow`, `aria-valuemin`,
    /// `aria-valuemax`, `aria-valuetext`): a spin button, a slider.
    pub range: Option<ValueRange>,
    /// Read as disabled, with what it holds, but still focusable
    /// (`aria-disabled`); its clicks do not run ([`Div::unavailable`]).
    pub unavailable: bool,
    /// Left out of what a screen reader reads, with its subtree.
    pub hidden: bool,
    /// Its name for other nodes' relations.
    pub node: Option<crate::access::NodeRef>,
    /// What it points to (labels, descriptions, what it controls…).
    pub relations: Relations,
    /// What else it states that changes nothing but what is read.
    pub announce: Announce,
    /// The language it and everything under it is in (`lang`): a BCP 47
    /// tag, passed through as written. An absent or blank tag inherits
    /// from the node above it. gui tells each node its effective tag.
    pub lang: Option<String>,
}

impl Semantics {
    gui_api!(
        /// Set [`role`](Self::role).
        role: Option<Role> => [const],
        /// Set [`label`](Self::label).
        label: Option<String> => [],
        /// Set [`checked`](Self::checked).
        checked: Option<Toggled> => [const],
        /// Set [`selected`](Self::selected).
        selected: Option<bool> => [const],
        /// Set [`expanded`](Self::expanded).
        expanded: Option<bool> => [const],
        /// Set [`row_count`](Self::row_count).
        row_count: Option<usize> => [const],
        /// Set [`row_index`](Self::row_index).
        row_index: Option<usize> => [const],
        /// Set [`set`](Self::set).
        set: Option<(usize, usize)> => [const],
        /// Set [`orientation`](Self::orientation).
        orientation: Option<crate::style::Axis> => [const],
        /// Set [`range`](Self::range).
        range: Option<ValueRange> => [],
        /// Set [`unavailable`](Self::unavailable).
        unavailable: bool => [const],
        /// Set [`hidden`](Self::hidden).
        hidden: bool => [const],
        /// Set [`node`](Self::node).
        node: Option<crate::access::NodeRef> => [const],
        /// Set [`relations`](Self::relations).
        relations: Relations => [],
        /// Set [`announce`](Self::announce).
        announce: Announce => [],
        /// Set [`lang`](Self::lang).
        lang: Option<String> => [],
    );
}

/// What a node states to a screen reader beyond its role, name and state,
/// changing nothing else about it: a heading's level, the current item of
/// a set, a role's own name, a live region.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct Announce {
    /// Its level as a heading, from 1 (`aria-level`; `h3` is 3).
    pub level: Option<usize>,
    /// It is the current one of its set (`aria-current`): a pagination's
    /// page, a stepper's step.
    pub current: Option<AriaCurrent>,
    /// What its role is called here (`aria-roledescription`): "carousel",
    /// "slide".
    pub role_description: Option<String>,
    /// What is read after its name (`aria-description`): an option's group,
    /// in a list whose groups are not nodes around their options.
    pub description: Option<String>,
    /// How changes inside it are told (`aria-live`).
    pub live: Option<Live>,
    /// A list or tree whose user may choose several (`aria-multiselectable`).
    pub multiselectable: bool,
    /// The text it holds, for a node that holds text without being a text
    /// input (a pin's slot, a one-time code): an input's `value`.
    pub value: Option<String>,
    /// A control a form needs filled (`aria-required`).
    pub required: bool,
    /// The popup it opens (`aria-haspopup`): a combobox's listbox.
    pub has_popup: Option<HasPopup>,
    /// How typing in it completes (`aria-autocomplete`).
    pub auto_complete: Option<AutoComplete>,
    /// Its value is not one it accepts (`aria-invalid`).
    pub invalid: bool,
    /// Its value is shown and moved through, not changed (`aria-readonly`):
    /// a read-only date segment, a calendar's grid.
    pub read_only: bool,
    /// What it holds is still coming (`aria-busy`): a reply streaming in.
    pub busy: bool,
    /// How the table or grid is sorted by this column header (`aria-sort`);
    /// none is ARIA's `none`.
    pub sort: Option<SortDirection>,
    /// The keys that operate it (`aria-keyshortcuts`), in ARIA's syntax as
    /// written: `"Control+Enter"`, alternatives apart by spaces.
    pub key_shortcuts: Option<String>,
}

impl Announce {
    gui_api!(
        /// Set [`level`](Self::level).
        level: Option<usize> => [const],
        /// Set [`current`](Self::current).
        current: Option<AriaCurrent> => [const],
        /// Set [`role_description`](Self::role_description).
        role_description: Option<String> => [],
        /// Set [`description`](Self::description).
        description: Option<String> => [],
        /// Set [`live`](Self::live).
        live: Option<Live> => [const],
        /// Set [`multiselectable`](Self::multiselectable).
        multiselectable: bool => [const],
        /// Set [`value`](Self::value).
        value: Option<String> => [],
        /// Set [`required`](Self::required).
        required: bool => [const],
        /// Set [`has_popup`](Self::has_popup).
        has_popup: Option<HasPopup> => [const],
        /// Set [`auto_complete`](Self::auto_complete).
        auto_complete: Option<AutoComplete> => [const],
        /// Set [`invalid`](Self::invalid).
        invalid: bool => [const],
        /// Set [`read_only`](Self::read_only).
        read_only: bool => [const],
        /// Set [`busy`](Self::busy).
        busy: bool => [const],
        /// Set [`sort`](Self::sort).
        sort: Option<SortDirection> => [const],
        /// Set [`key_shortcuts`](Self::key_shortcuts).
        key_shortcuts: Option<String> => [],
    );
}

/// A value in a range, as a screen reader is told it: a spin button's or a
/// slider's. A node holding one takes AccessKit's `Increment` and
/// `Decrement`, which reach its key handler as ArrowUp and ArrowDown, as a
/// press of those keys steps it.
#[derive(Clone, Debug, Default)]
#[non_exhaustive]
pub struct ValueRange {
    /// The value; none while it is empty (a time segment showing `--`).
    pub now: Option<f64>,
    /// The ends; an infinite one (a number field with no bound) is no end
    /// and is not told.
    pub min: f64,
    /// Upper bound of the accessible numeric range.
    pub max: f64,
    /// What is read for the value when its number is not what it means
    /// (`aria-valuetext`): "Blank" for an empty segment.
    pub text: Option<String>,
}

impl ValueRange {
    gui_api!(
        /// Set [`now`](Self::now).
        now: Option<f64> => [const],
        /// Set [`min`](Self::min).
        min: f64 => [const],
        /// Set [`max`](Self::max).
        max: f64 => [const],
        /// Set [`text`](Self::text).
        text: Option<String> => [],
    );
}

/// Equal when every number has the same bits, so the relation is an
/// equivalence (NaN equals itself) and the tree's diff stays exact.
impl PartialEq for ValueRange {
    fn eq(&self, other: &Self) -> bool {
        self.now.map(f64::to_bits) == other.now.map(f64::to_bits)
            && self.min.to_bits() == other.min.to_bits()
            && self.max.to_bits() == other.max.to_bits()
            && self.text == other.text
    }
}

impl Eq for ValueRange {}

/// A node's relations to others, by [`crate::access::NodeRef`]: told to a
/// screen reader only towards nodes it is shown, so none points at
/// something that is not there.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct Relations {
    /// References to nodes whose text supplies the accessible name.
    pub labelled_by: Vec<crate::access::NodeRef>,
    /// References to nodes supplying the accessible description.
    pub described_by: Vec<crate::access::NodeRef>,
    /// References to nodes operated by this control.
    pub controls: Vec<crate::access::NodeRef>,
    /// References to nodes treated as accessible children of this owner.
    pub owns: Vec<crate::access::NodeRef>,
    /// Reference to the active item for a container that retains focus.
    pub active_descendant: Option<crate::access::NodeRef>,
}

impl Relations {
    gui_api!(
        /// Set [`labelled_by`](Self::labelled_by).
        labelled_by: Vec<crate::access::NodeRef> => [],
        /// Set [`described_by`](Self::described_by).
        described_by: Vec<crate::access::NodeRef> => [],
        /// Set [`controls`](Self::controls).
        controls: Vec<crate::access::NodeRef> => [],
        /// Set [`owns`](Self::owns).
        owns: Vec<crate::access::NodeRef> => [],
        /// Set [`active_descendant`](Self::active_descendant).
        active_descendant: Option<crate::access::NodeRef> => [const],
    );
}

impl Relations {
    /// Whether all accessibility relationship lists are empty and no active descendant is set.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.labelled_by.is_empty()
            && self.described_by.is_empty()
            && self.controls.is_empty()
            && self.owns.is_empty()
            && self.active_descendant.is_none()
    }
}

pub use accesskit::{AriaCurrent, AutoComplete, HasPopup, Live, Role, SortDirection, Toggled};

/// One node kind plus what all kinds share.
#[derive(Clone)]
pub struct Node<K> {
    pub(crate) common: Common,
    pub(crate) kind: K,
}

/// A box of children.
pub type Div = Node<Vec<Element>>;
/// A paragraph: text wrapped as one, parts of it styled by [`Span`]s.
pub type Text = Node<TextSpec>;
/// A lucide icon, drawn in the content colour provided to it.
pub type IconElement = Node<IconSpec>;
/// An editable text box.
/// A bound mode, multiline setting or placeholder keeps its last successful
/// value if its closure panics. Before its first success it uses the last
/// fixed setting, or the default (editable, single-line text with no placeholder).
pub type TextInput = Node<InputSpec>;

mod text_marks {
    use super::{Color, Element, ElementKey, IntoElement, Range, Rc, SpanActs, SpanNode, TextRange};

    /// Stable identity of an annotation within its text node.
    pub type MarkKey = ElementKey;

    /// The meaning a mark adds to accessible text.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum MarkMeaning {
        /// A spelling problem.
        Spelling,
        /// A grammar problem.
        Grammar,
        /// A suggested change.
        Suggestion,
        /// A match for the current search.
        SearchMatch,
    }

    /// Paint and optional behaviour over a logical text range.
    #[derive(Clone)]
    pub struct TextMark {
        pub(crate) key: MarkKey,
        pub(crate) range: TextRange,
        pub(crate) line: Option<crate::style::TextDecoration>,
        pub(crate) fill: Option<Color>,
        pub(crate) meaning: Option<MarkMeaning>,
        pub(crate) acts: Option<SpanActs>,
    }

    impl TextMark {
        /// Make an annotation over `range` with a stable key.
        #[must_use]
        pub fn new(key: MarkKey, range: TextRange) -> Self {
            Self {
                key,
                range,
                line: None,
                fill: None,
                meaning: None,
                acts: None,
            }
        }

        /// Draw a decoration line over the marked text.
        #[must_use]
        pub fn line(mut self, line: crate::style::TextDecoration) -> Self {
            self.line = Some(line);
            self
        }

        /// Fill the marked fragments behind their glyphs.
        #[must_use]
        pub fn fill(mut self, color: Color) -> Self {
            self.fill = Some(color);
            self
        }

        /// Set the accessible meaning of the marked range.
        #[must_use]
        pub fn meaning(mut self, meaning: MarkMeaning) -> Self {
            self.meaning = Some(meaning);
            self
        }

        /// Attach handlers and deferred children to the marked fragments.
        #[must_use]
        pub fn acts(mut self, f: impl FnOnce(SpanActs) -> SpanActs) -> Self {
            let acts = self.acts.take().unwrap_or_else(|| SpanActs {
                implicit_link: false,
                ..SpanActs::new()
            });
            self.acts = Some(f(acts));
            self
        }

        pub(crate) fn acting_node(
            &self,
            range: Range<usize>,
            owner: Option<crate::reactive::OwnerId>,
        ) -> Option<Element> {
            let acts = self.acts.as_ref()?;
            let mut node = acts.node.clone();
            node.common.span = Some(Rc::new(SpanNode {
                index: 0,
                range,
                owner,
                mark: Some(self.key),
            }));
            node.common.key = Some(self.key);
            node.common.handlers.owner = owner;
            Some(
                acts.listeners
                    .iter()
                    .fold(node, |node, install| install(node))
                    .into_element(),
            )
        }
    }
}

pub use text_marks::{MarkKey, MarkMeaning, TextMark};

pub(crate) struct MarkSource {
    pub(crate) value: MarkValue,
    pub(crate) owner: Option<crate::reactive::OwnerId>,
    pub(crate) site: &'static std::panic::Location<'static>,
}

pub(crate) enum MarkValue {
    Fixed(Rc<[TextMark]>),
    Bound(Rc<dyn Fn() -> Vec<TextMark>>),
}

macro_rules! text_annotations {
    () => {
        /// Attach a reactive reference to this node's laid-out text.
        #[must_use]
        #[track_caller]
        pub fn text_ref(mut self, reference: &crate::TextRef) -> Self {
            reference.declared();
            self.common.text_ref = Some(*reference);
            self.common.text_ref_site = Some(std::panic::Location::caller());
            self
        }

        /// Supply paint marks for this text. The last setter wins.
        #[must_use]
        #[track_caller]
        pub fn marks<M>(mut self, marks: impl crate::value::IntoValue<Vec<TextMark>, M>) -> Self {
            let value = match marks.into_value() {
                crate::value::Value::Fixed(marks) => MarkValue::Fixed(marks.into()),
                crate::value::Value::Bound(read) => MarkValue::Bound(read),
            };
            self.common.marks = Some(Rc::new(MarkSource {
                value,
                owner: crate::component::handler_owner(),
                site: std::panic::Location::caller(),
            }));
            self
        }
    };
}
/// Vector figures drawn in the node's box.
pub type Figures = Node<Vec<Figure>>;
/// A raster image covering the node's box.
pub type Image = Node<ImageSource>;
/// A [`crate::chunk::Picture`] laid into the node's box (see [`drawing`]).
pub type Drawn = Node<DrawSpec>;

impl Drawn {
    pub(crate) fn with_plot_hover(mut self, f: impl Fn(Option<crate::chunk::plot::Hover>) + 'static) -> Self {
        let update = self.owned(Site::Hover, move |hit: &Option<_>| f(*hit));
        self.common.handlers.hover = Some(Rc::new(move |event| match event {
            crate::events::HoverEvent::Plot(hit) => update(&hit),
            crate::events::HoverEvent::Boundary(_) => {}
        }));
        self
    }
}

/// What a [`drawing`] draws: made by a closure run where the node is laid
/// out, under a tracker of its own.
#[derive(Clone)]
pub struct DrawSpec {
    pub(crate) make: Rc<dyn Fn() -> crate::chunk::Drawing>,
}

/// A paragraph's text and the spans styled inside it.
#[derive(Clone, Default)]
pub struct TextSpec {
    pub(crate) width_rounds_up: bool,
    pub(crate) content: String,
    /// Content bound to signals, read when laid out (see [`text_bound`]).
    pub(crate) bound: Option<Rc<dyn Fn() -> Vec<Span>>>,
    pub(crate) bound_owner: Option<crate::reactive::OwnerId>,
    pub(crate) spans: Vec<SpanSpec>,
    span_count: usize,
    /// Atomic inlines and static acting spans in text order. The `i`th
    /// atomic inline stands on the [`crate::text::OBJECT`] at byte `objects[i]`.
    pub(crate) children: Vec<Element>,
    pub(crate) objects: Vec<usize>,
}

/// A [`Span`] placed in its paragraph.
#[derive(Clone)]
pub(crate) struct SpanSpec {
    pub(crate) range: Range<usize>,
    pub(crate) style: Style,
    /// Its bound properties, replayed where its paragraph resolves.
    pub(crate) bindings: crate::value::Bindings,
    pub(crate) node: Option<Element>,
}

/// Text inside a paragraph in an inline style of its own, wrapping with the
/// rest of it (`<a>`, `<code>`, `<strong>`, a highlighted token). Of its style
/// it honours its content ([`crate::style::ContentStyle`]: colour, size,
/// weight, family, italic, underline, line-through, decoration style and
/// colour, tracking), each inherited field
/// it does not set taken from its paragraph (ADR-0001, ADR-0022), a
/// background with its corner radius and padding, and the cursor; layout
/// properties have no effect.
/// A closure given to a setter is bound to its paragraph's node, as an
/// element's is: a signal it reads resolves the paragraph again (a colour
/// repaints it, a size lays it out), not the instance that built it.
#[derive(Clone)]
pub struct Span {
    content: String,
    style: Style,
    bindings: crate::value::Bindings,
    acts: Option<Box<SpanActs>>,
    key: Option<ElementKey>,
}

/// Behaviour and semantics of an acting span. Its paragraph supplies the geometry.
#[derive(Clone)]
pub struct SpanActs {
    node: Div,
    listeners: Vec<Rc<dyn Fn(Div) -> Div>>,
    implicit_link: bool,
}

impl SpanActs {
    fn new() -> Self {
        Self {
            node: div(),
            listeners: Vec::new(),
            implicit_link: true,
        }
    }

    /// Run a click handler. The span is a focusable link unless given another role.
    #[must_use]
    pub fn on_click(self, f: impl Fn(&ClickEvent) + 'static) -> Self {
        self.on_click_rc(Rc::new(f))
    }

    /// [`Self::on_click`] of the handler made once, as it is given: the
    /// listener and the node's handler are then one type, whatever `f`
    /// (GUI-MONO 1d).
    fn on_click_rc(mut self, f: Rc<dyn Fn(&ClickEvent)>) -> Self {
        self.listeners.push(Rc::new(move |node: Div| {
            let f = Rc::clone(&f);
            node.on_click(move |e| f(e))
        }));
        if self.implicit_link {
            if self.node.common.attrs.semantics.role.is_none()
                && !self.node.common.bound_attrs.iter().any(|op| op.name == ROLE)
            {
                self.node = self.node.role(Role::Link);
            }
            self.node = self.node.focusable();
        }
        self
    }

    /// Run when the pointer enters or leaves the span's text.
    #[must_use]
    pub fn on_hover(self, f: impl Fn(bool) + 'static) -> Self {
        self.on_hover_rc(Rc::new(f))
    }

    fn on_hover_rc(mut self, f: Rc<dyn Fn(bool)>) -> Self {
        self.listeners.push(Rc::new(move |node: Div| {
            let f = Rc::clone(&f);
            node.on_hover(move |on| f(on))
        }));
        self
    }

    /// Run when the pointer moves over the span's text.
    #[must_use]
    pub fn on_pointer_move(self, f: impl Fn(&crate::events::PointerEvent) + 'static) -> Self {
        self.on_pointer_move_rc(Rc::new(f))
    }

    fn on_pointer_move_rc(mut self, f: Rc<dyn Fn(&crate::events::PointerEvent)>) -> Self {
        self.listeners.push(Rc::new(move |node: Div| {
            let f = Rc::clone(&f);
            node.on_pointer_move(move |e| f(e))
        }));
        self
    }

    /// Run while the span has focus. Return true to consume the key.
    #[must_use]
    pub fn on_key_down(self, f: impl Fn(&KeyEvent) -> bool + 'static) -> Self {
        self.on_key_down_rc(Rc::new(f))
    }

    fn on_key_down_rc(mut self, f: Rc<dyn Fn(&KeyEvent) -> bool>) -> Self {
        self.listeners.push(Rc::new(move |node: Div| {
            let f = Rc::clone(&f);
            node.on_key_down(move |e| f(e))
        }));
        self
    }

    /// Give the span a stable identity within its paragraph.
    #[must_use]
    pub fn key(self, key: ElementKey) -> Self {
        Self {
            node: self.node.key(key),
            ..self
        }
    }

    /// Declare a layer anchored to the union of the span's line boxes.
    #[must_use]
    pub fn child(self, child: Deferred) -> Self {
        Self {
            node: self.node.child(child),
            ..self
        }
    }

    /// Set this node's focusable; see [`Div::focusable`].
    #[must_use]
    pub fn focusable(self) -> Self {
        Self {
            node: self.node.focusable(),
            ..self
        }
    }

    /// Set this node's track focus; see [`Div::track_focus`].
    #[must_use]
    pub fn track_focus(self, handle: FocusHandle) -> Self {
        Self {
            node: self.node.track_focus(handle),
            ..self
        }
    }

    /// Set this node's tab stop; see [`Div::tab_stop`].
    #[must_use]
    pub fn tab_stop<M>(self, stop: impl crate::value::IntoValue<bool, M>) -> Self {
        Self {
            node: self.node.tab_stop(stop),
            ..self
        }
    }

    /// Set this node's role; see [`Div::role`].
    #[must_use]
    pub fn role<M>(self, role: impl crate::value::IntoValue<Role, M>) -> Self {
        Self {
            node: self.node.role(role),
            ..self
        }
    }

    /// Set this node's accessible label; see [`Div::aria_label`].
    #[must_use]
    pub fn aria_label<M>(self, label: impl crate::value::IntoValue<Option<String>, M>) -> Self {
        Self {
            node: self.node.aria_label(label),
            ..self
        }
    }

    /// Set this node's accessible checked; see [`Div::aria_checked`].
    #[must_use]
    pub fn aria_checked<M>(self, checked: impl crate::value::IntoValue<Option<Toggled>, M>) -> Self {
        Self {
            node: self.node.aria_checked(checked),
            ..self
        }
    }

    /// Set this node's accessible pressed; see [`Div::aria_pressed`].
    #[must_use]
    pub fn aria_pressed<M>(self, pressed: impl crate::value::IntoValue<Option<Toggled>, M>) -> Self {
        Self {
            node: self.node.aria_pressed(pressed),
            ..self
        }
    }

    /// Set this node's accessible selected; see [`Div::aria_selected`].
    #[must_use]
    pub fn aria_selected<M>(self, selected: impl crate::value::IntoValue<Option<bool>, M>) -> Self {
        Self {
            node: self.node.aria_selected(selected),
            ..self
        }
    }

    /// Set this node's accessible expanded; see [`Div::aria_expanded`].
    #[must_use]
    pub fn aria_expanded<M>(self, expanded: impl crate::value::IntoValue<Option<bool>, M>) -> Self {
        Self {
            node: self.node.aria_expanded(expanded),
            ..self
        }
    }

    /// Set this node's accessible row count; see [`Div::aria_row_count`].
    #[must_use]
    pub fn aria_row_count<M>(self, rows: impl crate::value::IntoValue<usize, M>) -> Self {
        Self {
            node: self.node.aria_row_count(rows),
            ..self
        }
    }

    /// Set this node's accessible row index; see [`Div::aria_row_index`].
    #[must_use]
    pub fn aria_row_index<M>(self, row: impl crate::value::IntoValue<usize, M>) -> Self {
        Self {
            node: self.node.aria_row_index(row),
            ..self
        }
    }

    /// Set this node's accessible pos in set; see [`Div::aria_pos_in_set`].
    #[must_use]
    pub fn aria_pos_in_set<M, N>(
        self,
        position: impl crate::value::IntoValue<usize, M>,
        size: impl crate::value::IntoValue<usize, N>,
    ) -> Self {
        Self {
            node: self.node.aria_pos_in_set(position, size),
            ..self
        }
    }

    /// Set this node's accessible orientation; see [`Div::aria_orientation`].
    #[must_use]
    pub fn aria_orientation<M>(self, orientation: impl crate::value::IntoValue<crate::style::Axis, M>) -> Self {
        Self {
            node: self.node.aria_orientation(orientation),
            ..self
        }
    }

    /// Set this node's accessible value range; see [`Div::aria_value_range`].
    #[must_use]
    pub fn aria_value_range<M>(self, range: impl crate::value::IntoValue<ValueRange, M>) -> Self {
        Self {
            node: self.node.aria_value_range(range),
            ..self
        }
    }

    /// Set this node's accessible level; see [`Div::aria_level`].
    #[must_use]
    pub fn aria_level<M>(self, level: impl crate::value::IntoValue<usize, M>) -> Self {
        Self {
            node: self.node.aria_level(level),
            ..self
        }
    }

    /// Set this node's accessible current; see [`Div::aria_current`].
    #[must_use]
    pub fn aria_current<M>(self, current: impl crate::value::IntoValue<Option<AriaCurrent>, M>) -> Self {
        Self {
            node: self.node.aria_current(current),
            ..self
        }
    }

    /// Set this node's accessible busy; see [`Div::aria_busy`].
    #[must_use]
    pub fn aria_busy<M>(self, busy: impl crate::value::IntoValue<bool, M>) -> Self {
        Self {
            node: self.node.aria_busy(busy),
            ..self
        }
    }

    /// Set this node's accessible sort; see [`Div::aria_sort`].
    #[must_use]
    pub fn aria_sort<M>(self, sort: impl crate::value::IntoValue<Option<SortDirection>, M>) -> Self {
        Self {
            node: self.node.aria_sort(sort),
            ..self
        }
    }

    /// Set this node's accessible keyshortcuts; see [`Div::aria_keyshortcuts`].
    #[must_use]
    pub fn aria_keyshortcuts<M>(self, keys: impl crate::value::IntoValue<Option<String>, M>) -> Self {
        Self {
            node: self.node.aria_keyshortcuts(keys),
            ..self
        }
    }

    /// Set this node's accessible role description; see [`Div::aria_role_description`].
    #[must_use]
    pub fn aria_role_description<M>(self, description: impl crate::value::IntoValue<String, M>) -> Self {
        Self {
            node: self.node.aria_role_description(description),
            ..self
        }
    }

    /// Set this node's accessible description; see [`Div::aria_description`].
    #[must_use]
    pub fn aria_description<M>(self, description: impl crate::value::IntoValue<String, M>) -> Self {
        Self {
            node: self.node.aria_description(description),
            ..self
        }
    }

    /// Set this node's accessible live; see [`Div::aria_live`].
    #[must_use]
    pub fn aria_live<M>(self, live: impl crate::value::IntoValue<Live, M>) -> Self {
        Self {
            node: self.node.aria_live(live),
            ..self
        }
    }

    /// Set this node's accessible multiselectable; see [`Div::aria_multiselectable`].
    #[must_use]
    pub fn aria_multiselectable<M>(self, multiple: impl crate::value::IntoValue<bool, M>) -> Self {
        Self {
            node: self.node.aria_multiselectable(multiple),
            ..self
        }
    }

    /// Set this node's accessible required; see [`Div::aria_required`].
    #[must_use]
    pub fn aria_required<M>(self, required: impl crate::value::IntoValue<bool, M>) -> Self {
        Self {
            node: self.node.aria_required(required),
            ..self
        }
    }

    /// Set this node's accessible invalid; see [`Div::aria_invalid`].
    #[must_use]
    pub fn aria_invalid<M>(self, invalid: impl crate::value::IntoValue<bool, M>) -> Self {
        Self {
            node: self.node.aria_invalid(invalid),
            ..self
        }
    }

    /// Set this node's accessible readonly; see [`Div::aria_readonly`].
    #[must_use]
    pub fn aria_readonly<M>(self, read_only: impl crate::value::IntoValue<bool, M>) -> Self {
        Self {
            node: self.node.aria_readonly(read_only),
            ..self
        }
    }

    /// Set this node's accessible has popup; see [`Div::aria_has_popup`].
    #[must_use]
    pub fn aria_has_popup<M>(self, popup: impl crate::value::IntoValue<HasPopup, M>) -> Self {
        Self {
            node: self.node.aria_has_popup(popup),
            ..self
        }
    }

    /// Set this node's accessible auto complete; see [`Div::aria_auto_complete`].
    #[must_use]
    pub fn aria_auto_complete<M>(self, complete: impl crate::value::IntoValue<AutoComplete, M>) -> Self {
        Self {
            node: self.node.aria_auto_complete(complete),
            ..self
        }
    }

    /// Set this node's accessible hidden; see [`Div::aria_hidden`].
    #[must_use]
    pub fn aria_hidden<M>(self, hidden: impl crate::value::IntoValue<bool, M>) -> Self {
        Self {
            node: self.node.aria_hidden(hidden),
            ..self
        }
    }

    /// Set this node's node ref; see [`Div::node_ref`].
    #[must_use]
    pub fn node_ref<M>(self, node: impl crate::value::IntoValue<Option<crate::access::NodeRef>, M>) -> Self {
        Self {
            node: self.node.node_ref(node),
            ..self
        }
    }

    /// Set this node's labelled by; see [`Div::labelled_by`].
    #[must_use]
    pub fn labelled_by<M>(self, to: impl crate::value::IntoValue<Targets, M>) -> Self {
        Self {
            node: self.node.labelled_by(to),
            ..self
        }
    }

    /// Set this node's described by; see [`Div::described_by`].
    #[must_use]
    pub fn described_by<M>(self, to: impl crate::value::IntoValue<Targets, M>) -> Self {
        Self {
            node: self.node.described_by(to),
            ..self
        }
    }

    /// Set this node's controls; see [`Div::controls`].
    #[must_use]
    pub fn controls<M>(self, to: impl crate::value::IntoValue<Targets, M>) -> Self {
        Self {
            node: self.node.controls(to),
            ..self
        }
    }
}

#[derive(Clone)]
pub(crate) struct SpanNode {
    pub(crate) index: usize,
    pub(crate) range: Range<usize>,
    owner: Option<crate::reactive::OwnerId>,
    pub(crate) mark: Option<MarkKey>,
}

/// A bound paragraph commits its string and corresponding byte ranges together.
#[derive(Clone, Default)]
pub(crate) struct BoundText {
    pub(crate) content: std::sync::Arc<str>,
    pub(crate) spans: Option<Rc<[SpanSpec]>>,
}

impl BoundText {
    pub(crate) fn from_spans(mut spans: Vec<Span>, owner: Option<crate::reactive::OwnerId>) -> Self {
        if spans.len() == 1
            && spans.last().is_some_and(Span::plain)
            && let Some(plain) = spans.pop()
        {
            return Self {
                content: plain.content.into(),
                spans: None,
            };
        }
        let mut content = String::new();
        let runs = spans
            .into_iter()
            .enumerate()
            .map(|(index, span)| {
                let spec = span.append(&mut content, owner, index);
                if let Some(name) = spec.node.as_ref().and_then(unexpanded_component) {
                    crate::engine::go_on(Box::new(format!(
                        "gui: component in a bound span layer: {name}; declare it outside text_spans with Deferred::anchor_span (D279)"
                    )));
                }
                spec
            })
            .collect();
        Self {
            content: content.into(),
            spans: Some(runs),
        }
    }
}

fn unexpanded_component(element: &Element) -> Option<&'static str> {
    match element {
        Element::Instance(_) => element.name(),
        Element::Deferred(layer) => unexpanded_component(&layer.child),
        other => other.kids()?.iter().find_map(unexpanded_component),
    }
}

impl Span {
    fn plain(&self) -> bool {
        self.style == Style::default() && self.bindings.is_empty() && self.acts.is_none()
    }

    fn append(self, content: &mut String, owner: Option<crate::reactive::OwnerId>, index: usize) -> SpanSpec {
        let start = content.len();
        content.push_str(&self.content);
        let range = start..content.len();
        let node = self.acts.map(|acts| {
            let SpanActs {
                mut node, listeners, ..
            } = *acts;
            node.common.span = Some(Rc::new(SpanNode {
                index,
                range: range.clone(),
                owner,
                mark: None,
            }));
            node.common.key = self.key;
            node.common.style.cursor = self.style.cursor;
            node.common.handlers.owner = owner;
            listeners
                .iter()
                .fold(node, |node, install| install(node))
                .into_element()
        });
        SpanSpec {
            range,
            style: self.style,
            bindings: self.bindings,
            node,
        }
    }
}

impl crate::styled::Fluent for Span {}

impl Styled for Span {
    fn style_and_bindings(&mut self) -> (&mut Style, Option<&mut crate::value::Bindings>) {
        (&mut self.style, Some(&mut self.bindings))
    }
}

impl Span {
    /// Called on a click on the span's text (a link).
    #[must_use]
    pub fn on_click(self, f: impl Fn(&ClickEvent) + 'static) -> Self {
        self.acts(|a| a.on_click(f))
    }

    /// Attach behaviour to the span's text.
    #[must_use]
    pub fn acts(mut self, f: impl FnOnce(SpanActs) -> SpanActs) -> Self {
        let mut acts = self.acts.take().map_or_else(SpanActs::new, |acts| *acts);
        acts.node.common.key = self.key;
        let acts = f(acts);
        self.key = acts.node.common.key;
        self.acts = Some(Box::new(acts));
        self
    }

    /// What this span is across builds of its paragraph, as a node's key
    /// is among its siblings: an input routed in a frame that showed it
    /// reaches its handler however spans were added or taken away before
    /// it since, and none once it is gone. Without one, a span is its
    /// place among its paragraph's spans (as an unkeyed child is), so a
    /// span put before it since takes its place.
    #[must_use]
    pub fn key(mut self, key: ElementKey) -> Self {
        self.key = Some(key);
        self
    }
}

impl From<&str> for Span {
    fn from(content: &str) -> Self {
        span(content)
    }
}

impl From<String> for Span {
    fn from(content: String) -> Self {
        span(content)
    }
}

/// Text to append to a paragraph in a style of its own; see [`Text::span`].
#[must_use]
pub fn span(content: impl Into<String>) -> Span {
    Span {
        content: content.into(),
        style: Style::default(),
        bindings: crate::value::Bindings::default(),
        acts: None,
        key: None,
    }
}

mod icon_payload {
    /// Payload carried by an icon element.
    #[derive(Clone, Copy, Debug, PartialEq)]
    pub struct IconSpec {
        pub(crate) icon: super::Icon,
    }
}

pub(crate) use icon_payload::IconSpec;

/// Field state and presentation settings carried by a text-input element.
#[derive(Clone)]
pub struct InputSpec {
    pub(crate) field: TextField,
    pub(crate) placeholder: String,
    pub(crate) multiline: bool,
    pub(crate) mode: InputMode,
    pub(crate) line_colors: Option<crate::LineColors>,
    pub(crate) bindings: InputReads,
}

#[derive(Clone, Default)]
pub(crate) struct InputReads {
    pub(crate) readonly: Option<InputRead<bool>>,
    pub(crate) kind: Option<InputRead<InputType>>,
    pub(crate) placeholder: Option<InputRead<String>>,
    pub(crate) multiline: Option<InputRead<bool>>,
    pub(crate) line_colors: Option<InputRead<Option<crate::LineColors>>>,
}

#[derive(Clone)]
pub(crate) struct InputRead<T> {
    pub(crate) owner: Option<crate::reactive::OwnerId>,
    pub(crate) read: Rc<dyn Fn() -> T>,
}

fn input_setting<T, M>(fixed: &mut T, bound: &mut Option<InputRead<T>>, value: impl crate::value::IntoValue<T, M>) {
    *bound = match value.into_value() {
        crate::value::Value::Fixed(value) => {
            *fixed = value;
            None
        }
        crate::value::Value::Bound(read) => Some(InputRead {
            read,
            owner: crate::component::handler_owner(),
        }),
    };
}

/// What a text input holds (`<input type>`), which decides how its value shows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum InputType {
    /// Display the editable value as ordinary text.
    #[default]
    Text,
    /// A bullet per character (`type="password"`); its value is never copied
    /// out, and the frame, the inspector and the debug dumps hold only bullets.
    Password,
}

/// How a text input shows and takes its value: its `type` and `readonly`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct InputMode {
    /// Controls whether the displayed characters are masked.
    pub input_type: InputType,
    /// Focusable, selectable and copyable, but never edited, and no caret shows (`readonly`).
    pub read_only: bool,
}

impl InputMode {
    gui_api!(
        /// Set [`input_type`](Self::input_type).
        input_type: InputType => [const],
        /// Set [`read_only`](Self::read_only).
        read_only: bool => [const],
    );
}

impl InputMode {
    /// `edit` as the input shows it, and the range of what an input method
    /// is composing there. A password takes no composition: the window offers
    /// it no input method, as a browser does. Its text is `last`'s (what it
    /// showed before) when the same ([`crate::edit::Shown`]).
    pub(crate) fn shown(
        self,
        edit: &TextEdit,
        last: Option<&crate::edit::Shown>,
    ) -> (crate::edit::Shown, Option<(usize, usize)>) {
        match self.input_type {
            InputType::Text => edit.displayed(last),
            InputType::Password => (edit.masked(last), None),
        }
    }

    /// Where an offset `at` in what the input shows of `edit` falls in its value.
    pub(crate) fn value_offset(self, edit: &TextEdit, at: usize) -> usize {
        match self.input_type {
            InputType::Text => edit.displayed_offset(at, None),
            InputType::Password => edit.unmasked(at),
        }
    }

    /// Whether the input takes text from an input method: it is edited and
    /// its value shows as typed.
    pub(crate) fn composes(self) -> bool {
        !self.read_only && self.input_type == InputType::Text
    }
}

/// Which side of its anchor a deferred layer opens on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    /// Place against the top edge.
    Top,
    /// Place against the right edge.
    Right,
    /// Place against the bottom edge.
    Bottom,
    /// Place against the left edge.
    Left,
}

/// How a deferred layer lines up with its anchor along the other axis.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SideAlign {
    /// Align the layer to the starting edge along the chosen side.
    Start,
    /// Center the layer along the chosen side.
    Center,
    /// Align the layer to the ending edge along the chosen side.
    End,
}

/// Where a deferred layer is asked to go; [`crate::Placement`] is where
/// layout put it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Positioning {
    /// The content occupies its declared slot in its parent's layout.
    InFlow,
    /// Next to the parent of the [`Deferred`] element, flipped and kept on screen.
    Anchored {
        /// Preferred edge of the anchor before collision adjustments.
        side: Side,
        /// Alignment along the anchor's selected edge.
        align: SideAlign,
        /// Gap between anchor and layer.
        offset: f32,
        /// Make the layer at least as wide as the anchor.
        match_width: bool,
        /// Make the layer at most as tall as the room on its side, to the
        /// window's edge (reka's `--reka-*-content-available-height`, which
        /// select and menu contents take as their `max-h`).
        fit_height: bool,
    },
    /// Over the anchor, moved so the referenced node `part` inside the layer lies
    /// on the referenced node `anchor_part` inside the anchor: their left edges
    /// line up, and `part`'s middle sits on the anchor's middle. At least as
    /// wide as the anchor to its right edge, kept on screen, cut to the
    /// window's height; a layer whose root keeps its offset in a
    /// [`crate::ScrollHandle`] opens scrolled so `part` stays over the anchor
    /// when the room above runs out (reka's select `position="item-aligned"`).
    /// Right to left (`direction`) the right edges line up instead. It is at
    /// least `min_height` tall (or all of itself), and `part` shows whole:
    /// what the window's bottom edge would cut is made up above.
    Over {
        /// Reference to the part of the popup to align with the anchor.
        part: crate::NodeRef,
        /// Reference to the counterpart inside the anchor.
        anchor_part: crate::NodeRef,
        /// Reading direction used to align the two parts.
        direction: crate::Direction,
        /// Minimum available height requested for the positioned layer.
        min_height: f32,
    },
    /// At a point in the window.
    At {
        /// Horizontal window coordinate in logical pixels.
        x: f32,
        /// Vertical window coordinate in logical pixels.
        y: f32,
    },
    /// Opened from a point in the window (a context menu at the pointer):
    /// down from it, or up when only the room above holds the layer, so it
    /// does not cover what is at the point.
    OpenAt {
        /// Horizontal window coordinate in logical pixels.
        x: f32,
        /// Vertical window coordinate in logical pixels.
        y: f32,
    },
    /// Covering the whole window (a dialog and its scrim, a sheet, toasts).
    Fill,
}

#[derive(Clone)]
pub(crate) enum TabTarget {
    Default,
    Fixed(Option<crate::NodeRef>),
    Bound {
        owner: Option<crate::reactive::OwnerId>,
        read: Rc<dyn Fn() -> Option<crate::NodeRef>>,
    },
}

#[derive(Clone, Copy)]
pub(crate) enum LayerAnchor {
    Declarer,
    Part(ElementKey),
    Span { text: crate::NodeRef, key: ElementKey },
}

/// A subtree that can occupy its declared slot or paint on a separate layer.
#[derive(Clone)]
pub struct Deferred {
    pub(crate) positioning: Positioning,
    /// Its tracked positioning. The fixed value supplies the fallback until
    /// the binding first succeeds.
    pub(crate) bound: Option<Rc<dyn Fn() -> Positioning>>,
    pub(crate) child: Element,
    /// Where layout reports how the layer was placed.
    pub(crate) placed: Option<crate::reactive::Signal<Option<crate::placement::Placement>>>,
    pub(crate) anchor: LayerAnchor,
    /// The invoker whose subtree the layer follows in sequential focus order.
    pub(crate) tab_after: TabTarget,
}

impl Deferred {
    /// Place it against the first already laid-out node keyed `part` in
    /// paint order. The search covers the declarer's in-flow subtree and
    /// earlier layers owned by that subtree, including nested layers. If
    /// none matches, place it against the declarer.
    #[must_use]
    pub fn anchor_part(self, part: ElementKey) -> Self {
        Self {
            anchor: LayerAnchor::Part(part),
            ..self
        }
    }

    /// Place the layer against the union of the keyed span's line boxes in
    /// the paragraph named by `text`. The paragraph must be in the declaring
    /// node's in-flow subtree. An absent span hides the layer while its content
    /// stays mounted. Its Tab stops follow the span unless overridden with
    /// [`Self::tab_after`].
    #[must_use]
    pub fn anchor_span(self, text: crate::NodeRef, span: ElementKey) -> Self {
        Self {
            anchor: LayerAnchor::Span { text, key: span },
            ..self
        }
    }

    /// Put its Tab stops after the live carrier of the given ref. A bound
    /// target can change while the layer stays mounted. An absent carrier,
    /// one inside this layer, or one below the modal floor uses the declarer.
    /// When requested placements form a cycle, each participating request
    /// falls back to its declarer until the order is acyclic.
    #[must_use]
    pub fn tab_after<M>(self, target: impl crate::value::IntoValue<Option<crate::NodeRef>, M>) -> Self {
        Self {
            tab_after: match target.into_value() {
                crate::value::Value::Fixed(name) => TabTarget::Fixed(name),
                crate::value::Value::Bound(read) => TabTarget::Bound {
                    owner: crate::component::handler_owner(),
                    read,
                },
            },
            ..self
        }
    }

    /// Report how the layer is placed into `placed` each time layout
    /// places it (`None` while it is not anchored): the side it opened on,
    /// its alignment, the room it has, its anchor and the origin facing
    /// it, which a look reads as reka's content reads `data-side`.
    #[must_use]
    pub fn placement(self, placed: crate::reactive::Signal<Option<crate::placement::Placement>>) -> Self {
        Self {
            placed: Some(placed),
            ..self
        }
    }
}

/// A node in the UI tree.
#[derive(Clone, Default)]
pub enum Element {
    /// A box containing styled child elements.
    Div(Rc<Div>),
    /// A paragraph containing text and inline spans.
    Text(Rc<Text>),
    /// A built-in icon painted with the resolved foreground.
    Icon(Rc<IconElement>),
    /// An editable text field with input and selection state.
    Input(Rc<TextInput>),
    /// A group of vector figures painted within one element.
    Figures(Rc<Figures>),
    /// An image drawn using the element's resolved bounds.
    Image(Rc<Image>),
    /// Caller-supplied drawing content.
    Drawn(Rc<Drawn>),
    /// A layer whose placement is resolved after its anchor.
    Deferred(Rc<Deferred>),
    /// A component instance's place (ADR-0013), replaced by its output
    /// when the frame resolves the tree.
    Instance(Rc<crate::component::ComponentElement>),
    /// Contributes no visible content.
    #[default]
    Empty,
}

impl Element {
    pub(crate) fn common(&self) -> Option<&Common> {
        match self {
            Self::Div(n) => Some(&n.common),
            Self::Text(n) => Some(&n.common),
            Self::Icon(n) => Some(&n.common),
            Self::Input(n) => Some(&n.common),
            Self::Figures(n) => Some(&n.common),
            Self::Image(n) => Some(&n.common),
            Self::Drawn(n) => Some(&n.common),
            Self::Deferred(_) | Self::Instance(_) | Self::Empty => None,
        }
    }

    pub(crate) fn common_mut(&mut self) -> Option<&mut Common> {
        match self {
            Self::Div(n) => Some(&mut Rc::make_mut(n).common),
            Self::Text(n) => Some(&mut Rc::make_mut(n).common),
            Self::Icon(n) => Some(&mut Rc::make_mut(n).common),
            Self::Input(n) => Some(&mut Rc::make_mut(n).common),
            Self::Figures(n) => Some(&mut Rc::make_mut(n).common),
            Self::Image(n) => Some(&mut Rc::make_mut(n).common),
            Self::Drawn(n) => Some(&mut Rc::make_mut(n).common),
            Self::Deferred(_) | Self::Instance(_) | Self::Empty => None,
        }
    }

    /// Return the explicit identity used for matching siblings, if supplied.
    #[must_use]
    pub fn key(&self) -> Option<ElementKey> {
        self.common().and_then(|c| c.key)
    }

    /// Its path segment as child `index` of its parent: the keyed
    /// component's whose root it is, else its key, else its static place
    /// beside a range, else its place.
    #[must_use]
    pub(crate) fn seg(&self, index: usize) -> crate::geometry::PathSeg {
        use crate::geometry::PathSeg;
        // A layer is placed as its content: by its key (a keyed component's
        // root, a keyed node, K4e r2), its static place, or its place, as
        // an ordinary child is, so keyed layers reordered keep their paths.
        if let Self::Deferred(d) = self {
            return d.child.seg(index);
        }
        match self.common() {
            Some(Common { span: Some(span), .. }) if let Some(mark) = span.mark => PathSeg::MarkKey(mark),
            Some(Common {
                span: Some(span), key, ..
            }) => key.map_or(PathSeg::SpanIndex(span.index), PathSeg::SpanKey),
            Some(Common {
                component_key: Some(k),
                key,
                ..
            }) => PathSeg::Component(*k, *key),
            Some(Common { key: Some(k), .. }) => PathSeg::Key(*k),
            Some(Common { place: Some(p), .. }) => PathSeg::Index(usize::try_from(*p).unwrap_or(index)),
            _ => PathSeg::Index(index),
        }
    }

    /// Whether another holds this very node (it is shared, not this one's
    /// alone to write in place).
    pub(crate) fn is_shared(&self) -> bool {
        match self {
            Self::Div(n) => Rc::strong_count(n) > 1,
            Self::Text(n) => Rc::strong_count(n) > 1,
            Self::Icon(n) => Rc::strong_count(n) > 1,
            Self::Input(n) => Rc::strong_count(n) > 1,
            Self::Figures(n) => Rc::strong_count(n) > 1,
            Self::Image(n) => Rc::strong_count(n) > 1,
            Self::Drawn(n) => Rc::strong_count(n) > 1,
            Self::Deferred(n) => Rc::strong_count(n) > 1,
            Self::Instance(n) => Rc::strong_count(n) > 1,
            Self::Empty => false,
        }
    }

    /// Whether `other` is this very element (the same shared node): a
    /// subtree a clean instance gave back again is known by pointer.
    #[must_use]
    pub fn ptr_eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Div(a), Self::Div(b)) => Rc::ptr_eq(a, b),
            (Self::Text(a), Self::Text(b)) => Rc::ptr_eq(a, b),
            (Self::Icon(a), Self::Icon(b)) => Rc::ptr_eq(a, b),
            (Self::Input(a), Self::Input(b)) => Rc::ptr_eq(a, b),
            (Self::Figures(a), Self::Figures(b)) => Rc::ptr_eq(a, b),
            (Self::Image(a), Self::Image(b)) => Rc::ptr_eq(a, b),
            (Self::Drawn(a), Self::Drawn(b)) => Rc::ptr_eq(a, b),
            (Self::Deferred(a), Self::Deferred(b)) => Rc::ptr_eq(a, b),
            (Self::Instance(a), Self::Instance(b)) => Rc::ptr_eq(a, b),
            (Self::Empty, Self::Empty) => true,
            _ => false,
        }
    }

    /// The node's own style, for a parent that styles its children by
    /// position (CSS `& > *`); `None` for a layer or nothing.
    pub fn style_mut(&mut self) -> Option<&mut Style> {
        match self {
            Self::Div(n) => Some(&mut Rc::make_mut(n).common.style),
            Self::Text(n) => Some(&mut Rc::make_mut(n).common.style),
            Self::Icon(n) => Some(&mut Rc::make_mut(n).common.style),
            Self::Input(n) => Some(&mut Rc::make_mut(n).common.style),
            Self::Figures(n) => Some(&mut Rc::make_mut(n).common.style),
            Self::Image(n) => Some(&mut Rc::make_mut(n).common.style),
            Self::Drawn(n) => Some(&mut Rc::make_mut(n).common.style),
            Self::Deferred(_) | Self::Instance(_) | Self::Empty => None,
        }
    }

    /// Applies `f` after the own style of every box this element places
    /// directly in its parent (CSS `& > *`). Components and control ranges
    /// forward the modifier to their outputs, including newly mounted rows.
    /// A layer or empty output has no box to style. A parent that joins its
    /// children by position counts a whole range as one child, so every box
    /// in that range receives the same positional modifier.
    #[must_use]
    pub fn restyle(mut self, f: impl Fn(Style) -> Style + 'static) -> Self {
        if let Self::Instance(c) = &mut self {
            let Some(c) = Rc::get_mut(c) else {
                eprintln!(
                    "gui: `{}` is placed twice; only its first place can be restyled",
                    c.name
                );
                return self;
            };
            let f: crate::component::Fallthrough = match c.fallthrough.take() {
                Some(before) => Rc::new(move |s| f(before(s))),
                None => Rc::new(f),
            };
            c.fallthrough = Some(f);
            return self;
        }
        if let Some(common) = self.common_mut() {
            common.bindings.restyle(Rc::new(f));
        }
        self
    }

    /// The name [`Node::named`] gave the node, or a component's place its
    /// component's name.
    #[must_use]
    pub fn name(&self) -> Option<&'static str> {
        match self {
            Self::Instance(c) => Some(c.name),
            _ => self.common().and_then(|c| c.name),
        }
    }

    /// The elements below this one in the tree: a box's children, or the
    /// atomic inlines and static acting spans of a paragraph; `None` for every
    /// other kind. Whatever walks the element tree walks them alike.
    pub(crate) fn kids(&self) -> Option<&[Self]> {
        match self {
            Self::Div(n) => Some(&n.kind),
            Self::Text(n) => Some(&n.kind.children),
            _ => None,
        }
    }

    /// [`Self::kids`], to change them in place (not to add or take any: a
    /// paragraph's stand on its content's [`crate::text::OBJECT`]s).
    pub(crate) fn kids_mut(&mut self) -> Option<&mut [Self]> {
        match self {
            Self::Div(n) => Some(&mut Rc::make_mut(n).kind),
            Self::Text(n) => Some(&mut Rc::make_mut(n).kind.children),
            _ => None,
        }
    }

    /// This element with `kids` in place of [`Self::kids`] (as many, in
    /// the same order), sharing everything else.
    pub(crate) fn with_kids(&self, mut kids: Vec<Self>) -> Self {
        // Expansion can expose a direct deferred child which was originally
        // a component. Apply the same partition as an explicit declaration.
        for kid in &mut kids {
            if matches!(kid, Self::Deferred(d) if matches!(d.child, Self::Deferred(_))) {
                *kid = std::mem::take(kid).nested_deferred();
            }
        }
        match self {
            Self::Div(n) => Self::Div(Rc::new(Node {
                common: n.common.clone(),
                kind: kids,
            })),
            Self::Text(n) => Self::Text(Rc::new(Node {
                common: n.common.clone(),
                kind: TextSpec {
                    width_rounds_up: n.kind.width_rounds_up,
                    content: n.kind.content.clone(),
                    bound: n.kind.bound.clone(),
                    bound_owner: n.kind.bound_owner,
                    spans: n.kind.spans.clone(),
                    span_count: n.kind.span_count,
                    children: kids,
                    objects: n.kind.objects.clone(),
                },
            })),
            other => other.clone(),
        }
    }

    /// A box's children, for a caller that reshapes a tree a component built
    /// (a docs page lifting each named demo out of its page); `None` for every
    /// other kind.
    pub fn children_mut(&mut self) -> Option<&mut Vec<Self>> {
        match self {
            Self::Div(n) => Some(&mut Rc::make_mut(n).kind),
            _ => None,
        }
    }
}

/// Anything that can stand where an element goes.
pub trait IntoElement {
    /// Convert this description into an element that can enter the UI tree.
    fn into_element(self) -> Element;
}

impl IntoElement for Element {
    fn into_element(self) -> Element {
        self
    }
}

impl IntoElement for Div {
    fn into_element(self) -> Element {
        Element::Div(Rc::new(self))
    }
}

impl IntoElement for Text {
    fn into_element(self) -> Element {
        Element::Text(Rc::new(self))
    }
}

impl IntoElement for IconElement {
    fn into_element(self) -> Element {
        Element::Icon(Rc::new(self))
    }
}

impl IntoElement for TextInput {
    fn into_element(self) -> Element {
        Element::Input(Rc::new(self))
    }
}

impl IntoElement for Figures {
    fn into_element(self) -> Element {
        Element::Figures(Rc::new(self))
    }
}

impl IntoElement for Image {
    fn into_element(self) -> Element {
        Element::Image(Rc::new(self))
    }
}

impl IntoElement for Drawn {
    fn into_element(self) -> Element {
        Element::Drawn(Rc::new(self))
    }
}

impl IntoElement for Deferred {
    fn into_element(self) -> Element {
        Element::Deferred(Rc::new(self)).nested_deferred()
    }
}

impl Element {
    /// Inline declarations are transparent. Two independently floating
    /// declarations need a box for the outer layer to place and for the
    /// inner one to use as its declarer.
    pub(crate) fn nested_deferred(self) -> Self {
        let Self::Deferred(outer) = &self else { return self };
        let Self::Deferred(_) = &outer.child else { return self };
        let inner = outer.child.clone().nested_deferred();
        if outer.bound.is_none() && outer.positioning == Positioning::InFlow && outer.placed.is_none() {
            return inner;
        }
        let child = match inner {
            Self::Deferred(d) if d.bound.is_none() && d.positioning == Positioning::InFlow && d.placed.is_none() => {
                d.child.clone()
            }
            child => div().child(child).into_element(),
        };
        Self::Deferred(Rc::new(Deferred {
            child,
            ..(**outer).clone()
        }))
    }
}

impl IntoElement for &str {
    fn into_element(self) -> Element {
        text(self).into_element()
    }
}

impl IntoElement for String {
    fn into_element(self) -> Element {
        text(self).into_element()
    }
}

impl<T: IntoElement> IntoElement for Option<T> {
    fn into_element(self) -> Element {
        self.map_or(Element::Empty, IntoElement::into_element)
    }
}

impl<K> crate::styled::Fluent for Node<K> {}

impl<K> Styled for Node<K> {
    fn style_and_bindings(&mut self) -> (&mut Style, Option<&mut crate::value::Bindings>) {
        (&mut self.common.style, Some(&mut self.common.bindings))
    }

    fn node_interaction(&self) -> Option<Interaction> {
        self.common.interaction
    }
}

impl<K> Node<K> {
    fn new(kind: K, style: Style) -> Self {
        Self {
            common: Common {
                style,
                ..Common::default()
            },
            kind,
        }
    }

    /// A stable identity among dynamic siblings.
    #[must_use]
    pub fn key(mut self, key: ElementKey) -> Self {
        self.common.key = Some(key);
        self
    }

    /// Set the attribute `name`, which `write` writes, as every attribute
    /// setter does: a value now, a closure (or a source) kept for the
    /// node's accessibility binding phase. Whichever was set last owns the
    /// attribute: a value given after a closure drops the closure.
    fn attr<T, M>(
        mut self,
        name: &'static str,
        value: impl crate::value::IntoValue<T, M>,
        write: fn(&mut Attrs, T),
    ) -> Self
    where
        T: Clone + PartialEq + 'static,
    {
        match value.into_value() {
            crate::value::Value::Fixed(v) => self.common.fix(name, |a| write(a, v)),
            crate::value::Value::Bound(read) => self.common.bind(name, read, write),
        }
        self
    }

    /// A name the debug tools show for this node.
    #[must_use]
    pub fn named(mut self, name: &'static str) -> Self {
        self.common.name = Some(name);
        self
    }

    /// Join `list` with `value` while laid out: the list holds its members'
    /// values in tree order as last laid out ([`crate::Members`]).
    ///
    /// A value or a closure (ADR-0037, A4). A closure is a binding of this
    /// node, under a tracker of its own: what it last gave joins the list
    /// at each pass, and a signal it reads changing runs it alone and
    /// fills the lists again, laying out no geometry. A list stays a
    /// snapshot of the frame laid out: a handler reads what the screen
    /// shows. A closure that panics is contained as a binding is: the
    /// node joins with what it gave before, nothing if it never gave. A
    /// node joins at most eight lists by closures.
    #[must_use]
    pub fn member<T: Clone + 'static, M>(
        mut self,
        list: &crate::Members<T>,
        value: impl crate::value::IntoValue<T, M>,
    ) -> Self {
        match value.into_value() {
            crate::value::Value::Fixed(v) => self.common.joins.push(crate::members::join(list, v)),
            crate::value::Value::Bound(read) => return self.bound_member(list, move || read(), None),
        }
        self
    }

    /// Join a collection whose bound item also supplies the node's disabled
    /// and unavailable flags. The item is read once and kept at this node.
    #[must_use]
    pub fn member_with_availability<T: Clone + 'static>(
        self,
        list: &crate::Members<T>,
        read: impl Fn() -> T + 'static,
        availability: fn(&T) -> (bool, bool),
    ) -> Self {
        self.bound_member(list, read, Some(availability))
    }

    fn bound_member<T: Clone + 'static>(
        mut self,
        list: &crate::Members<T>,
        read: impl Fn() -> T + 'static,
        availability: Option<crate::members::AvailabilityOf<T>>,
    ) -> Self {
        let bound = self
            .common
            .bound_attrs
            .iter()
            .filter(|op| crate::members::BOUND_MEMBERS.contains(&op.name))
            .count();
        let Some(&name) = crate::members::BOUND_MEMBERS.get(bound) else {
            #[expect(clippy::print_stderr, reason = "a misuse is reported, the node built on")]
            {
                eprintln!("gui: a node joins more than eight lists by closures (`Div::member`); the ninth is dropped");
            }
            return self;
        };
        let slot = u8::try_from(bound.saturating_add(1)).unwrap_or(u8::MAX);
        if availability.is_some() {
            self.common.unbind("disabled");
            self.common.unbind("unavailable");
            self.common.attrs.member_flags = [slot, slot];
        }
        let read = Rc::new(move || {
            let item = read();
            let flags = availability.map(|project| {
                let (disabled, unavailable) = project(&item);
                crate::members::MemberFlags {
                    slot,
                    disabled,
                    unavailable,
                }
            });
            crate::members::Given(item, flags)
        });
        self.common.bind(name, read, |attrs, crate::members::Given(_, flags)| {
            if let Some(flags) = flags {
                if attrs.member_flags[0] == flags.slot {
                    attrs.disabled = flags.disabled;
                }
                if attrs.member_flags[1] == flags.slot {
                    attrs.semantics.unavailable = flags.unavailable;
                }
            }
        });
        self.common.joins.push(crate::members::bound_join(list, name));
        self
    }

    /// Write what the pointer and the keyboard do to this node into `i`
    /// (hovered, pressed, focused, focus-visible, focus-within, disabled),
    /// for bindings to read: `.background(move || if i.hovered() { a } else { b })`.
    #[must_use]
    pub fn interaction(mut self, i: Interaction) -> Self {
        self.common.interaction = Some(i);
        self
    }

    /// Build on with this node's [`Interaction`], made and given to it when
    /// it has none: `.with_interaction(|d, i| d.border_color(move || …))`.
    #[must_use]
    #[track_caller]
    pub fn with_interaction(mut self, f: impl FnOnce(Self, Interaction) -> Self) -> Self {
        let i = match self.common.interaction {
            Some(i) => i,
            None => *self.common.interaction.insert(Interaction::new()),
        };
        f(self, i)
    }

    /// Make this node focusable by its place in the tree, in Tab order; for
    /// focus that must survive the node moving, use [`Self::track_focus`].
    #[must_use]
    pub fn focusable(mut self) -> Self {
        self.common.focusable = true;
        self
    }

    /// Make this subtree a keyboard boundary that only the user can open
    /// (an embedded preview). The user's latest act of pointing at or
    /// selecting a node (a press, a screen reader's focus action) and the
    /// node focus last moved to say which scopes the user is in: that node's
    /// scope and every scope around it, never one nested inside. An app's
    /// request to focus a node here is refused unless its scope is one the
    /// user is in (or focus already is in it); a blur is no act of leaving.
    /// Tab stops and [`Self::on_window_key`] listeners of a scope work while
    /// the user is in it, and so do those of every scope around it. Tab and
    /// programmatic focus can leave it, and a press outside it leaves it.
    #[must_use]
    pub fn pointer_focus_scope(mut self) -> Self {
        self.common.pointer_focus_scope = true;
        self
    }

    /// Make this node focusable through `handle`, in Tab order.
    #[must_use]
    pub fn track_focus(mut self, handle: FocusHandle) -> Self {
        self.common.focus = Some(handle);
        self
    }

    /// Whether this focusable node is a Tab stop (default true). One that
    /// is not still takes focus from code and the pointer (`tabindex="-1"`),
    /// and while it holds focus Tab goes on from it: a roving group's items
    /// other than its one stop.
    ///
    /// A value or a closure. Nothing is laid out, painted or announced from
    /// it, so it belongs to no phase: a closure is run, untracked, only when
    /// Tab looks for the next stop. A signal it reads changing (a roving
    /// group's stop moving) renders nothing and dirties nothing.
    #[must_use]
    pub fn tab_stop<M>(mut self, stop: impl crate::value::IntoValue<bool, M>) -> Self {
        self.common.tab_stop = match stop.into_value() {
            crate::value::Value::Fixed(true) => TabStop::Always,
            crate::value::Value::Fixed(false) => TabStop::Never,
            crate::value::Value::Bound(f) => TabStop::Bound(f),
        };
        self
    }

    /// Tab visits this node's children last first, each child's own
    /// subtree (and the layers declared in it) still in tree order: a
    /// stack of toasts declared oldest first, so the newest paints on top,
    /// whose newest Tab reaches first (reka's `ToastViewport`). Shift+Tab
    /// goes the other way, so from outside it reaches the oldest child's
    /// last stop.
    #[must_use]
    pub fn tab_children_reversed<M>(self, reversed: impl crate::value::IntoValue<bool, M>) -> Self {
        self.attr("tab_children_reversed", reversed, |a, v| a.tab_reversed = v)
    }

    /// Disable this node and its subtree, the deferred subtrees declared in
    /// it included, as [`Self::inert`] is inherited and as a disabled
    /// `<fieldset>` disables what it holds: every node in it takes no
    /// focus (Tab passes it by), no keys and no activation (no click from
    /// the pointer, Enter or Space, or a screen reader), and a screen
    /// reader reads it as disabled. No handler of a node in it that acts
    /// runs, for the pointer or the keyboard; what only follows the
    /// pointer still does, as Chrome sends `mouseover`, `mouseenter` and
    /// `mousemove` to a disabled control: [`Self::on_hover`],
    /// [`Self::on_pointer_move`] and [`Self::on_wheel`] (its hovered flag
    /// stays off). Gestures an enabled ancestor owns
    /// still reach that ancestor through it, as Chrome sends pointer events
    /// on past a disabled form control (a drawer swipes from a disabled
    /// button in it, a context menu around it opens): a press, a drag, a
    /// touch, a long press and a secondary click; a click never does. A
    /// press in it moves no focus. A drag or a touch a node in it holds
    /// when it is disabled is cancelled: its handler gets
    /// [`crate::DragPhase::Cancel`] or [`crate::TouchPhase::Cancelled`]
    /// once, its one call while disabled, and nothing after. Unlike
    /// [`Self::unavailable`], which keeps focus and keys.
    ///
    /// A value or a closure, as every attribute setter takes: a closure
    /// (a signal, any source) runs where the node resolves, under a tracker
    /// of its own, so a signal it reads changing resolves this node and
    /// what it passes on to its subtree, and renders nothing.
    #[must_use]
    pub fn disabled<M>(self, disabled: impl crate::value::IntoValue<bool, M>) -> Self {
        self.attr("disabled", disabled, |a, v| a.disabled = v)
    }

    /// An unavailable node still takes focus and keys, and a screen reader
    /// reads it, as disabled (`aria-disabled`); but it is not activated:
    /// no click runs on it or through it on its ancestors, whether from the
    /// pointer, Enter or Space, or a screen reader. Gestures an ancestor
    /// owns still reach the ancestor through it, as pointer events bubble
    /// past an `aria-disabled` element on the web (a drawer swipes from it,
    /// a context menu around it opens): a press, a drag, a touch, a long
    /// press and a secondary click. Its own handlers of those do not run,
    /// as they would act on it; a press still focuses it
    /// ([`Self::focus_on_press`], [`Self::press_focuses`]). Keys reach its
    /// handlers, which decide what an unavailable node does with them, and
    /// hover, pointer moves and the wheel reach it as they reach any node.
    /// A drag or a touch it holds when it is made unavailable is cancelled
    /// once, as on a disabled node. It applies to its own node for input:
    /// a node inside it keeps its own clicks (their click does not pass it
    /// to its ancestors) and its focus, but a screen reader reads that node
    /// as disabled too, as Chrome reads what an `aria-disabled` element
    /// holds.
    #[must_use]
    pub fn unavailable<M>(self, unavailable: impl crate::value::IntoValue<bool, M>) -> Self {
        self.attr("unavailable", unavailable, |a, v| a.semantics.unavailable = v)
    }

    /// What this node is to a screen reader (`role="…"`).
    ///
    /// This and every `aria_*` setter take a value or a closure (a
    /// signal, any source). A closure runs in the node's accessibility
    /// binding phase, under a tracker of its own: a signal it reads
    /// changing runs it again on this node alone, which tells a screen
    /// reader of this node alone, and renders, lays out and paints nothing.
    #[must_use]
    pub fn role<M>(self, role: impl crate::value::IntoValue<Role, M>) -> Self {
        self.attr(ROLE, role, |a, v| a.semantics.role = Some(v))
    }

    /// Its name to a screen reader when its content does not say it (`aria-label`).
    #[must_use]
    pub fn aria_label<M>(self, label: impl crate::value::IntoValue<Option<String>, M>) -> Self {
        self.attr("aria_label", label, |a, v| a.semantics.label = v)
    }

    /// Checked, unchecked or mixed, for a checkbox, switch or radio
    /// (`aria-checked`), and pressed or not for a toggle button (`aria-pressed`).
    #[must_use]
    pub fn aria_checked<M>(self, checked: impl crate::value::IntoValue<Option<Toggled>, M>) -> Self {
        self.attr("aria_checked", checked, |a, v| a.semantics.checked = v)
    }

    /// A toggle button's pressed state. Clearing it removes the toggle state.
    #[must_use]
    pub fn aria_pressed<M>(self, pressed: impl crate::value::IntoValue<Option<Toggled>, M>) -> Self {
        self.aria_checked(pressed)
    }

    /// The chosen one of its set, for a tab or an option (`aria-selected`).
    #[must_use]
    pub fn aria_selected<M>(self, selected: impl crate::value::IntoValue<Option<bool>, M>) -> Self {
        self.attr("aria_selected", selected, |a, v| a.semantics.selected = v)
    }

    /// Whether what it controls is open, for a disclosure or menu trigger (`aria-expanded`).
    #[must_use]
    pub fn aria_expanded<M>(self, expanded: impl crate::value::IntoValue<Option<bool>, M>) -> Self {
        self.attr("aria_expanded", expanded, |a, v| a.semantics.expanded = v)
    }

    /// How many rows a virtual list or table has in all, built or not
    /// (`aria-rowcount`; each row's `aria-setsize`).
    #[must_use]
    pub fn aria_row_count<M>(self, rows: impl crate::value::IntoValue<usize, M>) -> Self {
        self.attr("aria_row_count", rows, |a, v| a.semantics.row_count = Some(v))
    }

    /// This row's index among all of them, from 0 (`aria-rowindex`, `aria-posinset`).
    #[must_use]
    pub fn aria_row_index<M>(self, row: impl crate::value::IntoValue<usize, M>) -> Self {
        self.attr("aria_row_index", row, |a, v| a.semantics.row_index = Some(v))
    }

    pub(crate) fn virtual_row_place(self, position: impl Fn() -> VirtualRowPlace + 'static) -> Self {
        self.attr("aria_row_index", position, Attrs::row_place)
    }

    /// Its place in its set, from 1, of `size` (`aria-posinset`, `aria-setsize`):
    /// each a value or a closure of its own. Told only once both have
    /// given one (a closure whose first run panicked tells no place).
    #[must_use]
    pub fn aria_pos_in_set<M, N>(
        self,
        position: impl crate::value::IntoValue<usize, M>,
        size: impl crate::value::IntoValue<usize, N>,
    ) -> Self {
        self.attr("aria_pos_in_set.position", position, |a, v| {
            a.set_parts.0 = Some(v);
            a.semantics.set = a.set_parts.0.zip(a.set_parts.1);
        })
        .attr("aria_pos_in_set.size", size, |a, v| {
            a.set_parts.1 = Some(v);
            a.semantics.set = a.set_parts.0.zip(a.set_parts.1);
        })
    }

    /// Which way it runs, to a screen reader (`aria-orientation`).
    #[must_use]
    pub fn aria_orientation<M>(self, orientation: impl crate::value::IntoValue<crate::style::Axis, M>) -> Self {
        self.attr("aria_orientation", orientation, |a, v| {
            a.semantics.orientation = Some(v);
        })
    }

    /// The value it holds in a range, to a screen reader (`aria-valuenow`,
    /// `aria-valuemin`, `aria-valuemax`, `aria-valuetext`).
    #[must_use]
    pub fn aria_value_range<M>(self, range: impl crate::value::IntoValue<ValueRange, M>) -> Self {
        self.attr("aria_value_range", range, |a, v| a.semantics.range = Some(v))
    }

    /// Its level as a heading, from 1 (`aria-level`; an `h3` is 3).
    #[must_use]
    pub fn aria_level<M>(self, level: impl crate::value::IntoValue<usize, M>) -> Self {
        self.attr("aria_level", level, |a, v| a.semantics.announce.level = Some(v))
    }

    /// It is the current one of its set (`aria-current`).
    #[must_use]
    pub fn aria_current<M>(self, current: impl crate::value::IntoValue<Option<AriaCurrent>, M>) -> Self {
        self.attr("aria_current", current, |a, v| a.semantics.announce.current = v)
    }

    /// What it holds is still coming (`aria-busy`): a reply streaming in.
    #[must_use]
    pub fn aria_busy<M>(self, busy: impl crate::value::IntoValue<bool, M>) -> Self {
        self.attr("aria_busy", busy, |a, v| a.semantics.announce.busy = v)
    }

    /// How the table or grid is sorted by this column header (`aria-sort`);
    /// `None` is ARIA's `none`, and clears a direction given before.
    #[must_use]
    pub fn aria_sort<M>(self, sort: impl crate::value::IntoValue<Option<SortDirection>, M>) -> Self {
        self.attr("aria_sort", sort, |a, v| a.semantics.announce.sort = v)
    }

    /// The keys that operate it (`aria-keyshortcuts`), in ARIA's syntax,
    /// passed through as written: `"Control+Enter"`, alternatives apart by
    /// spaces (`"Enter Control+Enter"`).
    #[must_use]
    pub fn aria_keyshortcuts<M>(self, keys: impl crate::value::IntoValue<Option<String>, M>) -> Self {
        self.attr("aria_keyshortcuts", keys, |a, v| a.semantics.announce.key_shortcuts = v)
    }

    /// The language it and everything under it is in (`lang`): a BCP 47
    /// tag (`"fr"`, `"pt-BR"`), passed through as written. A node with
    /// `None` or a blank tag inherits the language of the node above it.
    /// The tag applies to accessibility speech. Text shaping is independent.
    #[must_use]
    pub fn lang<M>(self, lang: impl crate::value::IntoValue<Option<String>, M>) -> Self {
        self.attr("lang", lang, |a, v| a.semantics.lang = v)
    }

    /// The text it holds, to a screen reader, when it holds text without
    /// being a text input (a pin's slot): an input's `value`.
    #[must_use]
    pub fn aria_value<M>(self, value: impl crate::value::IntoValue<String, M>) -> Self {
        self.attr("aria_value", value, |a, v| a.semantics.announce.value = Some(v))
    }

    /// What its role is called here (`aria-roledescription`).
    #[must_use]
    pub fn aria_role_description<M>(self, description: impl crate::value::IntoValue<String, M>) -> Self {
        self.attr("aria_role_description", description, |a, v| {
            a.semantics.announce.role_description = Some(v);
        })
    }

    /// What is read after its name (`aria-description`).
    #[must_use]
    pub fn aria_description<M>(self, description: impl crate::value::IntoValue<String, M>) -> Self {
        self.attr("aria_description", description, |a, v| {
            a.semantics.announce.description = Some(v);
        })
    }

    /// How changes inside it are told (`aria-live`).
    #[must_use]
    pub fn aria_live<M>(self, live: impl crate::value::IntoValue<Live, M>) -> Self {
        self.attr("aria_live", live, |a, v| a.semantics.announce.live = Some(v))
    }

    /// Its user may choose several of its options (`aria-multiselectable`).
    #[must_use]
    pub fn aria_multiselectable<M>(self, multiple: impl crate::value::IntoValue<bool, M>) -> Self {
        self.attr("aria_multiselectable", multiple, |a, v| {
            a.semantics.announce.multiselectable = v;
        })
    }

    /// A form needs it filled (`aria-required`).
    #[must_use]
    pub fn aria_required<M>(self, required: impl crate::value::IntoValue<bool, M>) -> Self {
        self.attr("aria_required", required, |a, v| a.semantics.announce.required = v)
    }

    /// Its value is not one it accepts (`aria-invalid`).
    #[must_use]
    pub fn aria_invalid<M>(self, invalid: impl crate::value::IntoValue<bool, M>) -> Self {
        self.attr("aria_invalid", invalid, |a, v| a.semantics.announce.invalid = v)
    }

    /// Its value is not changed by its user (`aria-readonly`).
    #[must_use]
    pub fn aria_readonly<M>(mut self, read_only: impl crate::value::IntoValue<bool, M>) -> Self
    where
        K: 'static,
    {
        let kind: &mut dyn std::any::Any = &mut self.kind;
        if let Some(input) = kind.downcast_mut::<InputSpec>() {
            input_setting(&mut input.mode.read_only, &mut input.bindings.readonly, read_only);
            return self;
        }
        self.attr("aria_readonly", read_only, |a, v| a.semantics.announce.read_only = v)
    }

    /// The popup it opens (`aria-haspopup`).
    #[must_use]
    pub fn aria_has_popup<M>(self, popup: impl crate::value::IntoValue<HasPopup, M>) -> Self {
        self.attr("aria_has_popup", popup, |a, v| a.semantics.announce.has_popup = Some(v))
    }

    /// How typing in it completes (`aria-autocomplete`).
    #[must_use]
    pub fn aria_auto_complete<M>(self, complete: impl crate::value::IntoValue<AutoComplete, M>) -> Self {
        self.attr("aria_auto_complete", complete, |a, v| {
            a.semantics.announce.auto_complete = Some(v);
        })
    }

    /// While `hidden`, leave this node and its subtree out of what a screen
    /// reader reads (`aria-hidden`).
    #[must_use]
    pub fn aria_hidden<M>(self, hidden: impl crate::value::IntoValue<bool, M>) -> Self {
        self.attr("aria_hidden", hidden, |a, v| a.semantics.hidden = v)
    }

    /// Let clicks through to what is below (`pointer-events: none`).
    #[must_use]
    pub fn pass_through(mut self) -> Self {
        self.common.pass_through = true;
        self
    }

    /// While `on`, let the pointer through this node and everything in it
    /// to what is below (`pointer-events: none` as CSS inherits it): none of
    /// it is hit or hovered. Focus and the screen reader are unchanged. A
    /// splitter's panels while a drag runs.
    #[must_use]
    pub fn pass_through_all<M>(self, on: impl crate::value::IntoValue<bool, M>) -> Self {
        self.attr("pass_through_all", on, |a, v| a.pass_through_all = v)
    }

    /// While `on`, a primary press on this node moves the window, as a
    /// press on a title bar does (WINDOW-DRAG, D464, D465): the window
    /// server follows the pointer, and the press never reaches the app.
    ///
    /// The nearest node up the tree that is marked or that handles
    /// presses decides: a marked node inside a clickable card moves the
    /// window, and a button inside a marked row is pressed. A node handles
    /// presses when it has a click, press, release, drag, secondary-click,
    /// long-press or touch handler, takes focus, is a text field, holds a
    /// link, or is a scroll container its user scrolls; a disabled button
    /// keeps its handlers and still does, so enabling it never changes
    /// what moves the window (a disabled node with focus alone does not
    /// take focus, and so does not count). Hover, pointer-move and wheel
    /// handlers do not. A layer
    /// (a popover, a menu) never inherits the mark from the node it is
    /// anchored in. Nothing moves the window while a modal layer is open
    /// above the node, while a layer that a press outside dismisses is
    /// open (the press closes it), or in full screen.
    ///
    /// The same on every title bar ([`crate::window::TitleBar`]): under
    /// `Native` it marks content the window can be moved by. Under
    /// `Transparent` and `Unified` on macOS, only marked nodes move the
    /// window: the rest of the bar takes the app's presses, and an app
    /// that marks nothing cannot be moved with the mouse (the Window
    /// menu's Move & Resize and the keyboard still work). A double click
    /// on a marked node does what the system's title-bar setting says
    /// (zoom, minimize or nothing).
    #[must_use]
    pub fn window_drag<M>(self, on: impl crate::value::IntoValue<bool, M>) -> Self {
        self.attr("window_drag", on, |a, v| a.window_drag = v)
    }

    /// Let the text in this subtree be selected, across paragraphs, in
    /// `area` (ADR-0059). The nearest area around a text is its own.
    #[must_use]
    pub fn selection_area(mut self, area: &crate::SelectionArea) -> Self {
        self.common.selection_area = Some(*area);
        self
    }

    /// Select the text of this subtree as one by Select all.
    #[must_use]
    pub fn selection_group(mut self, group: crate::SelectionGroup) -> Self {
        self.common.selection_group = Some(group);
        self
    }

    /// The texts of this subtree are the lines of one text, as code drawn a
    /// row a line: Copy writes them a line apart, not a blank line apart.
    #[must_use]
    pub fn selection_lines(mut self) -> Self {
        self.common.selection_lines = true;
        self
    }

    /// Each child of this node is a cell of one row, whatever texts it
    /// holds, and the node around the rows that has
    /// [`Self::selection_lines`] is their table: Copy writes a tab between
    /// two cells and one line break between two rows, as a sheet pastes them.
    ///
    /// A cell with no text to select keeps its column, and one with
    /// [`grid_column_span`](crate::Styled::grid_column_span) takes as many
    /// as it spans; a child placed absolutely takes none, and its text goes
    /// with the cell after it. In a selection of more than one cell, a line
    /// break or a tab within a cell is written as a space. A selection
    /// inside one cell is written as text outside a table is, and one within
    /// a row has no tab before its first cell or after its last. A row with
    /// no text at all is not written. Of a list that builds the rows in
    /// view, Copy has the rows that are built, which a drag's are, from its
    /// first to its last.
    #[must_use]
    pub fn selection_cells(mut self) -> Self {
        self.common.selection_cells = true;
        self
    }

    /// While not `on`, the text of this subtree is left out of the selection
    /// area around it: a time, a caption. That of a control (it takes a
    /// click, or focus for more than its keys to scroll it) is left out as
    /// it is.
    #[must_use]
    pub fn selectable<M>(self, on: impl crate::value::IntoValue<bool, M>) -> Self {
        self.attr("selectable", on, |a, v| a.unselectable = !v)
    }

    /// While `on`, a secondary click passes this node's own
    /// [`Self::on_secondary_click`] by and runs the nearest one around it, as
    /// a web `contextmenu` goes on when nothing inside takes it
    /// ([`crate::grid::Grid::secondary_clicks`]).
    pub(crate) fn passes_secondary<M>(self, on: impl crate::value::IntoValue<bool, M>) -> Self {
        self.attr("passes_secondary", on, |a, v| a.passes_secondary = v)
    }

    /// While `on`, a secondary click on anything in this node runs its own
    /// [`Self::on_secondary_click`] before those of the nodes in it and the
    /// menus of the text there, as a web `contextmenu` listener of the
    /// capture phase does. A floating layer declared in it is not in it. A
    /// splitter while the pointer is within reach of a handle.
    #[must_use]
    pub fn takes_secondary_first<M>(self, on: impl crate::value::IntoValue<bool, M>) -> Self {
        self.attr("takes_secondary_first", on, |a, v| a.secondary_first = v)
    }

    /// `f` as a handler of this node: run inside the component instance
    /// rendering now, which the node records as its own ([`in_owner`]).
    /// A handler with no answer: in a fork, not called, and the engine goes
    /// on as live does ([`InFork::Same`]).
    fn owned<E: ?Sized + 'static>(&mut self, site: Site, f: impl Fn(&E) + 'static) -> Rc<dyn Fn(&E)> {
        in_owner(site, self.handler_owner(), f, InFork::Same(()))
    }

    /// A handler whose answer the engine acts on, with what a fork takes
    /// for it, stated here ([`InFork`]); `site` is its kind.
    fn answered<E: ?Sized + 'static, R: Default + Clone + 'static>(
        &mut self,
        site: Site,
        f: impl Fn(&E) -> R + 'static,
        fork: InFork<R>,
    ) -> Rc<dyn Fn(&E) -> R> {
        in_owner(site, self.handler_owner(), f, fork)
    }

    /// The owner of a handler given now, which the node records as its
    /// own: the instance rendering now, or its span's. Not generic.
    fn handler_owner(&mut self) -> Option<crate::reactive::OwnerId> {
        let owner = self
            .common
            .span
            .as_ref()
            .map_or_else(crate::component::handler_owner, |span| span.owner);
        self.common.handlers.owner = owner;
        owner
    }

    /// Called on a click (press and release on this node); bubbles to the
    /// nearest ancestor that has one.
    #[must_use]
    pub fn on_click(mut self, f: impl Fn(&ClickEvent) + 'static) -> Self {
        let f = self.owned(Site::Click, f);
        self.common.handlers.click = Some(then(self.common.handlers.click.take(), f));
        self
    }

    /// Called when the primary button goes down on this node.
    #[must_use]
    pub fn on_mouse_down(mut self, f: impl Fn(&ClickEvent) + 'static) -> Self {
        let f = self.owned(Site::MouseDown, f);
        self.common.handlers.mouse_down = Some(then(self.common.handlers.mouse_down.take(), f));
        self
    }

    /// Run `f` with each [`crate::motion::Stage`] this node reaches, after
    /// the layout pass that reached it: laid out (its entry animation
    /// starts), its entry animation ended (at once with none), left the tree
    /// (its exit animation starts), its exit ended (at once with none). The
    /// engine knows when each animation ends, the node's own and not its
    /// children's, under reduced motion too, so the four are exact (reka's
    /// `Presence` events). Leaving, the node keeps reporting, inert. Each
    /// given runs, in the order given.
    #[must_use]
    pub fn on_stage(mut self, f: impl Fn(crate::motion::Stage) + 'static) -> Self {
        let motion = Rc::make_mut(self.common.style.motion.get_or_insert_default());
        let f: Rc<dyn Fn(crate::motion::Stage)> = match motion.report.take() {
            Some(crate::motion::StageReport(before, _)) => Rc::new(move |stage| {
                before(stage);
                f(stage);
            }),
            None => Rc::new(f),
        };
        motion.report = Some(crate::motion::StageReport(f, crate::component::Owner::current()));
        self
    }

    /// Run `f` with the node's border box in layout space when it is placed.
    /// Scrolling alone does not re-fire the callback. Use
    /// [`crate::Placed::to_window`] when comparing with a window point.
    #[must_use]
    pub fn on_measured(mut self, f: impl Fn(&crate::Placed) + 'static) -> Self {
        let f = self.owned(Site::Measured, f);
        self.common.handlers.measured = Some(then(self.common.handlers.measured.take(), f));
        self
    }

    /// Called as the pointer or a finger presses on this node (or a child),
    /// moves and lifts: `Start`, `Move`s, then `End`, or `Cancel` once the
    /// node has been disabled ([`Self::disabled`]), made unavailable
    /// ([`Self::unavailable`]) or gone meanwhile. The node that started a
    /// drag gets its later phases wherever the pointer goes, followed by
    /// its path in the tree: in a list whose items come, go or move, key
    /// each item that takes drags ([`Self::key`]), as an unkeyed rebuild
    /// matches nodes by position (as Vue does) and the drag would follow
    /// whichever item came to its place.
    #[must_use]
    pub fn on_drag(mut self, f: impl Fn(&DragEvent) + 'static) -> Self {
        let f = self.owned(Site::Drag, f);
        self.common.handlers.drag = Some(then(self.common.handlers.drag.take(), f));
        self
    }

    /// Captured with the other nodes of `group`: a pointer that starts
    /// dragging or touching one of them captures them all, as one pointer
    /// captures one node, and another pointer pressing any of them
    /// meanwhile drags or touches nothing there.
    #[must_use]
    pub fn capture_group(mut self, group: crate::events::CaptureGroup) -> Self {
        self.common.handlers.capture_group = Some(group);
        self
    }

    /// Each pointer that presses it drags it and gets its raw touch, each
    /// its own from its start to its end (multi-touch). Without it, as in
    /// Chrome, the pointer that started a drag or a touch of the node has
    /// captured it: another pointer pressing it meanwhile gets nothing of
    /// it, so a control keeps one drag's state with no ownership of its own.
    #[must_use]
    pub fn multi_pointer(mut self) -> Self {
        self.common.handlers.multi_pointer = true;
        self
    }

    /// A finger drags it only after a long press: held still for
    /// [`crate::gesture::LONG_PRESS`], its drag starts where it was held
    /// (in place of [`Self::on_long_press`]) and follows the finger until
    /// it lifts; a finger that moves past [`crate::gesture::SLOP`] sooner
    /// scrolls, as on any node without a drag. A mouse or a pen drags it
    /// as it presses. This is how touch platforms tell a scroll from a
    /// drag on content that also scrolls: text selection on iOS and
    /// Android, Flutter's `ReorderableDelayedDragStartListener`,
    /// SortableJS's `delayOnTouchOnly`.
    #[must_use]
    pub fn drag_after_long_press(mut self) -> Self {
        self.common.handlers.drag_after_long_press = true;
        self
    }

    /// A finger drags it only along `axis`: one that mostly goes across it
    /// scrolls the page, as a slider or a carousel in a page of a phone
    /// lets it. A mouse or a pen drags it whichever way it goes.
    #[must_use]
    pub fn drag_along(mut self, axis: impl Fn() -> crate::style::Axis + 'static) -> Self {
        let axis = self.answered(
            Site::Drag,
            move |(): &()| Some(axis()),
            InFork::Refuse {
                site: "drag_along",
                inert: None,
            },
        );
        self.common.handlers.drag_along = Some(axis);
        self
    }

    /// Its drag ([`Self::on_drag`]) starts only from a finger that goes
    /// down within [`crate::gesture::EDGE`] of its `side` edge and pans
    /// away from that edge more than along it; such a pan drags it ahead
    /// of the nodes inside, their drags and their scrolling, as iOS's
    /// screen-edge pan (`UIScreenEdgePanGestureRecognizer`) takes the
    /// back swipe from a scroll view or a text selection under it. Any
    /// other press goes on as if it had no drag: a tap still lands on what
    /// is under the finger, a pan along the edge still scrolls, and a
    /// mouse or a pen never drags it. A navigation page that swipes back
    /// from its leading edge.
    #[must_use]
    pub fn edge_drag(mut self, side: Side) -> Self {
        self.common.handlers.edge_drag = Some(side);
        self
    }

    /// A finger that has scrolled something inside to its end and goes on
    /// toward `side` drags this node with the same pull
    /// ([`Div::on_drag`]), from where it got there: a bottom sheet with a
    /// list, `Side::Bottom`. Toward any other side the finger stays with
    /// what scrolls.
    #[must_use]
    pub fn takes_pan_past(mut self, side: Side) -> Self {
        self.common.handlers.pan_past = Some(side);
        self
    }

    /// Called with each key pressed while focus is inside this node; return
    /// `true` when handled.
    #[must_use]
    pub fn on_key_down(mut self, f: impl Fn(&KeyEvent) -> bool + 'static) -> Self {
        let f = self.answered(
            Site::KeyDown,
            f,
            InFork::Refuse {
                site: "on_key_down",
                inert: true,
            },
        );
        self.common.handlers.key_down = Some(or_consumed(self.common.handlers.key_down.take(), f));
        self
    }

    /// Called on release of a held key, along the current focused path and
    /// then the active layer's floor. Return `true` to stop propagation.
    /// Losing window focus releases its held keys in press order.
    #[must_use]
    pub fn on_key_up(mut self, f: impl Fn(&KeyEvent) -> bool + 'static) -> Self {
        let f = self.answered(
            Site::KeyUp,
            f,
            InFork::Refuse {
                site: "on_key_up",
                inert: true,
            },
        );
        self.common.handlers.key_up = Some(or_consumed(self.common.handlers.key_up.take(), f));
        self
    }

    /// Called with each key pressed in the window that the focused node
    /// and its ancestors did not take, wherever focus is (a document's
    /// `keydown` listener): a shortcut to a region (the toasts' F8). Return
    /// `true` when handled. A node below a modal layer is not told.
    /// Inside a [`Self::pointer_focus_scope`], the user must be in that
    /// scope: focus in it or in a scope nested in it, or, with nothing
    /// focused, the latest press there.
    #[must_use]
    pub fn on_window_key(mut self, f: impl Fn(&KeyEvent) -> bool + 'static) -> Self {
        let f = self.answered(
            Site::WindowKey,
            f,
            InFork::Refuse {
                site: "on_window_key",
                inert: true,
            },
        );
        self.common.handlers.window_key = Some(or_consumed(self.common.handlers.window_key.take(), f));
        self
    }

    /// Called when the secondary (right) button goes down on this node; bubbles.
    #[must_use]
    pub fn on_secondary_click(mut self, f: impl Fn(&ClickEvent) + 'static) -> Self {
        let f = self.owned(Site::SecondaryClick, f);
        self.common.handlers.secondary_click = Some(then(self.common.handlers.secondary_click.take(), f));
        self
    }

    /// Called with the files another app dropped on this node (a file
    /// dragged in from the Finder), as the web's `drop` event with its
    /// `dataTransfer.files`; bubbles to the nearest node that takes them.
    /// While files are dragged over the window, [`crate::environment::files_hovering`]
    /// holds: the platform tells no place until the drop.
    #[must_use]
    pub fn on_drop_files(mut self, f: impl Fn(&crate::events::FileDrop) + 'static) -> Self {
        let f = self.owned(Site::DropFiles, f);
        self.common.handlers.drop_files = Some(then(self.common.handlers.drop_files.take(), f));
        self
    }

    /// Called with `true` when the pointer enters this node and `false` when it leaves.
    #[must_use]
    pub fn on_hover(mut self, f: impl Fn(bool) + 'static) -> Self {
        let f = self.owned(Site::Hover, move |on: &bool| f(*on));
        let before = self.common.handlers.hover.take();
        self.common.handlers.hover = Some(Rc::new(move |event| {
            if let Some(b) = &before {
                b(event);
            }
            if let crate::events::HoverEvent::Boundary(on) = event {
                f(&on);
            }
        }));
        self
    }

    /// Called on each move of the pointer over this node (or a child), with
    /// where it is; [`Self::on_hover`] says when it leaves.
    #[must_use]
    pub fn on_pointer_move(mut self, f: impl Fn(&crate::events::PointerEvent) + 'static) -> Self {
        let f = self.owned(Site::PointerMove, f);
        self.common.handlers.pointer = Some(then(self.common.handlers.pointer.take(), f));
        self
    }

    /// Called with the wheel over this node (or a child); returns whether
    /// it consumed it. Consumed, it scrolls nothing above; declined, it goes
    /// on to the next handler or scroll container up (a field that steps
    /// only while focused). Over a node with one, the compositor hands the
    /// wheel to the UI thread instead of scrolling it itself (Chromium's
    /// wheel event handler region).
    #[must_use]
    pub fn on_wheel(mut self, f: impl Fn(&crate::events::WheelEvent) -> bool + 'static) -> Self {
        let f = self.answered(
            Site::Wheel,
            f,
            InFork::Refuse {
                site: "on_wheel",
                inert: true,
            },
        );
        self.common.handlers.wheel = Some(or_consumed(self.common.handlers.wheel.take(), f));
        self
    }

    /// Whether a primary press with the modifiers held focuses this node,
    /// asked when the press would focus it; refused, focus stays where it
    /// is (a `mousedown` whose default is prevented). Every press focuses
    /// a node without one.
    #[must_use]
    pub fn focus_on_press(mut self, f: impl Fn(&crate::events::Modifiers) -> bool + 'static) -> Self {
        let f = self.answered(
            Site::FocusOnPress,
            f,
            InFork::Refuse {
                site: "focus_on_press",
                inert: false,
            },
        );
        // Each one registered may refuse: it focuses when all allow it.
        self.common.handlers.press_focus = Some(match self.common.handlers.press_focus.take() {
            Some(before) => Rc::new(move |m| before(m) && f(m)),
            None => f,
        });
        self
    }

    /// A primary press on this node, not on a node inside it that takes
    /// focus, focuses what `f` returns, as a press on a node that takes
    /// focus focuses it; none (or a handle no node holds) leaves focus where
    /// it is. A box around segments focuses its first segment, as Chrome's
    /// date and time inputs do. It is focus, not an action: it runs on an
    /// unavailable node ([`Self::unavailable`]), whose own press handlers do
    /// not, and not on a disabled one.
    #[must_use]
    pub fn press_focuses(mut self, f: impl Fn() -> Option<crate::focus::FocusHandle> + 'static) -> Self {
        let f = self.answered(
            Site::PressFocuses,
            move |(): &()| f(),
            InFork::Refuse {
                site: "press_focuses",
                inert: None,
            },
        );
        // The first registered that names a focus has it.
        let before = self.common.handlers.press_focuses.take();
        self.common.handlers.press_focuses =
            Some(Rc::new(move || before.as_ref().and_then(|b| b()).or_else(|| f(&()))));
        self
    }

    /// Called when a touch or pen is held on this node (or a child) for
    /// [`crate::gesture::LONG_PRESS`] without moving past
    /// [`crate::gesture::SLOP`]; bubbles. With none, a long press runs the
    /// nearest [`Self::on_secondary_click`], as a platform opens a context
    /// menu on it.
    #[must_use]
    pub fn on_long_press(mut self, f: impl Fn(&ClickEvent) + 'static) -> Self {
        let f = self.owned(Site::LongPress, f);
        self.common.handlers.long_press = Some(then(self.common.handlers.long_press.take(), f));
        self
    }

    /// Hold a touch or pen `after` (not [`crate::gesture::LONG_PRESS`])
    /// before this node's [`Self::on_long_press`] runs: reka's context
    /// menu's `pressOpenDelay`. Read as the contact goes down.
    #[must_use]
    pub fn long_press_after(mut self, after: std::time::Duration) -> Self {
        self.common.handlers.long_press_after = Some(after);
        self
    }

    /// Called when a primary press (a mouse's, or a touch or pen's after its
    /// long press) that went down outside this node is released over it
    /// (or a child); bubbles to the nearest node with one. A press and
    /// release on the node itself is its click instead. A menu item picks
    /// on it: pressing a menubar trigger, dragging to an item and
    /// releasing picks it (reka's `MenuItem` `pointerup`).
    #[must_use]
    pub fn on_release(mut self, f: impl Fn(&ClickEvent) + 'static) -> Self {
        let f = self.owned(Site::Release, f);
        self.common.handlers.release = Some(then(self.common.handlers.release.take(), f));
        self
    }

    /// Called with each phase of the touch or pen contact that went down
    /// on this node (or a child), the first finger only, from `Started` to
    /// `Ended` or `Cancelled`, wherever it moves; bubbles to the nearest
    /// node with one, found as the contact goes down and kept until it
    /// lifts (a captured pointer). Disabled meanwhile ([`Self::disabled`]),
    /// the node gets `Cancelled` once and nothing after. The engine's
    /// gestures run as well: `Ended` is told
    /// after what the contact turned out to be (a tap's press and click)
    /// has run. A held button that repeats reads it (reka's
    /// `usePressedHold`).
    #[must_use]
    pub fn on_touch(mut self, f: impl Fn(&crate::events::TouchEvent) + 'static) -> Self {
        let f = self.owned(Site::Touch, f);
        self.common.handlers.touch = Some(then(self.common.handlers.touch.take(), f));
        self
    }

    /// Called with what an input method composes and commits while focus
    /// is on this node (or inside it, on a node that is not a text input):
    /// an input method may type into it (a pin's slot, a one-time code), its
    /// candidates placed at the focused node. A text input composes by
    /// itself and does not call it.
    #[must_use]
    pub fn on_ime(mut self, f: impl Fn(&crate::events::ImeEvent) + 'static) -> Self {
        let f = self.owned(Site::Ime, f);
        self.common.handlers.ime = Some(then(self.common.handlers.ime.take(), f));
        self
    }

    /// Where in its box an input method composing into it through
    /// [`Self::on_ime`] places its candidates: `f` is given the node's box
    /// and returns the part of it, in the same coordinates, the composition
    /// sits on (a grid's cursor cell). Asked each frame; without it the
    /// candidates go by the whole box.
    #[must_use]
    pub fn ime_area(mut self, f: impl Fn(crate::Bounds) -> crate::Bounds + 'static) -> Self {
        let f = self.answered(
            Site::Ime,
            move |b: &crate::Bounds| Some(f(*b)),
            InFork::Refuse {
                site: "ime_area",
                inert: None,
            },
        );
        self.common.handlers.ime_area = Some(f);
        self
    }

    /// Make this node the region of a floating layer the engine keeps
    /// (ADR-0024): presses and focus outside it, Escape and scrolls ask
    /// `layer`'s owner to close it, a modal one blocks what is below, and
    /// its focus scope keeps focus. Give it to the node a [`deferred`]
    /// subtree dismisses as (a dialog's content, not its overlay). With a
    /// focus scope it takes focus itself as a last resort (no Tab stop).
    #[must_use]
    pub fn layer<M>(mut self, layer: impl crate::value::IntoValue<crate::Layer, M>) -> Self {
        match layer.into_value() {
            crate::value::Value::Fixed(layer) => {
                self.common.layer_read = None;
                self.common.handlers.layer = Some(Rc::new(layer));
            }
            crate::value::Value::Bound(read) => {
                self.common.handlers.layer = None;
                self.common.layer_read = Some(Rc::new(crate::layer::BoundLayer {
                    owner: crate::component::handler_owner(),
                    read: Rc::new(move || Rc::new(read())),
                }));
            }
        }
        self
    }

    /// Make this node and its subtree inert (HTML's `inert`), the deferred
    /// subtrees declared in it included: nothing in it is hit by the
    /// pointer, takes focus, is a layer, or is read by a screen reader. It
    /// still lays out and paints.
    #[must_use]
    pub fn inert<M>(self, inert: impl crate::value::IntoValue<bool, M>) -> Self {
        self.attr("inert", inert, |a, v| a.inert = v)
    }

    /// Make this node and its subtree dormant: laid out but not shown
    /// (not painted, hit, focused, given keys or read by a screen reader),
    /// and still members of their lists ([`crate::Members`]), which their
    /// owner walks while they sleep: a closed select's options (typeahead
    /// and the arrows choose among them), a carousel's slides out of view.
    /// A member hidden for any other reason (`invisible`, inert, an inline
    /// a clamp hides) is in no list, its owner's included.
    #[must_use]
    pub fn dormant<M>(self, dormant: impl crate::value::IntoValue<bool, M>) -> Self {
        self.attr("dormant", dormant, |a, v| a.dormant = v)
    }

    /// A component's own dormancy condition. Its subtree sleeps when this
    /// condition or the caller's [`Self::dormant`] value is true. Each setter
    /// owns its own value, in either order.
    #[must_use]
    pub fn dormant_when<M>(self, dormant: impl crate::value::IntoValue<bool, M>) -> Self {
        self.attr("dormant_when", dormant, |a, v| a.dormant_when = v)
    }

    /// Name this node for other nodes' relations to it. A binding can
    /// change or clear the reference while the node stays mounted.
    #[must_use]
    pub fn node_ref<M>(self, node: impl crate::value::IntoValue<Option<crate::access::NodeRef>, M>) -> Self {
        self.attr("node_ref", node, |a, v| a.semantics.node = v)
    }

    /// Activate the current carrier of `control` when this label is clicked.
    /// Pair with `labelled_by` on the control for its accessible name.
    #[must_use]
    pub fn label_for(mut self, control: crate::NodeRef) -> Self {
        self.common.handlers.label_for = Some(control);
        self
    }

    /// Set the relation `name` to the targets `to` gives, as each relation
    /// setter does. The list is built in call order: a fixed call appends
    /// its targets; a closure replaces everything before it with what it
    /// gives; a fixed call after a closure appends to what the closure
    /// gives. So `controls(a).controls(|| vec![b]).controls(c)` is `[b, c]`.
    fn relation<M>(
        mut self,
        name: &'static str,
        to: impl crate::value::IntoValue<Targets, M>,
        list: fn(&mut Attrs) -> &mut Targets,
        set: fn(&mut Attrs, Targets),
    ) -> Self {
        match to.into_value() {
            crate::value::Value::Fixed(v) => match self.common.bound_read::<Targets>(name) {
                Some(before) => {
                    let read = move || {
                        let mut all = before();
                        all.extend(v.iter().cloned());
                        all
                    };
                    self.common.bind(name, Rc::new(read), set);
                }
                None => list(&mut self.common.attrs).extend(v),
            },
            crate::value::Value::Bound(read) => self.common.bind(name, read, set),
        }
        self
    }

    /// The nodes whose text names this one (`aria-labelledby`): one target,
    /// several, or a closure giving them (`Self::relation`'s rule: fixed
    /// calls add up, a closure gives the whole list).
    #[must_use]
    pub fn labelled_by<M>(self, to: impl crate::value::IntoValue<Targets, M>) -> Self {
        self.relation(
            "labelled_by",
            to,
            |a| &mut a.semantics.relations.labelled_by,
            |a, v| a.semantics.relations.labelled_by = v,
        )
    }

    /// The nodes whose text describes this one (`aria-describedby`), as
    /// [`Self::labelled_by`] takes them.
    #[must_use]
    pub fn described_by<M>(self, to: impl crate::value::IntoValue<Targets, M>) -> Self {
        self.relation(
            "described_by",
            to,
            |a| &mut a.semantics.relations.described_by,
            |a, v| a.semantics.relations.described_by = v,
        )
    }

    /// The nodes this one controls (`aria-controls`: a trigger's popup), as
    /// [`Self::labelled_by`] takes them.
    #[must_use]
    pub fn controls<M>(self, to: impl crate::value::IntoValue<Targets, M>) -> Self {
        self.relation(
            "controls",
            to,
            |a| &mut a.semantics.relations.controls,
            |a, v| a.semantics.relations.controls = v,
        )
    }

    /// The nodes this one owns though they are elsewhere in the tree
    /// (`aria-owns`), as [`Self::labelled_by`] takes them.
    #[must_use]
    pub fn owns<M>(self, to: impl crate::value::IntoValue<Targets, M>) -> Self {
        self.relation(
            "owns",
            to,
            |a| &mut a.semantics.relations.owns,
            |a, v| a.semantics.relations.owns = v,
        )
    }

    /// The descendant that is active while this node keeps focus
    /// (`aria-activedescendant`: a listbox's highlighted option): a value
    /// or a closure, as an `aria_*` setter takes.
    #[must_use]
    pub fn active_descendant<M>(self, node: impl crate::value::IntoValue<Option<crate::access::NodeRef>, M>) -> Self {
        self.attr("active_descendant", node, |a, v| {
            a.semantics.relations.active_descendant = v;
        })
    }

    /// Publish a virtual listbox's total option count and active descendant
    /// from the same data snapshot.
    #[must_use]
    pub fn virtual_listbox_state(self, state: impl Fn() -> (usize, Option<crate::access::NodeRef>) + 'static) -> Self {
        self.attr("active_descendant", state, Attrs::listbox_state)
    }
}

impl Div {
    /// Compute intrinsic widths as if this box had no children.
    /// Its children still lay out at the box's used width and determine its content height.
    #[must_use]
    pub fn width_ignores_content(mut self) -> Self {
        self.common.width_ignores_content = true;
        self
    }

    /// Keep this scroll container's offset in `handle`, which reads its
    /// layout and moves it. A box of children only: a text input's offset
    /// has one owner, its field ([`crate::TextField`]), so it has no such
    /// method:
    ///
    /// ```compile_fail,E0599
    /// use gui::{ScrollHandle, TextField, text_input};
    /// let _ = text_input(&TextField::new("")).track_scroll(&ScrollHandle::new());
    /// ```
    #[must_use]
    pub fn track_scroll(mut self, handle: &ScrollHandle) -> Self {
        self.common.scroll = Some(*handle);
        self
    }

    /// [`Self::track_scroll`], with what this render built the children
    /// from (the rows a virtual list chose): handed to the handle's hook
    /// after each layout of the frame, where state is written, so the
    /// render that chose it writes nothing (a render is pure, ADR-0013).
    #[must_use]
    pub(crate) fn track_scroll_built(mut self, handle: &ScrollHandle, built: Rc<dyn std::any::Any>) -> Self {
        self.common.scroll = Some(*handle);
        self.common.scroll_built = Some(built);
        self
    }

    /// Append one child after the box's existing children.
    #[must_use]
    pub fn child(mut self, child: impl IntoElement) -> Self {
        self.kind.push(child.into_element());
        self
    }

    /// Append the supplied children in iterator order.
    #[must_use]
    pub fn children<E: IntoElement>(mut self, children: impl IntoIterator<Item = E>) -> Self {
        self.kind.extend(children.into_iter().map(IntoElement::into_element));
        self
    }
}

impl Text {
    text_annotations!();

    /// Round the paragraph's intrinsic shaped width up to a whole logical pixel.
    /// Supplied widths and line metrics stay unchanged.
    #[must_use]
    pub fn width_rounds_up(mut self) -> Self {
        self.kind.width_rounds_up = true;
        self
    }

    fn check_static_spans(&self) {
        if self.kind.bound.is_some() {
            crate::engine::go_on(Box::new(String::from(
                "gui: span/spans cannot append to text_spans; the paragraph already has a content source",
            )));
        }
    }

    /// Append `span` to the paragraph: plain text, or a [`span`] styled on its own.
    #[must_use]
    pub fn span(mut self, span: impl Into<Span>) -> Self {
        self.check_static_spans();
        let span = span.into();
        let index = self.kind.span_count;
        self.kind.span_count = index.saturating_add(1);
        if span.plain() {
            self.kind.content.push_str(&span.content);
        } else {
            let span = span.append(&mut self.kind.content, crate::component::handler_owner(), index);
            self.kind.children.extend(span.node.iter().cloned());
            self.kind.spans.push(span);
        }
        self
    }

    /// Append each of `spans`, in order.
    #[must_use]
    pub fn spans<S: Into<Span>>(self, spans: impl IntoIterator<Item = S>) -> Self {
        self.check_static_spans();
        spans.into_iter().fold(self, Self::span)
    }

    /// Append `child` to the paragraph as an atomic inline (CSS
    /// `inline-flex`, `inline-block`: a button in a `<p>`): laid out at its
    /// shrink-to-fit width, it takes its size in the line, wraps with the
    /// words around it, and sits on the baseline by its own first baseline
    /// (its bottom margin edge when it has none); the line grows to hold
    /// it. It is a node of its own below the paragraph, hit, focused,
    /// painted and read as any child is. It stands on a
    /// [`crate::text::OBJECT`] in the content, which no reader or copy
    /// sees; a paragraph whose content is bound ([`text_bound`]) holds none.
    #[must_use]
    pub fn child(mut self, child: impl IntoElement) -> Self {
        self.kind.objects.push(self.kind.content.len());
        self.kind.content.push(crate::text::OBJECT);
        self.kind.children.push(child.into_element());
        self
    }

    /// Append each of `children` as [`Self::child`] does, in order.
    #[must_use]
    pub fn children<E: IntoElement>(self, children: impl IntoIterator<Item = E>) -> Self {
        children.into_iter().fold(self, Self::child)
    }
}

impl IconElement {
    /// Line width in the icon's 24-unit grid (lucide's default is 2): a
    /// value, or a closure bound to the node's paint.
    #[must_use]
    pub fn stroke_width<M>(mut self, width: impl crate::value::IntoValue<f32, M>) -> Self {
        let (style, bindings) = self.style_and_bindings();
        crate::value::set(
            style,
            bindings,
            crate::value::Fields::of(&[crate::value::Field::StrokeWidth]),
            width,
            |s, v| s.stroke_width = v,
        );
        self
    }
}

impl TextInput {
    text_annotations!();

    /// Supply the placeholder displayed while the field is empty.
    #[must_use]
    pub fn placeholder<M>(mut self, text: impl crate::value::IntoValue<String, M>) -> Self {
        input_setting(&mut self.kind.placeholder, &mut self.kind.bindings.placeholder, text);
        self
    }

    /// The placeholder's colour (`::placeholder { color }`): a value, or
    /// a closure bound to the node's paint.
    #[must_use]
    pub fn placeholder_color<M>(mut self, color: impl crate::value::IntoValue<Option<Color>, M>) -> Self {
        let (style, bindings) = self.style_and_bindings();
        crate::value::set(
            style,
            bindings,
            crate::value::Fields::of(&[crate::value::Field::PlaceholderColor]),
            color,
            |s, v| s.placeholder_color = v,
        );
        self
    }

    /// What is painted behind selected text (`::selection { background }`):
    /// a value, or a closure bound to the node's paint.
    #[must_use]
    pub fn selection_color<M>(mut self, color: impl crate::value::IntoValue<Option<Color>, M>) -> Self {
        let (style, bindings) = self.style_and_bindings();
        crate::value::set(
            style,
            bindings,
            crate::value::Fields::of(&[crate::value::Field::SelectionColor]),
            color,
            |s, v| s.selection_color = v,
        );
        self
    }

    /// Paint the value in these colours, line by line (syntax colours), in
    /// place of the text's own: a value, or a closure bound to the node's
    /// paint. What an input method is composing keeps the text's colour.
    #[must_use]
    pub fn line_colors<M>(mut self, colors: impl crate::value::IntoValue<Option<crate::LineColors>, M>) -> Self {
        input_setting(&mut self.kind.line_colors, &mut self.kind.bindings.line_colors, colors);
        self
    }

    /// Wrap lines and take Enter as a newline (a textarea).
    #[must_use]
    pub fn multiline(self) -> Self {
        self.multiline_when(true)
    }

    /// Bind wrapping and Enter handling on a mounted field.
    #[must_use]
    pub fn multiline_when<M>(mut self, multiline: impl crate::value::IntoValue<bool, M>) -> Self {
        input_setting(&mut self.kind.multiline, &mut self.kind.bindings.multiline, multiline);
        self
    }

    /// What the input holds (`type`); a [`InputType::Password`] shows bullets.
    #[must_use]
    pub fn input_type<M>(mut self, input_type: impl crate::value::IntoValue<InputType, M>) -> Self {
        input_setting(&mut self.kind.mode.input_type, &mut self.kind.bindings.kind, input_type);
        self
    }

    /// Let the value be selected and copied but not edited (`readonly`).
    #[must_use]
    pub fn read_only<M>(self, read_only: impl crate::value::IntoValue<bool, M>) -> Self {
        self.aria_readonly(read_only)
    }
}

/// A box (`<div>`): block layout until `.display(Display::Flex)` or `.display(Display::Grid)`.
#[must_use]
pub fn div() -> Div {
    Node::new(Vec::new(), Style::default())
}

/// A paragraph in the content style provided to it ([`crate::style::ContentStyle`]);
/// [`Text::span`] adds more to it.
#[must_use]
pub fn text(content: impl Into<String>) -> Text {
    Node::new(
        TextSpec {
            width_rounds_up: false,
            content: content.into(),
            bound: None,
            bound_owner: None,
            spans: Vec::new(),
            span_count: 0,
            children: Vec::new(),
            objects: Vec::new(),
        },
        Style::default(),
    )
}

/// A paragraph whose content `f` gives when it is laid out: a signal `f`
/// reads changes the text without rendering the instance that built it
/// (Vue Vapor's and Leptos' text bindings).
#[must_use]
#[track_caller]
pub fn text_bound(f: impl Fn() -> String + 'static) -> Text {
    text_spans(move || vec![span(f())])
}

/// A retained paragraph whose layout reads `f`. Span keys keep queued input attached
/// across edits. The binding supplies all content, so appending static spans is a fault.
#[must_use]
#[track_caller]
pub fn text_spans(f: impl Fn() -> Vec<Span> + 'static) -> Text {
    let site = std::panic::Location::caller();
    let component = crate::component::current_name();
    let mut t = text("");
    t.kind.bound_owner = crate::component::handler_owner();
    t.kind.bound = Some(Rc::new(move || match crate::engine::attempt(&f) {
        Ok(runs) => runs,
        Err(failed) => failed
            .contextualize(format_args!("gui: text_spans in `{component}` at {site}"))
            .go_on(),
    }));
    t
}

/// A lucide icon, as large as the `icon_size` provided to it (16px at the
/// root), and not shrinking.
#[must_use]
pub fn icon(icon: Icon) -> IconElement {
    Node::new(IconSpec { icon }, Style::default()).flex_shrink(0.0)
}

/// A text box editing `field`, focusable through the field's handle.
#[must_use]
pub fn text_input(field: &TextField) -> TextInput {
    let focus = field.focus;
    Node::new(
        InputSpec {
            field: *field,
            placeholder: String::new(),
            multiline: false,
            mode: InputMode::default(),
            line_colors: None,
            bindings: InputReads::default(),
        },
        Style::default(),
    )
    .track_focus(focus)
    .cursor(crate::style::Cursor::Text)
    // A browser's own `input, textarea { text-align: start }`: a field
    // starts its text at its start edge in a centred parent too.
    .text_align(crate::style::TextAlign::Left)
}

/// Vector `figures` drawn in the node's box (give it a size).
#[must_use]
pub fn figures(figures: Vec<Figure>) -> Figures {
    Node::new(figures, Style::default())
}

/// What `make` returns, drawn in the node's box (give it a size). `make`
/// runs where the node is laid out, tracked as a bound style or text is
/// (ADR-0013): a signal it read changing makes it run again and records
/// the node's chunk alone, without rendering the instance that built it.
#[must_use]
pub fn drawing(make: impl Fn() -> crate::chunk::Drawing + 'static) -> Drawn {
    Node::new(DrawSpec { make: Rc::new(make) }, Style::default())
}

/// `source` scaled to cover the node's box, clipped to its corners.
#[must_use]
pub fn image(source: ImageSource) -> Image {
    Node::new(source, Style::default())
}

/// Place `child` in its declared slot with [`Positioning::InFlow`] or on a layer.
#[must_use]
pub fn deferred(positioning: Positioning, child: impl IntoElement) -> Deferred {
    Deferred {
        positioning,
        bound: None,
        placed: None,
        anchor: LayerAnchor::Declarer,
        tab_after: TabTarget::Default,
        child: child.into_element(),
    }
}

/// Position `child` from a value or tracked closure. Switching to or from
/// [`Positioning::InFlow`] moves the mounted content between its parent's
/// layout and a layer, preserving its state and focus.
///
/// The layer root tracks the closure's reads. A changed dependency schedules
/// a frame and invalidates that root's placement.
#[must_use]
pub fn deferred_at<M>(positioning: impl crate::value::IntoValue<Positioning, M>, child: impl IntoElement) -> Deferred {
    match positioning.into_value() {
        crate::value::Value::Fixed(p) => deferred(p, child),
        crate::value::Value::Bound(f) => Deferred {
            bound: Some(f),
            ..deferred(Positioning::Fill, child)
        },
    }
}

/// Anything that renders to an element; implement it for a component struct.
pub trait View {
    /// Describe the element shown by this renderable value.
    fn render(&self) -> Element;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{NodeRef, Scenario, Signal};

    #[test]
    fn a_retained_nodes_ref_can_change_clear_and_recover_from_a_panicking_read() {
        let first = NodeRef::new();
        let second = NodeRef::new();
        let step = Signal::new(0_u8);
        let mut s = Scenario::measuring(
            move || {
                div()
                    .child(div().role(Role::Button).aria_label("A").controls(first))
                    .child(div().role(Role::Button).aria_label("B").controls(second))
                    .child(
                        div()
                            .role(Role::Button)
                            .aria_label("target")
                            .node_ref(move || match step.get() {
                                0 => Some(first),
                                1 => Some(second),
                                2 => panic!("ref read failed"),
                                _ => None,
                            }),
                    )
            },
            100,
            100,
            1.0,
        )
        .expect("scenario");
        let relations = |s: &mut Scenario| {
            let tree = s.pipeline_mut().access_tree(1.0, "refs");
            let node = |label: &str| {
                tree.nodes
                    .iter()
                    .find(|(_, n)| n.label() == Some(label))
                    .expect("button")
            };
            let id = node("target").0;
            (id, node("A").1.controls().to_vec(), node("B").1.controls().to_vec())
        };
        s.settle().expect("settled");
        let initial = relations(&mut s);
        let id = initial.0;
        assert_eq!(initial, (id, vec![id], vec![]));
        s.act("move ref", || step.set(1));
        s.settle().expect("settled");
        assert_eq!(relations(&mut s), (id, vec![], vec![id]));
        s.act("fault", || step.set(2));
        let failed = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| s.settle()));
        assert!(failed.is_err());
        assert_eq!(relations(&mut s), (id, vec![], vec![id]), "last good ref");
        s.act("clear ref", || step.set(3));
        s.settle().expect("settled");
        assert_eq!(relations(&mut s), (id, vec![], vec![]));
    }
}
