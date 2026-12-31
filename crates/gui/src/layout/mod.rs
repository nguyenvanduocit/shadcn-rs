//! From an element tree to a [`Frame`]: every node's box in window pixels,
//! what it paints, and what it does when acted on.
//!
//! Layout runs on a tree kept across frames ([`LayoutTree`], ADR-0014): each
//! pass patches it from the resolved element tree by identity (place, key
//! and kind), compares each node's layout style and content with what it
//! held, and lays out again only what changed, Taffy's algorithms reading
//! the tree through its low-level traits ([`engine`]). Interactive state
//! from the last frame (hover, press, focus, scroll offsets) is applied
//! first: each node's [`Interaction`](crate::Interaction) flags written
//! before its bindings run, and its scroll offsets. [`Deferred`] subtrees are laid
//! out afterwards, each on a layer of its own (a root of its own), placed
//! against their anchor and kept inside the window.

#[cfg(any(test, feature = "testing"))]
pub mod boxstyle;
#[cfg(not(any(test, feature = "testing")))]
pub(crate) mod boxstyle;
#[path = "engine/api.rs"]
pub mod engine;
mod leaf;

mod attrs;
mod binding;
mod changes;
mod field;
mod frame;
mod identity;
pub mod lay;
mod layers;
mod patch;
mod place;
mod reading;
#[cfg(debug_assertions)]
pub(crate) mod referee;
mod state;
pub mod table;
mod write;

use crate::hash::{Map, Set};
use std::rc::Rc;
use std::sync::Arc;

#[cfg(any(test, feature = "testing"))]
pub use boxstyle::BoxStyle;
#[cfg(not(any(test, feature = "testing")))]
pub(crate) use boxstyle::BoxStyle;
pub use boxstyle::Len;
#[cfg(any(test, feature = "testing"))]
pub use engine::Schedule;
#[cfg(not(any(test, feature = "testing")))]
use engine::Schedule;
pub use engine::{Asks, Stats};
pub use lay::{Lay, Reverse, column, row, stack};
#[cfg(any(test, feature = "testing"))]
pub use leaf::ImageMeasure;
#[cfg(not(any(test, feature = "testing")))]
pub(crate) use leaf::ImageMeasure;
pub use leaf::Leaf;
#[cfg(feature = "testing")]
pub use patch::{BrokenLeafChanged, break_leaf_changed};

pub(crate) use attrs::{AttrBound, attr_def};
pub(crate) use changes::SlotChange;
pub(crate) use changes::{Changed, ReadAt, Since};
pub(crate) use field::{FieldSettled, caret_reveal, field_reach, input_text};
pub(crate) use frame::ScopeChain;
pub(crate) use frame::SpanTarget;
pub(crate) use frame::check_without_walk_count;
#[cfg(test)]
pub(crate) use frame::walk_visits;
pub use frame::{Behaviour, Content, Frame, FrameNode, Moving, Placed, Scroll};
#[cfg(any(test, feature = "testing"))]
pub use frame::{Layer, Look};
#[cfg(not(any(test, feature = "testing")))]
pub(crate) use frame::{Layer, Look};
pub(crate) use identity::Slot;
pub(crate) use reading::Reading;
pub(crate) use state::{ByScroller, ScrollId};
pub(crate) use write::{index_step, publication_step};

/// The deepest element tree `gui` takes: Chromium's HTML parser nests no
/// deeper (`kMaximumHTMLParserDOMTreeDepth`). Building, laying out and
/// painting a node recurse into its children, so the threads that run them
/// get a stack sized for it ([`STACK`]).
pub const MAX_TREE_DEPTH: usize = 512;

/// The stack of the UI thread and of the layout workers: room for a tree
/// [`MAX_TREE_DEPTH`] deep in a debug build (the deepest frame measured, a
/// level of build, layout and paint, is under 40 KB there), twice over. It
/// is address space: pages are committed only as the stack reaches them.
pub const STACK: usize = 64 << 20;

use crate::color::Color;
use crate::edit::TextField;
use crate::element::{Deferred, Element, Handler, InputMode, Positioning};
use crate::focus::FocusId;
use crate::geometry::{Bounds, NodeId, NodePath, PathSeg};
use crate::icon::Icon;
use crate::motion::Motion;
use crate::style::{ContentStyle, Display, Edges, Effects, Overflow, Position, ResolvedText, Ring, Style};
use crate::text::{InlineSlot, Run, TextSystem};

use binding::{DrawBinding, StyleBinding, TextBinding, Tracker};
use place::ChildPlacement;

/// A node of the retained tree.
#[cfg(any(test, feature = "testing"))]
pub type Node = engine::Node<BoxStyle, Leaf>;
#[cfg(not(any(test, feature = "testing")))]
pub(crate) type Node = engine::Node<BoxStyle, Leaf>;

/// The interactive state a frame is built with.
#[derive(Clone, Debug, Default)]
pub struct UiState {
    /// Nodes that receive hover styles in this frame.
    pub hovered: Set<NodeId>,
    /// Nodes that receive pressed styles in this frame.
    pub active: Set<NodeId>,
    /// Those of them a finger's press lights up as the pointer over them
    /// does ([`crate::Interaction::hovered`]).
    pub(crate) touched: Set<NodeId>,
    /// The offsets of the scroll containers without a handle, by identity
    /// ([`ScrollId`]), exactly ([`crate::compositor::motion`]).
    pub(crate) scroll: ByScroller<crate::compositor::motion::Exact>,
    /// How many times the UI set each of those offsets itself (its wheel),
    /// not taking in the compositor's scroll (ADR-0015).
    pub(crate) scroll_generation: ByScroller<u64>,
    /// Focus identity used when resolving this frame's styles.
    pub focused: Option<FocusId>,
    /// Where the focused node lies (it and its ancestors, and its layer) in
    /// the frame the next is built over, found once from the focus owner
    /// before a pass descends ([`crate::interact::InputState::sync_focus`]):
    /// what `focus_within` is decided by, the same for a live pass and a
    /// cold one. Focus within a node is focus at or below it in the same layer.
    pub(crate) focus_at: Option<FocusAt>,
    /// Whether the current focus owner receives focus-visible styling.
    pub focus_visible: bool,
    /// Device pixels per logical pixel: scroll offsets move content by
    /// whole device pixels (ADR-0020). Zero leaves them as they are.
    pub scale: f32,
    /// What the system draws over each edge of the window
    /// ([`crate::environment::safe_area`]): no anchored layer goes there.
    pub(crate) safe_area: crate::Edges<f32>,
}

/// Where the focused node lies ([`UiState::focus_at`]): its id and its
/// ancestors' within its layer, innermost first, taken once as focus moves
/// (ADR-0026: "is below" is a walk of parent links, made once here, not
/// per node), and its layer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct FocusAt {
    pub(crate) chain: Rc<[NodeId]>,
    pub(crate) layer: u64,
}

impl FocusAt {
    /// Node `i` of `frame` and its ancestors.
    pub(crate) fn of(frame: &Frame, i: usize) -> Option<Self> {
        frame.node(i)?;
        let layer = frame.layer_identity(i);
        let chain: Rc<[NodeId]> = frame.ancestors(i).filter_map(|k| frame.node(k).map(|n| n.id)).collect();
        Some(Self { chain, layer })
    }

    /// Whether `at` is where node `i` of `frame` (`None`: no node) lies, as
    /// [`Self::of`] would take it, walked with nothing allocated: asked
    /// every pass, it is taken anew only when focus moved.
    pub(crate) fn same(at: Option<&Self>, frame: &Frame, i: Option<usize>) -> bool {
        let Some(i) = i.filter(|&i| frame.node(i).is_some()) else {
            return at.is_none();
        };
        let Some(at) = at else { return false };
        let mut chain = at.chain.iter();
        frame.layer_identity(i) == at.layer
            && frame
                .ancestors(i)
                .filter_map(|k| frame.node(k).map(|n| n.id))
                .all(|id| chain.next() == Some(&id))
            && chain.next().is_none()
    }

    /// Whether focus is at or below node `id` in `layer`.
    pub(crate) fn within(&self, id: NodeId, layer: u64) -> bool {
        self.layer == layer && self.chain.contains(&id)
    }
}

impl UiState {
    /// Whether a scroll was written since the last layout pass.
    fn scrolled(&self) -> bool {
        !self.scroll.changed.with(|c| c.is_empty()) || !self.scroll_generation.changed.with(|c| c.is_empty())
    }

    /// Scroll container `id` (without a handle) at `offset`: what another
    /// instance left at its path goes, so a path holds one entry.
    pub(crate) fn set_scroll(&mut self, id: ScrollId, pos: crate::compositor::motion::Exact) {
        self.scroll.insert(id, pos);
    }
}

/// What a node draws, as the frame will hold it.
enum Pending {
    None,
    Text { content: Arc<str>, runs: Rc<[Run]> },
    Icon { icon: Icon, stroke_width: f32 },
    Input(Box<PendingInput>),
    Figures(Vec<crate::figure::Figure>),
    Drawn(crate::chunk::Drawing),
    Image(crate::image::ImageSource),
}

struct PendingInput {
    field: TextField,
    /// What it shows, made as it resolved ([`crate::edit::Shown`]).
    shown: crate::edit::Shown,
    /// The byte range of `shown`'s text an input method is composing.
    preedit: Option<(usize, usize)>,
    /// A finger selected what is selected: its ends have handles.
    handles: bool,
    placeholder: Arc<str>,
    placeholder_color: Option<Color>,
    selection_color: Option<Color>,
    line_colors: Option<crate::LineColors>,
    multiline: bool,
    mode: InputMode,
}

/// A field value changed by a mark getter after the frame sampled it.
/// Later passes of the same presentation and its cold rebuild use this input.
#[derive(Clone)]
struct MarkWrite {
    frame: u32,
    shown: crate::edit::Shown,
    preedit: Option<(usize, usize)>,
    value: crate::edit::RangeValue,
}

/// What the text field of a leaving copy showed as it left, and goes on
/// showing while its exit plays, whatever is typed in the field since.
#[derive(Clone)]
struct FrozenInput {
    shown: crate::edit::Shown,
    preedit: Option<(usize, usize)>,
    value: Option<crate::edit::RangeValue>,
}

impl FrozenInput {
    /// What `content` shows, of a leaving copy that showed something.
    fn of(
        common: &crate::element::Common,
        content: &Pending,
        annotations: Option<&place::Annotations>,
    ) -> Option<Self> {
        match content {
            Pending::Input(input) if common.held_by.is_some() => Some(Self {
                shown: input.shown.clone(),
                preedit: input.preedit,
                value: annotations.and_then(|a| a.value.clone()),
            }),
            _ => None,
        }
    }
}

