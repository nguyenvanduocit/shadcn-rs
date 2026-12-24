//! What a screen reader is told about a frame (ADR-0009, ADR-0021): an
//! AccessKit tree of the laid out nodes, each with the role, name and state
//! its [`Semantics`] or its content give it, the window as its root and
//! each layer a child of it.
//!
//! **A node's semantics are a phase of it.** [`Accessibility`] keeps what
//! each node's AccessKit node was built from the last time it was sent (its
//! role, name, state, box, text, and its child list) and, for a new frame,
//! builds and sends only the nodes whose inputs differ: new or changed
//! nodes, and parents whose child list changed. A node gone from the frame
//! is not sent; its parent, sent with the list it has now, removes it with
//! its subtree. A screen reader connecting gets the whole tree once
//! ([`Accessibility::reset`]). Nothing runs while no assistive technology
//! listens: the window asks for an update only then.
//!
//! **Text fields** have a `TextRun` child per line of their text (per part
//! of a line in one direction, at most 256 characters), with each
//! character's length, position and width and where words start, and the
//! field the selection over them, so a screen reader moves by character,
//! word and line and follows the caret. `SetTextSelection` comes back as
//! input (`selection_in`).
//!
//! **A paragraph in a selection area** ([`crate::Div::selection_area`]) is a
//! label with the same runs and its own part of what the area has selected,
//! and takes `SetTextSelection`. One holding links or inline objects is told
//! as before, by the pieces around them, with no selection.
//!
//! **Rows** (a node with a row index, as [`crate::list::virtual_each`] marks
//! its rows) take the role their list's role implies and their place in the
//! whole list: position and size of set, row index; the list carries the
//! row count.
//!
//! **Scrolling moves one node.** A scroll container's node carries the
//! translation to its content (AccessKit's `transform`), and the nodes
//! inside it have their boxes relative to that content, as Chromium's
//! accessibility tree keeps a scroll offset apart from the boxes under it:
//! a scroll sends the container alone.
//! A painted transform likewise belongs to the node that declares it.
//! AccessKit applies the affine to that node and all of its descendants.
//!
//! **Layers** (ADR-0024): a modal layer's region is marked modal, and
//! while it is open every subtree below it (the page, the layers under it)
//! is hidden, in the same update that moves focus into it; closing shows
//! them again in the update that gives focus back. An inert subtree is
//! left out.
//!
//! **Relations** (`labelled_by`, `described_by`, `controls`, `owns`,
//! `active_descendant`) name their targets by [`NodeRef`], never by a
//! string id, and are told only towards targets the tree holds: a node
//! is sent again when one of its targets comes or goes.
//!
//! Ids are hashes of node paths, a text run's of its field's id and its
//! index; debug builds check that no two nodes of a frame share one.

use std::borrow::Cow;
use std::hash::{BuildHasher, Hash, Hasher};
use std::rc::Rc;
use std::time::{Duration, Instant};

use accesskit::{
    Action, Affine, Node, NodeId, Rect, Role, TextDirection, TextPosition, TextSelection, Toggled, TreeId, TreeInfo,
    TreeUpdate,
};

use crate::element::{ElementKey, InputType, Relations, RowGroup, Semantics};
use crate::focus::FocusId;
use crate::geometry::Bounds;
use crate::layout::{Behaviour, Content, Frame, FrameNode, ReadAt, Since, input_text};
use crate::style::ResolvedText;
use crate::text::{MarkAttribute, MarkedRun, PlacedMarks, TextRun, TextSystem, mark_runs, mark_style};

mod announcement;
pub(crate) use announcement::Speech;
pub use announcement::{Announcement, Live, SharedString, announce};

/// Where the application declared a virtual row.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct RowSource {
    /// List that supplied the virtual row.
    pub list: &'static str,
    /// Component associated with the row declaration.
    pub component: &'static str,
    /// Caller location of the row declaration.
    pub site: &'static std::panic::Location<'static>,
}

impl RowSource {
    #[track_caller]
    pub(crate) fn of<T>(_: &T) -> Self {
        let list = std::any::type_name::<T>().trim_end_matches("::{{closure}}");
        Self {
            list,
            component: list,
            site: std::panic::Location::caller(),
        }
    }
}

/// A virtual row whose semantics or group disagree with its list's contract.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct RowFault {
    /// List that supplied the virtual row.
    pub list: &'static str,
    /// Component associated with the row declaration.
    pub component: &'static str,
    /// Caller location of the row declaration.
    pub site: &'static std::panic::Location<'static>,
    /// Mismatch between the mounted row and its declared semantics.
    pub reason: &'static str,
}

pub(crate) fn report_row_fault(fault: RowFault) {
    eprintln!(
        "gui: {} in list `{}`, row `{}` at {}",
        fault.reason, fault.list, fault.component, fault.site
    );
    crate::field::row_role_fault(fault);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum RowRole {
    Generic,
    Item(usize),
}

/// Accessibility's reader of laid-out geometry ([`crate::layout::Sight`]).
#[derive(Clone, Copy)]
pub(crate) struct Sight(());

/// Accessibility's `Sight`.
const SIGHT: Sight = Sight(());

/// The window, the root every layer hangs from.
const WINDOW: NodeId = NodeId(0);

/// The node refs made, numbered.
static NEXT_REF: crate::engine::IdKind = crate::engine::IdKind::new("node ref");

/// A caller-owned name for alignment and relations. Attaching the same name
/// to a new mount transfers it there. Leaving nodes relinquish their names
/// as their exit starts. Simultaneous live carriers are reported and the
/// first in frame order owns the name.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct NodeRef(u64);

impl Default for NodeRef {
    fn default() -> Self {
        Self::new()
    }
}

impl NodeRef {
    /// Create a fresh reference for relating accessibility nodes across frames.
    #[must_use]
    pub fn new() -> Self {
        Self(crate::engine::unique_id(&NEXT_REF))
    }
}

/// A node's relations as told: towards the nodes the tree holds.
#[derive(Clone, Debug, Default, PartialEq)]
struct Told {
    labelled_by: Vec<NodeId>,
    described_by: Vec<NodeId>,
    controls: Vec<NodeId>,
    owns: Vec<NodeId>,
    active_descendant: Option<NodeId>,
}

impl Told {
    fn of(r: &Relations, frame: &Frame, slots: &[Option<Slot>]) -> Self {
        let resolve = |name| slots.get(frame.ref_index(name)?).copied().flatten().map(|s| s.id);
        let ids = |v: &[NodeRef]| v.iter().copied().filter_map(resolve).collect();
        Self {
            labelled_by: ids(&r.labelled_by),
            described_by: ids(&r.described_by),
            controls: ids(&r.controls),
            owns: ids(&r.owns),
            active_descendant: r.active_descendant.and_then(resolve),
        }
    }

    fn apply(&self, node: &mut Node) {
        if !self.labelled_by.is_empty() {
            node.set_labelled_by(self.labelled_by.clone());
        }
        if !self.described_by.is_empty() {
            node.set_described_by(self.described_by.clone());
        }
        if !self.controls.is_empty() {
            node.set_controls(self.controls.clone());
        }
        if !self.owns.is_empty() {
            node.set_owns(self.owns.clone());
        }
        if let Some(a) = self.active_descendant {
            node.set_active_descendant(a);
        }
    }
}

/// The hasher ids are made with: fast and the same in every run.
fn hasher() -> impl Hasher {
    foldhash::fast::FixedState::with_seed(0xa11e_5021).build_hasher()
}

/// A node's identity across frames: its published [`crate::geometry::NodeId`]
/// (ADR-0026), kept through a keyed move and a frame that rebuilds
/// everything, never another node's.
pub(crate) fn id_of(id: crate::geometry::NodeId) -> NodeId {
    NodeId(id.published())
}

/// The id of text run `index` of the field `parent`: in the synthetic
/// domain (the top bits 2), so it never names a node.
fn run_id(parent: NodeId, index: usize) -> NodeId {
    let mut h = hasher();
    (parent.0, index, "run").hash(&mut h);
    NodeId((h.finish() & ((1 << 62) - 1)) | (2 << 62))
}

fn group_id(column: NodeId, heading: ElementKey) -> NodeId {
    let mut h = hasher();
    (column.0, heading).hash(&mut h);
    NodeId((h.finish() & ((1 << 61) - 1)) | (3 << 62) | (1 << 61))
}

fn marked_run_id(parent: NodeId, run: &MarkedRun) -> NodeId {
    if run.part == 0 {
        return run_id(parent, run.original);
    }
    let mut h = hasher();
    (parent.0, run.original, run.part, "marked run").hash(&mut h);
    NodeId((h.finish() & ((1 << 62) - 1)) | (2 << 62))
}

/// The node an action from assistive technology names, in `frame`: none
/// when the tree leaves it out (it or an ancestor hidden, inert or not
/// rendered), so an action queued for a node since dropped does nothing.
#[must_use]
pub fn target(frame: &Frame, id: NodeId) -> Option<usize> {
    let i = frame.index_of(crate::geometry::NodeId::from_published(id.0)?)?;
    // Shown ([`Frame::shown`]), and out of the tree by none of its
    // ancestors' semantics.
    let in_tree = |k: usize| frame.shown(k) && frame.behaviour(k).is_some_and(|b| !b.semantics.hidden);
    let mut at = Some(i);
    while let Some(k) = at {
        if !in_tree(k) {
            return None;
        }
        at = frame.node(k).and_then(|n| n.parent);
    }
    Some(i)
}

/// The whole tree for `frame`, laid out at `scale` physical pixels per
/// logical one, with focus on the node `focused` names.
#[must_use]
pub fn tree(frame: &Frame, focused: Option<FocusId>, scale: f32, title: &str, text: &mut TextSystem) -> TreeUpdate {
    Accessibility::default().update(frame, focused, scale, title, text)
}

/// What the last update cost.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct AccessStats {
    /// Nodes sent (text runs included).
    pub sent: usize,
    /// Frame nodes read.
    pub visited: usize,
    /// Nodes in the tree.
    pub nodes: usize,
    /// Whether it was the whole tree.
    pub full: bool,
    /// Text runs compared with those sent before, to send only what changed.
    pub compared: usize,
    /// Text runs built: only for a field whose text, box or look changed,
    /// never for its caret or selection alone.
    pub runs_built: usize,
    /// Elapsed time spent building this accessibility update.
    pub took: Duration,
}

/// How much of a kept node an update changed.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Dirty {
    /// Nothing of its own (its child list, perhaps).
    No,
    /// The node, not a field's runs: its caret or selection moved, or it
    /// scrolled (its runs are in its content's space).
    Node,
    /// A field's text, box or look: its runs are built again.
    Runs,
}

/// What a field's text runs are built from (its caret and selection
/// apart: they move over the runs, which stay).
#[derive(Clone, Debug, PartialEq)]
struct Field {
    area: Bounds,
    text: ResolvedText,
    multiline: bool,
    /// Being edited: its text is never cut short.
    focused: bool,
    marks: Option<Rc<PlacedMarks>>,
}

