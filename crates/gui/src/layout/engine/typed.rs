//! Typed containers (ADR-0027): `row()`, `column()` and `stack()`, whose
//! children each sit in a slot the container owns, laid out in one pass.
//!
//! - **The caller names the semantics.** A node whose [`Node::typed`] is
//!   set is laid out here and nowhere else: no `row → stack → flex` chain,
//!   no `return None`. Its children's slots are [`Node::item`], written by
//!   the parent's [`Lay`] and by nothing in `Style`.
//! - **Constraints down, a size up.** A limit per axis: `Exact` (the parent
//!   fixed it), `AtMost` (widths only: as large as the content, no larger)
//!   or `Unbounded`. A child is asked one of three questions: its width
//!   alone, both sizes (two kinds of *measure*, which place nothing and are
//!   kept in its cache per limits), or a *layout*, which places its own
//!   children. They map onto Taffy's `LayoutInput` (`Exact`: a known size;
//!   `AtMost`: a definite available space; `Unbounded`: max-content), so a
//!   CSS child of a typed container, and a typed child of a CSS one, are
//!   asked through the same cache ("The bridge").
//! - **The bound.** One layout per child, and at most two kept measures at
//!   distinct limits. A `fixed` slot, a `fill` in an `Exact` row and a `hug`
//!   with no `min`/`max` are laid out once with no measure; a `fit`, a slot
//!   sized by its content with a `min`/`max`, and every `fit`/`fill` of an
//!   `AtMost` row are measured once (width alone in a row, both sizes in a
//!   column); a child stretched across a line whose height is its content's
//!   is measured once more for that height when its layout reads it. The
//!   per-node counters ([`super::cache::Passes`]) and the test helper `check_passes` hold
//!   the algorithm to it.
//! - **Slots stay within their [min, max]** in every branch: the content
//!   of a `hug`, `fit` or `fill` is clamped before anything is summed,
//!   compared or shrunk; a `fixed` size too; a fill's share by the grow loop
//!   ("How fills grow"); a fit's by the shrink loop ("How fits shrink"),
//!   whose floor is the child's padding and border, or its `min` when larger.
//!
//! What it allocates is kept on the node (`Node`'s `cells`), so a steady
//! relayout allocates nothing once the node has run once.

#![expect(
    clippy::arithmetic_side_effects,
    reason = "f32 layout arithmetic, as in the CSS algorithms beside it"
)]

use std::marker::PhantomData;

use taffy::{
    AlignContentKeyword, AlignItemsKeyword, AvailableSpace, Baselines, BoxGenerationMode, BoxSizing, Contain,
    CoreStyle, Dimension, Direction, FlexboxContainerStyle, Layout, LayoutInput, LayoutOutput, Line, MaybeMath,
    MaybeResolve, NodeId, OofCandidates, OofPositioningArea, Overflow, Point, Rect, RequestedAxis, ResolveOrZero,
    RunMode, Size, SizingMode,
};

#[cfg(any(test, feature = "testing"))]
use super::cache::{Bound, Passes};
use super::{Measure, Node, NodeStyle, View};
use crate::convert::usize_to_f32;

// ── What a container and its slots are ───────────────────────────────────────

/// Which typed algorithm lays a node's children out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// Children along the horizontal axis, each in a slot.
    Row,
    /// Children along the vertical axis, each in a slot.
    Column,
    /// Children over one another in one box.
    Stack,
    /// A table (`layout::table::table()`, ADR-0027 "Table container"): its
    /// row groups and rows on columns shared by every row ([`table`]).
    Table,
    /// A table's row group (`table_rows()`): laid out as a [`Kind::Column`],
    /// and keyed on its table's grid (D468 A1).
    TableRows,
    /// A table's row (`table_row()`): its cells on its table's grid.
    TableRow,
}

impl Kind {
    /// Whether it lays its children out top to bottom as a column: a
    /// column, or a table's row group, which is one.
    #[must_use]
    pub const fn is_column(self) -> bool {
        matches!(self, Self::Column | Self::TableRows)
    }
}

pub(super) mod table;
pub(crate) use table::Grid;

/// A typed container: its algorithm, and whether a row or column places its
/// children from the other end (`row().reverse()`). Right to left comes from
/// the direction the node's style inherits, as for CSS rows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Typed {
    /// Algorithm used to size and place the children.
    pub kind: Kind,
    /// Whether a linear container places children from the opposite main-axis edge.
    pub reverse: bool,
}

impl Typed {
    /// Create a horizontal container with forward placement.
    #[must_use]
    pub const fn row() -> Self {
        Self {
            kind: Kind::Row,
            reverse: false,
        }
    }

    /// Create a vertical container with forward placement.
    #[must_use]
    pub const fn column() -> Self {
        Self {
            kind: Kind::Column,
            reverse: false,
        }
    }

    /// Create a container whose children occupy the same box.
    #[must_use]
    pub const fn stack() -> Self {
        Self {
            kind: Kind::Stack,
            reverse: false,
        }
    }

    /// A table (`layout::table::table()`).
    #[must_use]
    pub const fn table() -> Self {
        Self {
            kind: Kind::Table,
            reverse: false,
        }
    }

    /// A table's row group (`layout::table::table_rows()`).
    #[must_use]
    pub const fn table_rows() -> Self {
        Self {
            kind: Kind::TableRows,
            reverse: false,
        }
    }

    /// A table's row (`layout::table::table_row()`).
    #[must_use]
    pub const fn table_row() -> Self {
        Self {
            kind: Kind::TableRow,
            reverse: false,
        }
    }

    /// Children placed from the other end of the main axis.
    #[must_use]
    pub const fn reverse(self) -> Self {
        Self { reverse: true, ..self }
    }
}

/// A child's alignment across a line, or on one axis of a stack.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Align {
    /// Align the child's starting edge with the available space's starting edge.
    Start,
    /// Center the child in the available space.
    Center,
    /// Align the child's ending edge with the available space's ending edge.
    End,
    /// Across a line: the line's cross size, when the child sets none of
    /// its own on that axis. In a stack, `Start` (stretching is `matching`).
    #[default]
    Stretch,
}

/// A typed slot's length in logical pixels, finite and within `±2^25`
/// (ADR-0055 §7, D462 (4)): a larger one is `±2^25` and NaN is 0, admitted
/// where it is made, so a typed container's arithmetic stays finite.
#[derive(Clone, Copy, Debug, Default, PartialEq, PartialOrd)]
pub struct Px(f32);

impl Px {
    /// No length.
    pub const ZERO: Self = Self(0.0);

    /// `px`, admitted to the layout extent.
    #[must_use]
    #[inline]
    pub fn new(px: f32) -> Self {
        Self(super::domain::lay_length(px))
    }

    /// The length in logical pixels.
    #[must_use]
    #[inline]
    pub const fn get(self) -> f32 {
        self.0
    }
}

impl From<f32> for Px {
    fn from(px: f32) -> Self {
        Self::new(px)
    }
}

/// A fraction of an axis (0.3 is 30 %), finite and within `±2^25`, as
/// [`Px`]: of a length in the extent it stays finite.
#[derive(Clone, Copy, Debug, Default, PartialEq, PartialOrd)]
pub struct Fraction(f32);

impl Fraction {
    /// None of the axis.
    pub const ZERO: Self = Self(0.0);

    /// `fraction`, admitted.
    #[must_use]
    #[inline]
    pub fn new(fraction: f32) -> Self {
        Self(super::domain::lay_length(fraction))
    }

    /// The fraction.
    #[must_use]
    #[inline]
    pub const fn get(self) -> f32 {
        self.0
    }
}

impl From<f32> for Fraction {
    fn from(fraction: f32) -> Self {
        Self::new(fraction)
    }
}

/// An offset of an overlay from an edge: px, plus a fraction of the
/// container's padding box on that axis (a slider thumb at 30 %).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Offset {
    /// Absolute part of the offset in logical pixels.
    pub px: Px,
    /// Offset proportional to the containing axis length.
    pub fraction: Fraction,
}

impl Offset {
    /// Offset with no absolute or proportional displacement.
    pub const ZERO: Self = Self {
        px: Px::ZERO,
        fraction: Fraction::ZERO,
    };

    /// Offset independent of the containing box size.
    #[must_use]
    pub fn px(px: f32) -> Self {
        Self {
            px: Px::new(px),
            fraction: Fraction::ZERO,
        }
    }

    /// Offset proportional to the containing box size, with no absolute displacement.
    #[must_use]
    pub fn fraction(fraction: f32) -> Self {
        Self {
            px: Px::ZERO,
            fraction: Fraction::new(fraction),
        }
    }

    fn of(self, len: f32) -> f32 {
        self.px.0 + self.fraction.0 * len
    }
}

/// Where an overlay sits on one axis of its container's padding box.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Edge {
    /// Its start edge this far from the box's start; as large as its content.
    Start(Offset),
    /// Its end edge this far from the box's end; as large as its content.
    End(Offset),
    /// Centred, then moved by the offset; as large as its content.
    Center(Offset),
    /// From this far after the start to this far before the end, exactly
    /// (`inset` on both sides; `Span(ZERO, ZERO)` is the whole axis).
    Span(Offset, Offset),
}

/// Where an overlay sits in its container: one [`Edge`] per axis
/// (ADR-0027, "Children outside slots": an edge or corner with offsets, or
/// the whole box). Edges are physical: `Start` is the left and the top.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Anchor {
    /// Placement against the left and right padding edges.
    pub x: Edge,
    /// Placement against the top and bottom padding edges.
    pub y: Edge,
}

impl Anchor {
    /// The whole padding box (`inset: 0`).
    pub const FILL: Self = Self {
        x: Edge::Span(Offset::ZERO, Offset::ZERO),
        y: Edge::Span(Offset::ZERO, Offset::ZERO),
    };
}