/// What a retained node needs before the frame is right again (ADR-0013's
/// phases on the retained tree): its own, and as a summary of its subtree,
/// so a pass walks only the paths that lead to work.
mod need {
    /// Resolve its style and content again (a binding or a signal its
    /// patch read changed, its hover or focus changed, its motion moves).
    pub(super) const RESOLVE: u8 = 1;
    /// Write its frame node again (a scroll offset or a signal placing it
    /// read changed, or it was resolved again).
    pub(super) const PLACE: u8 = 2;
    /// Visit it each pass (it joins a list, or holds a deferred subtree):
    /// work a clean pass still does.
    pub(super) const VISIT: u8 = 4;
}

/// Node and phase marks that signal writes left for the next pass: the
/// tree's world's (review r18, decision 2), so no check marks a live tree.
/// Each with the cause of the write that made it (ADR-0051 §3.2: what
/// runs as a tracker's mark runs for its tracker's first mark).
type Marks = Rc<MarkLog>;

/// A tree's marks, read as the list they are, and the nodes a mark asks
/// for no frame for (ADR-0062).
#[derive(Default)]
struct MarkLog {
    marks: crate::engine::WorldRefCell<Vec<(u32, u8, crate::profile::Cause)>>,
    /// The nodes a hidden node (`display: none`) holds, the hidden node
    /// itself left out: no observer reaches one, so a write its bindings
    /// read is marked and asks for no frame. The mark waits in the list,
    /// taken by the next pass, which the write that shows the hidden node
    /// asks for. Only ever too small: a node shown that is in it would
    /// show a stale value, one hidden that is not in it costs a frame.
    unseen: crate::engine::WorldRefCell<Set<u32>>,
    /// The dormant nodes whose bound styles only colour what they paint
    /// ([`binding::StyleBinding::paints_only`]): a dormant node is laid
    /// out and not painted, so a write those styles read asks for no frame
    /// either. Each node's own resolve puts it in or takes it out, and a
    /// node whose dormancy changes resolves. Only ever too small, as
    /// `unseen` is.
    unshown: crate::engine::WorldRefCell<Set<u32>>,
}

impl std::ops::Deref for MarkLog {
    type Target = crate::engine::WorldRefCell<Vec<(u32, u8, crate::profile::Cause)>>;

    fn deref(&self) -> &Self::Target {
        &self.marks
    }
}

impl MarkLog {
    fn new() -> Self {
        Self {
            marks: crate::engine::WorldRefCell::new("a layout tree's marks (`LayoutTree::marks`)", Vec::new()),
            unseen: crate::engine::WorldRefCell::new("the nodes a layout tree's hidden nodes hold", Set::default()),
            unshown: crate::engine::WorldRefCell::new("a layout tree's dormant nodes that only paint", Set::default()),
        }
    }

    /// Whether a mark of node `u`'s bound styles asks for no frame; it
    /// does ask while the set is written.
    fn is_unshown(&self, u: u32) -> bool {
        self.unshown.try_with(|s| s.contains(&u)).unwrap_or(false)
    }

    /// Node `u` is dormant with styles that only paint, or no longer.
    /// Nothing is written when it is as it was: most nodes never are.
    fn set_unshown(&self, u: u32, unshown: bool) {
        if self.is_unshown(u) != unshown {
            self.unshown.try_with_mut(|s| {
                if unshown {
                    s.insert(u);
                } else {
                    s.remove(&u);
                }
            });
        }
    }

    /// Whether a mark of node `u` asks for no frame; it does ask while the
    /// set is written.
    fn is_unseen(&self, u: u32) -> bool {
        self.unseen.try_with(|s| s.contains(&u)).unwrap_or(false)
    }

    /// Node `u` is held by a hidden node from now on, or no longer.
    /// Nothing is written when it is as it was.
    fn set_unseen(&self, u: u32, unseen: bool) {
        if self.is_unseen(u) != unseen {
            self.unseen.try_with_mut(|s| {
                if unseen {
                    s.insert(u);
                } else {
                    s.remove(&u);
                }
            });
        }
    }

    /// No node is held by a hidden node, as far as this knows.
    fn all_seen(&self) {
        self.unseen.try_with_mut(|s| s.clear());
        self.unshown.try_with_mut(|s| s.clear());
    }
}

/// The cause of what runs now (a tracker's mark: the write that woke it).
fn mark_cause() -> crate::profile::Cause {
    crate::profile::wire::now().1
}

/// What the tree keeps beside each layout node: who it is and what paint
/// and input read of it.
struct Extra {
    /// Who it is (ADR-0026, "Node identity"): taken when it was built.
    id: NodeId,
    /// Where it is: the patch's match key and the correspondence's
    /// (ADR-0026, "As built (K4e)"), made once when it was built.
    path: NodePath,
    kind: u8,
    /// What it was built as (its kind and making instance), the evidence
    /// its id was given for: what the patch keeps it by
    /// ([`identity::Evidence::stands_for`]).
    ev: identity::Evidence,
    name: Option<&'static str>,
    /// The component path that made it (ADR-0051 §3.1): its instance's
    /// site, else its parent's. Where its layout and paint ops are charged.
    site: crate::profile::site::Site,
    row_stamp: engine::attr::RowStamp,
    /// What a write marked it for in pass `cause_pass` (§3.2: the first
    /// mark wins), spent by the resolve or placing that mark asked for:
    /// read in that pass only, so one no phase spent is never a later
    /// pass's (class 37).
    cause: crate::profile::Cause,
    cause_pass: u32,
    /// What placing and paint read of its resolved style (bindings and
    /// motion applied); the layout half is the node's own style.
    style: PaintStyle,
    /// The content it holds or passes on: what was provided to it with
    /// what it provides itself ([`ContentStyle`]).
    text: ResolvedText,
    /// What it provides itself, as last resolved, and what each of its
    /// spans does: a provider above it changing only what paints (a
    /// hover colour) is applied from these without resolving it.
    provides: ContentStyle,
    span_content: Vec<ContentStyle>,
    /// One per span, made for a span that binds a property.
    span_bindings: Vec<Option<StyleBinding>>,
    /// What each span's bindings gave it at the last resolve (`None` for
    /// a span that binds nothing); empty when no span binds.
    span_styles: Vec<Option<Style>>,
    /// Atomic inlines and acting spans of the resolved paragraph, in text order.
    paragraph_children: Option<Rc<[Element]>>,
    /// Retained mark binding and unscrolled range geometry, when requested.
    annotations: Option<Box<place::Annotations>>,
    /// Its text's part of the selection of the area it is in.
    text_part: Option<crate::selection::TextPart>,
    /// The runs its last resolve made, kept for the buffer
    /// ([`trim_scratch`]).
    runs: Vec<Run>,
    /// Runs it showed, given back by the frame node that shared them once
    /// that node was written anew (at most [`SPARE_RUNS`]): what it shows
    /// next is written into one held by nothing else, so a run's colour
    /// changing back and forth allocates nothing. Paint's chunk shares the
    /// runs it last recorded until it records the node again: with runs
    /// written twice before a paint, one spare is still paint's, and the
    /// next is used.
    spare_runs: Vec<Rc<[Run]>>,
    /// The spans its last resolve had: its scratch is cut to the larger of
    /// these and the spans it has now ([`trim_scratch`]), so a paragraph
    /// that alternates between sizes keeps the room of the larger.
    last_spans: usize,
    /// The boxes of its atomic inlines its frame node held before it was
    /// last written: the next frame node's are written into them.
    spare_boxes: Vec<InlineSlot>,
    /// Its enclosing boxes' decorations reach it
    /// ([`Style::takes_decorations`]).
    takes_decorations: bool,
    opacity: f32,
    invisible: bool,
    /// It or an ancestor is dormant ([`crate::Div::dormant`]).
    dormant: bool,
    /// Its translation is moving this pass ([`Motion::sample`]): paint
    /// applies it as a transform, and its subtree's paint space leaves it out.
    translating: bool,
    /// Only its opacity and transform move, and the compositor moves them
    /// by these (ADR-0015).
    curves: Option<std::sync::Arc<crate::motion::Curves>>,
    content: Pending,
    behaviour: Rc<Behaviour>,
    layer: u64,
    /// Boxed: few nodes bind, and a binding keeps a whole style.
    style_binding: Option<Box<StyleBinding>>,
    text_binding: Option<Box<TextBinding>>,
    draw_binding: Option<Box<DrawBinding>>,
    /// Its bound attributes, mounted: made for a node that binds one.
    attr_binding: Option<Box<attrs::AttrBinding>>,
    layer_binding: Option<Box<binding::LayerBinding>>,
    tab_binding: Option<Box<binding::TabBinding>>,
    input_bindings: Option<Box<binding::InputBindings>>,
    /// For a root: its layout style before layout's overrides.
    base: Option<Box<BoxStyle>>,
    /// The element it was last patched from (shared, so an element a clean
    /// instance gave back again is known by pointer), what it inherited
    /// then, and what it passed on.
    element: Element,
    inherit: Option<Inherit>,
    mine: Inherit,
    /// Its parent's slot ([`NO_SLOT`] for a root).
    parent: u32,
    /// For a layer's root, the slot of the node the layer was declared in
    /// ([`NO_SLOT`] else): what "is below" continues through.
    anchor: u32,
    /// What it needs ([`need`]) and what its subtree needs.
    own: u8,
    below: u8,
    /// Each declaration names one retained node, either shown or offstage.
    direct_children: bool,
    parent_index: usize,
    patch_slots: PatchIndex,
    frame_slot: Option<identity::Slot>,
    /// The run of its own layout algorithm it was last placed after.
    ran: u64,
    /// What it passed its children when last placed.
    kids: Option<ChildPlacement>,
    /// Its own last resolve gave `display: none`: it is retained among its
    /// parent's offstage children (or held so as a root), takes no space,
    /// is not placed, and what is marked below it waits until it is shown
    /// (ADR-0026, "As built (K4e)").
    offstage: bool,
    /// The layers it declares, held by it, in declared order (the portal
    /// rule: a layer's content is its declaring node's).
    layers: Vec<HeldLayer>,
    /// What patching and placing it read (ADR-0013).
    resolve: Tracker,
    place: Tracker,
    /// Its focus handle's id, as the tree indexes it.
    focus_id: Option<FocusId>,
    /// The text field handle it holds the claim of, by its focus id
    /// ([`LayoutTree::claim_fields`]): the claim is the node's, so a node
    /// patched to show another handle gives its old one up.
    claim: Option<FocusId>,
    /// Motion keeps a state for it, and its height is measured for it.
    motion: bool,
    measures: bool,
    /// Its behaviour was made anew since it was last placed.
    fresh_behaviour: bool,
    /// Its [`Interaction`](crate::Interaction) flags, made once and bound
    /// to the handle its element gives (ADR-0022): a render that makes a
    /// new handle makes no signal. Unbound, its flags disposed, in the
    /// world that made it as the node goes (ADR-0035, Opus r19 I1).
    interaction: crate::engine::Ends<crate::interact::NodeInteraction>,
}