/// Everything a node's AccessKit node is built from (its children aside).
/// Borrowed from the frame while compared; owned once kept. Boxes are in
/// the space of the nearest scroll container's content around it.
#[derive(Clone, Debug, PartialEq)]
struct Inputs<'f> {
    role: Role,
    bounds: Bounds,
    /// The node's painted transform and scroll translation in its parent's space.
    transform: Option<Affine>,
    scroll: Option<(f32, f32)>,
    label: Option<Cow<'f, str>>,
    value: Option<Cow<'f, str>>,
    placeholder: Option<Cow<'f, str>>,
    field: Option<Field>,
    /// A field's selection, (anchor, caret), in what it shows, or the part
    /// of a paragraph its area has selected.
    selection: Option<(usize, usize)>,
    /// A paragraph whose text is selected in an area.
    selectable: bool,
    read_only: bool,
    focusable: bool,
    clickable: bool,
    scrolls_into_view: bool,
    disabled: bool,
    checked: Option<Toggled>,
    selected: Option<bool>,
    expanded: Option<bool>,
    orientation: Option<crate::style::Axis>,
    /// Its value in a range, and whether its keys step it.
    range: Option<Cow<'f, crate::element::ValueRange>>,
    row_count: Option<usize>,
    /// Its index among its list's rows.
    row_index: Option<usize>,
    row_group: Option<RowGroup>,
    /// Its place in its set, from 1, and the set's size when known.
    set: Option<(usize, Option<usize>)>,
    /// It is a modal layer's region (`aria-modal`).
    modal: bool,
    /// A root below the top modal layer: hidden with its subtree.
    hidden: bool,
    relations: Cow<'f, Relations>,
    announce: Cow<'f, crate::element::Announce>,
    /// Its effective language from [`Frame::up`] ancestry, told on the
    /// node and on its text runs.
    lang: Option<Rc<str>>,
}

fn owned(c: Option<Cow<'_, str>>) -> Option<Cow<'static, str>> {
    c.map(|c| Cow::Owned(c.into_owned()))
}

impl Inputs<'_> {
    fn into_owned(self) -> Inputs<'static> {
        Inputs {
            label: owned(self.label),
            value: owned(self.value),
            placeholder: owned(self.placeholder),
            role: self.role,
            bounds: self.bounds,
            transform: self.transform,
            scroll: self.scroll,
            field: self.field,
            selection: self.selection,
            selectable: self.selectable,
            read_only: self.read_only,
            focusable: self.focusable,
            clickable: self.clickable,
            scrolls_into_view: self.scrolls_into_view,
            disabled: self.disabled,
            checked: self.checked,
            selected: self.selected,
            expanded: self.expanded,
            orientation: self.orientation,
            range: self.range.map(|r| Cow::Owned(r.into_owned())),
            row_count: self.row_count,
            row_index: self.row_index,
            row_group: self.row_group,
            set: self.set,
            modal: self.modal,
            hidden: self.hidden,
            relations: Cow::Owned(self.relations.into_owned()),
            announce: Cow::Owned(self.announce.into_owned()),
            lang: self.lang,
        }
    }
}

/// A node as last sent.
struct Kept {
    inputs: Inputs<'static>,
    /// Its children in the frame (its text runs apart).
    children: Vec<NodeId>,
    /// A field's text runs.
    runs: Vec<(NodeId, Node)>,
    inline: Option<InlineChildren>,
    /// Its relations as last told.
    told: Told,
    /// The update that last saw it.
    stamp: u64,
}

#[derive(PartialEq)]
struct GroupKept {
    parent: NodeId,
    key: ElementKey,
    children: Vec<NodeId>,
    bounds: Bounds,
    label: String,
}

impl GroupKept {
    fn node(&self) -> Node {
        let mut node = Node::new(Role::Group);
        node.set_children(self.children.clone());
        node.set_bounds(rect(self.bounds));
        node.set_label(self.label.as_str());
        node
    }
}

#[derive(PartialEq)]
struct InlineChildren {
    order: Vec<NodeId>,
    runs: Vec<(NodeId, Node)>,
}

impl InlineChildren {
    /// Its runs as they are read.
    fn in_order(&self) -> impl Iterator<Item = (NodeId, &Node)> {
        self.order.iter().filter_map(|id| {
            let at = self.runs.binary_search_by_key(&id.0, |(id, _)| id.0).ok()?;
            self.runs.get(at).map(|(id, run)| (*id, run))
        })
    }
}

impl Kept {
    fn run_count(&self) -> usize {
        self.runs
            .len()
            .saturating_add(self.inline.as_ref().map_or(0, |i| i.runs.len()))
    }
}

/// The window's node as last sent.
#[derive(PartialEq)]
struct WindowKept {
    title: String,
    scale: f32,
    viewport: Bounds,
    children: Vec<NodeId>,
}

/// A node of the frame as last read, once it is known to be shown: what
/// its children's inputs are read under.
#[derive(Clone, Copy, PartialEq)]
struct Slot {
    id: NodeId,
    /// The role and row count of the nearest list around it (itself included).
    set: Option<(Role, usize)>,
    /// It is inside a scroll container (or is one).
    scrolls: bool,
    /// It or a node around it is unavailable ([`crate::Div::unavailable`]):
    /// read as disabled, as Chrome reads what an `aria-disabled` element
    /// holds, though it keeps its focus and its own actions.
    unavailable: bool,
    /// Where the space its children's boxes are in starts, in window pixels:
    /// a scroll container's content, moving with it.
    space: (f32, f32),
}

/// What reading one frame node gave.
struct Read {
    slot: Option<Slot>,
    /// How its inputs differ from those last sent (all, when it is new).
    dirty: Dirty,
    focus: Option<FocusId>,
    group_changed: bool,
}

/// The tree a screen reader holds, kept so each frame reads and sends only
/// what changed (ADR-0021).
///
/// It keeps, per frame node, what the last update read (whether it is
/// shown, the space and list its children are read in, its focus) and the
/// frame's child lists. An update after one that read the same frame
/// structure reads only the nodes the frame's change log names (written in
/// place by layout), their subtrees where what their children are read
/// under changed, and the tabs above them (a tab is named by the text
/// inside it); it sends those whose inputs changed and the parents whose
/// list of shown children changed. A frame rebuilt (nodes came, went or
/// moved) is read whole, still sending only what differs.
#[derive(Default)]
pub struct Accessibility {
    speech: announcement::Sent,
    last_sent_focus: Option<NodeId>,
    kept: crate::hash::Map<NodeId, Kept>,
    groups: crate::hash::Map<NodeId, GroupKept>,
    window: Option<WindowKept>,
    stamp: u64,
    /// Where it read the frame's change log up to.
    read: ReadAt,
    /// Per frame node, as last read.
    slots: Vec<Option<Slot>>,
    focus_at: Vec<Option<FocusId>>,
    /// Label defaults depend on the current carrier even when the label itself is unchanged.
    labels: crate::hash::Map<NodeRef, Vec<usize>>,
    associations: crate::hash::Map<usize, (Option<NodeRef>, Option<NodeRef>)>,
    /// Per frame node, its children in the frame, and the nodes without a parent.
    kids: Vec<Vec<u32>>,
    roots: Vec<u32>,
    /// Deferred layer roots indexed by their declarer in [`Frame::up`].
    /// The frame rebuild defines these links. The roots depend on their
    /// declarer's language and remain window children.
    layer_kids: crate::hash::Map<usize, Vec<usize>>,
    /// The node each focus handle is on.
    focus: crate::hash::Map<FocusId, NodeId>,
    /// The nodes that have relations.
    relating: crate::hash::Set<NodeId>,
    /// The layers of the frame last read, and its top modal layer's floor
    /// then (everything before it is hidden).
    layers: crate::layer::Stack,
    floor: usize,
    /// Text runs kept, over every field.
    runs: usize,
    /// Effective language per frame node, including nodes filtered out of the
    /// platform tree. Zero means none; other ids index into `langs`.
    effective_lang: Vec<u32>,
    /// The language tags read, each once.
    langs: Vec<Rc<str>>,
    lang_ids: crate::hash::Map<Rc<str>, u32>,
    /// Scratch kept across updates.
    seen: Vec<u64>,
    list: Vec<NodeId>,
    stats: AccessStats,
}

impl Accessibility {
    /// Forget what was sent: the next update is the whole tree (a screen
    /// reader connected again, or went away).
    pub fn reset(&mut self) {
        self.speech = announcement::Sent::default();
        self.last_sent_focus = None;
        self.kept.clear();
        self.groups.clear();
        self.window = None;
        self.read = ReadAt::default();
    }

    /// What the last update cost.
    #[must_use]
    pub fn stats(&self) -> AccessStats {
        self.stats
    }

    pub(crate) fn admit_next_announcement(&mut self, speech: &mut Speech) {
        if !crate::engine::forking() {
            self.speech.admit_next(speech, self.window.is_none());
        }
    }

    pub(crate) fn check_delivery_of(&mut self, live: &Self) {
        self.speech.through = live.speech.through;
    }

    /// Update the adapter between frames without resolving any view inputs.
    pub(crate) fn speech_delta(&mut self) -> Option<TreeUpdate> {
        let focus = self.last_sent_focus?;
        let started = Instant::now();
        let mut nodes = Vec::new();
        let speech_nodes = self.speech.update(false, &mut nodes);
        self.stats = AccessStats {
            nodes: self
                .kept
                .len()
                .saturating_add(self.groups.len())
                .saturating_add(1)
                .saturating_add(self.runs)
                .saturating_add(speech_nodes),
            sent: nodes.len(),
            took: started.elapsed(),
            ..AccessStats::default()
        };
        Some(TreeUpdate {
            nodes,
            tree: None,
            tree_id: TreeId::ROOT,
            focus,
        })
    }