/// Where a sizing child of a stack sits in it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Place {
    /// Horizontal alignment within the stack.
    pub x: Align,
    /// Vertical alignment within the stack.
    pub y: Align,
}

/// What a container gives a child (ADR-0027, "Slots along the main axis").
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Slot {
    /// This size on the main axis, under every limit.
    Fixed(Px),
    /// Its content's size, never squeezed.
    Hug,
    /// Its content's size while the line has room; shrunk by weight × content
    /// when it has not.
    Fit(f32),
    /// What the others and the gaps leave, by weight, as its outer size;
    /// its content where nothing is shared.
    Fill(f32),
    /// What is left after the fills grew, shared by the spacers; takes no gap.
    Spacer,
    /// Takes no space: laid out after the slots against the padding box.
    Overlay(Anchor),
    /// A stack's child that sizes it.
    Child(Place),
    /// A stack's child laid out at the stack's size, which it does not size.
    Matching,
}

/// A child's slot and its parameters, kept beside the child and written
/// only by its parent's [`Lay`] (ADR-0027: item parameters out of `Style`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Item {
    /// How the parent allocates space for this child.
    pub slot: Slot,
    /// Bounds of the slot's main-axis size.
    pub min: Option<Px>,
    /// Upper bound for the slot's main-axis size, when set.
    pub max: Option<Px>,
    /// Its own cross alignment; else its container's `align-items`.
    pub align: Option<Align>,
}

impl Default for Item {
    fn default() -> Self {
        Self::of(Slot::Hug)
    }
}

impl Item {
    /// Use the given slot with no explicit bounds or cross-axis alignment override.
    #[must_use]
    pub const fn of(slot: Slot) -> Self {
        Self {
            slot,
            min: None,
            max: None,
            align: None,
        }
    }

    /// `v` within this slot's [min, max] (the minimum wins, as in CSS).
    fn clamp(&self, v: f32) -> f32 {
        let v = self.max.map_or(v, |m| v.min(m.0));
        self.min.map_or(v, |m| v.max(m.0))
    }

    fn weight(&self) -> f32 {
        match self.slot {
            Slot::Fit(w) | Slot::Fill(w) => weight(w),
            _ => 0.0,
        }
    }
}

/// The largest weight a `fit` or `fill` has: a larger one, or an infinite
/// one, is taken as this (a share is a proportion, and a weight a million
/// times another's already takes all but a millionth).
pub const MAX_WEIGHT: f32 = 1.0e6;

/// `w` as a weight: finite, from 0 to [`MAX_WEIGHT`]; NaN and a negative
/// weight are 0.
#[must_use]
pub fn weight(w: f32) -> f32 {
    if w.is_nan() || w <= 0.0 { 0.0 } else { w.min(MAX_WEIGHT) }
}

// ── `Lay`: the builder ───────────────────────────────────────────────────────

/// `Lay<Row, _>`: a row's children are added through its slots.
#[derive(Debug)]
pub struct Row(());
/// `Lay<Column, _>`.
#[derive(Debug)]
pub struct Column(());
/// `Lay<Stack, _>`.
#[derive(Debug)]
pub struct Stack(());

mod sealed {
    pub trait Line {}
    impl Line for super::Row {}
    impl Line for super::Column {}
}

/// A row or a column: the containers with slots along a main axis.
pub trait LineKind: sealed::Line {}

impl LineKind for Row {}
impl LineKind for Column {}

impl Row {
    pub(crate) const TYPED: Typed = Typed::row();
}

impl Column {
    pub(crate) const TYPED: Typed = Typed::column();
}

/// What a container's builder closure is given (ADR-0027: `r: &mut
/// Lay<Row>`): the only way to add a child to a typed container, so a slot
/// the container does not have, a child without a slot, or a weight in a
/// stack does not compile. `T` is the child's description (a layout
/// `Node` here; an element where gui builds one). A spacer has no child of
/// its own: the entry's child is `None`.
#[derive(Debug)]
pub struct Lay<C, T> {
    entries: Vec<(Item, Option<T>)>,
    kind: PhantomData<fn() -> C>,
}

impl<C, T> Default for Lay<C, T> {
    fn default() -> Self {
        Self {
            entries: Vec::new(),
            kind: PhantomData,
        }
    }
}

/// The slot just added, for its parameters: `r.hug(child).min(40.0)`.
/// Dropping it keeps the slot as it is.
#[derive(Debug)]
pub struct SlotMut<'a> {
    item: Option<&'a mut Item>,
}

impl SlotMut<'_> {
    fn set(mut self, f: impl FnOnce(&mut Item)) -> Self {
        if let Some(item) = self.item.as_deref_mut() {
            f(item);
        }
        self
    }

    /// No smaller than `px` on the main axis.
    pub fn min(self, px: f32) -> Self {
        self.set(|i| i.min = Some(Px::new(px)))
    }

    /// No larger than `px` on the main axis.
    pub fn max(self, px: f32) -> Self {
        self.set(|i| i.max = Some(Px::new(px)))
    }

    /// Its own cross alignment.
    pub fn align(self, align: Align) -> Self {
        self.set(|i| i.align = Some(align))
    }
}

impl<C, T> Lay<C, T> {
    /// Start an empty slot list for this container kind.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// The slots added, in order, with their children.
    #[must_use]
    #[cfg(any(test, feature = "testing"))]
    pub fn into_entries(self) -> Vec<(Item, Option<T>)> {
        self.entries
    }

    #[cfg(not(any(test, feature = "testing")))]
    pub(crate) fn into_entries(self) -> Vec<(Item, Option<T>)> {
        self.entries
    }

    /// Number of slots added, including spacers.
    #[must_use]
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Whether the container has received any slots.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub(crate) fn push(&mut self, slot: Slot, child: Option<T>) -> SlotMut<'_> {
        self.entries.push((Item::of(slot), child));
        SlotMut {
            item: self.entries.last_mut().map(|(item, _)| item),
        }
    }

    /// A child that takes no space, laid out after the slots at `anchor`.
    pub fn overlay(&mut self, anchor: Anchor, child: impl Child<T>) -> SlotMut<'_> {
        self.push(Slot::Overlay(anchor), Some(child.into_child()))
    }
}

/// What a [`Lay`] of `T` takes as a child: a `T` (a layout `Node`), or
/// anything that is an element where `T` is gui's element entry.
pub trait Child<T> {
    /// Consume the supplied child and return the representation the container stores.
    fn into_child(self) -> T;
}

impl<S: NodeStyle, L> Child<Node<S, L>> for Node<S, L> {
    fn into_child(self) -> Self {
        self
    }
}

impl<C: LineKind, T> Lay<C, T> {
    /// `px` on the main axis, under every limit.
    pub fn fixed(&mut self, px: f32, child: impl Child<T>) -> SlotMut<'_> {
        self.push(Slot::Fixed(Px::new(px)), Some(child.into_child()))
    }

    /// Its content's size, never squeezed.
    pub fn hug(&mut self, child: impl Child<T>) -> SlotMut<'_> {
        self.push(Slot::Hug, Some(child.into_child()))
    }

    /// Its content's size while there is room; shrinks by `weight` × content.
    /// The weight is taken as [`weight`] says.
    pub fn fit(&mut self, w: f32, child: impl Child<T>) -> SlotMut<'_> {
        self.push(Slot::Fit(weight(w)), Some(child.into_child()))
    }

    /// What is left, by `weight`; a minimum of zero. The weight is taken as
    /// [`weight`] says.
    pub fn fill(&mut self, w: f32, child: impl Child<T>) -> SlotMut<'_> {
        self.push(Slot::Fill(weight(w)), Some(child.into_child()))
    }

    /// What is left after the fills (an `auto` margin); takes no gap.
    pub fn spacer(&mut self) {
        self.entries.push((Item::of(Slot::Spacer), None));
    }
}

impl<T> Lay<Stack, T> {
    /// A child that sizes the stack, placed at `place`.
    pub fn child(&mut self, place: Place, child: impl Child<T>) -> SlotMut<'_> {
        self.push(Slot::Child(place), Some(child.into_child()))
    }

    /// A child laid out at the stack's size.
    pub fn matching(&mut self, child: impl Child<T>) -> SlotMut<'_> {
        self.push(Slot::Matching, Some(child.into_child()))
    }
}

#[cfg(any(test, feature = "testing"))]
impl<S: NodeStyle + Default, L: Measure> Node<S, L> {
    /// A typed container of `style` whose children `lay` added; a spacer
    /// becomes an empty node of the default style.
    #[must_use]
    pub fn with_lay<C>(style: S, typed: Typed, lay: Lay<C, Self>) -> Self {
        let mut node = Self::new(style, None);
        node.typed = Some(typed);
        for (item, child) in lay.into_entries() {
            let mut child = child.unwrap_or_else(|| Self::new(S::default(), None));
            child.item = item;
            node.count = node.count.saturating_add(child.count);
            node.children.push(child);
        }
        node
    }

    /// `row(|r| …)`.
    #[must_use]
    pub fn row(style: S, build: impl FnOnce(&mut Lay<Row, Self>)) -> Self {
        let mut lay = Lay::new();
        build(&mut lay);
        Self::with_lay(style, Row::TYPED, lay)
    }

    /// `column(|c| …)`.
    #[must_use]
    pub fn column(style: S, build: impl FnOnce(&mut Lay<Column, Self>)) -> Self {
        let mut lay = Lay::new();
        build(&mut lay);
        Self::with_lay(style, Column::TYPED, lay)
    }

    /// `stack(|s| …)`.
    #[must_use]
    pub fn stack(style: S, build: impl FnOnce(&mut Lay<Stack, Self>)) -> Self {
        let mut lay = Lay::new();
        build(&mut lay);
        Self::with_lay(style, Typed::stack(), lay)
    }

    /// A row or column placing its children from the other end.
    #[must_use]
    pub fn reversed(mut self) -> Self {
        self.typed = self.typed.map(Typed::reverse);
        self
    }
}