impl Extra {
    /// What the tree keeps beside a node built as `ev` at `path` with id
    /// `id`, a child of slot `parent`, before its first resolve.
    fn new(id: NodeId, path: NodePath, ev: identity::Evidence, inherit: Inherit, layer: u64, parent: u32) -> Self {
        Self {
            id,
            path,
            kind: ev.kind(),
            ev,
            name: None,
            site: crate::profile::site::Site::ROOT,
            row_stamp: Default::default(),
            cause: crate::profile::Cause::UNKNOWN,
            cause_pass: 0,
            style: PaintStyle::default(),
            text: inherit.text.clone(),
            provides: ContentStyle::default(),
            span_content: Vec::new(),
            runs: Vec::new(),
            spare_runs: Vec::new(),
            last_spans: 0,
            spare_boxes: Vec::new(),
            takes_decorations: true,
            span_bindings: Vec::new(),
            span_styles: Vec::new(),
            paragraph_children: None,
            annotations: None,
            text_part: None,
            opacity: 1.0,
            invisible: false,
            dormant: false,
            translating: false,
            curves: None,
            content: Pending::None,
            behaviour: Rc::default(),
            layer,
            style_binding: None,
            layer_binding: None,
            tab_binding: None,
            input_bindings: None,
            text_binding: None,
            draw_binding: None,
            attr_binding: None,
            base: None,
            element: Element::Empty,
            inherit: None,
            mine: inherit,
            parent,
            anchor: NO_SLOT,
            own: need::RESOLVE,
            below: 0,
            direct_children: false,
            parent_index: 0,
            patch_slots: Default::default(),
            frame_slot: None,
            ran: u64::MAX,
            kids: None,
            offstage: false,
            layers: Vec::new(),
            resolve: Tracker::default(),
            place: Tracker::default(),
            focus_id: None,
            claim: None,
            motion: false,
            measures: false,
            fresh_behaviour: true,
            interaction: crate::engine::Ends::default(),
        }
    }

    /// Its last step in the tree.
    fn seg(&self) -> PathSeg {
        self.path.0.last().copied().unwrap_or(PathSeg::Index(0))
    }

    /// Its background image or mask may paint `currentColor`.
    fn effects_read_color(&self) -> bool {
        self.style.effects.background_image.is_some() || self.style.effects.mask.is_some()
    }

    /// Its frame node shows what of its content only paints (the colour,
    /// underline, line-through): its text, icon or input draws in it, its
    /// effects read `currentColor`, or its focus ring or scrollbar thumb reads the colour.
    fn paints_content(&self) -> bool {
        matches!(
            self.content,
            Pending::Text { .. } | Pending::Icon { .. } | Pending::Input(_)
        ) || self.effects_read_color()
            || (self.focus_id.is_some() && self.element.common().is_some_and(|c| c.span.is_some()))
            || ((self.style.overflow_x == Overflow::Scroll || self.style.overflow_y == Overflow::Scroll)
                && !self.style.scrollbar_hidden)
    }

    /// Take a new `inherit` that differs from the one it has only in what
    /// paints (see [`Inherit::paints_as`]), from what it and its spans
    /// provide, without resolving it: only its frame node is written again,
    /// and only when it shows what changed.
    fn repaint_content(&mut self, inherit: &Inherit) {
        let enclosing = if self.takes_decorations {
            inherit.text.clone()
        } else {
            inherit.text.clone().undecorated()
        };
        let text = self.text.clone().painted_as(&enclosing.provide(&self.provides));
        let mut changed = text != self.text;
        if let Pending::Text { runs, .. } = &mut self.content {
            let painted = |r: &Run, own| r.text.clone().painted_as(&Run::style_in(&text, own));
            if runs
                .iter()
                .zip(&self.span_content)
                .any(|(r, own)| painted(r, own) != r.text)
            {
                changed = true;
                for (r, own) in writable(runs, &mut self.spare_runs).iter_mut().zip(&self.span_content) {
                    r.text = painted(r, own);
                }
            }
        }
        self.text = text.clone();
        self.mine.text = text;
        self.inherit = Some(inherit.clone());
        if changed && self.paints_content() {
            self.own |= need::PLACE;
        }
    }
}

/// The most runs a node keeps given back ([`Extra::spare_runs`]): one
/// paint's chunk holds, and one for each time they are written again
/// before the next paint.
const SPARE_RUNS: usize = 3;

/// `runs`, made writable: written in place when held by nothing else,
/// else copied into a spare of the same length held by nothing else (runs
/// the frame node gave back), and copied anew only when there is none.
fn writable<'a>(runs: &'a mut Rc<[Run]>, spares: &mut Vec<Rc<[Run]>>) -> &'a mut [Run] {
    if Rc::get_mut(runs).is_none()
        && let Some(at) = spares
            .iter_mut()
            .position(|s| s.len() == runs.len() && Rc::get_mut(s).is_some())
    {
        let mut s = spares.swap_remove(at);
        if let Some(m) = Rc::get_mut(&mut s) {
            m.clone_from_slice(runs);
        }
        *runs = s;
    }
    Rc::make_mut(runs)
}

/// Keep `runs`, given back by a frame node, among `spares`: in room left,
/// else over one paint still holds (of no use until it lets go).
fn keep_spare(spares: &mut Vec<Rc<[Run]>>, runs: Rc<[Run]>) {
    if spares.len() < SPARE_RUNS {
        spares.push(runs);
    } else if let Some(held) = spares.iter_mut().find(|s| Rc::strong_count(s) > 1) {
        *held = runs;
    }
}

/// A node's scratch buffer after a resolve: let go when it holds nothing,
/// cut to `keep` (what it holds, or more) when large (over 64 KiB) and
/// over twice that. A node resolves only on a change, so it is cut then,
/// not after frames; `keep` is the larger of what it holds now and held
/// at the last resolve, so sizes taken by turns do not cut and grow it.
fn trim_scratch<T>(v: &mut Vec<T>, keep: usize) {
    let keep = keep.max(v.len());
    if v.is_empty() {
        *v = Vec::new();
    } else if v.capacity().saturating_mul(std::mem::size_of::<T>()) > 64 * 1024 && v.capacity() > keep.saturating_mul(2)
    {
        v.shrink_to(keep);
    }
}

/// No slot: the parent of a root.
const NO_SLOT: u32 = u32::MAX;

/// The part of a resolved [`Style`] that placing and paint read.
#[derive(Default)]
struct PaintStyle {
    display: Display,
    position: Position,
    sticky: crate::style::Sticky,
    overflow_x: Overflow,
    overflow_y: Overflow,
    scrollbar_hidden: bool,
    background: Option<Color>,
    border_color: Option<Color>,
    border_style: crate::style::BorderStyle,
    border_widths: Edges<f32>,
    shape: crate::shape::Shape,
    shadows: crate::style::Shadows,
    ring: Option<Ring>,
    decoration: crate::shape::Decoration,
    hit_slop: Edges<f32>,
    transform: crate::style::Transform,
    effects: Effects,
}

impl PaintStyle {
    fn of(style: Style) -> Self {
        Self {
            display: style.display,
            position: style.position,
            sticky: style.sticky,
            overflow_x: style.overflow_x,
            overflow_y: style.overflow_y,
            scrollbar_hidden: style.scrollbar_hidden,
            background: style.background,
            border_color: style.border_color,
            border_style: style.border_style,
            border_widths: style.used_border_widths(),
            shape: style.shape,
            shadows: style.shadows,
            ring: style.ring,
            decoration: style.decoration,
            hit_slop: style.hit_slop,
            transform: style.transform,
            effects: style.effects,
        }
    }

    /// It cuts its content to its padding box (see [`Style::clips`]).
    fn clips(&self) -> bool {
        self.overflow_x != Overflow::Visible || self.overflow_y != Overflow::Visible
    }
}

/// What a node passes to its children: the content provided to them
/// ([`ContentStyle`], with the direction, which alone flows to every node),
/// whether they are seen, how they are laid out.
#[derive(Clone, PartialEq)]
struct Inherit {
    text: ResolvedText,
    invisible: bool,
    /// It or an ancestor is dormant ([`crate::Div::dormant`]).
    dormant: bool,
    inert: bool,
    keyboard_scope: ScopeChain,
    /// It or an ancestor lets the pointer through ([`crate::Div::pass_through_all`]).
    passes: bool,
    /// It or an ancestor is disabled.
    disabled: bool,
    /// The area its text is selected in ([`crate::Div::selection_area`]).
    selects: Option<Rc<crate::selection::InArea>>,
    /// It lays its children out in block flow.
    block: bool,
}

impl Inherit {
    /// What the window gives its root.
    fn root() -> Self {
        Self {
            text: ResolvedText::root(Color::BLACK),
            invisible: false,
            dormant: false,
            inert: false,
            keyboard_scope: ScopeChain::default(),
            passes: false,
            disabled: false,
            selects: None,
            block: true,
        }
    }

    /// The two differ in what paints alone (a provider's colour): a node
    /// taking `other` for `self` lays out as it did.
    fn paints_as(&self, other: &Self) -> bool {
        self.invisible == other.invisible
            && self.dormant == other.dormant
            && self.inert == other.inert
            && self.keyboard_scope == other.keyboard_scope
            && self.passes == other.passes
            && self.disabled == other.disabled
            && self.selects == other.selects
            && self.block == other.block
            && self.text.clone().shape() == other.text.clone().shape()
    }
}

/// A layer declared this pass, to lay out once the tree it is declared in
/// is: its declaring node's slot, and which of its held layers it is.
struct LayerTodo {
    deferred: Rc<Deferred>,
    /// Where a root built for it goes (its declaring node's path and its
    /// content's segment): a path, not its identity.
    path: NodePath,
    /// The declaring node's slot, and the layer's place among its held
    /// layers ([`Extra::layers`]).
    declarer: u32,
    held: usize,
    /// The anchor is inert, and so is the subtree.
    inert: bool,
    /// The anchor is disabled, and so is the subtree.
    disabled: bool,
}