    /// The update that brings the tree last sent to `frame` (the whole
    /// tree when none was sent), laid out at `scale`, focus on `focused`.
    pub fn update(
        &mut self,
        frame: &Frame,
        focused: Option<FocusId>,
        scale: f32,
        title: &str,
        text: &mut TextSystem,
    ) -> TreeUpdate {
        let started = Instant::now();
        let full = self.window.is_none();
        self.stamp = self.stamp.wrapping_add(1);
        let log = frame.slot_changes.since(&mut self.read);
        self.layers.refresh(frame);
        let floor_changed = std::mem::replace(&mut self.floor, self.layers.floor_layer) != self.floor;
        // What to send: frame indices, and how their inputs changed (not
        // at all: only their child list).
        let mut emit: Vec<(usize, Dirty)> = Vec::new();
        let mut window_moved = false;
        let mut nodes = Vec::new();
        let visited = match log {
            Since::Logged(log) if !full => {
                self.patch(frame, log, floor_changed, &mut emit, &mut nodes, &mut window_moved)
            }
            Since::Logged(_) | Since::Rebuilt | Since::FellBehind => {
                window_moved = true;
                self.walk(frame, &mut emit, &mut nodes)
            }
        };
        nodes.reserve(emit.len());
        let mut paragraphs = Vec::new();
        match log {
            Since::Logged(log) if !full => {
                for change in log {
                    let Some(i) = frame.at_address(change.slot()) else {
                        continue;
                    };
                    if let Some(n) = frame.node(i) {
                        paragraphs.push(i);
                        paragraphs.extend(n.parent);
                        if n.acting_text
                            && let Some(children) = self.kids.get(i)
                        {
                            paragraphs.extend(children.iter().filter_map(|&child| {
                                let child = usize::try_from(child).ok()?;
                                frame.node(child)?.span.as_ref().map(|_| child)
                            }));
                        }
                    }
                }
                paragraphs.extend(emit.iter().map(|&(i, _)| i));
                paragraphs.sort_unstable();
                paragraphs.dedup();
            }
            _ => paragraphs.extend(frame.entries().map(|(i, _)| i)),
        }
        for i in paragraphs {
            if self.inline_children(frame, i, text, &mut nodes) {
                emit.push((i, Dirty::No));
            }
        }
        emit.sort_unstable_by_key(|&(i, _)| i);
        emit.dedup_by(|b, a| {
            if a.0 == b.0 {
                a.1 = a.1.max(b.1);
                true
            } else {
                false
            }
        });
        let (mut compared, mut runs_built) = (0_usize, 0_usize);
        for &(i, dirty) in &emit {
            let Some(slot) = self.slots.get(i).copied().flatten() else {
                continue;
            };
            let Some(k) = self.kept.get_mut(&slot.id) else { continue };
            // A caret moved or a field scrolled keeps the runs sent.
            let dirty = dirty == Dirty::Runs;
            if dirty && let Some(field) = &k.inputs.field {
                let value = k.inputs.value.as_deref().unwrap_or("");
                let runs = run_nodes(slot.id, value, field, k.inputs.lang.as_deref(), text);
                runs_built = runs_built.saturating_add(runs.len());
                // A run's id is its index ([`run_id`]): each compared with
                // the one sent at its index alone.
                let mut old_by_id = None;
                for (i, (rid, run)) in runs.iter().enumerate() {
                    compared = compared.saturating_add(1);
                    let before = k
                        .runs
                        .get(i)
                        .filter(|(kid, _)| kid == rid)
                        .map(|(_, node)| node)
                        .or_else(|| {
                            old_by_id
                                .get_or_insert_with(|| {
                                    k.runs
                                        .iter()
                                        .map(|(id, node)| (*id, node))
                                        .collect::<crate::hash::Map<_, _>>()
                                })
                                .get(rid)
                                .copied()
                        });
                    if before != Some(run) {
                        nodes.push((*rid, run.clone()));
                    }
                }
                self.runs = self.runs.saturating_sub(k.runs.len()).saturating_add(runs.len());
                k.runs = runs;
            } else if dirty && !k.runs.is_empty() {
                self.runs = self.runs.saturating_sub(k.runs.len());
                k.runs.clear();
            }
            k.told = Told::of(&k.inputs.relations, frame, &self.slots);
            nodes.push((slot.id, build(k)));
        }
        // A node whose relation's target came or went is told again.
        if !self.relating.is_empty() {
            let mut relating: Vec<NodeId> = self.relating.iter().copied().collect();
            relating.sort_unstable_by_key(|id| id.0);
            for id in relating {
                let Some(k) = self.kept.get_mut(&id).filter(|k| !k.inputs.relations.is_empty()) else {
                    self.relating.remove(&id);
                    continue;
                };
                let told = Told::of(&k.inputs.relations, frame, &self.slots);
                if told != k.told && !nodes.iter().any(|(n, _)| *n == id) {
                    k.told = told;
                    nodes.push((id, build(k)));
                }
            }
        }

        let children = if window_moved {
            self.roots
                .iter()
                .filter_map(|&r| {
                    self.slots
                        .get(usize::try_from(r).unwrap_or(usize::MAX))
                        .copied()
                        .flatten()
                        .map(|s| s.id)
                })
                .chain(announcement::REGIONS)
                .collect()
        } else {
            self.window.as_ref().map(|w| w.children.clone()).unwrap_or_default()
        };
        let window = WindowKept {
            title: title.to_owned(),
            scale,
            viewport: frame.viewport(SIGHT),
            children,
        };
        if self.window.as_ref() != Some(&window) {
            let mut node = Node::new(Role::Window);
            node.set_label(title);
            node.set_transform(Affine::scale(f64::from(scale)));
            node.set_bounds(rect(frame.viewport(SIGHT)));
            node.set_children(window.children.clone());
            nodes.push((WINDOW, node));
            self.window = Some(window);
        }
        let tree = full.then(|| {
            let mut info = TreeInfo::new(WINDOW);
            info.toolkit_name = Some("gui".to_owned());
            info
        });
        let focus = focused.and_then(|f| self.focus.get(&f).copied()).unwrap_or(WINDOW);
        self.last_sent_focus = Some(focus);
        let speech_nodes = self.speech.update(full, &mut nodes);
        self.stats = AccessStats {
            sent: nodes.len(),
            visited,
            nodes: self
                .kept
                .len()
                .saturating_add(self.groups.len())
                .saturating_add(1)
                .saturating_add(self.runs)
                .saturating_add(speech_nodes),
            full,
            compared,
            runs_built,
            took: started.elapsed(),
        };
        TreeUpdate {
            nodes,
            tree,
            tree_id: TreeId::ROOT,
            focus,
        }
    }

    /// Read every node of `frame`; how many were read.
    fn walk(&mut self, frame: &Frame, emit: &mut Vec<(usize, Dirty)>, groups: &mut Vec<(NodeId, Node)>) -> usize {
        let stamp = self.stamp;
        let count = frame.capacity_used();
        self.slots.clear();
        self.slots.resize(count, None);
        self.focus_at.clear();
        self.focus_at.resize(count, None);
        self.labels.clear();
        self.associations.clear();
        self.focus.clear();
        self.roots.clear();
        self.layer_kids.clear();
        self.effective_lang.clear();
        self.effective_lang.resize(count, 0);
        if self.kids.len() < count {
            self.kids.resize_with(count, Vec::new);
        }
        self.kids.truncate(count);
        for k in &mut self.kids {
            k.clear();
        }
        let mut seen = 0_usize;
        for (i, n) in frame.entries() {
            let at = u32::try_from(i).unwrap_or(u32::MAX);
            match n.parent.and_then(|p| self.kids.get_mut(p)) {
                Some(k) => k.push(at),
                None => {
                    self.roots.push(at);
                    if let Some(declarer) = frame.up(i) {
                        self.layer_kids.entry(declarer).or_default().push(i);
                    }
                }
            }
            self.index_label(frame, i);
            let lang = self.read_lang(frame, i);
            if let Some(slot) = self.effective_lang.get_mut(i) {
                *slot = lang;
            }
            let r = self.read(frame, i, stamp, lang);
            if let Some(slot) = r.slot {
                seen = seen.saturating_add(1);
                if let Some(f) = r.focus {
                    self.focus.insert(f, slot.id);
                }
                if r.dirty != Dirty::No {
                    emit.push((i, r.dirty));
                }
            }
            if let Some(slot) = self.focus_at.get_mut(i) {
                *slot = r.focus.filter(|_| r.slot.is_some());
            }
            if let Some(slot) = self.slots.get_mut(i) {
                *slot = r.slot;
            }
        }
        if seen != self.kept.len() {
            self.kept.retain(|_, k| k.stamp == stamp);
        }
        self.runs = self.kept.values().map(Kept::run_count).sum();
        #[cfg(debug_assertions)]
        for k in self.kept.values() {
            for (rid, _) in &k.runs {
                assert!(
                    !self.kept.contains_key(rid),
                    "a text run's accessibility id {rid:?} is a node's"
                );
            }
        }
        for i in 0..count {
            if self.relist(frame, i, groups) {
                emit.push((i, Dirty::No));
            }
        }
        self.groups.retain(|_, g| self.kept.contains_key(&g.parent));
        frame.len()
    }

    fn index_label(&mut self, frame: &Frame, i: usize) -> (Option<NodeRef>, Option<NodeRef>) {
        let before = self.associations.get(&i).copied().unwrap_or_default();
        let after = frame
            .behaviour(i)
            .map(|b| (b.handlers.label_for, b.semantics.node))
            .unwrap_or_default();
        if before != after {
            if before.0 != after.0 {
                if let Some(name) = before.0
                    && let Some(labels) = self.labels.get_mut(&name)
                {
                    labels.retain(|&label| label != i);
                    if labels.is_empty() {
                        self.labels.remove(&name);
                    }
                }
                if let Some(name) = after.0 {
                    self.labels.entry(name).or_default().push(i);
                }
            }
            if after == (None, None) {
                self.associations.remove(&i);
            } else {
                self.associations.insert(i, after);
            }
        }
        (before.1, after.1)
    }