// ── The pass bound, checked per node ─────────────────────────────────────────

/// ADR-0027's bound, per node, in typed limits ("Counts (L2)", D095 as
/// D397 amends it). Each question runs once and each node has one layout.
/// - a node with a typed parent and no CSS container above it: at most
///   [`super::cache::STRICT_MEASURES`] distinct measures, no min-content
///   probe ([`Bound::Strict`]);
/// - the root of a bridge region (a typed node whose parent is a CSS
///   container): [`Bound::RegionRoot`];
/// - a node below it in its region (down to the next CSS container): one
///   measure per question the root was asked and its own width alone
///   ([`Bound::Below`]), one probe per height;
/// - at the root and below it, one width alone and one both-sizes measure
///   per (width, height) cell, and the
///   [`super::cache::ROOT_FINITE_CEILING`] tripwire (D397).
///
/// The faults, one per node, with the node's path of child indexes, its
/// questions, and for a node below a root the root's. Counted in debug
/// builds only ([`Node::passes`]); in release this finds nothing.
#[must_use]
#[cfg(any(test, feature = "testing"))]
pub fn check_passes<S: NodeStyle, L>(root: &Node<S, L>) -> Vec<String> {
    let mut faults = Vec::new();
    let mut path = Vec::new();
    walk(root, None, None, &mut path, &mut faults);
    faults.into_iter().map(|(_, f)| f).collect()
}

/// [`check_passes`] split in two, a diagnostic (D399: the gate is
/// [`check_passes`] whole): the faults of pure typed subtrees and of the
/// nodes no bound counts but by their layouts, and those of the bridge
/// region ([`Bound::RegionRoot`], [`Bound::Below`]).
#[must_use]
#[cfg(any(test, feature = "testing"))]
pub fn check_passes_split<S: NodeStyle, L>(root: &Node<S, L>) -> (Vec<String>, Vec<String>) {
    let mut faults = Vec::new();
    let mut path = Vec::new();
    walk(root, None, None, &mut path, &mut faults);
    let (bridge, strict): (Vec<_>, Vec<_>) = faults.into_iter().partition(|(bridge, _)| *bridge);
    (
        strict.into_iter().map(|(_, f)| f).collect(),
        bridge.into_iter().map(|(_, f)| f).collect(),
    )
}

/// `parent` says whether the parent is typed. `region` carries the
/// bridge root's counters down to the next CSS container.
#[cfg(any(test, feature = "testing"))]
fn walk<S: NodeStyle, L>(
    node: &Node<S, L>,
    parent: Option<bool>,
    region: Option<Passes>,
    path: &mut Vec<usize>,
    faults: &mut Vec<(bool, String)>,
) {
    let typed = node.typed.is_some();
    let p = if node.trace.valid() {
        node.trace.summary
    } else {
        Passes::default()
    };
    // D430 counts B by all the inputs of its size and lines.
    let reads = p.read_block();
    let judge = |bound| p.fault(bound, reads);
    // The root of a region: a typed node whose parent is a CSS container.
    let root = typed && parent == Some(false);
    let fault = if root {
        judge(Bound::RegionRoot)
    } else if parent == Some(true) {
        match region {
            Some(r) => judge(Bound::Below(r.region())).map(|f| {
                format!(
                    "{f}; its region's root asked {} ({} measures, {} probes, {} layouts): {}",
                    r.region(),
                    r.measures(),
                    r.min_content,
                    r.layouts,
                    r.questions()
                )
            }),
            None => judge(Bound::Strict),
        }
    } else {
        // CSS under CSS has no measure budget. D397(b)'s width-only
        // cell would merge H(U x U) and H(U x min), distinct under (a).
        (p.layouts > 1).then(|| format!("{} layouts (1 allowed): {}", p.layouts, p.questions()))
    };
    if let Some(f) = fault {
        // In the bridge region: its root, or below one.
        let bridge = root || (parent == Some(true) && region.is_some());
        faults.push((bridge, format!("{path:?}: {f}")));
    }
    // A typed node passes its region on (a root starts one); a CSS
    // container ends it: below it, a typed child is a root again.
    let below = match (typed, root) {
        (true, true) => Some(p),
        (true, false) => region,
        (false, _) => None,
    };
    for (i, c) in node.children.iter().enumerate() {
        path.push(i);
        walk(c, Some(typed), below, path, faults);
        path.pop();
    }
}

// ── The algorithm ────────────────────────────────────────────────────────────

/// A limit on one axis.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Limit {
    Exact(f32),
    AtMost(f32),
    Unbounded,
    /// A CSS parent's min-content probe ("The bridge").
    MinContent,
}

impl Limit {
    fn known(self) -> Option<f32> {
        match self {
            Self::Exact(v) => Some(v),
            _ => None,
        }
    }

    fn space(self) -> AvailableSpace {
        match self {
            Self::Exact(v) | Self::AtMost(v) => AvailableSpace::Definite(v),
            Self::Unbounded => AvailableSpace::MaxContent,
            Self::MinContent => AvailableSpace::MinContent,
        }
    }

    /// The limit inside `by` of padding, border or margin.
    fn less(self, by: f32) -> Self {
        match self {
            Self::Exact(v) => Self::Exact((v - by).max(0.0)),
            Self::AtMost(v) => Self::AtMost((v - by).max(0.0)),
            other => other,
        }
    }
}

/// What a child is asked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Q {
    /// A measure of its width alone.
    Width,
    /// A measure of both sizes.
    Both,
    /// The selected child at the proposal used to place it (D445).
    Line,
    /// Its final layout.
    Layout,
}

/// A child as one run of its container sees it; kept on the container
/// between runs for its capacity.
#[derive(Debug, Default)]
pub(super) struct Member {
    item: Item,
    hidden: bool,
    margin: Rect<f32>,
    padding: Rect<f32>,
    border: Rect<f32>,
    overflow: Point<Overflow>,
    contain: Contain,
    scrollbar: f32,
    stretch: bool,
    align: Align,
    /// Its layout does not read its cross size: a box with no children,
    /// whose stretched box can be set without laying it out again.
    free_cross: bool,
    /// The least it takes along the line ([`Member::clamp_main`] of 0).
    floor: f32,
    /// Its padding and border along the line.
    pb_main: f32,
    /// Its own min and max along the line (its style's).
    main_bounds: (Option<f32>, Option<f32>),
    /// Across, the least it takes (its padding and border, or its own
    /// min) and its own max.
    cross_bounds: (f32, Option<f32>),
    content: f32,
    main: f32,
    cross: f32,
    decided: bool,
    frozen: bool,
    laid: bool,
    measured_cross: bool,
    /// Its main size is its content's at an unbounded main axis (a hug,
    /// or a fill in a row that hugs): it is laid out so, not at that size
    /// (a row of fills at its own content's width would share it out by
    /// weight instead).
    hugged: bool,
    pos: Point<f32>,
    size: Size<f32>,
    out_overflow: Rect<f32>,
    baseline: Option<f32>,
    oof: OofCandidates,
}

impl Member {
    fn in_line(&self) -> bool {
        !self.hidden && !matches!(self.item.slot, Slot::Overlay(_))
    }

    fn is_spacer(&self) -> bool {
        self.item.slot == Slot::Spacer
    }

    /// What it is laid out at along the line.
    fn main_limit(&self) -> Limit {
        if self.hugged {
            Limit::Unbounded
        } else {
            Limit::Exact(self.main)
        }
    }

    /// `v` along the line as the child resolves it: within its slot's min
    /// and max (the line's, the min winning), then its own (the child's,
    /// as it resolves an exact size it is given in [`frame`] or as a CSS
    /// box does), never below its padding and border. The line plans with
    /// what the child will be.
    fn clamp_main(&self, v: f32) -> f32 {
        let (lo, hi) = self.main_bounds;
        let v = self.item.clamp(v);
        let v = hi.map_or(v, |m| v.min(m));
        lo.map_or(v, |m| v.max(m)).max(self.pb_main)
    }

    /// Whether it has a min or a max along the line, its slot's or its own.
    fn bounded(&self) -> bool {
        let (lo, hi) = self.main_bounds;
        self.item.min.is_some() || self.item.max.is_some() || lo.is_some() || hi.is_some()
    }

    /// `v` across the line as the child resolves it.
    fn clamp_cross(&self, v: f32) -> f32 {
        let (lo, hi) = self.cross_bounds;
        hi.map_or(v, |m| v.min(m)).max(lo)
    }

    fn keep(&mut self, out: &mut LayoutOutput) {
        self.laid = true;
        self.out_overflow = out.scrollable_overflow_rect;
        self.baseline = out.baselines.first;
        self.oof = out.oof_candidates.take();
    }
}

/// The container's own box, as its input and style give it.
#[derive(Debug)]
struct Frame {
    /// Outer limits (border box).
    w: Limit,
    h: Limit,
    padding: Rect<f32>,
    border: Rect<f32>,
    pb: Size<f32>,
    min: Size<Option<f32>>,
    max: Size<Option<f32>>,
    gap: Size<f32>,
    align: Align,
    justify: AlignContentKeyword,
    rtl: bool,
    scroll: bool,
}

/// A typed node's own box as `input` gives it: its outer limits and what
/// they were resolved from. The one place a node resolves them
/// ([`frame`] lays out from it, [`Node::asked`] keys by it: D091, rule 2).
struct Limits {
    w: Limit,
    h: Limit,
    padding: Rect<f32>,
    border: Rect<f32>,
    pb: Size<f32>,
    min: Size<Option<f32>>,
    max: Size<Option<f32>>,
}