/// A layer held by the node that declares it (ADR-0026, "As built (K4e)"):
/// matched only among that node's held layers, by its content's segment
/// and [`identity::Evidence::stands_for`], so it never aliases one of the
/// node's in-flow children.
struct HeldLayer {
    seg: PathSeg,
    placement: Positioning,
    report: Option<crate::Signal<Option<crate::placement::Placement>>>,
    binding: Option<Box<binding::PositionBinding>>,
    binding_root: Option<NodeId>,
    inline_child: Option<(Element, Element)>,
    /// Its root; `None` only while the layer loop has it out, or before a
    /// layer declared this pass is first built.
    node: Option<Node>,
    /// The unbuilt content last inspected for offstage exit roots.
    unbuilt: Option<Element>,
    memo: Option<LayerMemo>,
    /// The span lookup can be reused even when the layer is unplaced.
    span_anchor: Option<SpanAnchorMemo>,
    /// Where its root goes, as the last pass declared it (its declarer's
    /// path and its segment): handed on again while those stay, so a pass
    /// that declares it allocates no path (issue 188).
    path: Option<NodePath>,
    /// When it opened, as [`LayoutTree::opened`] counts: layers paint in
    /// opening order (ADR-0024). Zero: not opened yet.
    opened: u64,
}

/// The interactive state the last pass read, to mark what changed since.
#[derive(Default)]
struct Seen {
    focused: Option<FocusId>,
    focus_visible: bool,
    scale: f32,
}

impl Seen {
    fn of(state: &UiState) -> Self {
        Self {
            focused: state.focused,
            focus_visible: state.focus_visible,
            scale: state.scale,
        }
    }

    fn same_as(&self, state: &UiState) -> bool {
        !state.scrolled()
            && self.focused == state.focused
            && self.focus_visible == state.focus_visible
            && self.scale == state.scale
    }
}

/// Nodes each pass of the tree visited (ADR-0013: a pass walks only what
/// leads to work): resolved again, frame nodes written, and visited at all.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct Visits {
    /// Nodes patched: their style and content resolved again.
    pub resolved: u64,
    /// Nodes walked by the patch without resolving them again.
    pub walked: u64,
    /// Of those, nodes that took a provider's new colour (what of the
    /// content only paints) without resolving ([`ContentStyle`]).
    pub repainted: u64,
    /// Frame nodes written again.
    pub placed: u64,
    /// Passes that rebuilt the whole frame (nodes came, went or moved
    /// among their siblings).
    pub rebuilt: u64,
    /// Virtual rows whose resolved semantic item roles were checked.
    pub row_role_checks: u64,
    /// Paragraph lookups and child visits made while resolving span anchors.
    pub span_anchor_visits: u64,
    #[cfg(test)]
    pub(crate) interest_moves: u64,
    #[cfg(test)]
    pub(crate) anchored_placed: u64,
}

impl std::fmt::Display for Visits {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "resolved {}  walked {} (repainted {})  placed {}  rebuilt {}",
            self.resolved, self.walked, self.repainted, self.placed, self.rebuilt
        )
    }
}

impl Visits {
    /// Accumulate another pass's visit counts, saturating each counter on overflow.
    pub fn add(&mut self, o: Self) {
        self.resolved = self.resolved.saturating_add(o.resolved);
        self.walked = self.walked.saturating_add(o.walked);
        self.repainted = self.repainted.saturating_add(o.repainted);
        self.placed = self.placed.saturating_add(o.placed);
        self.rebuilt = self.rebuilt.saturating_add(o.rebuilt);
        self.row_role_checks = self.row_role_checks.saturating_add(o.row_role_checks);
        self.span_anchor_visits = self.span_anchor_visits.saturating_add(o.span_anchor_visits);
        #[cfg(test)]
        {
            self.interest_moves = self.interest_moves.saturating_add(o.interest_moves);
            self.anchored_placed = self.anchored_placed.saturating_add(o.anchored_placed);
        }
    }
}

/// How a layer was placed, reused while nothing it was placed from changed.
#[derive(Clone, Copy, PartialEq)]
struct LayerMemo {
    /// Where the layer was asked to go: a new request places it again.
    positioning: Positioning,
    anchor: Option<Bounds>,
    part: Option<Bounds>,
    /// The layer part can only answer if an earlier layer has not claimed its name.
    layer_part: Option<crate::NodeRef>,
    room: Bounds,
    origin: (f32, f32),
    placed: Option<crate::placement::Placement>,
    over_budget: Option<layers::OverBudget>,
}

#[derive(Clone, Copy, PartialEq)]
struct SpanAnchorMemo {
    text: crate::NodeRef,
    key: crate::ElementKey,
    owner: Option<NodeId>,
    resolved: Option<(NodeId, Bounds)>,
}

/// A single intervention on a detached layout pass.
#[derive(Clone)]
pub(crate) enum TrialStyle {
    Width(NodePath, f32),
    FontScale(f32),
    Hide(NodePath),
}

/// The layout tree kept across frames (ADR-0014): the window's root and each
/// layer's, patched every pass from the resolved element tree.
pub struct LayoutTree {
    trial: Option<TrialStyle>,
    /// The window's root, retained whether it is shown or offstage.
    root: Option<Node>,
    /// Boxed: a pass takes each out and puts it back.
    extras: Vec<Option<Box<Extra>>>,
    free: Vec<u32>,
    /// The held layers of extras a pass has taken out ([`Self::take_extra`]),
    /// by slot: an unwind that drops an extra leaves its layers here, for
    /// the repair to give back.
    lent: Vec<(u32, Vec<HeldLayer>)>,
    /// Its nodes' ids (ADR-0026): live for the window's tree, cold for a
    /// detached one.
    ids: crate::geometry::Ids,
    /// Passes laid out.
    passes: u64,
    /// Whether any owned Over layer reserved another build in this pass.
    pub(crate) rebuild_over: bool,
    #[cfg(test)]
    pub(crate) over_alignment_rebuilds: u8,
    #[cfg(test)]
    pub(crate) over_alignment_round_fault: Option<NodeId>,
    /// Nodes built at a path another node of the tree holds (duplicate
    /// keys): each took an id of its own.
    duplicates: u64,
    schedule: Schedule,
    stats: Stats,
    visits: Visits,
    /// Where the walk found the focused node (its path and layer), each tree
    /// as soon as it is patched: what placing reads (a scroll container
    /// tells its handle which child holds focus, a virtual list keeps that
    /// row built, ADR-0021), in the pass that moved it. Not what resolving
    /// reads ([`UiState::focus_at`], decided before the walk). With the
    /// slots of it and its ancestors, innermost first.
    focused: Option<(NodeId, u64)>,
    focused_slots: Vec<(u32, NodeId)>,
    /// The window root's path, its own segment (D046, rule 2): derived
    /// each pass from the root element, made again only when that changed,
    /// so a pass allocates nothing for it.
    root_path: NodePath,
    /// The deferred root declaration and its implicit window-sized declarer.
    /// Reuse the anchor while the declaration stays the same.
    viewport_anchor: Option<(Element, Element)>,
    /// The frame as laid out, kept and written in place (ADR-0013).
    frame: Rc<Frame>,
    /// What signal writes marked since the last pass.
    marks: Marks,
    /// Runs a phase of a node that has no tracker yet. Declared after
    /// `extras`, so their trackers end before it.
    probe: binding::Node,
    /// Nodes by path and by focus id, to mark what interactive state names.
    by_path: crate::hash::Map<NodePath, u32>,
    /// Each node built and not released, by its id: its slot and what it
    /// was built as, kept apart from its extra so a pass that panicked with
    /// the extra out of the tree still knows what the node is ([`Self::repair`]).
    by_id: crate::hash::Map<NodeId, (u32, identity::Ident)>,
    /// Only stamped row output roots (D058), kept across clean passes.
    exit_roots: crate::hash::Map<crate::reactive::OwnerId, crate::hash::Set<u32>>,
    /// Rows whose visibility this pass could have changed.
    exit_nominees: crate::hash::Set<crate::reactive::OwnerId>,
    row_nominees: crate::hash::Set<u32>,
    row_targets: crate::hash::Map<NodeId, Vec<NodeId>>,
    retired_rows: Vec<NodeId>,
    #[cfg(test)]
    exit_checks: usize,
    by_focus: crate::hash::Map<FocusId, u32>,
    /// The field showing each text field handle, by its focus: one at a
    /// time ([`LayoutTree::claim_fields`]).
    by_field: crate::hash::Map<FocusId, u32>,
    /// Fields resolved since the last claim: whose handle each shows.
    mounting: Vec<(FocusId, u32)>,
    seen: Option<Seen>,
    /// Scroll writes the passes placed (tests: a pass costs what changed).
    #[cfg(test)]
    scroll_marked: u64,
    /// Test faults, the broken variants the referee and the repair test
    /// must catch ([`Faults`]).
    #[cfg(test)]
    pub(crate) faults: Faults,
    /// The cross-frame identity referee ([`referee`]): a live tree's, under
    /// `GUI_COLD_CHECK=1` in a debug build.
    #[cfg(debug_assertions)]
    pub(crate) referee: Option<Box<referee::Referee>>,
    /// A cold build's: the ids the window's frame shows, by derived path,
    /// each with its content's kind (ADR-0026, "As built (K4e)", D039). A
    /// node built at a path takes the first of the same kind there; else a
    /// cold id. No record of the window's tree is read.
    carried_ids: crate::hash::Map<NodePath, Vec<(NodeId, u8)>>,
    /// Nodes released and repaired (tests: what identity's bookkeeping
    /// visits is what it releases or repairs).
    #[cfg(test)]
    pub(crate) identity_steps: u64,
    /// Ids a repair after a panicking pass found no retained node for
    /// (tests: none is ever lost).
    #[cfg(test)]
    pub(crate) lost: u64,
    /// Nodes released this pass that motion kept a state for, with where
    /// they were.
    released: Vec<(NodeId, NodePath)>,
    retired_frame: Vec<identity::Slot>,
    /// This pass added, removed or reordered a node: the frame is rebuilt.
    structure: bool,
    /// An outside layout input invalidated every published box.
    frame_invalidated: bool,
    /// The roots of the layers the last pass placed, in paint order: a
    /// layer at another place in that order is written anew. With the
    /// list this pass fills, kept so it allocates nothing.
    layer_ids: Vec<NodeId>,
    layer_ids_now: Vec<NodeId>,
    /// End of the slot journal after the last completed layer pass. Scroll
    /// updates can write the frame before the next layout pass begins.
    span_anchor_read: ReadAt,
    /// The layers a pass has found declared and not laid out yet, kept
    /// between passes for its memory alone (issue 188): empty outside a
    /// pass, and emptied as one starts.
    layer_todo: std::collections::VecDeque<LayerTodo>,
    /// The lists a node's children move into as one is hidden or shown
    /// ([`LayoutTree::rehome`]), swapped with the node's: kept so moving
    /// allocates nothing once they have grown.
    spare_homes: (Vec<Node>, Vec<Node>),
    /// The member nodes ([`crate::Members`]) this pass patched or walked,
    /// in tree order: each joins its lists once placed, when shown.
    joining: Vec<u32>,
    /// The measure hooks ([`crate::Div::on_measured`]) of the nodes placed
    /// since the lists were last filled, with their boxes: run after them.
    measured_due: crate::engine::WorldRefCell<Vec<(Handler<Placed>, Placed)>>,
    /// What placing text fields says of their scroll state, for the input
    /// state to take ([`LayoutTree::swap_fields`]).
    fields: crate::engine::WorldRefCell<Vec<FieldSettled>>,
    /// Its lists ([`crate::Members`]), filled each pass.
    lists: Rc<crate::members::Lists>,
    /// A tree laid out beside the window's own: it writes nothing of the
    /// window's (its lists, focus, scroll handles, measure hooks,
    /// placement reports), so laying it out changes nothing. A cold
    /// check's, and every tree a check makes, by whatever constructor: the
    /// world decides, not the path (review r18, Codex 2: a tree a check
    /// made with `LayoutTree::new` took a live list over).
    detached: bool,
    /// How many layers have opened: the next one's place in opening order.
    opened: u64,
    /// The opening order of a tree laid out beside the window's (a cold
    /// check, [`layout_carrying`]): the window's held layers, by their
    /// declarers and segments, where they opened. Which layer opened first is
    /// retained state, as a scroll offset is, so a cold build paints the
    /// layers in the order the window does.
    carried: Map<(NodeId, PathSeg), u64>,
    /// What the window's bindings hold over runs that panicked, by node
    /// (a cold check, [`layout_carrying`]): reused as they are, never run
    /// again, so a hold never switches the check off (ADR-0015, rule 6).
    held: Map<NodePath, binding::HeldNode>,
    /// The window size the last pass laid out at.
    size: (f32, f32),
    /// The motion generation the last pass sampled at.
    motion_seen: u64,
    /// The cause the node being resolved or placed is written for
    /// (ADR-0051 §3.2): its own mark, else its asker's, which its children
    /// inherit; what its frame node is charged to.
    placing: crate::profile::Cause,
}