    /// Read the nodes `log` names (and what depends on them) again; how
    /// many were read.
    fn patch(
        &mut self,
        frame: &Frame,
        log: &[crate::layout::SlotChange],
        floor_changed: bool,
        emit: &mut Vec<(usize, Dirty)>,
        groups: &mut Vec<(NodeId, Node)>,
        window: &mut bool,
    ) -> usize {
        use crate::layout::SlotChange;
        let stamp = self.stamp;
        let count = frame.capacity_used();
        self.seen.resize(count, 0);
        self.slots.resize(count, None);
        self.focus_at.resize(count, None);
        self.effective_lang.resize(count, 0);
        self.kids.resize_with(count, Vec::new);
        let mut todo: Vec<usize> = Vec::with_capacity(log.len());
        let mut relist = Vec::new();
        self.patch_children(frame, log, &mut todo, &mut relist, window);
        if log
            .iter()
            .all(|c| matches!(c, SlotChange::Changed { scroll_only: true, .. }))
        {
            for c in log {
                todo.extend(frame.sticky_under(c.slot()).filter_map(|slot| frame.at_address(slot)));
            }
        } else {
            todo.extend(frame.sticky_slots().filter_map(|slot| frame.at_address(slot)));
        }
        if *window || floor_changed {
            todo.extend(self.labels.values().flatten().copied());
            todo.extend(self.roots.iter().filter_map(|&r| {
                let i = usize::try_from(r).ok()?;
                let node = frame.node(i)?;
                let was = self.kept.get(&id_of(node.id))?.inputs.hidden;
                (was != (frame.layer_number(node) < self.floor)).then_some(i)
            }));
        }
        for c in log {
            let Some(i) = frame.at_address(c.slot()) else { continue };
            if matches!(c, SlotChange::Moved { previous_parent, .. }
                if frame.node(i).and_then(|n| n.parent).and_then(|p| frame.address(p)) == *previous_parent)
            {
                continue;
            }
            todo.push(i);
            let (old, new) = self.index_label(frame, i);
            for name in old.into_iter().filter(|old| Some(*old) != new).chain(new) {
                if let Some(labels) = self.labels.get(&name) {
                    todo.extend(labels);
                }
            }
            // A tab without a label of its own is named by the text inside it.
            let mut up = frame.node(i).and_then(|n| n.parent);
            while let Some(p) = up {
                let named_within = self
                    .slots
                    .get(p)
                    .copied()
                    .flatten()
                    .and_then(|s| self.kept.get(&s.id))
                    .is_some_and(|k| k.inputs.role == Role::Tab)
                    && frame.behaviour(p).is_some_and(|b| b.semantics.label.is_none());
                if named_within {
                    todo.push(p);
                }
                up = frame.node(p).and_then(|n| n.parent);
                if frame
                    .behaviour(p)
                    .and_then(|b| b.semantics.row_group)
                    .is_some_and(RowGroup::is_heading)
                {
                    relist.extend(up);
                }
            }
        }
        todo.sort_unstable_by_key(|&i| (frame.above(i).count(), i));
        todo.dedup();
        let mut stack: Vec<usize> = Vec::new();
        let mut visited = 0_usize;
        for i in todo {
            stack.push(i);
            while let Some(j) = stack.pop() {
                if self.seen.get(j).is_none_or(|&s| s == stamp) {
                    continue;
                }
                if let Some(s) = self.seen.get_mut(j) {
                    *s = stamp;
                }
                visited = visited.saturating_add(1);
                let old = self.slots.get(j).copied().flatten();
                let lang = self.read_lang(frame, j);
                let lang_changed = self
                    .effective_lang
                    .get_mut(j)
                    .is_some_and(|old| std::mem::replace(old, lang) != lang);
                let r = self.read(frame, j, stamp, lang);
                let was = self.focus_at.get(j).copied().flatten();
                if let (Some(f), Some(o)) = (was, old)
                    && self.focus.get(&f) == Some(&o.id)
                {
                    self.focus.remove(&f);
                }
                let now = r.focus.filter(|_| r.slot.is_some());
                if let (Some(f), Some(slot)) = (now, r.slot) {
                    self.focus.insert(f, slot.id);
                }
                if let Some(at) = self.focus_at.get_mut(j) {
                    *at = now;
                }
                let parent = frame.node(j).and_then(|n| n.parent);
                if r.group_changed {
                    relist.extend(parent);
                }
                match (old, r.slot) {
                    (Some(o), None) => {
                        if let Some(k) = self.kept.remove(&o.id) {
                            self.runs = self.runs.saturating_sub(k.run_count());
                            self.forget_groups(&k.children);
                        }
                        match parent {
                            Some(p) => relist.push(p),
                            None => *window = true,
                        }
                    }
                    (None, Some(_)) => {
                        emit.push((j, Dirty::Runs));
                        relist.push(j);
                        match parent {
                            Some(p) => relist.push(p),
                            None => *window = true,
                        }
                    }
                    (Some(_), Some(_)) if r.dirty != Dirty::No => emit.push((j, r.dirty)),
                    _ => {}
                }
                if let Some(s) = self.slots.get_mut(j) {
                    *s = r.slot;
                }
                // A declarer's language also reaches the layers it opens.
                if lang_changed && let Some(kids) = self.layer_kids.get(&j) {
                    stack.extend(kids.iter().rev().copied());
                }
                // What its physical children are read under changed.
                if (old != r.slot || lang_changed)
                    && let Some(kids) = self.kids.get(j)
                {
                    stack.extend(kids.iter().rev().map(|&k| usize::try_from(k).unwrap_or(usize::MAX)));
                }
            }
        }
        relist.sort_unstable();
        relist.dedup();
        for p in relist {
            if self.relist(frame, p, groups) {
                emit.push((p, Dirty::No));
            }
        }
        visited
    }

    fn patch_children(
        &mut self,
        frame: &Frame,
        log: &[crate::layout::SlotChange],
        todo: &mut Vec<usize>,
        relist: &mut Vec<usize>,
        window: &mut bool,
    ) {
        use crate::layout::SlotChange;
        for &change in log {
            let slot = change.slot();
            let i = slot.index();
            let previous_parent = match change {
                SlotChange::Inserted(_) => None,
                SlotChange::Moved { previous_parent, .. } => Some(previous_parent),
                SlotChange::Removed { parent, id, .. } => {
                    self.remove_projection(i, id_of(id), todo);
                    Some(parent)
                }
                SlotChange::Changed { .. } => continue,
            };
            let current_parent = frame.at_address(slot).and_then(|i| frame.node(i)).map(|n| n.parent);
            // A retired parent has its own removal record. It is not a
            // window root merely because its address no longer resolves.
            match previous_parent {
                Some(Some(parent)) => relist.extend(frame.at_address(parent)),
                Some(None) => *window = true,
                None => {}
            }
            match current_parent {
                Some(Some(parent)) => relist.push(parent),
                Some(None) => *window = true,
                None => {}
            }
        }
        if *window {
            self.roots.clear();
            self.layer_kids.clear();
            self.roots
                .extend(frame.first_root().and_then(|i| u32::try_from(i).ok()));
            for layer in &frame.layers {
                self.roots.extend(u32::try_from(layer.root).ok());
                if let Some(owner) = layer.owner {
                    self.layer_kids.entry(owner).or_default().push(layer.root);
                }
            }
        }
        relist.sort_unstable();
        relist.dedup();
        for &i in relist.iter() {
            if let Some(kids) = self.kids.get_mut(i) {
                kids.clear();
                kids.extend(frame.children(i).filter_map(|(child, _)| u32::try_from(child).ok()));
            }
        }
        // Removing the last text child has no current slot to walk from.
        let mut names = Vec::new();
        for &i in relist.iter() {
            let mut up = Some(i);
            while let Some(p) = up {
                up = frame.node(p).and_then(|node| node.parent);
                if frame
                    .behaviour(p)
                    .and_then(|b| b.semantics.row_group)
                    .is_some_and(RowGroup::is_heading)
                {
                    names.extend(up);
                }
            }
        }
        relist.extend(names);
    }

    fn remove_projection(&mut self, i: usize, id: NodeId, todo: &mut Vec<usize>) {
        if let Some(slot) = self.slots.get_mut(i).filter(|slot| slot.is_some_and(|s| s.id == id)) {
            *slot = None;
            if let Some(focus) = self.focus_at.get_mut(i).and_then(Option::take)
                && self.focus.get(&focus) == Some(&id)
            {
                self.focus.remove(&focus);
            }
        }
        if let Some(kept) = self.kept.remove(&id) {
            self.runs = self.runs.saturating_sub(kept.run_count());
            self.forget_groups(&kept.children);
        }
        if let Some(kids) = self.kids.get_mut(i) {
            kids.clear();
        }
        if let Some((label_for, name)) = self.associations.remove(&i) {
            if let Some(name) = label_for
                && let Some(labels) = self.labels.get_mut(&name)
            {
                labels.retain(|&label| label != i);
                if labels.is_empty() {
                    self.labels.remove(&name);
                }
            }
            if let Some(labels) = name.and_then(|name| self.labels.get(&name)) {
                todo.extend(labels);
            }
        }
    }

    /// Read frame node `i`, its parent read already.
    fn read(&mut self, frame: &Frame, i: usize, stamp: u64, lang: u32) -> Read {
        const NONE: Read = Read {
            slot: None,
            dirty: Dirty::No,
            focus: None,
            group_changed: false,
        };
        let Some(n) = frame.node(i) else { return NONE };
        let parent = match n.parent {
            Some(p) => match self.slots.get(p).copied().flatten() {
                Some(s) => Some(s),
                None => return NONE,
            },
            None => None,
        };
        let Some(b) = frame.behaviour(i).filter(|b| frame.shown(i) && !b.semantics.hidden) else {
            return NONE;
        };
        let set = parent.and_then(|s| s.set);
        let scrolls = parent.is_some_and(|s| s.scrolls);
        let unavailable = b.semantics.unavailable || parent.is_some_and(|s| s.unavailable);
        let outer = parent.map_or((0.0, 0.0), |s| s.space);
        let space = n.scroll(SIGHT).map_or(outer, |_| {
            let bounds = n.bounds(SIGHT);
            (bounds.x, bounds.y)
        });
        let hidden = n.parent.is_none() && frame.layer_number(n) < self.floor;
        let Some(mut inputs) = inputs_of(frame, i, b, set, scrolls, unavailable, outer, space, hidden, self.floor)
        else {
            return NONE;
        };
        inputs.lang = self.lang_tag(lang);
        let id = id_of(n.id);
        if !inputs.relations.is_empty() {
            self.relating.insert(id);
        }
        let mut group_changed = inputs.row_group.is_some();
        let dirty = match self.kept.get_mut(&id) {
            Some(k) => {
                group_changed = k.inputs.row_group != inputs.row_group
                    || (inputs.row_group.is_some() && k.inputs.bounds != inputs.bounds);
                debug_assert!(
                    k.stamp != stamp,
                    "two nodes share the accessibility id {id:?} ({})",
                    frame.path_of(i)
                );
                k.stamp = stamp;
                // Compared with the selection kept: a caret moved alone
                // moves over the runs kept, and its text is not taken again.
                let selection = std::mem::replace(&mut inputs.selection, k.inputs.selection);
                if k.inputs == inputs {
                    if k.inputs.selection == selection {
                        Dirty::No
                    } else {
                        k.inputs.selection = selection;
                        Dirty::Node
                    }
                } else {
                    // Its runs carry its text and its language.
                    let runs = k.inputs.field != inputs.field
                        || k.inputs.value != inputs.value
                        || k.inputs.lang != inputs.lang;
                    inputs.selection = selection;
                    k.inputs = inputs.into_owned();
                    if runs { Dirty::Runs } else { Dirty::Node }
                }
            }
            None => {
                self.kept.insert(
                    id,
                    Kept {
                        inputs: inputs.into_owned(),
                        children: Vec::new(),
                        runs: Vec::new(),
                        inline: None,
                        told: Told::default(),
                        stamp,
                    },
                );
                Dirty::Runs
            }
        };
        let s = &b.semantics;
        let role = self.kept.get(&id).map_or(Role::Unknown, |k| k.inputs.role);
        Read {
            slot: Some(Slot {
                id,
                set: s.row_count.map(|rows| (role, rows)).or(set),
                scrolls: scrolls || n.scroll(SIGHT).is_some(),
                unavailable,
                space,
            }),
            dirty,
            focus: b.focus.map(|h| h.id()),
            group_changed,
        }
    }