/// `input` as a typed node of `style` reads it: its width and height as
/// [`frame`] resolves them (its own size, min and max applied, and its
/// padding and border as a floor), written back as the question that
/// asks exactly them. Two inputs it resolves to one pair of limits are one
/// question; it is idempotent, and `frame` of it is `frame` of `input`.
pub(super) fn limits<T: CoreStyle>(style: &T, mut input: LayoutInput, calc: fn(*const (), f32) -> f32) -> LayoutInput {
    let l = resolve(style, &super::In::projecting(input, &std::cell::Cell::default()), calc);
    let (w_known, w_space) = match l.w {
        Limit::Exact(v) => (Some(v), AvailableSpace::Definite(v)),
        Limit::AtMost(v) => (None, AvailableSpace::Definite(v)),
        Limit::Unbounded => (None, AvailableSpace::MaxContent),
        Limit::MinContent => (None, AvailableSpace::MinContent),
    };
    let (h_known, h_space) = match l.h {
        Limit::Exact(v) => (Some(v), AvailableSpace::Definite(v)),
        _ => (None, AvailableSpace::MaxContent),
    };
    input.known_dimensions = Size {
        width: w_known,
        height: h_known,
    };
    input.available_space = Size {
        width: w_space,
        height: h_space,
    };
    input
}

fn resolve<T: CoreStyle>(style: &T, input: &super::In<'_>, calc: fn(*const (), f32) -> f32) -> Limits {
    let padding = input.edges(style.padding(), calc);
    let border = input.edges(style.border(), calc);
    let pb = (padding + border).sum_axes();
    let adjust = if style.box_sizing() == BoxSizing::ContentBox {
        pb
    } else {
        Size::ZERO
    };
    let (set, min, max) = if input.sizing_mode() == SizingMode::InherentSize {
        (
            input.resolve(style.size(), calc).maybe_add(adjust),
            input
                .resolve(style.min_size().map(taffy::Dimension::from), calc)
                .maybe_add(adjust),
            input
                .resolve(style.max_size().map(taffy::Dimension::from), calc)
                .maybe_add(adjust),
        )
    } else {
        (Size::NONE, Size::NONE, Size::NONE)
    };
    let known = input.known();
    // Its outer size, wherever it comes from (the parent's exact size, its
    // own style), within its own min and max and never below its padding
    // and border: the one place the floor applies (CSS's box model; Taffy
    // resolves a leaf's the same way, `compute/leaf.rs` 143–151).
    let own = |known: Option<f32>, set: Option<f32>, min: Option<f32>, max: Option<f32>, pb: f32| {
        known.or(set).map(|v| v.maybe_clamp(min, max).max(pb))
    };
    let w = match own(known.width, set.width, min.width, max.width, pb.width) {
        Some(v) => Limit::Exact(v),
        None => match (input.width(), max.width) {
            (AvailableSpace::Definite(v), m) => Limit::AtMost(m.map_or(v, |m| v.min(m))),
            (AvailableSpace::MaxContent, Some(m)) => Limit::AtMost(m),
            (AvailableSpace::MaxContent, None) => Limit::Unbounded,
            (AvailableSpace::MinContent, _) => Limit::MinContent,
        },
    };
    // A height is the content's unless it is known: only text wraps.
    let h = match own(known.height, set.height, min.height, max.height, pb.height) {
        Some(v) => Limit::Exact(v),
        None => Limit::Unbounded,
    };
    Limits {
        w,
        h,
        padding,
        border,
        pb,
        min,
        max,
    }
}

pub(super) fn alignment(keyword: AlignItemsKeyword) -> Align {
    match keyword {
        AlignItemsKeyword::Center => Align::Center,
        AlignItemsKeyword::End | AlignItemsKeyword::FlexEnd | AlignItemsKeyword::SelfEnd => Align::End,
        AlignItemsKeyword::Stretch | AlignItemsKeyword::Normal => Align::Stretch,
        _ => Align::Start,
    }
}

fn frame<T: CoreStyle + FlexboxContainerStyle>(
    style: &T,
    input: &super::In<'_>,
    calc: fn(*const (), f32) -> f32,
) -> Frame {
    let Limits {
        w,
        h,
        padding,
        border,
        pb,
        min,
        max,
    } = resolve(style, input, calc);
    let align = alignment(FlexboxContainerStyle::align_items(style).keyword);
    let overflow = style.overflow();
    Frame {
        w,
        h,
        padding,
        border,
        pb,
        min,
        max,
        gap: style.gap().resolve_or_zero(Size::NONE, calc),
        align,
        justify: style.justify_content().keyword,
        rtl: style.direction() == Direction::Rtl,
        scroll: overflow.x.is_scroll_container() || overflow.y.is_scroll_container(),
    }
}

/// The container's outer size on one axis: its limit where `Exact`, else
/// its content and padding and border within its own min and max.
/// The container's size: its content plus its insets, within its limits.
/// The sum saturates (ADR-0055 §7), as a `LayoutUnit` add does.
fn outer(limit: Limit, inner: f32, pb: f32, min: Option<f32>, max: Option<f32>) -> f32 {
    match limit {
        Limit::Exact(v) => v,
        _ => super::domain::admit((inner + pb).maybe_clamp(min, max).max(pb), super::domain::Site::Sum),
    }
}

/// A sum over a line's children (sizes, margins and gaps), saturated.
fn line_sum(x: bool, cells: &[Member], gaps: f32) -> f32 {
    let sum = cells.iter().filter(|c| c.in_line()).fold(gaps, |s, c| {
        s + if c.decided { c.main } else { 0.0 } + main_margin(x, c)
    });
    super::domain::admit(sum, super::domain::Site::Sum)
}

/// `(main, cross)` as `(width, height)`.
fn wh<T>(x: bool, main: T, cross: T) -> (T, T) {
    if x { (main, cross) } else { (cross, main) }
}

/// A size as `(main, cross)`.
fn axes(x: bool, s: Size<f32>) -> (f32, f32) {
    if x { (s.width, s.height) } else { (s.height, s.width) }
}

fn main_margin(x: bool, c: &Member) -> f32 {
    if x {
        c.margin.left + c.margin.right
    } else {
        c.margin.top + c.margin.bottom
    }
}

fn cross_margin(x: bool, c: &Member) -> f32 {
    if x {
        c.margin.top + c.margin.bottom
    } else {
        c.margin.left + c.margin.right
    }
}

/// Ask child `i` a question at `(w, h)`. The child resolves its own outer
/// size from it (its min and max, its padding and border), and what it
/// answers is what the line uses.
fn ask<S: NodeStyle, L: Measure>(
    view: &mut View<'_, S, L>,
    i: usize,
    limits: (Limit, Limit),
    parent: Size<Option<f32>>,
    q: Q,
) -> LayoutOutput {
    let input = question(limits, parent, q);
    view.child_output(
        NodeId::new(u64::try_from(i).unwrap_or(u64::MAX)),
        super::Request::new(input, q == Q::Line),
        None,
    )
}

/// Put the questions `plan` gives the in-line children ahead, in a
/// parallel batch where the schedule and the tree call for one
/// ([`View::batch`]): the loop that follows asks each the same.
fn batch<S: NodeStyle, L: Measure>(
    view: &mut View<'_, S, L>,
    cells: &[Member],
    parent: Size<Option<f32>>,
    plan: impl Fn(&Member) -> Option<((Limit, Limit), Q)>,
) {
    if !view.parallel() {
        return;
    }
    view.batch(
        cells
            .iter()
            .enumerate()
            .filter(|(_, c)| c.in_line())
            .filter_map(|(i, c)| plan(c).map(|(l, q)| (i, question(l, parent, q)))),
    );
}

/// The input that asks a child `q` at `(w, h)`.
fn question((w, h): (Limit, Limit), parent: Size<Option<f32>>, q: Q) -> LayoutInput {
    LayoutInput {
        run_mode: if q == Q::Layout {
            RunMode::PerformLayout
        } else {
            RunMode::ComputeSize
        },
        sizing_mode: SizingMode::InherentSize,
        axis: if q == Q::Width {
            RequestedAxis::Horizontal
        } else {
            RequestedAxis::Both
        },
        known_dimensions: Size {
            width: w.known(),
            height: h.known(),
        },
        known_dimensions_are_definite: Size {
            width: true,
            height: true,
        },
        parent_size: parent,
        available_space: Size {
            width: w.space(),
            height: h.space(),
        },
        vertical_margins_are_collapsible: Line::FALSE,
    }
}

/// Lay the typed node of `view` out for `input`.
pub(super) fn compute<S: NodeStyle, L: Measure>(view: &mut View<'_, S, L>, input: super::In<'_>) -> LayoutOutput {
    let Some(typed) = view.node.typed else {
        return LayoutOutput::HIDDEN;
    };
    // Taken for the run and given back: a run that panics loses only the
    // capacity.
    let mut cells = std::mem::take(&mut view.node.cells);
    let out = run(view, typed, input, &mut cells);
    view.node.cells = cells;
    out
}