/// The broken variants of identity a test turns on, each for the referee
/// (or, for `homeless_unwind`, the repair test) to catch (ADR-0026, "As
/// built (K4e)").
#[cfg(test)]
#[derive(Clone, Copy, Default)]
pub(crate) struct Faults {
    /// (a) Reconciliation matches by segment alone, `stands_for` skipped,
    /// among children and among held layers.
    pub(crate) skip_correspondence: bool,
    /// (b) Held layers are matched among the declaring node's in-flow and
    /// offstage children too: the alias of D039's hole.
    pub(crate) merge_layer_lists: bool,
    /// (d) An offstage child is released instead of retained.
    pub(crate) drop_offstage: bool,
    /// Suppress one dirty declaration during a direct walk (mounted index referee).
    pub(crate) drop_patch_slot: bool,
    /// (e) The homes of a children patch are not restored on a panic.
    pub(crate) homeless_unwind: bool,
    /// (f) A root (the window's, a layer's) is matched by what it stands
    /// for alone, its segment ignored: D046's hole 2.
    pub(crate) root_ignores_segment: bool,
    /// (g) The held layers of a declarer that is not placed are neither
    /// declared nor renewed: D046's hole 1.
    pub(crate) unplaced_layers_wait: bool,
    /// (h) Each keyed node is written into the frame with segment
    /// `Index(0)`: caught by the referee's check D alone.
    pub(crate) misplaced_segment: bool,
    pub(crate) over: Option<OverFault>,
}

#[cfg(test)]
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum OverFault {
    WritesPixels,
    Realigns,
    DefersRebuild,
}

#[cfg(test)]
crate::engine::engine_local! {
    /// The faults every tree made on this thread starts with: how a
    /// seeded test turns one on in a window's tree, which it cannot reach.
    [Shared("a test's switch; set before any tree is made, read only at `LayoutTree::new`")]
    pub(crate) static FAULTS: std::cell::Cell<Faults> = std::cell::Cell::new(Faults::default());
}

#[derive(Clone, Copy)]
enum ChildHome {
    Shown(usize),
    Offstage(usize),
}

#[derive(Default)]
struct PatchIndex {
    dirty: smallvec::SmallVec<[usize; 1]>,
    /// Empty when the shown and declared slots coincide.
    homes: Vec<ChildHome>,
}

impl Default for LayoutTree {
    fn default() -> Self {
        Self::new()
    }
}

fn set_style(node: &mut Node, style: BoxStyle) {
    if node.style != style {
        node.style = style;
        node.invalidate();
    }
}

impl LayoutTree {
    /// What its nodes' bindings hold over runs that panicked in turns, by
    /// path, for a cold build to reuse ([`binding::HeldNode`]). A walk of
    /// the nodes, on a cold check's path only.
    fn held_values(&self) -> Map<NodePath, binding::HeldNode> {
        let mut values: Map<_, _> = self
            .extras
            .iter()
            .flatten()
            .filter_map(|ex| {
                let held = binding::HeldNode::of(
                    ex.style_binding.as_deref(),
                    &ex.span_bindings,
                    ex.text_binding.as_deref(),
                    ex.draw_binding.as_deref(),
                    ex.attr_binding.as_deref(),
                    None,
                    ex.layer_binding.as_deref(),
                );
                let tab_after = ex.tab_binding.as_deref().and_then(binding::TabBinding::held_target);
                let input = ex.input_bindings.as_deref().and_then(binding::InputBindings::held);
                let marks = ex.annotations.as_deref().and_then(place::Annotations::held_marks);
                let mark_write = ex
                    .annotations
                    .as_deref()
                    .and_then(place::Annotations::mark_write)
                    .cloned();
                let frozen_input = ex
                    .element
                    .common()
                    .and_then(|c| FrozenInput::of(c, &ex.content, ex.annotations.as_deref()));
                let selects = ex.text_part.is_some().then_some(ex.id);
                if held.is_none()
                    && frozen_input.is_none()
                    && tab_after.is_none()
                    && input.is_none()
                    && marks.is_none()
                    && mark_write.is_none()
                    && selects.is_none()
                {
                    return None;
                }
                let mut held = held.unwrap_or_default();
                held.tab_after = tab_after;
                held.input = input;
                held.marks = marks;
                held.mark_write = mark_write.map(Box::new);
                held.frozen_input = frozen_input;
                held.selects = selects;
                Some((ex.path.clone(), held))
            })
            .collect();
        for ex in self.extras.iter().flatten() {
            for h in &ex.layers {
                if let Some(held) = binding::HeldNode::of(None, &[], None, None, None, h.binding.as_deref(), None) {
                    values.entry(ex.path.child(h.seg)).or_default().positioning = held.positioning;
                }
            }
        }
        values
    }

    /// Each layer it holds, by its declarer and segment, with when it opened: the
    /// order a cold build paints the layers in (a walk of the nodes, on a
    /// cold check's path only).
    fn held_layers_opened(&self) -> Map<(NodeId, PathSeg), u64> {
        self.extras
            .iter()
            .flatten()
            .flat_map(|e| {
                e.layers
                    .iter()
                    .filter(|l| l.opened != 0)
                    .map(|l| ((e.id, l.seg), l.opened))
            })
            .collect()
    }

    /// Create an empty layout tree using the schedule selected by the environment.
    #[must_use]
    pub fn new() -> Self {
        Self::from_schedule(Schedule::from_env())
    }

    /// A tree laid out as `schedule` says (the determinism checks).
    #[cfg(any(test, feature = "testing"))]
    #[must_use]
    pub fn with_schedule(schedule: Schedule) -> Self {
        Self::from_schedule(schedule)
    }

    fn from_schedule(schedule: Schedule) -> Self {
        if schedule.parallel {
            engine::pool();
        }
        Self {
            root: None,
            extras: Vec::new(),
            free: Vec::new(),
            lent: Vec::new(),
            ids: crate::geometry::Ids::new(if crate::engine::forking() {
                crate::geometry::Domain::Cold
            } else {
                crate::geometry::Domain::Live
            }),
            passes: 0,
            rebuild_over: false,
            #[cfg(test)]
            over_alignment_rebuilds: 0,
            #[cfg(test)]
            over_alignment_round_fault: None,
            duplicates: 0,
            schedule,
            stats: Stats::default(),
            visits: Visits::default(),
            focused: None,
            focused_slots: Vec::new(),
            root_path: NodePath::new([PathSeg::Index(0)].into()),
            viewport_anchor: None,
            frame: Rc::default(),
            marks: Rc::new(MarkLog::new()),
            probe: binding::Node::new(crate::reactive::detached(|| crate::reactive::RenderNode::new(|| {}))),
            by_path: crate::hash::Map::default(),
            by_id: crate::hash::Map::default(),
            exit_roots: crate::hash::Map::default(),
            exit_nominees: crate::hash::Set::default(),
            row_nominees: Default::default(),
            row_targets: Default::default(),
            retired_rows: Vec::new(),
            #[cfg(test)]
            exit_checks: 0,
            by_focus: crate::hash::Map::default(),
            by_field: crate::hash::Map::default(),
            mounting: Vec::new(),
            seen: None,
            #[cfg(test)]
            scroll_marked: 0,
            #[cfg(test)]
            faults: FAULTS.with(std::cell::Cell::get),
            #[cfg(debug_assertions)]
            referee: (!crate::engine::forking() && referee::wanted()).then(Box::default),
            carried_ids: crate::hash::Map::default(),
            #[cfg(test)]
            identity_steps: 0,
            #[cfg(test)]
            lost: 0,
            released: Vec::new(),
            retired_frame: Vec::new(),
            structure: true,
            frame_invalidated: false,
            layer_ids: Vec::new(),
            layer_ids_now: Vec::new(),
            span_anchor_read: ReadAt::default(),
            layer_todo: std::collections::VecDeque::new(),
            spare_homes: (Vec::new(), Vec::new()),
            joining: Vec::new(),
            measured_due: crate::engine::WorldRefCell::new("a layout tree's measure hooks due", Vec::new()),
            fields: crate::engine::WorldRefCell::new("a layout tree's text fields placed", Vec::new()),
            lists: Rc::default(),
            detached: crate::engine::forking(),
            trial: None,
            opened: 0,
            carried: Map::default(),
            held: Map::default(),
            size: (-1.0, -1.0),
            motion_seen: 0,
            placing: crate::profile::Cause::UNKNOWN,
        }
    }