    /// The node's language or the effective one from the node above it.
    fn read_lang(&mut self, frame: &Frame, i: usize) -> u32 {
        match frame
            .behaviour(i)
            .and_then(|b| b.semantics.lang.as_deref())
            .filter(|tag| !tag.trim().is_empty())
        {
            Some(tag) => self.lang_id(tag),
            None => frame
                .up(i)
                .and_then(|p| self.effective_lang.get(p).copied())
                .unwrap_or_default(),
        }
    }

    /// The id of the language `tag`, read once per tag.
    fn lang_id(&mut self, tag: &str) -> u32 {
        if let Some(&id) = self.lang_ids.get(tag) {
            return id;
        }
        let tag: Rc<str> = Rc::from(tag);
        self.langs.push(Rc::clone(&tag));
        let id = u32::try_from(self.langs.len()).unwrap_or(u32::MAX);
        self.lang_ids.insert(tag, id);
        id
    }

    /// The tag of the language `id` names; none for 0.
    fn lang_tag(&self, id: u32) -> Option<Rc<str>> {
        let at = usize::try_from(id).ok()?.checked_sub(1)?;
        self.langs.get(at).cloned()
    }

    /// Bring the kept child list of node `i` (if shown) to its shown
    /// children; whether it changed.
    fn relist(&mut self, frame: &Frame, i: usize, emit: &mut Vec<(NodeId, Node)>) -> bool {
        let Some(slot) = self.slots.get(i).copied().flatten() else {
            return false;
        };
        self.list.clear();
        let mut projected = crate::hash::Set::default();
        let mut run: Option<(NodeId, GroupKept)> = None;
        for &child in self.kids.get(i).into_iter().flatten() {
            let Ok(at) = usize::try_from(child) else { continue };
            let Some(id) = self.slots.get(at).copied().flatten().map(|s| s.id) else {
                continue;
            };
            let Some(k) = self.kept.get(&id) else { continue };
            let group = k.inputs.row_group;
            let bounds = k.inputs.bounds;
            if group == Some(RowGroup::Fault) {
                self.list.push(id);
                continue;
            }
            if let Some(RowGroup::Member { key, heading: false }) = group
                && let Some((_, active)) = &mut run
                && key == active.key
            {
                active.children.push(id);
                active.bounds = active.bounds.union(&bounds);
                continue;
            }
            Self::keep_group(&mut self.groups, &self.kept, run.take(), emit);
            if let Some(RowGroup::Member { key, heading: true }) = group {
                let gid = group_id(slot.id, key);
                if projected.insert(gid) {
                    self.list.push(gid);
                    run = Some((
                        gid,
                        GroupKept {
                            parent: slot.id,
                            key,
                            children: vec![id],
                            bounds,
                            label: text_within(frame, at),
                        },
                    ));
                    continue;
                }
                debug_assert!(
                    self.groups.get(&gid).is_none_or(|old| old.key == key),
                    "group id collision"
                );
            }
            self.list.push(id);
        }
        Self::keep_group(&mut self.groups, &self.kept, run, emit);
        let Some(k) = self.kept.get_mut(&slot.id) else {
            return false;
        };
        if k.children == self.list {
            false
        } else {
            for removed in k.children.iter().filter(|id| !projected.contains(id)) {
                if self.groups.get(removed).is_some_and(|g| g.parent == slot.id) {
                    self.groups.remove(removed);
                }
            }
            k.children.clone_from(&self.list);
            true
        }
    }

    fn keep_group(
        groups: &mut crate::hash::Map<NodeId, GroupKept>,
        kept: &crate::hash::Map<NodeId, Kept>,
        run: Option<(NodeId, GroupKept)>,
        emit: &mut Vec<(NodeId, Node)>,
    ) {
        let Some((id, group)) = run else { return };
        debug_assert!(!kept.contains_key(&id), "group id overlaps a frame node");
        debug_assert!(
            groups
                .get(&id)
                .is_none_or(|old| old.parent == group.parent && old.key == group.key),
            "group id collision"
        );
        if groups.get(&id) != Some(&group) {
            emit.push((id, group.node()));
            groups.insert(id, group);
        }
    }

    fn forget_groups(&mut self, children: &[NodeId]) {
        for id in children {
            self.groups.remove(id);
        }
    }

    fn inline_children(
        &mut self,
        frame: &Frame,
        i: usize,
        text: &mut TextSystem,
        emit: &mut Vec<(NodeId, Node)>,
    ) -> bool {
        let Some(slot) = self.slots.get(i).copied().flatten() else {
            return false;
        };
        let Some(kept) = self.kept.get_mut(&slot.id) else {
            return false;
        };
        if let Some(value) = frame.span_text(i).filter(|value| !value.is_empty()) {
            let id = run_id(slot.id, 0);
            let span_text = frame
                .node(i)
                .and_then(|node| Some((node.span.as_ref()?, frame.node(node.parent?)?)));
            if let Some((span, parent)) = span_text
                && let Content::Text {
                    content,
                    text: style,
                    runs,
                    boxes,
                } = &parent.content
                && let Some(marks) = parent.text_marks.as_ref()
                && marks.attributes.iter().any(|mark| overlaps(&mark.range, &span.range))
            {
                let area = parent.content_box(SIGHT);
                let selecting = text.selecting(
                    crate::text::Paragraph { content, runs, boxes },
                    style,
                    crate::layout::text_width(style, &area),
                );
                let mut next = InlineChildren {
                    order: Vec::new(),
                    runs: Vec::new(),
                };
                inline_labels(
                    &mut next,
                    id,
                    content,
                    span.range.clone(),
                    kept.inputs.lang.as_deref(),
                    &marks.attributes,
                    |part| {
                        if part == span.range {
                            kept.inputs.bounds
                        } else {
                            inline_bounds(&selecting, part, area, slot.space)
                        }
                    },
                );
                next.order.extend(&kept.children);
                next.runs.sort_unstable_by_key(|(id, _)| id.0);
                return Self::keep_inline(kept, next, &mut self.runs, emit);
            }
            let mut run = Node::new(Role::Label);
            run.set_value(crate::text::readable(value).into_owned());
            run.set_bounds(rect(kept.inputs.bounds));
            if let Some(lang) = &kept.inputs.lang {
                run.set_language(&**lang);
            }
            let mut order = vec![id];
            order.extend(&kept.children);
            return Self::keep_inline(
                kept,
                InlineChildren {
                    order,
                    runs: vec![(id, run)],
                },
                &mut self.runs,
                emit,
            );
        }
        let Some(n) = frame
            .node(i)
            .filter(|n| n.acting_text || has_mark_attributes(n) || kept.inputs.selectable)
        else {
            if let Some(previous) = kept.inline.take() {
                self.runs = self.runs.saturating_sub(previous.runs.len());
                return true;
            }
            return false;
        };
        let Content::Text {
            content,
            text: style,
            runs,
            boxes,
        } = &n.content
        else {
            return false;
        };
        let marks = n.text_marks.as_ref().map_or(&[][..], |m| m.attributes.as_slice());
        if !n.acting_text {
            let area = n.content_box(SIGHT);
            let para = crate::text::Paragraph { content, runs, boxes };
            let width = crate::layout::text_width(style, &area);
            let runs = text.paragraph_runs(para, style, width);
            let offset = (area.x - n.bounds(SIGHT).x, area.y - n.bounds(SIGHT).y);
            let base = (kept.inputs.bounds.x + offset.0, kept.inputs.bounds.y + offset.1);
            let runs = runs
                .into_iter()
                .map(|mut run| {
                    run.bounds = run.bounds.translated(base.0, base.1);
                    run
                })
                .collect();
            let mut runs = accessible_runs(slot.id, content, kept.inputs.lang.as_deref(), mark_runs(runs, marks));
            let mut order: Vec<_> = runs.iter().map(|(id, _)| *id).collect();
            order.extend(&kept.children);
            runs.sort_unstable_by_key(|(id, _)| id.0);
            return Self::keep_inline(kept, InlineChildren { order, runs }, &mut self.runs, emit);
        }
        let kids = self.kids.get(i).map(Vec::as_slice).unwrap_or_default();
        let mut inlines = boxes
            .iter()
            .filter(|b| usize::try_from(b.id).is_ok_and(|id| id < kids.len()));
        let ranges = kids.iter().filter_map(|&child| {
            let child = usize::try_from(child).ok()?;
            let n = frame.node(child)?;
            let range = n.span.as_ref().map(|s| s.range.clone()).or_else(|| {
                let at = inlines.next()?.at;
                Some(at..at.saturating_add(crate::text::OBJECT.len_utf8()))
            })?;
            let visible = self.slots.get(child).copied().flatten().map(|s| s.id);
            if n.span.is_some() && visible.is_none() {
                return None;
            }
            Some((range, id_of(n.id), visible))
        });
        let area = n.content_box(SIGHT);
        let para = crate::text::Paragraph { content, runs, boxes };
        let width = crate::layout::text_width(style, &area);
        let selecting = text.selecting(para, style, width);
        let mut next = InlineChildren {
            order: Vec::new(),
            runs: Vec::new(),
        };
        let mut start = 0;
        let plain = |next: &mut InlineChildren, before, start, end| {
            inline_labels(
                next,
                run_id(before, usize::MAX),
                content,
                start..end,
                kept.inputs.lang.as_deref(),
                marks,
                |part| inline_bounds(&selecting, part, area, slot.space),
            );
        };
        for (range, id, visible) in ranges {
            plain(&mut next, id, start, range.start);
            next.order.extend(visible);
            start = start.max(range.end);
        }
        plain(&mut next, slot.id, start, content.len());
        next.runs.sort_unstable_by_key(|(id, _)| id.0);
        Self::keep_inline(kept, next, &mut self.runs, emit)
    }

    fn keep_inline(kept: &mut Kept, next: InlineChildren, runs: &mut usize, emit: &mut Vec<(NodeId, Node)>) -> bool {
        for (id, run) in &next.runs {
            let before = kept.inline.as_ref().and_then(|old| {
                let at = old.runs.binary_search_by_key(&id.0, |(id, _)| id.0).ok()?;
                old.runs.get(at).map(|(_, run)| run)
            });
            if before != Some(run) {
                emit.push((*id, run.clone()));
            }
        }
        let changed = kept.inline.as_ref().is_none_or(|old| old.order != next.order);
        let previous = kept.inline.as_ref().map_or(0, |old| old.runs.len());
        *runs = runs.saturating_sub(previous).saturating_add(next.runs.len());
        kept.inline = Some(next);
        changed
    }