fn run<S: NodeStyle, L: Measure>(
    view: &mut View<'_, S, L>,
    typed: Typed,
    input: super::In<'_>,
    cells: &mut Vec<Member>,
) -> LayoutOutput {
    let q = match (input.run_mode(), input.axis()) {
        (RunMode::PerformLayout, _) => Q::Layout,
        (_, RequestedAxis::Horizontal) => Q::Width,
        _ => Q::Both,
    };
    let f = {
        let style = view.node.style.view();
        frame(&style, &input, S::calc)
    };
    let x = !typed.kind.is_column();
    if q == Q::Layout {
        view.node.scroll_reversed = (
            typed.kind == Kind::Row && typed.reverse,
            typed.kind.is_column() && typed.reverse,
        );
    }
    // A table answers before the known-size shortcut below: it is never
    // narrower than its columns' min-content, whatever it was given.
    match typed.kind {
        Kind::Table => return table::table(view, &f, q, cells),
        Kind::TableRow => return table::row(view, &f, q, cells),
        Kind::Row | Kind::Column | Kind::TableRows | Kind::Stack => {}
    }
    if q == Q::Both
        && !input.wants_baselines()
        && let (Some(width), Some(height)) = (f.w.known(), f.h.known())
    {
        return LayoutOutput::from_outer_size(Size { width, height });
    }
    gather(&view.node.children, x, &f, cells);
    if let Some((pivot, y)) = view.node.list_origin
        && let (Some(width), Some(height)) = (f.w.known(), f.h.known())
    {
        let size = Size { width, height };
        if q == Q::Width {
            return LayoutOutput::from_outer_size(size);
        }
        list_column(view, &f, size, cells, pivot, y, q);
        if q == Q::Both {
            return measured(size, cells);
        }
        return finish(view, &f, size, cells);
    }
    let size = match typed.kind {
        Kind::Stack => stack(view, &f, q, cells),
        // A table and its row returned above.
        Kind::Row | Kind::Column | Kind::TableRows | Kind::Table | Kind::TableRow => {
            line(view, x, typed.reverse, &f, q, cells)
        }
    };
    if q == Q::Width {
        return LayoutOutput::from_outer_size(size);
    }
    if q == Q::Layout {
        overlays(view, &f, size, cells);
    }
    if let Some((pivot, y)) = view.node.list_origin {
        list_offsets(&f, cells, pivot, y);
    }
    if q == Q::Both {
        return measured(size, cells);
    }
    finish(view, &f, size, cells)
}

fn measured(size: Size<f32>, cells: &[Member]) -> LayoutOutput {
    let mut out = LayoutOutput::from_outer_size(size);
    out.baselines.first = cells
        .iter()
        .filter(|c| c.in_line() && !c.is_spacer())
        .find_map(|c| c.baseline.map(|b| b + c.pos.y));
    out
}

/// Rows are laid out once at the final width. Then an integer prefix
/// on either side of the pivot gives them their final positions.
fn list_column<S: NodeStyle, L: Measure>(
    view: &mut View<'_, S, L>,
    f: &Frame,
    size: Size<f32>,
    cells: &mut [Member],
    pivot: usize,
    y: i64,
    q: Q,
) {
    let width = (size.width - f.pb.width).max(0.0);
    let height = (size.height - f.pb.height).max(0.0);
    let parent = Size {
        width: Some(width),
        height: Some(height),
    };
    let limits = |c: &Member| (Limit::Exact(c.clamp_cross(width)), Limit::Unbounded);
    let mut need_line = q == Q::Both && view.wants_baselines;
    if !need_line {
        batch(view, cells, parent, |c| Some((limits(c), q)));
    }
    let left = f.border.left + f.padding.left;
    for (i, c) in cells.iter_mut().enumerate().filter(|(_, c)| !c.hidden) {
        let mut out = ask(
            view,
            i,
            limits(c),
            parent,
            if need_line && c.in_line() { Q::Line } else { q },
        );
        need_line &= out.baselines.first.is_none();
        c.size = out.size;
        c.keep(&mut out);
        c.pos.x = left;
    }
    list_offsets(f, cells, pivot, y);
}

fn list_offsets(f: &Frame, cells: &mut [Member], pivot: usize, y: i64) {
    use crate::list::extent_tree::{UNITS, units};

    let top = f.border.top + f.padding.top;
    for c in cells.iter_mut().filter(|c| matches!(c.item.slot, Slot::Overlay(_))) {
        c.pos.y = top - c.size.height;
    }
    let (above, below) = cells.split_at_mut(pivot.min(cells.len()));
    let mut at = y;
    for c in above.iter_mut().rev().filter(|c| c.in_line()) {
        at = at.saturating_sub(i64::from(units(c.size.height)));
        c.pos.y = top + f64_to_f32(crate::convert::i64_to_f64(at) / f64::from(UNITS));
    }
    let mut at = y;
    for c in below.iter_mut().filter(|c| c.in_line()) {
        c.pos.y = top + f64_to_f32(crate::convert::i64_to_f64(at) / f64::from(UNITS));
        at = at.saturating_add(i64::from(units(c.size.height)));
    }
}

/// Read each child's style into its cell.
fn gather<S: NodeStyle, L: Measure>(children: &[Node<S, L>], x: bool, f: &Frame, cells: &mut Vec<Member>) {
    cells.clear();
    let inner_w = f.w.less(f.pb.width).known();
    let calc = S::calc;
    for c in children {
        let s = c.style.view();
        let padding = s.padding().resolve_or_zero(inner_w, calc);
        let border = s.border().resolve_or_zero(inner_w, calc);
        let pb = (padding + border).sum_axes();
        // Its own min and max (its style's) bound its slot as the slot's
        // own do: the line plans the size the child resolves itself to.
        let adjust = if s.box_sizing() == BoxSizing::ContentBox {
            pb
        } else {
            Size::ZERO
        };
        let inner = Size {
            width: inner_w,
            height: f.h.less(f.pb.height).known(),
        };
        let own_min = s.min_size().maybe_resolve(inner, calc).maybe_add(adjust);
        let own_max = s.max_size().maybe_resolve(inner, calc).maybe_add(adjust);
        let (min_main, min_cross) = wh(x, own_min.width, own_min.height);
        let (max_main, max_cross) = wh(x, own_max.width, own_max.height);
        let item = c.item;
        let align = item.align.unwrap_or(f.align);
        let size = s.size();
        let cross_set = if x { size.height } else { size.width };
        let (pb_main, pb_cross) = axes(x, pb);
        let free_cross = c.children.is_empty()
            && super::ratio::of(&s).is_none()
            && if x {
                c.leaf.as_ref().is_none_or(|l| {
                    let r = l.reads();
                    !r.available_height && !r.width_reads_height && !r.baseline_reads_height
                })
            } else {
                c.leaf.is_none()
            };
        cells.push(Member {
            item,
            hidden: s.box_generation_mode() == BoxGenerationMode::None,
            margin: s.margin().resolve_or_zero(inner_w, calc),
            padding,
            border,
            overflow: s.overflow(),
            contain: s.contain(),
            scrollbar: s.scrollbar_width(),
            stretch: align == Align::Stretch && cross_set == Dimension::auto(),
            align,
            free_cross,
            pb_main,
            main_bounds: (min_main, max_main),
            cross_bounds: (pb_cross.max(min_cross.unwrap_or(0.0)), max_cross),
            ..Member::default()
        });
        if let Some(c) = cells.last_mut() {
            c.floor = c.clamp_main(0.0);
        }
    }
}

/// Both inner contributions use the same slot clamps, stretch and gaps as the line.
pub(super) fn intrinsic<S: NodeStyle, L: Measure>(
    cx: &mut super::intrinsic::IntrinsicCx<'_, S, L>,
    kind: Kind,
    style: &impl FlexboxContainerStyle,
    mut input: LayoutInput,
    cells: &mut Vec<Member>,
) -> super::intrinsic::Widths {
    use super::intrinsic::Widths;
    let row = kind == Kind::Row;
    input.sizing_mode = SizingMode::ContentSize;
    let mut f = frame(style, &super::In::projecting(input, &std::cell::Cell::default()), S::calc);
    f.h = input.known_dimensions.height.map_or(Limit::Unbounded, Limit::Exact);
    f.pb.height = 0.;
    gather(cx.children(), row, &f, cells);
    let items = cells.iter().filter(|c| c.in_line() && !c.is_spacer()).count();
    let mut result = Widths::fixed(if row {
        f.gap.width * usize_to_f32(items.saturating_sub(1))
    } else {
        0.
    });
    for (i, c) in cells.iter().enumerate().filter(|(_, c)| c.in_line()) {
        let margin = c.margin.left + c.margin.right;
        if row {
            let widths = match c.item.slot {
                Slot::Fixed(px) => Widths::fixed(c.clamp_main(px.get())),
                Slot::Spacer => Widths::default(),
                slot => {
                    let max = c.clamp_main(cx.child(i, child_cross(true, c, f.h).0.known()).max);
                    let min = if matches!(slot, Slot::Fit(_) | Slot::Fill(_)) {
                        c.floor
                    } else {
                        max
                    };
                    Widths { min, max }
                }
            };
            result.min += widths.min + margin;
            result.max += widths.max + margin;
        } else if !c.is_spacer() && c.item.slot != Slot::Matching {
            let height = match c.item.slot {
                Slot::Fixed(px) if kind.is_column() => Some(c.clamp_main(px.get())),
                _ => None,
            };
            let widths = cx.child(i, height);
            result.min = result.min.max(widths.min + margin);
            result.max = result.max.max(widths.max + margin);
        }
    }
    result
}

/// The limit a child is given across a line, and whether it is stretched
/// across a line whose cross size is not known yet (its content's).
fn child_cross(x: bool, c: &Member, cross: Limit) -> (Limit, bool) {
    let m = cross_margin(x, c);
    match cross {
        Limit::Exact(v) if c.stretch => (Limit::Exact((v - m).max(0.0)), false),
        // Not stretched: fit-content in a column, its content in a row.
        Limit::Exact(v) | Limit::AtMost(v) => (
            if x {
                Limit::Unbounded
            } else {
                Limit::AtMost((v - m).max(0.0))
            },
            false,
        ),
        Limit::Unbounded | Limit::MinContent => (Limit::Unbounded, c.stretch),
    }
}