    /// The identity referee judges the frame committed, laid out from
    /// `root` (the last pass's, exits spliced in), when the tree has one
    /// (D039): panics on an identity it refutes. Called once a frame's
    /// passes are done: a pass inside one is not shown.
    /// The identity referee follows the window's cold check: it is a
    /// check's work, so a window whose check is turned off (a measuring
    /// test's measured pass under `GUI_COLD_CHECK=1`) neither keeps one nor
    /// pays for it, and one turned on starts one afresh, with no history
    /// to judge against (every id it sees first is new to it). A test's
    /// [`referee::force`] keeps one either way; a detached (cold) tree
    /// never has one.
    #[cfg(debug_assertions)]
    pub(crate) fn referee_follows(&mut self, on: bool) {
        let on = (on || referee::forced()) && !self.detached && !crate::engine::forking();
        match (on, self.referee.is_some()) {
            (true, false) => self.referee = Some(Box::default()),
            (false, true) => self.referee = None,
            _ => {}
        }
    }

    #[cfg(debug_assertions)]
    pub(crate) fn judge_identity(&mut self, root: Option<&Element>) {
        if let (Some(r), Some(root)) = (self.referee.as_deref_mut(), root) {
            check_without_walk_count(|| r.judge(root, self.viewport_anchor.is_some(), &self.frame));
        }
    }

    /// What the last pass did.
    #[must_use]
    pub fn stats(&self) -> Stats {
        self.stats
    }

    /// The nodes the last pass visited.
    #[must_use]
    pub fn visits(&self) -> Visits {
        self.visits
    }

    /// The frame as last laid out.
    #[must_use]
    pub fn frame(&self) -> &Frame {
        &self.frame
    }

    pub(crate) fn frame_for_callbacks(&self) -> &Rc<Frame> {
        &self.frame
    }

    /// Compare the observable registrations of bound regions. Callback code
    /// is opaque and invoking it during a cold frame would run user effects.
    #[cfg(debug_assertions)]
    pub(crate) fn layer_policy_mismatch(&self, cold: &Frame) -> Option<NodeId> {
        let policy = |frame: &Frame, index| {
            let spec = frame.behaviour(index)?.handlers.layer.as_ref()?;
            Some((
                spec.modal,
                spec.policy,
                spec.scope,
                spec.opener,
                spec.handle,
                spec.on_dismiss.is_some(),
                spec.branch,
                spec.untabbable,
            ))
        };
        self.extras.iter().flatten().find_map(|ex| {
            ex.element.common()?.layer_read.as_ref()?;
            let index = self.frame.at_address(ex.frame_slot?)?;
            let cold_policy = cold.index_of(ex.id).and_then(|i| policy(cold, i));
            (self.frame.node(index)?.id == ex.id && policy(&self.frame, index) != cold_policy).then_some(ex.id)
        })
    }

    /// The frame as last laid out, for a test to make stale.
    #[cfg(all(test, debug_assertions))]
    pub(crate) fn frame_mut(&mut self) -> &mut Frame {
        Rc::make_mut(&mut self.frame)
    }

    /// The focus handles it finds nodes by.
    #[cfg(test)]
    pub(crate) fn focus_entries(&self) -> usize {
        self.by_focus.len()
    }

    /// Where the node holding focus `id` lies in the frame as laid out: its
    /// index, id and layer. The one word on where focus is, as the walk
    /// found it: what [`UiState::focus_at`] is taken from, and what a pass
    /// is checked against ([`Self::focus_settled`]).
    pub(crate) fn focus_location(&self, id: FocusId) -> Option<(usize, NodeId, u64)> {
        let e = self.by_focus.get(&id).and_then(|&u| self.extra(u))?;
        let i = self.frame.at_address(e.frame_slot?)?;
        self.frame
            .node(i)
            .filter(|n| n.id == e.id)
            .map(|n| (i, n.id, self.frame.layer_identity(i)))
    }

    /// Whether the last pass found the focused node where `state` (what it
    /// was built over) says it is: if not, the flags it resolved are of the
    /// place focus left, and another pass, over where it is, is due.
    pub(crate) fn focus_settled(&self, state: &UiState) -> bool {
        let found = state.focused.and_then(|id| self.focus_location(id)).map(|(i, _, _)| i);
        FocusAt::same(state.focus_at.as_ref(), &self.frame, found)
    }

    /// Take where the walk found the focused node (as the tree just patched
    /// left [`Self::by_focus`]) before the tree is placed. Moved, the scroll
    /// containers above where it was and where it is are placed again: what
    /// they tell their handles of the child holding focus depends on it.
    fn find_focus(&mut self, state: &UiState) {
        let now = state
            .focused
            .and_then(|f| self.by_focus.get(&f).copied())
            .and_then(|u| self.extra(u).map(|e| (u, e.id, e.layer)));
        // The same node under the same ancestors: nothing moved.
        let same = match (&self.focused, &now) {
            (Some((p, l)), Some((u, q, m))) => {
                p == q && l == m && self.focused_slots.iter().copied().eq(self.above(*u))
            }
            (None, None) => true,
            _ => false,
        };
        if same {
            return;
        }
        if self.focused.take().is_some() {
            // The scroll containers above where it was: from its nearest
            // ancestor still in the tree.
            let was = std::mem::take(&mut self.focused_slots);
            if let Some(&(u, _)) = was.iter().find(|&&(u, id)| self.extra(u).is_some_and(|e| e.id == id)) {
                if self.extra(u).is_some_and(|e| e.behaviour.scroll.is_some()) {
                    self.mark(u, need::PLACE);
                }
                self.mark_scrollers_above(u);
            }
            self.focused_slots = was;
        }
        self.focused_slots.clear();
        if let Some((u, id, l)) = now {
            self.mark_scrollers_above(u);
            self.focused = Some((id, l));
            let mut slots = std::mem::take(&mut self.focused_slots);
            slots.extend(self.above(u));
            self.focused_slots = slots;
        }
    }