    /// Whether this holds the tree `other` holds (the debug check that an
    /// update read incrementally equals one read whole); what differs.
    pub(crate) fn differs_from(&self, other: &Self) -> Option<String> {
        if self.speech != other.speech {
            return Some("live announcement regions".to_owned());
        }
        if self.window != other.window {
            return Some("the window node".to_owned());
        }
        if self.groups != other.groups {
            return Some("virtual list groups".to_owned());
        }
        if self.kept.len() != other.kept.len() {
            return Some(format!("{} nodes kept against {}", self.kept.len(), other.kept.len()));
        }
        let mut nodes: Vec<_> = self.kept.iter().collect();
        nodes.sort_unstable_by_key(|(id, _)| **id);
        for (id, k) in nodes {
            let Some(o) = other.kept.get(id) else {
                return Some(format!("node {id:?} is not in the tree read whole"));
            };
            if k.inputs != o.inputs {
                return Some(format!("node {id:?}: {:?} against {:?}", k.inputs, o.inputs));
            }
            if k.children != o.children {
                return Some(format!(
                    "node {id:?}'s children: {:?} against {:?}",
                    k.children, o.children
                ));
            }
            if k.runs != o.runs || k.inline != o.inline {
                return Some(format!("node {id:?}'s text runs"));
            }
        }
        if self.focus != other.focus {
            return Some("the focus map".to_owned());
        }
        None
    }
}

/// What node `i` is built from; `None` leaves it out (an icon or a drawing
/// with no name says nothing).
#[expect(clippy::too_many_arguments, reason = "a node and what it is read under")]
fn inputs_of<'f>(
    frame: &'f Frame,
    i: usize,
    b: &'f Behaviour,
    set: Option<(Role, usize)>,
    scrolls: bool,
    unavailable: bool,
    outer: (f32, f32),
    space: (f32, f32),
    hidden: bool,
    floor: usize,
) -> Option<Inputs<'f>> {
    let n = frame.node(i)?;
    let s = &b.semantics;
    let projection = frame.row_roles.get(&n.id);
    let (explicit, row_index, selected, place) = match projection {
        Some(RowRole::Generic) => (Some(Role::GenericContainer), None, None, None),
        Some(RowRole::Item(index)) => (s.role, s.row_index.or(Some(*index)), s.selected, None),
        None => (s.role, s.row_index, s.selected, s.set),
    };
    let role = explicit
        .or_else(|| row_index.map(|_| row_role(set.map(|(r, _)| r))))
        .or_else(|| implied_role(n, b, s))
        .or_else(|| frame.is_sticky(i).then_some(Role::GenericContainer))?;
    let label = match &s.label {
        Some(label) => Some(Cow::Borrowed(label.as_str())),
        None if n.span.is_some() && s.relations.labelled_by.is_empty() => frame.span_text(i).map(crate::text::readable),
        // AccessKit names a button from the text inside it, but not a tab.
        None if role == Role::Tab => Some(Cow::Owned(text_within(frame, i))),
        None => None,
    };
    let applied = n.scroll(SIGHT).map(|scroll| scroll.applied);
    let (dx, dy) = applied.unwrap_or_default();
    let mut inputs = Inputs {
        role,
        bounds: local(n.bounds(SIGHT), space).translated(-dx, -dy),
        transform: access_transform(
            n,
            outer,
            space,
            frame.address(i).and_then(|s| frame.sticky_shift(s)).unwrap_or_default(),
        ),
        scroll: applied.map(|(x, y)| (-x, -y)),
        label,
        value: None,
        placeholder: None,
        field: None,
        selection: None,
        selectable: false,
        read_only: false,
        focusable: b.focus.is_some(),
        clickable: crate::interact::has_click_action(frame, i, b, floor),
        scrolls_into_view: scrolls,
        // Disabled is inherited in the frame already; unavailable is read
        // down from the slot around it.
        disabled: b.disabled || unavailable,
        checked: s.checked,
        selected,
        expanded: s.expanded,
        orientation: s.orientation,
        range: s.range.as_ref().map(Cow::Borrowed),
        row_count: s.row_count,
        row_index,
        row_group: s.row_group,
        set: place.map(|(at, of)| (at, Some(of))).or_else(|| {
            let rank = match projection {
                Some(RowRole::Item(index)) => Some(*index),
                _ => row_index,
            };
            rank.map(|r| (r.saturating_add(1), set.map(|(_, rows)| rows)))
        }),
        modal: b.handlers.layer.as_ref().is_some_and(|l| l.is_modal()),
        hidden,
        relations: Cow::Borrowed(&s.relations),
        announce: Cow::Borrowed(&s.announce),
        // Filled from the effective language in [`Accessibility::read`].
        lang: None,
    };
    match &n.content {
        // Its atomic inlines are nodes of their own: their places are not read.
        Content::Text { content, .. } if !n.acting_text && !has_mark_attributes(n) => {
            inputs.value = Some(crate::text::readable(content));
        }
        Content::Input {
            edit,
            placeholder,
            mode,
            text,
            multiline,
            focused,
            ..
        } => {
            inputs.value = Some(Cow::Borrowed(&*edit.text));
            inputs.placeholder = (!placeholder.is_empty()).then_some(Cow::Borrowed(&**placeholder));
            inputs.read_only = mode.read_only;
            inputs.selection = Some((edit.anchor, edit.caret));
            // Its runs are in its content's space as laid out unscrolled:
            // the node's transform carries its scroll, so a scroll alone
            // moves the node and none of its runs.
            let unscrolled = n
                .scroll(SIGHT)
                .map_or(space, |_| (n.bounds(SIGHT).x, n.bounds(SIGHT).y));
            inputs.field = Some(Field {
                area: local(n.content_box(SIGHT), unscrolled),
                text: text.clone(),
                multiline: *multiline,
                focused: *focused,
                marks: n.text_marks.clone().filter(|m| !m.attributes.is_empty()),
            });
        }
        _ => {}
    }
    if selectable(n, b) {
        inputs.selectable = true;
        inputs.selection = n.text_marks.as_ref().and_then(|m| m.selected);
    }
    Some(inputs)
}

/// Whether the text of `n` is selected in an area and told by its runs.
fn selectable(n: &FrameNode, b: &Behaviour) -> bool {
    b.selects.is_some() && !n.acting_text && matches!(n.content, Content::Text { .. })
}

/// The AccessKit node kept as `k`: its inputs, its text selection, its
/// children and text runs, its relations as told.
fn build(k: &Kept) -> Node {
    let mut node = node_of(&k.inputs, k.inline.is_some());
    if let Some(selection) = k.inputs.selection
        && let Some(sel) = match &k.inline {
            Some(inline) => selection_of(|| inline.in_order(), selection),
            None => selection_of(|| k.runs.iter().map(|(id, run)| (*id, run)), selection),
        }
    {
        node.set_text_selection(sel);
    }
    let mut all = k
        .inline
        .as_ref()
        .map_or_else(|| k.children.clone(), |s| s.order.clone());
    all.extend(k.runs.iter().map(|(rid, _)| *rid));
    node.set_children(all);
    k.told.apply(&mut node);
    node
}

/// The AccessKit node `inputs` describe, children aside.
fn node_of(inputs: &Inputs<'_>, has_inline_text: bool) -> Node {
    let a = &*inputs.announce;
    // The platform filter flattens generic containers. Give the global ARIA
    // busy state, keyboard shortcuts and inline text a group to expose them on.
    let role = if inputs.role == Role::GenericContainer && (a.busy || a.key_shortcuts.is_some() || has_inline_text) {
        Role::Group
    } else {
        inputs.role
    };
    let mut node = Node::new(role);
    if inputs.modal {
        node.set_modal();
    }
    if inputs.hidden {
        node.set_hidden();
    }
    node.set_bounds(rect(inputs.bounds));
    if let Some(transform) = inputs.transform {
        node.set_transform(transform);
    }
    if let Some((x, y)) = inputs.scroll {
        node.set_scroll_x(f64::from(x));
        node.set_scroll_y(f64::from(y));
    }
    if let Some(label) = &inputs.label {
        node.set_label(&**label);
    }
    if let Some(value) = &inputs.value {
        node.set_value(&**value);
    }
    if let Some(p) = &inputs.placeholder {
        node.set_placeholder(&**p);
    }
    if inputs.selectable {
        node.add_action(Action::SetTextSelection);
        node.set_read_only();
    }
    if inputs.field.is_some() {
        node.add_action(Action::SetTextSelection);
        if inputs.read_only {
            node.set_read_only();
        } else {
            node.add_action(Action::SetValue);
        }
    }
    if inputs.focusable {
        node.add_action(Action::Focus);
    }
    if inputs.clickable {
        node.add_action(Action::Click);
    }
    if inputs.scrolls_into_view {
        node.add_action(Action::ScrollIntoView);
    }
    if inputs.disabled {
        node.set_disabled();
    }
    if let Some(checked) = inputs.checked {
        node.set_toggled(checked);
    }
    if let Some(selected) = inputs.selected {
        node.set_selected(selected);
    }
    if let Some(expanded) = inputs.expanded {
        node.set_expanded(expanded);
    }
    if let Some(o) = inputs.orientation {
        node.set_orientation(match o {
            crate::style::Axis::Horizontal => accesskit::Orientation::Horizontal,
            crate::style::Axis::Vertical => accesskit::Orientation::Vertical,
        });
    }
    if let Some(range) = &inputs.range {
        if let Some(now) = range.now {
            node.set_numeric_value(now);
        }
        // An end that is not finite is no end: it is left out (no `aria-valuemin`).
        if range.min.is_finite() {
            node.set_min_numeric_value(range.min);
        }
        if range.max.is_finite() {
            node.set_max_numeric_value(range.max);
        }
        if let Some(text) = &range.text {
            node.set_value(text.as_str());
        }
        if inputs.focusable {
            node.add_action(Action::Increment);
            node.add_action(Action::Decrement);
        }
    }
    if let Some(rows) = inputs.row_count {
        node.set_row_count(rows);
        if inputs.role == Role::ListBox {
            node.set_size_of_set(rows);
        }
    }
    if let Some(row) = inputs.row_index {
        node.set_row_index(row);
    }
    if let Some((at, of)) = inputs.set {
        if let Some(index) = at.checked_sub(1) {
            node.set_position_in_set(index);
        }
        if let Some(of) = of {
            node.set_size_of_set(of);
        }
    }
    if let Some(level) = a.level {
        // AccessKit counts levels from 0, ARIA from 1.
        node.set_level(level.saturating_sub(1));
    }
    if let Some(current) = a.current {
        node.set_aria_current(current);
    }
    if let Some(d) = &a.role_description {
        node.set_role_description(d.as_str());
    }
    if let Some(d) = &a.description {
        node.set_description(d.as_str());
    }
    if let Some(v) = &a.value {
        node.set_value(v.as_str());
    }
    if let Some(live) = a.live {
        node.set_live(live);
    }
    if a.multiselectable {
        node.set_multiselectable();
    }
    if a.required {
        node.set_required();
    }
    if a.invalid {
        node.set_invalid(accesskit::Invalid::True);
    }
    if a.read_only {
        node.set_read_only();
    }
    if let Some(popup) = a.has_popup {
        node.set_has_popup(popup);
    }
    if let Some(complete) = a.auto_complete {
        node.set_auto_complete(complete);
    }
    if a.busy {
        node.set_busy();
    }
    if let Some(sort) = a.sort {
        node.set_sort_direction(sort);
    }
    if let Some(keys) = &a.key_shortcuts {
        node.set_keyboard_shortcut(keys.as_str());
    }
    if let Some(lang) = &inputs.lang {
        node.set_language(&**lang);
    }
    node
}