#[expect(
    clippy::too_many_lines,
    reason = "one pass over a line, step by step as ADR-0027 states it"
)]
fn line<S: NodeStyle, L: Measure>(
    view: &mut View<'_, S, L>,
    x: bool,
    reverse: bool,
    f: &Frame,
    q: Q,
    cells: &mut [Member],
) -> Size<f32> {
    let (pbm, pbc) = wh(x, f.pb.width, f.pb.height);
    let (om, oc) = wh(x, f.w, f.h);
    let (min_m, min_c) = wh(x, f.min.width, f.min.height);
    let (max_m, max_c) = wh(x, f.max.width, f.max.height);
    let mut main = om.less(pbm);
    let mut cross = oc.less(pbc);
    let gap = if x { f.gap.width } else { f.gap.height };
    let items = cells.iter().filter(|c| c.in_line() && !c.is_spacer()).count();
    let gaps = gap * usize_to_f32(items.saturating_sub(1));
    let done = |main: f32, cross: f32| {
        let (w, h) = wh(x, main, cross);
        Size { width: w, height: h }
    };

    // A column's width before anything else: its widest child's when it is
    // not known (a hugging column of stretched rows, ADR-0027).
    if !x {
        if !matches!(cross, Limit::Exact(_)) {
            let probe = if cross == Limit::MinContent {
                Limit::MinContent
            } else {
                Limit::Unbounded
            };
            let parent = Size {
                width: None,
                height: main.known(),
            };
            let plan = |c: &Member| {
                let m = match c.item.slot {
                    Slot::Fixed(px) => Limit::Exact(c.clamp_main(px.get())),
                    _ => Limit::Unbounded,
                };
                (!c.is_spacer()).then_some(((probe, m), Q::Width))
            };
            batch(view, cells, parent, plan);
            let mut widest = 0.0_f32;
            for (i, c) in cells.iter().enumerate() {
                if !c.in_line() {
                    continue;
                }
                let Some((limits, aq)) = plan(c) else { continue };
                let w = ask(view, i, limits, parent, aq).size.width;
                widest = widest.max(w + cross_margin(x, c));
            }
            let inner = match cross {
                Limit::AtMost(v) => widest.min(v),
                _ => widest,
            };
            let inner = (inner + pbc).maybe_clamp(min_c, max_c).max(pbc) - pbc;
            cross = Limit::Exact(inner);
        }
        if q == Q::Width {
            let inner = cross.known().unwrap_or(0.0);
            return Size {
                width: outer(oc, inner, pbc, min_c, max_c),
                height: 0.0,
            };
        }
    } else if q == Q::Width
        && let Limit::Exact(v) = om
    {
        // The given outer width, as `outer` gives it to a layout: the inner
        // width plus the padding again need not be it in f32.
        return Size { width: v, height: 0.0 };
    }

    // A row's min-content ("The bridge"): a fixed or hugging child its size,
    // a fit or fill its floor.
    if x && main == Limit::MinContent {
        let plan = |c: &Member| match c.item.slot {
            Slot::Fixed(_) | Slot::Spacer | Slot::Fit(_) | Slot::Fill(_) => None,
            _ => Some(((Limit::Unbounded, child_cross(x, c, cross).0), Q::Width)),
        };
        batch(view, cells, Size::NONE, plan);
        let mut sum = gaps;
        for i in 0..cells.len() {
            let Some(c) = cells.get(i) else { continue };
            if !c.in_line() {
                continue;
            }
            let own = match c.item.slot {
                Slot::Fixed(px) => c.clamp_main(px.get()),
                Slot::Spacer => 0.0,
                Slot::Fit(_) | Slot::Fill(_) => c.floor,
                _ => match plan(c) {
                    Some((limits, aq)) => c.clamp_main(ask(view, i, limits, Size::NONE, aq).size.width),
                    None => 0.0,
                },
            };
            sum += own + main_margin(x, c);
        }
        if q == Q::Width {
            return Size {
                width: outer(om, sum, pbm, min_m, max_m),
                height: 0.0,
            };
        }
        main = Limit::Exact(super::domain::admit(sum, super::domain::Site::Sum));
    }

    // Each slot's main size, where its kind or its content decides it.
    let measure_q = if x { Q::Width } else { Q::Both };
    let parent = {
        let (w, h) = wh(x, main.known(), cross.known());
        Size { width: w, height: h }
    };
    // Whether its main size is its content's measured (a fit, a bounded
    // slot, a fill in a row that may not fit), not its layout's.
    let needs = |c: &Member| match c.item.slot {
        Slot::Fit(_) => true,
        Slot::Fill(_) => matches!(main, Limit::AtMost(_)) || c.bounded(),
        _ => c.bounded(),
    };
    // What each slot whose content decides its size is asked first.
    let first = |c: &Member| match c.item.slot {
        Slot::Fixed(_) | Slot::Spacer => None,
        Slot::Fill(_) if matches!(main, Limit::Exact(_)) => None,
        _ => {
            let (cl, open) = child_cross(x, c, cross);
            let aq = if needs(c) {
                measure_q
            } else if q == Q::Layout && (!open || c.free_cross) {
                Q::Layout
            } else if q == Q::Width {
                Q::Width
            } else {
                Q::Both
            };
            Some((wh(x, Limit::Unbounded, cl), aq))
        }
    };
    batch(view, cells, parent, first);
    for i in 0..cells.len() {
        let Some(c) = cells.get_mut(i) else { continue };
        if !c.in_line() {
            continue;
        }
        match c.item.slot {
            Slot::Fixed(px) => {
                c.main = c.clamp_main(px.get());
                c.decided = true;
            }
            Slot::Spacer => {
                c.main = 0.0;
                c.decided = true;
            }
            Slot::Fill(_) if matches!(main, Limit::Exact(_)) => {}
            _ => {
                let needs = needs(c);
                let Some((limits, aq)) = first(c) else { continue };
                if needs {
                    let answer = ask(view, i, limits, parent, aq);
                    c.baseline = answer.baselines.first;
                    let s = answer.size;
                    c.content = c.clamp_main(axes(x, s).0);
                    c.main = c.content;
                    // A column's child measured both ways has its width:
                    // the one it has at any height it gets, unless its
                    // width reads its height (else a third measure, at
                    // the height shared out, at every depth). A width it
                    // was given (stretched across an `Exact` column) is
                    // its width at any height, whatever it reads.
                    let given = matches!(limits.0, Limit::Exact(_));
                    if !x
                        && (given
                            || !view.node.children.get(i).is_some_and(|n| {
                                n.intrinsic_depends_on_block() || super::ratio::of(&n.style.view()).is_some()
                            }))
                    {
                        c.cross = s.width;
                        c.measured_cross = true;
                    }
                } else if aq == Q::Layout {
                    let mut out = ask(view, i, limits, parent, aq);
                    (c.main, c.cross) = axes(x, out.size);
                    c.content = c.main;
                    c.keep(&mut out);
                } else {
                    let answer = ask(view, i, limits, parent, aq);
                    c.baseline = answer.baselines.first;
                    let s = answer.size;
                    (c.main, c.cross) = axes(x, s);
                    c.content = c.main;
                    c.measured_cross = aq == Q::Both;
                }
                c.hugged = !needs;
                c.decided = true;
            }
        }
    }

    // Shared out along the main axis.
    let inner_main = match main {
        Limit::Exact(v) => {
            let used = line_sum(x, cells, gaps);
            if used > v {
                shrink(cells, used - v, |c| matches!(c.item.slot, Slot::Fit(_)));
            }
            let left = (v - line_sum(x, cells, gaps)).max(0.0);
            grow(cells, left);
            let spare = v - line_sum(x, cells, gaps);
            let spacers = cells.iter().filter(|c| c.in_line() && c.is_spacer()).count();
            if spare > 0.0 && spacers > 0 {
                let each = spare / usize_to_f32(spacers);
                for c in cells.iter_mut().filter(|c| c.in_line() && c.is_spacer()) {
                    c.main = each;
                }
            }
            v
        }
        Limit::AtMost(v) => {
            let total = line_sum(x, cells, gaps);
            if total <= v {
                total
            } else {
                shrink(cells, total - v, |c| {
                    matches!(c.item.slot, Slot::Fit(_) | Slot::Fill(_))
                });
                v
            }
        }
        _ => line_sum(x, cells, gaps),
    };
    let outer_main = outer(om, inner_main, pbm, min_m, max_m);
    if x && q == Q::Width {
        return Size {
            width: outer_main,
            height: 0.0,
        };
    }
    let inner_main = outer_main - pbm;

    // Across: each child's size at its main size.
    let parent = {
        let (w, h) = wh(x, Some(inner_main), cross.known());
        Size { width: w, height: h }
    };
    // With both axes assigned there is no cross size left to discover.
    // The first contributing child's baseline is requested below.
    if q == Q::Both && matches!(cross, Limit::Exact(_)) {
        for c in cells
            .iter_mut()
            .filter(|c| c.in_line() && !c.is_spacer() && !c.measured_cross)
        {
            if let (Limit::Exact(_), (Limit::Exact(v), _)) = (c.main_limit(), child_cross(x, c, cross)) {
                c.cross = c.clamp_cross(v);
                c.measured_cross = true;
            }
        }
    }
    let across = |c: &Member| {
        let ml = c.main_limit();
        if c.is_spacer() {
            return (q == Q::Layout).then_some((wh(x, ml, Limit::Exact(0.0)), Q::Layout));
        }
        if c.laid || c.measured_cross {
            return None;
        }
        let (cl, open) = child_cross(x, c, cross);
        let aq = if q == Q::Both || (open && !c.free_cross) {
            Q::Both
        } else {
            Q::Layout
        };
        Some((wh(x, ml, cl), aq))
    };
    batch(view, cells, parent, across);
    for i in 0..cells.len() {
        let Some(c) = cells.get_mut(i) else { continue };
        if !c.in_line() {
            continue;
        }
        let asked = across(c);
        if c.is_spacer() {
            if let Some((limits, aq)) = asked {
                let mut out = ask(view, i, limits, parent, aq);
                c.keep(&mut out);
            }
            c.cross = 0.0;
            continue;
        }
        match asked {
            Some((limits, Q::Both)) => {
                let out = ask(view, i, limits, parent, Q::Both);
                c.cross = axes(x, out.size).1;
                c.baseline = out.baselines.first;
                c.measured_cross = true;
            }
            Some((limits, aq)) => {
                let mut out = ask(view, i, limits, parent, aq);
                (c.main, c.cross) = axes(x, out.size);
                c.keep(&mut out);
            }
            None => {}
        }
    }
    let line = cells
        .iter()
        .filter(|c| c.in_line() && !c.is_spacer())
        .fold(0.0_f32, |m, c| m.max(c.cross + cross_margin(x, c)));
    let inner_cross = match cross {
        Limit::Exact(v) => v,
        Limit::AtMost(v) => line.min(v),
        _ => line,
    };
    let outer_cross = outer(oc, inner_cross, pbc, min_c, max_c);
    let inner_cross = outer_cross - pbc;

    // Stretched across a line its content sized: laid out at the line.
    let open_line = !matches!(cross, Limit::Exact(_));
    let target = |c: &Member| c.clamp_cross(inner_cross - cross_margin(x, c));
    // Its final layout, where it has none yet that holds: a stretched
    // child at the line's size, any other at its own limits.
    let last = |c: &Member| {
        if c.is_spacer() || q != Q::Layout {
            None
        } else if open_line && c.stretch {
            (!(c.laid && c.free_cross)).then_some((wh(x, c.main_limit(), Limit::Exact(target(c))), Q::Layout))
        } else if c.laid {
            None
        } else {
            Some((wh(x, c.main_limit(), child_cross(x, c, cross).0), Q::Layout))
        }
    };
    batch(view, cells, parent, last);
    let mut need_line = q == Q::Both && view.wants_baselines;
    for i in 0..cells.len() {
        let Some(c) = cells.get_mut(i) else { continue };
        if !c.in_line() || c.is_spacer() {
            continue;
        }
        if need_line {
            let cl = if open_line && c.stretch {
                Limit::Exact(target(c))
            } else {
                child_cross(x, c, cross).0
            };
            let out = ask(view, i, wh(x, c.main_limit(), cl), parent, Q::Line);
            c.baseline = out.baselines.first;
            need_line = c.baseline.is_none();
        }
        if open_line && c.stretch && c.laid && c.free_cross {
            c.cross = target(c);
        } else if let Some((limits, aq)) = last(c) {
            let mut out = ask(view, i, limits, parent, aq);
            (c.main, c.cross) = axes(x, out.size);
            c.keep(&mut out);
        }
    }

    // Placed: along from the start (or the end), across by alignment.
    let spare = (inner_main - line_sum(x, cells, gaps)).max(0.0);
    let (lead, between) = justify(f.justify, spare, items);
    let flip = reverse ^ (x && f.rtl);
    let (start_pb, end_pb) = if x {
        (f.padding.left + f.border.left, f.padding.right + f.border.right)
    } else {
        (f.padding.top + f.border.top, f.padding.bottom + f.border.bottom)
    };
    let cross_start = if x {
        f.padding.top + f.border.top
    } else {
        f.padding.left + f.border.left
    };
    let mut o = lead;
    let mut first = true;
    for c in cells.iter_mut().filter(|c| c.in_line()) {
        if !c.is_spacer() {
            if !first {
                o += gap + between;
            }
            first = false;
        }
        let (ms, me, cs, ce) = if x {
            (c.margin.left, c.margin.right, c.margin.top, c.margin.bottom)
        } else {
            (c.margin.top, c.margin.bottom, c.margin.left, c.margin.right)
        };
        let (ms, me) = if flip { (me, ms) } else { (ms, me) };
        let at = o + ms;
        o = at + c.main + me;
        let along = if flip {
            outer_main - end_pb - at - c.main
        } else {
            start_pb + at
        };
        let mut align = c.align;
        if !x && f.rtl {
            align = match align {
                Align::Start | Align::Stretch => Align::End,
                Align::End => Align::Start,
                Align::Center => Align::Center,
            };
        }
        let free = inner_cross - c.cross - cs - ce;
        let across = cross_start
            + cs
            + match align {
                Align::Start | Align::Stretch => 0.0,
                Align::Center => free / 2.0,
                Align::End => free,
            };
        let (px, py) = wh(x, along, across);
        c.pos = Point { x: px, y: py };
        let (w, h) = wh(x, c.main, c.cross);
        c.size = Size { width: w, height: h };
    }
    done(outer_main, outer_cross)
}