    /// Slot `u` and its ancestors' slots, with their ids, innermost first.
    fn above(&self, u: u32) -> impl Iterator<Item = (u32, NodeId)> + '_ {
        std::iter::successors(Some(u), |&s| {
            self.extra(s)
                .map(|e| if e.parent == NO_SLOT { e.anchor } else { e.parent })
                .filter(|&p| p != NO_SLOT)
        })
        // Layers nest at most as deep as trees do.
        .take(MAX_TREE_DEPTH.saturating_mul(8))
        .filter_map(|s| self.extra(s).map(|e| (s, e.id)))
    }

    /// Whether the focused node, as the walk found it, is slot `u` or below it.
    fn focus_below(&self, u: u32) -> bool {
        self.focused_slots.iter().any(|&(s, _)| s == u)
    }

    /// Whether a node at `path` is in the tree.
    #[must_use]
    pub fn holds(&self, path: &NodePath) -> bool {
        self.by_path.contains_key(path)
    }

    /// The id of the node at `path`, if the tree holds one (tests).
    #[must_use]
    pub fn id_at(&self, path: &NodePath) -> Option<NodeId> {
        self.by_path.get(path).and_then(|&u| self.extra(u)).map(|e| e.id)
    }

    pub(crate) fn take_slot_report(&mut self, into: &mut Vec<SlotChange>) {
        if !Rc::make_mut(&mut self.frame).slot_changes.take_report(into) {
            into.extend(
                self.frame
                    .entries()
                    .filter_map(|(i, _)| self.frame.address(i).map(SlotChange::Inserted)),
            );
        }
    }

    /// What layout read outside any node changed: the next pass writes the
    /// whole frame and places every layer again.
    pub fn invalidate_all(&mut self) {
        self.frame_invalidated = true;
        for ex in self.extras.iter_mut().flatten() {
            for l in &mut ex.layers {
                l.memo = None;
            }
        }
    }

    /// The frame, taken: the next pass builds it anew.
    pub fn take_frame(&mut self) -> Frame {
        self.structure = true;
        let slot = Rc::make_mut(&mut self.frame);
        let frame = slot.next_publication();
        std::mem::replace(slot, frame)
    }

    /// Nodes the tree holds.
    #[must_use]
    pub fn len(&self) -> usize {
        self.extras.len().saturating_sub(self.free.len())
    }

    /// Whether there are zero layout nodes.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Whether a pass now would do anything: something marked a node, or
    /// the interactive state, the size or what moves changed since the last.
    #[must_use]
    pub fn is_clean(&self, root: &Element, width: f32, height: f32, state: &UiState) -> bool {
        let root = self.laid_out_root(root);
        let root_same = self.root.as_ref().and_then(|n| self.extra(n.user)).is_some_and(|e| {
            // An offstage root waits for its own marks alone.
            let needs = if e.offstage {
                e.own & need::RESOLVE
            } else {
                (e.own | e.below) & (need::RESOLVE | need::PLACE)
            };
            e.element.ptr_eq(root) && needs == 0
        });
        root_same
            && self.layer_ids.is_empty()
            && self.marks.with(Vec::is_empty)
            && self.size == (width, height)
            && self.seen.as_ref().is_some_and(|s| s.same_as(state))
    }

    fn viewport_anchor_for(&self, root: &Element) -> Option<&Element> {
        let (declared, anchor) = self.viewport_anchor.as_ref()?;
        declared.ptr_eq(root).then_some(anchor)
    }

    /// The root whose paths this layout assigned for the given declaration.
    pub(crate) fn laid_out_root<'a>(&'a self, declared: &'a Element) -> &'a Element {
        self.viewport_anchor_for(declared).unwrap_or(declared)
    }

    fn extra(&self, u: u32) -> Option<&Extra> {
        self.extras.get(usize::try_from(u).ok()?)?.as_deref()
    }

    fn extra_mut(&mut self, u: u32) -> Option<&mut Extra> {
        self.extras.get_mut(usize::try_from(u).ok()?)?.as_deref_mut()
    }

    fn alloc(&mut self, extra: Box<Extra>) -> u32 {
        if let Some(u) = self.free.pop()
            && let Some(slot) = usize::try_from(u).ok().and_then(|i| self.extras.get_mut(i))
        {
            *slot = Some(extra);
            // Another node's slot once: what held that one says nothing of this.
            self.marks.set_unseen(u, false);
            self.marks.set_unshown(u, false);
            return u;
        }
        self.extras.push(Some(extra));
        u32::try_from(self.extras.len().saturating_sub(1)).unwrap_or(u32::MAX)
    }

    /// Every node `node` holds (its children in flow and offstage, the
    /// layers it declares, and theirs) is held by a hidden node from now
    /// on, or no longer (ADR-0062): a mark of one asks for no frame while
    /// it is. `node` itself only when `below`: the hidden node's own
    /// bindings show it again, so its marks always ask. A node below that
    /// is hidden itself is seen again with the rest, and keeps what it
    /// holds unseen. O(subtree), once per hide and once per show.
    ///
    /// Not read to the end (ADR-0062, "Read through again", D593): whether
    /// a node can leave a hidden subtree for a shown parent without
    /// resolving (`project_children`, held layers). One that did would
    /// stay in the set and its marks would ask for no frame, so it would
    /// show an old value until something else resolved it. No test writes
    /// under a hidden or a dormant node and counts the frames asked for.
    fn set_unseen(&self, node: &Node, below: bool, unseen: bool) {
        if below {
            self.marks.set_unseen(node.user, unseen);
            if !unseen && self.extra(node.user).is_some_and(|e| e.offstage) {
                return;
            }
        }
        if let Some(e) = self.extra(node.user) {
            for n in e.layers.iter().filter_map(|l| l.node.as_ref()) {
                self.set_unseen(n, true, unseen);
            }
        }
        for c in node.children.iter().chain(&node.offstage) {
            self.set_unseen(c, true, unseen);
        }
    }

    /// `node` went offstage (hidden): it and everything it holds leave the
    /// frame while retained, so each reads neither hovered, pressed nor
    /// focused, as a node removed does; hit testing and focus, which write
    /// those from the frame, no longer reach them. Shown again, a node
    /// resolving writes its flags from the window's state, and hit testing
    /// from then on. What moves on each stops ([`Motion::hidden`], CSS's
    /// `display: none`), and each node below `node` that moved is marked to
    /// resolve, a mark that waits below the hidden node: shown again, it is
    /// sampled afresh. O(subtree), once per hide; nothing per frame.
    fn leave_frame(
        &self,
        node: &Node,
        motion: &mut Motion,
        below: bool,
        nominees: &mut crate::hash::Set<crate::reactive::OwnerId>,
        retired: &mut Vec<identity::Slot>,
    ) {
        if let Some(e) = self.extra(node.user) {
            if let Some(annotations) = &e.annotations {
                annotations.leave_frame();
            }
            if let Some(f) = e.interaction.flags() {
                f.leave_frame();
            }
            if !self.detached
                && let Some(o) = e.element.common().and_then(|c| c.exit_root)
            {
                nominees.insert(o);
            }
            if e.motion {
                motion.hidden(e.id);
                // Marked as a tracker marks (taken at the next pass, where
                // it waits below the hidden node).
                if below {
                    let cause = crate::profile::Cause::animation(e.site);
                    self.marks.try_with_mut(|m| m.push((node.user, need::RESOLVE, cause)));
                }
            }
            for n in e.layers.iter().filter_map(|l| l.node.as_ref()) {
                self.leave_frame(n, motion, true, nominees, retired);
            }
        }
        for c in node.children.iter().chain(&node.offstage) {
            self.leave_frame(c, motion, true, nominees, retired);
        }
        if let Some(slot) = self.extra(node.user).and_then(|ex| ex.frame_slot) {
            retired.push(slot);
        }
    }

    /// Keep the sparse placement index in step with the root's stamp.
    fn set_exit_root(
        &mut self,
        slot: u32,
        was: Option<crate::reactive::OwnerId>,
        now: Option<crate::reactive::OwnerId>,
    ) {
        if self.detached || was == now {
            return;
        }
        if let Some(owner) = was {
            self.exit_nominees.insert(owner);
            if let std::collections::hash_map::Entry::Occupied(mut entry) = self.exit_roots.entry(owner) {
                entry.get_mut().remove(&slot);
                if entry.get().is_empty() {
                    entry.remove();
                }
            }
        }
        if let Some(owner) = now {
            self.exit_roots.entry(owner).or_default().insert(slot);
            self.exit_nominees.insert(owner);
        }
    }

    /// Let `node` go with everything it holds: its children in flow and
    /// offstage and the layers it declares. Every id is freed at once (a
    /// node removed is gone; one declared again is new). One motion keeps
    /// a state for is told it left ([`Motion::left`]).
    fn release(&mut self, node: Node) {
        self.structure = true;
        let mut layers = Vec::new();
        let mut address = None;
        if let Some(slot) = usize::try_from(node.user).ok().and_then(|i| self.extras.get_mut(i))
            && let Some(mut ex) = slot.take()
        {
            address = ex.frame_slot;
            if ex.element.common().is_some_and(|c| c.virtual_row.is_some()) {
                self.row_nominees.remove(&node.user);
                self.retired_rows.push(ex.id);
                if let Some(mut targets) = self.row_targets.remove(&ex.id) {
                    self.retired_rows.append(&mut targets);
                }
            }
            self.set_exit_root(node.user, ex.element.common().and_then(|c| c.exit_root), None);
            #[cfg(test)]
            {
                self.identity_steps = self.identity_steps.saturating_add(1);
            }
            if self.by_id.get(&ex.id).is_some_and(|(u, _)| *u == node.user) {
                self.by_id.remove(&ex.id);
                self.ids.free(ex.id);
            }
            layers = std::mem::take(&mut ex.layers);
            if self.by_path.get(&ex.path) == Some(&node.user) {
                self.by_path.remove(&ex.path);
                #[cfg(debug_assertions)]
                if let Some(r) = self.referee.as_deref_mut()
                    && ex.text_binding.is_some()
                {
                    r.bound_spans(&ex.path, None);
                }
            }
            if let Some(f) = ex.focus_id
                && self.by_focus.get(&f) == Some(&node.user)
            {
                self.by_focus.remove(&f);
            }
            if let Some(f) = ex.claim
                && self.by_field.get(&f) == Some(&node.user)
            {
                self.by_field.remove(&f);
            }
            if ex.motion {
                self.released.push((ex.id, ex.path.clone()));
            }
            self.free.push(node.user);
        }
        // Its layers, lent out with its extra by a pass that unwound.
        if let Some(at) = self.lent.iter().position(|(s, _)| *s == node.user) {
            layers.extend(self.lent.swap_remove(at).1);
        }
        for c in node.children {
            self.release(c);
        }
        for c in node.offstage {
            self.release(c);
        }
        for l in layers {
            self.release_layer(l);
        }
        self.retired_frame.extend(address);
    }

    fn release_layer(&mut self, layer: HeldLayer) {
        self.clear_layer_placement(layer.report);
        if let Some(node) = layer.node {
            self.release(node);
        }
    }

    /// How many ids it has freed: what holds state by id lets go of what
    /// a freed one held when this changes.
    #[must_use]
    pub fn freed(&self) -> u64 {
        self.ids.freed()
    }

    /// Id slots retired for good at their last generation (ADR-0026,
    /// "Generations"; devtools `memory`).
    #[must_use]
    pub fn retired_ids(&self) -> u64 {
        self.ids.retired()
    }

    /// Whether `id` names a node of this tree (one hidden included).
    #[must_use]
    pub fn holds_id(&self, id: NodeId) -> bool {
        self.ids.holds(id)
    }

    /// Nodes built at a path another node held (tests).
    #[cfg(test)]
    pub(crate) fn duplicates(&self) -> u64 {
        self.duplicates
    }

    /// Ids its allocator holds (tests: none leak).
    #[cfg(test)]
    pub(crate) fn ids_held(&self) -> usize {
        self.ids.held()
    }

    /// Take slot `u`'s extra out, to resolve or place it. The layers it
    /// holds stay with the tree ([`Self::lent`]) until it is put back: an
    /// unwind that drops the extra drops none of them.
    fn take_extra(&mut self, u: u32) -> Option<Box<Extra>> {
        let mut ex = self.extras.get_mut(usize::try_from(u).ok()?)?.take()?;
        if !ex.layers.is_empty() {
            self.lent.push((u, std::mem::take(&mut ex.layers)));
        }
        Some(ex)
    }

    fn put_extra(&mut self, u: u32, mut extra: Box<Extra>) {
        if let Some(at) = self.lent.iter().rposition(|(s, _)| *s == u) {
            extra.layers = self.lent.swap_remove(at).1;
        }
        if let Some(slot) = usize::try_from(u).ok().and_then(|i| self.extras.get_mut(i)) {
            *slot = Some(extra);
        }
    }

    /// Mark `need` on node `u`, and as a need below on its ancestors. An
    /// offstage node wakes its parent only to be resolved (it may be shown
    /// again); what is marked below an offstage node waits there until it
    /// is shown (Chrome's `content-visibility` rule): no ancestor above it
    /// is marked, so a hidden subtree costs no visit.
    fn mark(&mut self, u: u32, need: u8) {
        self.mark_by(u, need, crate::profile::Cause::UNKNOWN);
    }

    /// [`Self::mark`], for `cause` (§3.2: a mark it holds already wins).
    fn mark_by(&mut self, u: u32, need: u8, cause: crate::profile::Cause) {
        let Some(ex) = self.extra_mut(u) else { return };
        let pass = engine::attr::pass();
        if ex.cause_pass != pass {
            ex.cause = crate::profile::Cause::UNKNOWN;
            ex.cause_pass = pass;
        }
        ex.cause.mark(cause);
        ex.own |= need;
        let need = if ex.offstage { need & need::RESOLVE } else { need };
        let mut p = ex.parent;
        let mut i = ex.parent_index;
        while p != NO_SLOT && need != 0 {
            let Some(e) = self.extra_mut(p) else { break };
            if !e.offstage
                && e.direct_children
                && need & (need::RESOLVE | need::VISIT) != 0
                && !e.patch_slots.dirty.contains(&i)
            {
                e.patch_slots.dirty.push(i);
            }
            i = e.parent_index;
            if e.below & need == need {
                break;
            }
            e.below |= need;
            if e.offstage {
                break;
            }
            p = e.parent;
        }
    }

    /// After a pass that panicked: every node the tree retains (each in
    /// its home, as the pass's guards left it) gets an extra again if the
    /// unwind dropped its own (the same id, what it was built as, its path,
    /// to resolve), and is resolved again in the next pass from its element
    /// (its element let go, so nothing is taken as patched). An id no
    /// retained node holds is released, and counted (tests: none is).
    /// O(retained nodes), once per panicking pass.
    fn repair(&mut self) {
        // Each node's extra may be another now, shown until it resolves:
        // every mark asks for a frame until a node is hidden again.
        self.marks.all_seen();
        let mut by_slot: crate::hash::Map<u32, NodeId> = crate::hash::Map::default();
        for (&id, (u, _)) in &self.by_id {
            by_slot.insert(*u, id);
        }
        let mut reached: crate::hash::Set<NodeId> = crate::hash::Set::default();
        let mut root = self.root.take();
        if let Some(n) = root.as_mut() {
            self.repair_node(n, NO_SLOT, NO_SLOT, &by_slot, &mut reached);
        }
        self.root = root;
        // Layers lent out with an extra no node reaches any more.
        let orphans: Vec<(u32, Vec<HeldLayer>)> = std::mem::take(&mut self.lent);
        for (_, layers) in orphans {
            for l in layers {
                self.release_layer(l);
            }
        }
        let mut lost: Vec<(NodeId, u32)> = self
            .by_id
            .iter()
            .filter(|(id, _)| !reached.contains(id))
            .map(|(id, (u, _))| (*id, *u))
            .collect();
        // Returning ids to the free list determines which ids the next pass issues.
        lost.sort_unstable_by_key(|&(id, _)| id);
        #[cfg(test)]
        {
            self.lost = self.lost.saturating_add(u64::try_from(lost.len()).unwrap_or(u64::MAX));
        }
        for &(id, u) in &lost {
            self.by_id.remove(&id);
            self.ids.free(id);
            if let Some(slot) = usize::try_from(u).ok().and_then(|i| self.extras.get_mut(i)) {
                *slot = None;
                if !self.free.contains(&u) {
                    self.free.push(u);
                }
            }
        }
        if !lost.is_empty() {
            let gone: crate::hash::Set<u32> = lost.iter().map(|&(_, u)| u).collect();
            self.by_path.retain(|_, u| !gone.contains(u));
            self.by_focus.retain(|_, u| !gone.contains(u));
            self.by_field.retain(|_, u| !gone.contains(u));
        }
    }

    /// [`Self::repair`] for `node`, a child of slot `parent` (a layer's
    /// root: declared by slot `anchor`), and everything it holds.
    fn repair_node(
        &mut self,
        node: &mut Node,
        parent: u32,
        anchor: u32,
        by_slot: &crate::hash::Map<u32, NodeId>,
        reached: &mut crate::hash::Set<NodeId>,
    ) {
        let u = node.user;
        let Some(&id) = by_slot.get(&u) else { return };
        reached.insert(id);
        #[cfg(test)]
        {
            self.identity_steps = self.identity_steps.saturating_add(1);
        }
        if self.extra(u).is_none() {
            let ident = self.by_id.get(&id).map(|(_, i)| i.clone());
            if let Some(ident) = ident {
                let mut ex = Extra::new(id, ident.path, ident.ev, Inherit::root(), 0, parent);
                ex.site = node.site;
                ex.anchor = anchor;
                self.put_extra(u, Box::new(ex));
            }
        }
        let mut layers = Vec::new();
        if let Some(ex) = self.extra_mut(u) {
            ex.element = Element::Empty;
            ex.inherit = None;
            ex.own |= need::RESOLVE;
            ex.below |= need::RESOLVE;
            ex.parent = parent;
            layers = std::mem::take(&mut ex.layers);
        }
        for c in node.children.iter_mut().chain(node.offstage.iter_mut()) {
            self.repair_node(c, u, NO_SLOT, by_slot, reached);
        }
        for l in &mut layers {
            l.memo = None;
            l.span_anchor = None;
            l.unbuilt = None;
            if let Some(n) = l.node.as_mut() {
                self.repair_node(n, NO_SLOT, u, by_slot, reached);
            }
        }
        if let Some(ex) = self.extra_mut(u) {
            ex.layers = layers;
        }
        node.invalidate();
    }

    /// The scroll containers holding node `u` (focus within them moved).
    fn mark_scrollers_above(&mut self, u: u32) {
        let mut p = self.extra(u).map_or(NO_SLOT, |e| e.parent);
        while p != NO_SLOT {
            let Some(e) = self.extra(p) else { break };
            let (scrolls, up) = (e.behaviour.scroll.is_some(), e.parent);
            if scrolls {
                self.mark(p, need::PLACE);
            }
            p = up;
        }
    }

    /// Take in what signal writes marked and what of the interactive state
    /// changed since the last pass, as marks.
    fn take_marks(&mut self, state: &UiState) {
        let marks = self.marks.with_mut(std::mem::take);
        for &(u, need, cause) in &marks {
            self.mark_by(u, need, cause);
        }
        // Give the buffer back, so marking allocates nothing once it has grown.
        let mut marks = marks;
        marks.clear();
        self.marks.try_with_mut(|m| {
            if m.is_empty() {
                *m = marks;
            }
        });
        // The scroll writes since the last pass, taken: this pass places
        // them (a detached tree, the cold check's, leaves them to the
        // window's own).
        let written = if self.detached {
            Set::default()
        } else {
            let mut w = state.scroll.take_written();
            w.extend(state.scroll_generation.take_written());
            w
        };
        let Some(mut seen) = self.seen.take() else {
            self.seen = Some(Seen::of(state));
            return;
        };
        // Hover, press and focus reach the nodes' styles through their
        // `Interaction`s' signals, which hit testing and focus write. What
        // focus moving changes here is placed: an input's frame node says
        // whether it holds focus (its caret), and the scroll containers
        // above the nodes it left and came to keep it in view.
        if seen.focused != state.focused || seen.focus_visible != state.focus_visible {
            for f in [seen.focused, state.focused].into_iter().flatten() {
                if let Some(&u) = self.by_focus.get(&f) {
                    self.mark(u, need::PLACE);
                    self.mark_scrollers_above(u);
                }
            }
            seen.focused = state.focused;
            seen.focus_visible = state.focus_visible;
        }
        // The scroll containers written since the last pass, and only
        // those ([`ByScroller`]'s log).
        for &id in &written {
            #[cfg(test)]
            {
                self.scroll_marked = self.scroll_marked.saturating_add(1);
            }
            // Placed for its scroll: a scroll of this scroller (§3.2).
            if let Some(&(u, _)) = self.by_id.get(&id) {
                let site = self.extra(u).map_or(crate::profile::site::Site::ROOT, |e| e.site);
                self.mark_by(u, need::PLACE, crate::profile::Cause::scroll(site));
            }
        }
        if seen.scale != state.scale {
            // Scroll offsets and moving translations round to the new pixels.
            self.structure = true;
            seen.scale = state.scale;
            // A scroll container's layout hook is told the scale it was
            // placed at (a list chooses the rows it builds in device pixels,
            // D455 3): each is placed again at the new one. Rare: no scratch.
            let scrollers: Vec<u32> = self
                .by_id
                .values()
                .map(|&(u, _)| u)
                .filter(|&u| self.extra(u).is_some_and(|e| e.behaviour.scroll.is_some()))
                .collect();
            for u in scrollers {
                self.mark(u, need::PLACE);
            }
            // A single line input's line is sized in device pixels (D529).
            let inputs: Vec<u32> = self
                .by_id
                .values()
                .map(|&(u, _)| u)
                .filter(|&u| {
                    self.extra(u)
                        .is_some_and(|e| matches!(&e.content, Pending::Input(p) if !p.multiline))
                })
                .collect();
            for u in inputs {
                self.mark(u, need::RESOLVE);
            }
        }
        self.seen = Some(seen);
    }
}