/// A field's text runs as laid out where it paints them, in the space its area is in.
fn field_runs(value: &str, field: &Field, text: &mut TextSystem) -> Vec<TextRun> {
    // In the field's content space: its node's transform scrolls it, as
    // a scroll container's moves its children.
    let it = input_text(
        text,
        value,
        &field.text,
        field.area,
        field.multiline,
        field.focused,
        (0.0, 0.0),
    );
    let mut runs = text.text_runs(value, &it.t, it.width);
    for r in &mut runs {
        r.bounds.x += it.origin.0;
        r.bounds.y += it.origin.1;
    }
    runs
}

/// The `TextRun` nodes of the field `parent` showing `value`, in the
/// language `lang` (an adapter reads it per run).
fn run_nodes(
    parent: NodeId,
    value: &str,
    field: &Field,
    lang: Option<&str>,
    text: &mut TextSystem,
) -> Vec<(NodeId, Node)> {
    let runs = mark_runs(field_runs(value, field, text), attributes(field));
    accessible_runs(parent, value, lang, runs)
}

fn has_mark_attributes(node: &FrameNode) -> bool {
    node.text_marks.as_ref().is_some_and(|m| !m.attributes.is_empty())
}

fn attributes(field: &Field) -> &[crate::text::MarkAttribute] {
    field.marks.as_ref().map_or(&[], |m| m.attributes.as_slice())
}

fn overlaps(a: &std::ops::Range<usize>, b: &std::ops::Range<usize>) -> bool {
    a.start < b.end && b.start < a.end
}

fn inline_bounds(
    selecting: impl Fn(std::ops::Range<usize>) -> Vec<Bounds>,
    source: std::ops::Range<usize>,
    area: Bounds,
    space: (f32, f32),
) -> Bounds {
    let bounds = selecting(source)
        .into_iter()
        .filter(|b| !b.is_empty())
        .reduce(|a, b| a.union(&b))
        .unwrap_or_default();
    local(bounds.translated(area.x, area.y), space)
}

/// Split one reading-order label. The first part keeps the unmarked id.
/// A semantic child stays between the same labels as before.
fn inline_labels(
    next: &mut InlineChildren,
    id: NodeId,
    content: &str,
    range: std::ops::Range<usize>,
    lang: Option<&str>,
    marks: &[MarkAttribute],
    bounds: impl Fn(std::ops::Range<usize>) -> Bounds,
) {
    if range.is_empty() {
        return;
    }
    let mut edges = smallvec::SmallVec::<[usize; 4]>::new();
    for mark in marks.iter().filter(|m| overlaps(&m.range, &range)) {
        edges.extend(
            [mark.range.start, mark.range.end]
                .into_iter()
                .filter(|&at| range.start < at && at < range.end),
        );
    }
    edges.sort_unstable();
    edges.dedup();
    let mut start = range.start;
    for end in edges.into_iter().chain([range.end]) {
        let part = start..end;
        if let Some(value) = content.get(part.clone()) {
            let key = if start == range.start {
                id
            } else {
                run_id(id, start.saturating_sub(range.start))
            };
            let mut label = Node::new(Role::Label);
            label.set_value(crate::text::readable(value).into_owned());
            let bounds = bounds(part.clone());
            label.set_bounds(rect(bounds));
            if let Some(lang) = lang {
                label.set_language(lang);
            }
            if !bounds.is_empty() {
                let (meaning, underline) = mark_style(marks.iter().filter(|mark| overlaps(&mark.range, &part)));
                apply_mark_style(&mut label, meaning, underline);
            }
            next.order.push(key);
            next.runs.push((key, label));
        }
        start = end;
    }
}

fn apply_mark_style(
    node: &mut Node,
    [spelling, grammar, suggestion, search]: [bool; 4],
    underline: Option<crate::style::TextDecoration>,
) {
    if spelling {
        node.set_is_spelling_error();
    }
    if grammar {
        node.set_is_grammar_error();
    }
    if suggestion {
        node.set_is_suggestion();
    }
    if search {
        node.set_is_search_match();
    }
    if let Some(underline) = underline {
        use crate::style::DecorationStyle;
        use accesskit::TextDecorationStyle;
        let style = match underline.style {
            DecorationStyle::Solid => TextDecorationStyle::Solid,
            DecorationStyle::Dotted => TextDecorationStyle::Dotted,
            DecorationStyle::Dashed => TextDecorationStyle::Dashed,
            DecorationStyle::Wavy => TextDecorationStyle::Wavy,
        };
        let [red, green, blue, alpha] = underline.color.to_rgba8();
        node.set_underline(accesskit::TextDecoration {
            style,
            color: accesskit::Color {
                red,
                green,
                blue,
                alpha,
            },
        });
    }
}

fn accessible_runs(parent: NodeId, value: &str, lang: Option<&str>, runs: Vec<MarkedRun>) -> Vec<(NodeId, Node)> {
    // Runs on one visual line are linked on it.
    let lines: Vec<_> = runs.iter().map(|r| (r.run.line, marked_run_id(parent, r))).collect();
    runs.into_iter()
        .enumerate()
        .map(|(i, marked)| {
            let id = marked_run_id(parent, &marked);
            let r = marked.run;
            let mut node = Node::new(Role::TextRun);
            if let Some((_, before)) = i
                .checked_sub(1)
                .and_then(|b| lines.get(b))
                .filter(|(line, _)| *line == r.line)
            {
                node.set_previous_on_line(*before);
            }
            if let Some((_, after)) = i
                .checked_add(1)
                .and_then(|a| lines.get(a))
                .filter(|(line, _)| *line == r.line)
            {
                node.set_next_on_line(*after);
            }
            node.set_bounds(rect(r.bounds));
            node.set_value(value.get(r.range.clone()).unwrap_or(""));
            node.set_text_direction(if r.rtl {
                TextDirection::RightToLeft
            } else {
                TextDirection::LeftToRight
            });
            node.set_character_lengths(r.lengths);
            node.set_character_positions(r.positions);
            node.set_character_widths(r.widths);
            node.set_word_starts(r.word_starts);
            if let Some(lang) = lang {
                node.set_language(lang);
            }
            apply_mark_style(&mut node, marked.meaning, marked.underline);
            (id, node)
        })
        .collect()
}

/// Where byte `at` of a text lies in its runs.
fn position_of<'a>(runs: impl Iterator<Item = (NodeId, &'a Node)>, at: usize) -> Option<TextPosition> {
    let mut start = 0_usize;
    let mut runs = runs.peekable();
    while let Some((id, node)) = runs.next() {
        let len = node.value().map_or(0, str::len);
        let end = start.saturating_add(len);
        if at < end || runs.peek().is_none() {
            let mut index = 0_usize;
            let mut b = start;
            for l in node.character_lengths() {
                let next = b.saturating_add(usize::from(*l));
                if at < next {
                    break;
                }
                b = next;
                index = index.saturating_add(1);
            }
            return Some(TextPosition {
                node: id,
                character_index: index,
            });
        }
        start = end;
    }
    None
}

/// A text's selection, (anchor, caret), over its runs.
fn selection_of<'a, I>(runs: impl Fn() -> I, (anchor, caret): (usize, usize)) -> Option<TextSelection>
where
    I: Iterator<Item = (NodeId, &'a Node)>,
{
    Some(TextSelection {
        anchor: position_of(runs(), anchor)?,
        focus: position_of(runs(), caret)?,
    })
}

/// The byte range of the text shown at `i`, an input's or a paragraph's in
/// a selection area, that a selection over its runs names: (anchor, caret),
/// in what it shows.
pub(crate) fn selection_in(
    frame: &Frame,
    i: usize,
    selection: &TextSelection,
    text: &mut TextSystem,
) -> Option<(usize, usize)> {
    let n = frame.node(i)?;
    let marks = n.text_marks.clone().filter(|m| !m.attributes.is_empty());
    let runs = match &n.content {
        Content::Input {
            edit,
            text: t,
            multiline,
            focused,
            ..
        } => {
            let field = Field {
                area: n.content_box(SIGHT),
                text: t.clone(),
                multiline: *multiline,
                focused: *focused,
                marks: None,
            };
            field_runs(&edit.text, &field, text)
        }
        Content::Text {
            content,
            text: style,
            runs,
            boxes,
        } if frame.behaviour(i).is_some_and(|b| selectable(n, b)) => {
            let width = crate::layout::text_width(style, &n.content_box(SIGHT));
            text.paragraph_runs(crate::text::Paragraph { content, runs, boxes }, style, width)
        }
        _ => return None,
    };
    let parent = id_of(n.id);
    let runs = mark_runs(runs, marks.as_ref().map_or(&[], |m| m.attributes.as_slice()));
    let byte = |p: &TextPosition| {
        runs.iter()
            .find(|r| marked_run_id(parent, r) == p.node)
            .map(|r| r.run.byte_of(p.character_index).min(r.run.range.end))
    };
    Some((byte(&selection.anchor)?, byte(&selection.focus)?))
}

/// Whether a node of `role` is a row of a list (it carries its index there).
#[must_use]
pub fn is_row_role(role: Role) -> bool {
    matches!(
        role,
        Role::Row
            | Role::ListItem
            | Role::ListBoxOption
            | Role::TreeItem
            | Role::MenuItem
            | Role::MenuItemCheckBox
            | Role::MenuItemRadio
            | Role::Tab
    )
}

/// The role a row takes in a list of `list`'s role, as ARIA pairs them.
fn row_role(list: Option<Role>) -> Role {
    match list {
        Some(Role::ListBox) => Role::ListBoxOption,
        Some(Role::Table | Role::Grid | Role::TreeGrid | Role::RowGroup) => Role::Row,
        Some(Role::Tree) => Role::TreeItem,
        Some(Role::TabList) => Role::Tab,
        Some(Role::Menu | Role::MenuBar) => Role::MenuItem,
        _ => Role::ListItem,
    }
}

/// The text of the nodes inside the node at `i`, in reading order: they
/// follow it in the frame until the first that is not inside it.
fn text_within(frame: &Frame, i: usize) -> String {
    let words: Vec<Cow<'_, str>> = frame
        .subtree(i)
        .skip(1)
        .filter_map(|(_, node)| match &node.content {
            Content::Text { content, .. } => Some(crate::text::readable(content)),
            _ => None,
        })
        .collect();
    words.join(" ")
}

/// The role a node's content implies when it sets none: text is a label, a
/// text box an input of its kind, a box that takes clicks a button.
fn implied_role(n: &FrameNode, b: &Behaviour, s: &Semantics) -> Option<Role> {
    if n.span.as_ref().is_some_and(|span| span.mark.is_some()) {
        return None;
    }
    match &n.content {
        // AccessKit reads a selection over a label's runs, and none over a paragraph's.
        Content::Text { .. } if selectable(n, b) => Some(Role::Label),
        Content::Text { .. } if n.acting_text || has_mark_attributes(n) => Some(Role::Paragraph),
        Content::Text { .. } => Some(Role::Label),
        Content::Input { mode, multiline, .. } => Some(match (mode.input_type, multiline) {
            (InputType::Password, _) => Role::PasswordInput,
            (InputType::Text, true) => Role::MultilineTextInput,
            (InputType::Text, false) => Role::TextInput,
        }),
        Content::Image { .. } => Some(Role::Image),
        Content::Icon { .. } | Content::Figures(_) | Content::Drawn(_) => s.label.as_ref().map(|_| Role::Image),
        Content::None if b.handlers.click.is_some() => Some(Role::Button),
        Content::None => Some(Role::GenericContainer),
    }
}

/// `b` (window pixels) in a space starting at `space`, on 1/64 px so a
/// box that did not move does not change.
fn local(b: Bounds, space: (f32, f32)) -> Bounds {
    let q = |v: f32| (v * 64.0).round() / 64.0;
    Bounds {
        x: q(b.x - space.0),
        y: q(b.y - space.1),
        width: q(b.width),
        height: q(b.height),
    }
}

#[expect(
    clippy::arithmetic_side_effects,
    reason = "AccessKit affine multiplication is float arithmetic"
)]
fn access_transform(n: &FrameNode, outer: (f32, f32), space: (f32, f32), sticky: (f32, f32)) -> Option<Affine> {
    let b = n.bounds(SIGHT);
    let (dx, dy) = n.scroll(SIGHT).map_or((0.0, 0.0), |scroll| scroll.applied);
    let space = (space.0 + dx, space.1 + dy);
    // Accessibility describes the stable destination of a transition.
    // The compositor can show intermediate matrices without sending a
    // new accessibility node on every animation frame.
    let t = n
        .moving
        .as_ref()
        .filter(|m| m.curves.track_end().is_some())
        .map_or(n.look.transform, |m| {
            m.curves.destination_transform(m.transform).painted(b, m.opened)
        });
    if t.is_identity() {
        return (space != outer || sticky != (0.0, 0.0)).then(|| {
            Affine::translate((
                f64::from(space.0 - outer.0 + sticky.0),
                f64::from(space.1 - outer.1 + sticky.1),
            ))
        });
    }
    let matrix = crate::scene::GroupTransform {
        origin: (b.x + t.origin.0, b.y + t.origin.1),
        scale: t.scales(),
        rotate: t.rotate,
    }
    .matrix();
    // Move the node's local coordinates to the laid-out frame, apply
    // the shared paint matrix there, then express it in its parent's space.
    Some(
        Affine::translate((
            f64::from(sticky.0) - f64::from(outer.0),
            f64::from(sticky.1) - f64::from(outer.1),
        )) * Affine::new(matrix.map(f64::from))
            * Affine::translate((f64::from(space.0), f64::from(space.1))),
    )
}