/// Where the first item starts and what goes between two, for spare space
/// left on a line (`justify-content` of the container).
fn justify(keyword: AlignContentKeyword, spare: f32, items: usize) -> (f32, f32) {
    if spare <= 0.0 || items == 0 {
        return (0.0, 0.0);
    }
    let n = usize_to_f32(items);
    match keyword {
        AlignContentKeyword::End | AlignContentKeyword::FlexEnd => (spare, 0.0),
        AlignContentKeyword::Center => (spare / 2.0, 0.0),
        AlignContentKeyword::SpaceBetween if items > 1 => (0.0, spare / (n - 1.0)),
        AlignContentKeyword::SpaceAround => (spare / n / 2.0, spare / n),
        AlignContentKeyword::SpaceEvenly => (spare / (n + 1.0), spare / (n + 1.0)),
        _ => (0.0, 0.0),
    }
}

/// How fits shrink (ADR-0027): each target is its content less the deficit
/// by weight × content; a slot whose target is below its floor freezes
/// there, and the rest give up what it could not.
fn shrink(cells: &mut [Member], mut deficit: f32, pick: impl Fn(&Member) -> bool) {
    for c in cells.iter_mut() {
        c.frozen = !(c.in_line() && c.decided && pick(c));
    }
    // Each pass commits every slot left, or freezes at least one: at most
    // one pass per slot, and a pass that would freeze none commits (CSS's
    // resolve-flexible-lengths). Shares in f64, weights finite ([`weight`]):
    // no product overflows and no target is NaN.
    for _ in 0..=cells.len() {
        if deficit <= 0.0 {
            return;
        }
        let total = cells
            .iter()
            .filter(|c| !c.frozen)
            .fold(0.0_f64, |t, c| t + f64::from(c.item.weight()) * f64::from(c.content));
        if total <= 0.0 {
            // Every weight left is zero: the line overflows.
            return;
        }
        let d = f64::from(deficit);
        let target = |c: &Member| {
            let by = d * f64::from(c.item.weight()) * f64::from(c.content) / total;
            f64_to_f32(f64::from(c.content) - by)
        };
        let freezes = cells.iter().filter(|c| !c.frozen && target(c) < c.floor).count();
        if freezes == 0 {
            for c in cells.iter_mut().filter(|c| !c.frozen) {
                c.main = target(c);
            }
            return;
        }
        let mut gave = 0.0_f32;
        for c in cells.iter_mut().filter(|c| !c.frozen) {
            if target(c) < c.floor {
                c.main = c.floor;
                c.frozen = true;
                gave += c.content - c.floor;
            }
        }
        deficit -= gave;
    }
    debug_assert!(false, "the shrink loop froze no slot in a pass");
}

/// `v` as an `f32` (a share of an `f32` length is one).
#[expect(
    clippy::as_conversions,
    clippy::cast_possible_truncation,
    reason = "a share of an f32 length fits one"
)]
fn f64_to_f32(v: f64) -> f32 {
    v as f32
}

/// How fills grow (ADR-0027): `left` shared by weight; a share below a
/// fill's floor or above its max is frozen there, and the others share
/// what that leaves.
fn grow(cells: &mut [Member], mut left: f32) {
    for c in cells.iter_mut() {
        c.frozen = !(c.in_line() && !c.decided && matches!(c.item.slot, Slot::Fill(_)));
    }
    // As in `shrink`: each pass commits the rest or freezes at least one.
    for _ in 0..=cells.len() {
        if cells.iter().all(|c| c.frozen) {
            return;
        }
        let total = cells
            .iter()
            .filter(|c| !c.frozen)
            .fold(0.0_f64, |t, c| t + f64::from(c.item.weight()));
        let share = |c: &Member| {
            if total > 0.0 {
                f64_to_f32(f64::from(left) * f64::from(c.item.weight()) / total)
            } else {
                0.0
            }
        };
        let size = |c: &Member| c.clamp_main(share(c));
        let (mut excess, mut raised, mut cut) = (0.0_f32, false, false);
        for c in cells.iter().filter(|c| !c.frozen) {
            let (s, d) = (share(c), size(c));
            excess += d - s;
            raised |= d > s;
            cut |= d < s;
        }
        if !raised && !cut {
            for c in cells.iter_mut().filter(|c| !c.frozen) {
                c.main = size(c);
                c.decided = true;
                c.frozen = true;
            }
            return;
        }
        let freeze = |s: f32, d: f32| {
            if excess > 0.0 {
                d > s
            } else if excess < 0.0 {
                d < s
            } else {
                d != s
            }
        };
        let freezes = cells.iter().filter(|c| !c.frozen && freeze(share(c), size(c))).count();
        let mut took = 0.0_f32;
        for c in cells.iter_mut().filter(|c| !c.frozen) {
            let (s, d) = (share(c), size(c));
            // A pass that would freeze none commits all (it cannot loop).
            if freezes == 0 || freeze(s, d) {
                c.main = d;
                c.decided = true;
                c.frozen = true;
                took += d;
            }
        }
        left = (left - took).max(0.0);
    }
    debug_assert!(false, "the grow loop froze no slot in a pass");
}