/// What one patch pass reads and fills.
struct Pass<'s> {
    state: &'s UiState,
    motion: &'s mut Motion,
    todo: &'s mut std::collections::VecDeque<LayerTodo>,
}

/// Lay `root` out on a tree of its own, cold: what the retained tree's
/// layout must equal (the cold check, tests).
pub fn layout(
    root: &Element,
    width: f32,
    height: f32,
    state: &UiState,
    motion: &mut Motion,
    text: &mut TextSystem,
) -> Frame {
    layout_carrying(root, width, height, state, motion, text, None)
}

/// [`layout`], the layers that `window`'s tree holds open painting in the
/// order they opened there (ADR-0024): the cold check's build, which
/// carries the window's retained state and nothing of its history else.
pub(crate) fn layout_carrying(
    root: &Element,
    width: f32,
    height: f32,
    state: &UiState,
    motion: &mut Motion,
    text: &mut TextSystem,
    window: Option<&LayoutTree>,
) -> Frame {
    layout_trial(root, (width, height), state, motion, text, window, None)
}

pub(crate) fn layout_trial(
    root: &Element,
    (width, height): (f32, f32),
    state: &UiState,
    motion: &mut Motion,
    text: &mut TextSystem,
    window: Option<&LayoutTree>,
    trial: Option<TrialStyle>,
) -> Frame {
    let mut tree = LayoutTree::new();
    tree.trial = trial;
    tree.detached = true;
    #[cfg(debug_assertions)]
    {
        tree.referee = None;
    }
    tree.ids = crate::geometry::Ids::new(crate::geometry::Domain::Cold);
    if let Some(w) = window {
        // A node takes the id the window's frame shows at its derived path
        // when its kind matches, else a cold id (ADR-0026, "As built
        // (K4e)", D039): the cold check referees values; identity across
        // frames is the referee's ([`referee`]). Hidden nodes are in
        // neither frame.
        let live = w.frame();
        Rc::make_mut(&mut tree.frame).reserve_cold(live.len());
        for (i, n) in live.entries() {
            tree.carried_ids
                .entry(live.path_of(i))
                .or_default()
                .push((n.id, identity::content_kind(&n.content)));
        }
        tree.carried = w.held_layers_opened();
        tree.opened = w.opened;
        tree.held = w.held_values();
    }
    tree.layout(root, width, height, state, motion, text);
    std::mem::take(Rc::make_mut(&mut tree.frame))
}

/// The wrap width a text node is drawn with, given its area.
#[must_use]
pub fn text_width(text: &ResolvedText, area: &Bounds) -> Option<f32> {
    leaf::wrap_width(text, area.width)
}

#[cfg(test)]
mod phases;

#[cfg(test)]
#[expect(
    clippy::arithmetic_side_effects,
    clippy::as_conversions,
    reason = "tests: seeds, counts and offsets are small"
)]
mod tests;