fn rect(b: Bounds) -> Rect {
    Rect {
        x0: f64::from(b.x),
        y0: f64::from(b.y),
        x1: f64::from(b.right()),
        y1: f64::from(b.bottom()),
    }
}

#[cfg(test)]
#[test]
fn axis_scale_access_reports_the_target_through_compositor_flight() {
    axis_scale_access_flight(80, 1.4, 2.0, false);
}

#[cfg(test)]
#[test]
fn axis_scale_access_seeded_retargets_keep_one_stable_destination() {
    crate::testing::run_seeded(8, &[], |seed| {
        let mut rng = crate::random::seeded::Rng::new(seed);
        let time = 32_u64.saturating_add(rng.below(89));
        let first = 1.4 + 0.4 * rng.unit();
        let last = 1.9 + 0.3 * rng.unit();
        axis_scale_access_flight(time, first, last, true);
    });
}

#[cfg(test)]
fn axis_scale_access_flight(retarget_ms: u64, first: f32, last: f32, cold: bool) {
    use crate::prelude::*;
    let zoom = crate::Signal::new(1.0);
    let origin = crate::style::Origin::At([crate::style::Calc::default(); 2]);
    let mut s = crate::Scenario::measuring(
        move || {
            crate::div().size(260.0).child(
                crate::div()
                    .position(crate::Position::Absolute)
                    .left(100.0)
                    .size(100.0)
                    .scale_x(2.0)
                    .scale_y(0.5)
                    .rotate(90.0)
                    .origin(origin)
                    .child(
                        crate::div()
                            .position(crate::Position::Absolute)
                            .left(10.0)
                            .top(10.0)
                            .width(50.0)
                            .height(20.0)
                            .origin(origin)
                            .background(crate::Color::BLACK)
                            .scale_x(move || zoom.get())
                            .transition(crate::motion::Properties::TRANSFORM)
                            .duration_ms(200.0)
                            .ease(crate::motion::Easing::Linear)
                            .aria_label("target")
                            .on_click(|_| {}),
                    ),
            )
        },
        260,
        260,
        1.0,
    )
    .expect("a scenario");
    if cold {
        s.check_cold(true);
    }
    s.play_motion();
    s.settle().expect("mounted");
    let initial = s.pipeline_mut().access_update(1.0, "access");
    let target = initial
        .nodes
        .iter()
        .find(|(_, n)| n.label() == Some("target"))
        .expect("target")
        .0;
    let bottom = |s: &mut crate::Scenario| {
        let tree = accesskit_consumer::Tree::new(s.pipeline_mut().access_tree(1.0, "access"), true);
        tree.state()
            .node_by_tree_local_id(target, TreeId::ROOT)
            .and_then(|node| node.bounding_box())
            .expect("accessible bounds")
            .y1
    };
    let get_delta = |s: &mut crate::Scenario| {
        s.pipeline_mut()
            .access_update(1.0, "access")
            .nodes
            .into_iter()
            .map(|(id, _)| id)
            .collect::<Vec<_>>()
    };
    let key = s
        .pipeline()
        .frame()
        .walk()
        .find(|node| id_of(node.id) == target)
        .map(|node| crate::compositor::NodeKey::of(node.id))
        .expect("target hit key");
    let hit = |s: &crate::Scenario, y| crate::clip::hit_in(&s.presented(), (90.0, y), |t| t.key == key).is_some();
    let endpoint = |factor| 20.0 + 100.0 * f64::from(factor);
    s.act("start", || zoom.set(first));
    s.settle().expect("started");
    assert!((bottom(&mut s) - endpoint(first)).abs() < 0.001);
    assert_eq!(get_delta(&mut s), [target]);

    let time = std::time::Duration::from_millis(retarget_ms);
    s.at(time);
    s.parts().1.draw(time);
    assert!(hit(&s, 119.0), "the in-flight button still covers its initial bounds");
    assert!(
        !hit(&s, crate::convert::f64_to_f32(endpoint(first) - 1.0)),
        "the in-flight button has not reached the delivered target"
    );
    assert!((bottom(&mut s) - endpoint(first)).abs() < 0.001);
    assert!(get_delta(&mut s).is_empty());

    s.act("retarget", || zoom.set(last));
    s.settle().expect("retargeted");
    assert_eq!(get_delta(&mut s), [target]);
    assert!((bottom(&mut s) - endpoint(last)).abs() < 0.001);
    assert!(get_delta(&mut s).is_empty());
    s.at(std::time::Duration::from_millis(retarget_ms.saturating_add(201)));
    s.settle().expect("settled");
    let edge = bottom(&mut s);
    assert!((edge - endpoint(last)).abs() < 0.001);
    assert!(hit(&s, crate::convert::f64_to_f32(edge - 0.5)));
    assert!(!hit(&s, crate::convert::f64_to_f32(edge + 0.5)));
    let pixel_y = crate::convert::f32_to_u32(crate::convert::f64_to_f32(edge.floor()));
    let pixels = s.shot(false).expect("settled pixels");
    assert_eq!(pixels.pixel(90, pixel_y.saturating_sub(2)), Some([0, 0, 0, 255]));
    assert_eq!(pixels.pixel(90, pixel_y.saturating_add(2)), Some([255, 255, 255, 255]));
    assert!(
        get_delta(&mut s).is_empty(),
        "the final frame keeps the delivered target"
    );
}

#[cfg(test)]
#[test]
fn painted_transform_updates_only_the_accessibility_node_that_owns_it() {
    use crate::prelude::*;
    let active = crate::Signal::new(false);
    let mut s = crate::Scenario::measuring(
        move || {
            crate::div().size(240.0).child(
                crate::div()
                    .position(crate::Position::Absolute)
                    .left(80.0)
                    .top(20.0)
                    .width(120.0)
                    .height(80.0)
                    .role(Role::Group)
                    .aria_label("transformed")
                    .origin(crate::style::Origin::At([crate::style::Calc::default(); 2]))
                    .scale(move || if active.get() { 2.0 } else { 1.0 })
                    .scale_x(move || if active.get() { 2.0 } else { 1.0 })
                    .scale_y(move || if active.get() { 0.5 } else { 1.0 })
                    .rotate(move || if active.get() { 90.0 } else { 0.0 })
                    .child(
                        crate::div()
                            .position(crate::Position::Absolute)
                            .left(10.0)
                            .top(5.0)
                            .width(20.0)
                            .height(10.0)
                            .role(Role::Button)
                            .aria_label("child"),
                    ),
            )
        },
        240,
        240,
        1.0,
    )
    .expect("a scenario");
    s.settle().expect("mounted");
    let initial = s.pipeline_mut().access_update(1.0, "access");
    let id = |label| {
        initial
            .nodes
            .iter()
            .find(|(_, n)| n.label() == Some(label))
            .expect("named node")
            .0
    };
    let (group, child) = (id("transformed"), id("child"));
    s.act("transform", || active.set(true));
    s.settle().expect("transformed");
    let delta = s.pipeline_mut().access_update(1.0, "access");
    assert_eq!(delta.nodes.iter().map(|(id, _)| *id).collect::<Vec<_>>(), [group]);
    let tree = accesskit_consumer::Tree::new(s.pipeline_mut().access_tree(1.0, "access"), true);
    let bounds = tree
        .state()
        .node_by_tree_local_id(child, accesskit::TreeId::ROOT)
        .and_then(|node| node.bounding_box())
        .expect("accessible bounds");
    for (actual, expected) in [bounds.x0, bounds.y0, bounds.x1, bounds.y1]
        .into_iter()
        .zip([65.0, 60.0, 75.0, 140.0])
    {
        assert!((actual - expected).abs() < 0.001, "bounds: {bounds:?}");
    }
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod bound;

#[cfg(test)]
mod set;