/// A stack: its sizing children over one another, its matching ones at
/// its size.
fn stack<S: NodeStyle, L: Measure>(view: &mut View<'_, S, L>, f: &Frame, q: Q, cells: &mut [Member]) -> Size<f32> {
    let w = f.w.less(f.pb.width);
    let h = f.h.less(f.pb.height);
    let cw = match w {
        Limit::Exact(v) | Limit::AtMost(v) => Limit::AtMost(v),
        other => other,
    };
    let parent = Size {
        width: w.known(),
        height: h.known(),
    };
    let sizing = |c: &Member| c.in_line() && c.item.slot != Slot::Matching;
    if q == Q::Width
        && let Limit::Exact(v) = f.w
    {
        // The given outer width, as `outer` gives it to a layout: the inner
        // width plus the padding again need not be it in f32.
        return Size { width: v, height: 0.0 };
    }
    let first = |c: &Member| sizing(c).then_some(((cw.less(c.margin.left + c.margin.right), Limit::Unbounded), q));
    batch(view, cells, parent, first);
    let (mut widest, mut tallest) = (0.0_f32, 0.0_f32);
    for i in 0..cells.len() {
        let Some(c) = cells.get_mut(i) else { continue };
        let Some((limits, aq)) = first(c) else { continue };
        let mx = c.margin.left + c.margin.right;
        let my = c.margin.top + c.margin.bottom;
        let mut out = ask(view, i, limits, parent, aq);
        c.size = out.size;
        c.baseline = out.baselines.first;
        if q == Q::Layout {
            c.keep(&mut out);
        }
        widest = widest.max(c.size.width + mx);
        tallest = tallest.max(c.size.height + my);
    }
    let inner_w = match w {
        Limit::Exact(v) => v,
        Limit::AtMost(v) => widest.min(v),
        _ => widest,
    };
    let width = outer(f.w, inner_w, f.pb.width, f.min.width, f.max.width);
    if q == Q::Width {
        return Size { width, height: 0.0 };
    }
    let inner_h = h.known().unwrap_or(tallest);
    let height = outer(f.h, inner_h, f.pb.height, f.min.height, f.max.height);
    let (inner_w, inner_h) = (width - f.pb.width, height - f.pb.height);
    let start = Point {
        x: f.padding.left + f.border.left,
        y: f.padding.top + f.border.top,
    };
    let inner = Size {
        width: Some(inner_w),
        height: Some(inner_h),
    };
    let matching = |c: &Member| {
        let (mx, my) = (c.margin.left + c.margin.right, c.margin.top + c.margin.bottom);
        (c.item.slot == Slot::Matching).then_some((
            (
                Limit::Exact((inner_w - mx).max(0.0)),
                Limit::Exact((inner_h - my).max(0.0)),
            ),
            q,
        ))
    };
    let mut need_line = q == Q::Both && view.wants_baselines;
    if !need_line {
        batch(view, cells, inner, matching);
    }
    for i in 0..cells.len() {
        let Some(c) = cells.get_mut(i) else { continue };
        if !c.in_line() {
            continue;
        }
        let (mx, my) = (c.margin.left + c.margin.right, c.margin.top + c.margin.bottom);
        if let Some((limits, aq)) = matching(c) {
            let mut out = ask(view, i, limits, inner, if need_line { Q::Line } else { aq });
            need_line &= out.baselines.first.is_none();
            c.size = out.size;
            c.keep(&mut out);
            c.pos = Point {
                x: start.x + c.margin.left,
                y: start.y + c.margin.top,
            };
            continue;
        }
        if need_line && let Some((limits, _)) = first(c) {
            c.baseline = ask(view, i, limits, parent, Q::Line).baselines.first;
            need_line = c.baseline.is_none();
        }
        let place = match c.item.slot {
            Slot::Child(p) => p,
            _ => Place {
                x: Align::Start,
                y: Align::Start,
            },
        };
        let mut px = place.x;
        if f.rtl {
            px = match px {
                Align::Start | Align::Stretch => Align::End,
                Align::End => Align::Start,
                Align::Center => Align::Center,
            };
        }
        let at = |a: Align, free: f32| match a {
            Align::Start | Align::Stretch => 0.0,
            Align::Center => free / 2.0,
            Align::End => free,
        };
        c.pos = Point {
            x: start.x + c.margin.left + at(px, inner_w - c.size.width - mx),
            y: start.y + c.margin.top + at(place.y, inner_h - c.size.height - my),
        };
    }
    Size { width, height }
}

/// The overlays, laid out once against the container's final padding box.
fn overlays<S: NodeStyle, L: Measure>(view: &mut View<'_, S, L>, f: &Frame, size: Size<f32>, cells: &mut [Member]) {
    let pbox = Size {
        width: (size.width - f.border.left - f.border.right).max(0.0),
        height: (size.height - f.border.top - f.border.bottom).max(0.0),
    };
    let parent = Size {
        width: Some(pbox.width),
        height: Some(pbox.height),
    };
    // An overlay's margin box is what its anchor places (as an absolutely
    // positioned box's is): its margins `m` come off the room it is given.
    let limit = |e: Edge, len: f32, m: f32, wraps: bool| match e {
        Edge::Span(a, b) => Limit::Exact((len - a.of(len) - b.of(len) - m).max(0.0)),
        Edge::Start(o) | Edge::End(o) if wraps => Limit::AtMost((len - o.of(len) - m).max(0.0)),
        Edge::Center(_) if wraps => Limit::AtMost((len - m).max(0.0)),
        _ => Limit::Unbounded,
    };
    let at = |e: Edge, len: f32, size: f32| match e {
        Edge::Start(o) | Edge::Span(o, _) => o.of(len),
        Edge::End(o) => len - o.of(len) - size,
        Edge::Center(o) => (len - size) / 2.0 + o.of(len),
    };
    for i in 0..cells.len() {
        let Some(c) = cells.get_mut(i) else { continue };
        let Slot::Overlay(anchor) = c.item.slot else { continue };
        if c.hidden {
            continue;
        }
        let (mx, my) = (c.margin.left + c.margin.right, c.margin.top + c.margin.bottom);
        let limits = (
            limit(anchor.x, pbox.width, mx, true),
            limit(anchor.y, pbox.height, my, false),
        );
        let mut out = ask(view, i, limits, parent, Q::Layout);
        c.size = out.size;
        c.keep(&mut out);
        c.pos = Point {
            x: f.border.left + at(anchor.x, pbox.width, c.size.width + mx) + c.margin.left,
            y: f.border.top + at(anchor.y, pbox.height, c.size.height + my) + c.margin.top,
        };
    }
}

fn write_child_box<S: NodeStyle, L: Measure>(child: &mut Node<S, L>, layout: Layout) {
    // `order` describes the solver's sibling order. The frame publishes
    // that order through its links, independently of geometry writes.
    child.moved |= child.layout.set_geometry(&layout);
}

/// Write each child's box, lay the hidden ones out as hidden, and return
/// the container's output: its overflow, first baseline and the
/// out-of-flow boxes its children passed up.
fn finish<S: NodeStyle, L: Measure>(
    view: &mut View<'_, S, L>,
    f: &Frame,
    size: Size<f32>,
    cells: &mut [Member],
) -> LayoutOutput {
    let clip = super::overflow::ScrollClip::flex(
        f.scroll,
        view.node.scroll_reversed,
        Size {
            width: size.width - f.border.horizontal_axis_sum(),
            height: size.height - f.border.vertical_axis_sum(),
        },
    );
    let mut overflow = Rect::ZERO;
    let mut candidates = OofCandidates::new();
    let mut first = None;
    for (i, c) in cells.iter_mut().enumerate() {
        let order = u32::try_from(i).unwrap_or(u32::MAX);
        if c.hidden {
            if let Some(child) = view.node.children.get_mut(i) {
                let layout = Layout::with_order(order);
                write_child_box(child, layout);
            }
            let hidden = LayoutInput {
                run_mode: RunMode::PerformHiddenLayout,
                ..LayoutInput::HIDDEN
            };
            view.child_output(NodeId::new(u64::from(order)), hidden, None);
            continue;
        }
        if !c.laid {
            continue;
        }
        let mut layout = Layout {
            order,
            location: c.pos,
            size: c.size,
            scrollable_overflow_rect: c.out_overflow,
            scrollbar_size: Size {
                width: if c.overflow.y == Overflow::Scroll {
                    c.scrollbar
                } else {
                    0.0
                },
                height: if c.overflow.x == Overflow::Scroll {
                    c.scrollbar
                } else {
                    0.0
                },
            },
            border: c.border,
            padding: c.padding,
            margin: c.margin,
        };
        if let Some(child) = view.node.children.get_mut(i) {
            if c.free_cross && c.stretch {
                c.out_overflow = child.leaf_overflow_at(&layout);
                layout.scrollable_overflow_rect = c.out_overflow;
            }
            write_child_box(child, layout);
        }
        if first.is_none() && c.in_line() && !c.is_spacer() {
            first = c.baseline.map(|b| b + c.pos.y);
            if first.is_some() {
                // Read: this child's baseline, and the none of each before it.
                view.node.baseline_read = super::BaselineRead::before(i.saturating_add(1));
            }
        }
        let origin = Point {
            x: if f.rtl {
                size.width - (c.pos.x + c.size.width) - f.border.right
            } else {
                c.pos.x - f.border.left
            },
            y: c.pos.y - f.border.top,
        };
        overflow = overflow.union(view.node.record_overflow(
            i,
            super::overflow::Frame {
                origin,
                size: c.size,
                overflow: c.overflow,
                contain: c.contain,
                scroll: clip,
                child: view.node.child_space(i, f.rtl, c.border),
            },
            c.out_overflow,
            c.in_line(),
        ));
        if f.scroll && c.in_line() {
            let bounds = super::overflow::inflow_bounds(
                origin,
                c.size,
                c.margin,
                None,
                f.padding,
                f.rtl,
                view.node.scroll_reversed,
            );
            overflow = overflow.union(view.node.overflow_union.record_inflow(bounds));
        }
        if !c.oof.is_empty() {
            c.oof.translate(c.pos);
            candidates.append(&mut c.oof);
        }
    }
    let mut output = LayoutOutput::from_sizes_and_baselines(size, overflow, Baselines::from_first(first));
    output.oof_candidates = candidates;
    output.oof_positioning_area = Some(OofPositioningArea {
        size: Size {
            width: (size.width - f.border.left - f.border.right).max(0.0),
            height: (size.height - f.border.top - f.border.bottom).max(0.0),
        },
        offset: Point {
            x: f.border.left,
            y: f.border.top,
        },
    });
    output
}

#[cfg(test)]
mod tests;
