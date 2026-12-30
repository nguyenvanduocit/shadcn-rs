//! Each node's layout cache, keyed by the inputs the node reads (ADR-0014).
//!
//! Each entry keeps the mask recorded during its run. Known sizes and
//! available space remain independent even at an imposed size.
//! A pass keeps every distinct projected size. At invalidation the
//! second-chance hand trims its overflow back to [`MEASURE_SLOTS`].
//!
//! Entries keep the whole input they answered, so a node whose content
//! changed can be laid out again for each of them and its new answers
//! compared with the old ([`NodeCache::take_check`]): when they agree, the
//! parent's results, built from them, stand.

// The only caller until PROTO-CORE (#1138) is the protocol harness.
// Both debug and release run the same admission code.
#[cfg(any(test, feature = "testing"))]
pub mod user;

use super::Measured;
use taffy::{
    AvailableSpace, CollapsibleMarginSet, LayoutInput, LayoutOutput, RequestedAxis, RunMode, Size, SizingMode,
};

/// How many size probes a node keeps. Taffy keeps 9; a flex item inside a
/// grid inside a flex row is probed at more widths than that in one pass.
pub const MEASURE_SLOTS: usize = 16;

/// What one axis of a key holds: a known dimension, else which available
/// space. Kept beside the size's bits, not folded into them, so no two
/// inputs share a key whatever their bits (a known `1.5` and an available
/// `-1.0` once did, folded into one `u32`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Kind {
    Known,
    Definite,
    MinContent,
    MaxContent,
}

/// One axis of a key: its kind, and the size's exact bits (0 for min- and
/// max-content). Bits, not values: `-0.0` and `0.0`, or two NaNs of other
/// payloads, are different keys, so such a pair only misses (a node laid
/// out again), never answers for the other.
pub(super) fn axis_key(known: Option<f32>, available: AvailableSpace) -> (Kind, u32) {
    match (known, available) {
        (Some(v), _) => (Kind::Known, v.to_bits()),
        (None, AvailableSpace::Definite(v)) => (Kind::Definite, v.to_bits()),
        (None, AvailableSpace::MinContent) => (Kind::MinContent, 0),
        (None, AvailableSpace::MaxContent) => (Kind::MaxContent, 0),
    }
}

use super::reads::Reads;

/// Compare the recorded projection with full proposals or deliberately
/// omit block dimensions even when consumed. Thread-local for the referee.
#[cfg(any(test, feature = "testing"))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Precision {
    /// As built.
    On,
    /// Use all fields, even unread ones.
    Off,
    /// Ignore known and available height (deliberately broken).
    Broken,
}

#[cfg(any(test, feature = "testing"))]
crate::engine::engine_local! {
    [Fresh] static PRECISION: std::cell::Cell<Precision> = const { std::cell::Cell::new(Precision::On) };
}

/// Set this thread's [`Precision`]; the one it had.
#[cfg(any(test, feature = "testing"))]
pub fn set_precision(precision: Precision) -> Precision {
    PRECISION.replace(precision)
}

/// Six independently varying coordinates, including both the known
/// and available size on each axis. Tags never consume float bits.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Key {
    known: [u32; 2],
    space: [u32; 2],
    parent: [u32; 2],
}

const _: () = assert!(size_of::<Key>() == 24 && size_of::<Reads>() == 1);

/// Low bits match Reads. A second bit for the block keyword is
/// selected with LIMIT. The upper byte always participates.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Identity {
    key: Key,
    tags: u16,
    reads: Reads,
    wants_baselines: bool,
    /// The id of the table grid the node held (D468 A1), 0 for none: what
    /// a table's group or row read besides its question. Never masked.
    grid: u32,
}

impl Identity {
    const PLACEMENT: u16 = 1 << 15;

    #[inline]
    pub(super) fn new(p: &LayoutInput, reads: Reads) -> Self {
        let k = p.known_dimensions;
        let a = p.available_space;
        let parent = p.parent_size;
        let (x, w) = axis_key(None, a.width);
        let (y, h) = axis_key(None, a.height);
        let bit = |v: bool, flag: u8| if v { u16::from(flag) } else { 0 };
        let tags = bit(y == Kind::MinContent, Reads::LIMIT)
            | bit(y == Kind::MaxContent, 128)
            | bit(p.known_dimensions_are_definite.height, Reads::DEFINITE)
            | bit(parent.width.is_some(), Reads::X)
            | bit(parent.height.is_some(), Reads::Y)
            | bit(p.vertical_margins_are_collapsible.start, Reads::START)
            | bit(p.vertical_margins_are_collapsible.end, Reads::END)
            | bit(k.height.is_some(), Reads::HEIGHT)
            | (u16::from(k.width.is_some()) << 8)
            | (u16::from(p.known_dimensions_are_definite.width) << 9)
            | (match x {
                Kind::Known => 0,
                Kind::Definite => 1,
                Kind::MinContent => 2,
                Kind::MaxContent => 3,
            } << 10)
            | (u16::from(p.sizing_mode == SizingMode::InherentSize) << 12)
            | (match p.axis {
                RequestedAxis::Horizontal => 1,
                RequestedAxis::Vertical => 2,
                RequestedAxis::Both => 3,
            } << 13)
            | if p.run_mode == RunMode::PerformLayout {
                Self::PLACEMENT
            } else {
                0
            };
        let bits = |v: Option<f32>| v.unwrap_or(0.).to_bits();
        Self {
            key: Key {
                known: [bits(k.width), bits(k.height)],
                space: [w, h],
                parent: [bits(parent.width), bits(parent.height)],
            },
            tags,
            reads,
            wants_baselines: p.axis == RequestedAxis::Both,
            grid: 0,
        }
    }

    /// Keyed on the grid whose id is `grid` (D468 A1).
    #[inline]
    fn gridded(mut self, grid: u32) -> Self {
        self.grid = if grid_unkeyed() { 0 } else { grid };
        self
    }

    // D445. This mode bit fits beside the read mask in Identity's padding.
    #[inline]
    fn demand(mut self, wanted: bool) -> Self {
        self.wants_baselines = wanted;
        self
    }

    /// The one projection used for entries and their callers. The
    /// producing run alone determines which fields may be omitted.
    #[inline]
    fn masked(mut self, reads: Reads) -> Self {
        let has = |b| reads.has(b);
        self.tags &= 0xff00 | u16::from(reads.0) | if has(Reads::LIMIT) { 128 } else { 0 };
        if !has(Reads::LIMIT) {
            self.key.space[1] = 0;
        }
        if !has(Reads::HEIGHT) {
            self.key.known[1] = 0;
        }
        if !has(Reads::X) {
            self.key.parent[0] = 0;
        }
        if !has(Reads::Y) {
            self.key.parent[1] = 0;
        }
        self.reads = reads;
        self
    }
    /// The same question at any width: its known and available width and
    /// the tags that describe them (known, definite, kind) dropped.
    #[cfg(all(debug_assertions, any(test, feature = "testing")))]
    fn without_width(mut self) -> Self {
        self.key.known[0] = 0;
        self.key.space[0] = 0;
        self.tags &= !0x0f00;
        self
    }
    #[inline]
    pub(super) fn matches(self, request: Self) -> bool {
        self.masked(self.reads) == request.masked(self.reads)
    }
    #[inline]
    fn placement(mut self) -> Self {
        self.tags |= Self::PLACEMENT;
        self.wants_baselines = true;
        self
    }
    fn axis(self) -> u16 {
        (self.tags >> 13) & 3
    }
    #[cfg(all(debug_assertions, any(test, feature = "testing")))]
    fn block_read(self) -> bool {
        self.reads
            .has(Reads::HEIGHT | Reads::LIMIT | Reads::Y | Reads::DEFINITE)
    }
}

/// Opaque identity of the producing run, for the IMA observer.
#[cfg(any(test, feature = "testing"))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TraceKey(Identity);

#[cfg(any(test, feature = "testing"))]
impl TraceKey {
    pub(super) fn observed(input: &LayoutInput, reads: Reads) -> Self {
        Self(Identity::new(input, reads).masked(reads))
    }
    pub(super) fn demand(self, wanted: bool) -> Self {
        Self(self.0.demand(wanted))
    }
    pub(super) fn matches(self, other: Self) -> bool {
        self.0.matches(other.0)
    }
    pub(super) fn difference(self, other: Self) -> &'static str {
        let (a, b) = (self.0, other.0);
        let tags = a.tags ^ b.tags;
        if a.wants_baselines != b.wants_baselines {
            "baseline demand"
        } else if a.axis() != b.axis() {
            "axis"
        } else if tags & (0x1000 | 48) != 0 {
            "mode_or_margins"
        } else if a.key.known[0] != b.key.known[0] || a.key.space[0] != b.key.space[0] || tags & 0xd00 != 0 {
            "inline"
        } else if a.key.known[1] != b.key.known[1] || tags & 64 != 0 {
            "known_block"
        } else if a.key.space[1] != b.key.space[1] || tags & 129 != 0 {
            "available_block"
        } else if tags & 0x202 != 0 {
            "definiteness"
        } else if a.key.parent[0] != b.key.parent[0] || tags & 4 != 0 {
            "percentage_inline"
        } else if a.key.parent[1] != b.key.parent[1] || tags & 8 != 0 {
            "percentage_block"
        } else {
            "same"
        }
    }
}

pub(super) struct Hit {
    pub output: LayoutOutput,
    pub reads: Reads,
    #[cfg(any(test, feature = "testing"))]
    pub source: LayoutInput,
}

/// An answer the node gave, and what it was asked.
#[derive(Clone, Debug)]
pub struct Answer<T = LayoutOutput> {
    /// Constraints under which the cached result was computed.
    pub input: LayoutInput,
    /// D445 demand of the original caller, retained for local verification.
    pub(super) wants_baselines: bool,
    /// Result reusable for the corresponding layout input.
    pub output: T,
    /// It was laid out in its parent's block formatting context.
    pub in_flow: bool,
}

/// What a size question's answer is: its size, and the margins a block
/// hands its parent with it (the sets that collapse at its top and bottom,
/// and whether they collapse through it). Taffy's cache keeps the size
/// alone, so it rebuilds a hit with `from_outer_size` and cannot keep an
/// answer that carries margins (its cache.rs:320-330); such an answer then
/// ran again at each ask, and a batched one at the parent's turn too
/// (issue 95). Kept whole, every size answer is kept, as a final layout's
/// already is. Both baselines are retained when requested. Overflow belongs to placement.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct SizeAnswer {
    baselines: taffy::Baselines,
    /// The border-box size.
    size: Size<f32>,
    /// The margins that collapse at its top.
    top_margin: CollapsibleMarginSet,
    /// The margins that collapse at its bottom.
    bottom_margin: CollapsibleMarginSet,
    /// Whether its margins collapse through it.
    margins_can_collapse_through: bool,
}

impl SizeAnswer {
    /// The size answer `output` gives.
    pub(crate) fn of(output: &LayoutOutput) -> Self {
        Self {
            baselines: output.baselines,
            size: output.size,
            top_margin: output.top_margin,
            bottom_margin: output.bottom_margin,
            margins_can_collapse_through: output.margins_can_collapse_through,
        }
    }

    /// The output a hit hands its parent.
    pub(super) fn output(self) -> LayoutOutput {
        let mut out = LayoutOutput::from_outer_size(self.size);
        out.baselines = self.baselines;
        out.top_margin = self.top_margin;
        out.bottom_margin = self.bottom_margin;
        out.margins_can_collapse_through = self.margins_can_collapse_through;
        out
    }
}

/// A size probe's answer ([`SizeAnswer`]).
type Probe = Answer<SizeAnswer>;

/// What differs between two final layouts of a node for one question,
/// ordered by how much of it a parent may have read ([`moved`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Moved {
    /// Nothing a parent reads.
    Nothing,
    /// Its last baseline only, which no container reads of a child (each
    /// builds its own from a child's first: `Baselines::from_first`).
    Last,
    /// Its first baseline, and nothing but baselines: a parent read it
    /// only if its own came from it ([`super::BaselineRead`]).
    First,
    /// Its size, margins or out-of-flow boxes: what any parent reads.
    Answer,
}

/// What differs between `before` and `after`, a final layout run again for
/// the question `before` answered, its scrollable overflow aside (that
/// reaches the parent through the overflow union, not by a relayout). One
/// judgement for a node's answers checked after a change inside (where any
/// difference counts) and for a relayout boundary laid out alone (issue
/// 1033), whose parent fixed its size but may have read its first baseline
/// (docs/research-2026-12-12-baseline-cache.md). Every field is named, so
/// one Taffy adds is a compile error here, not a field left unjudged.
pub(super) fn moved(before: &LayoutOutput, after: &LayoutOutput) -> Moved {
    let LayoutOutput {
        size,
        scrollable_overflow_rect: _,
        baselines,
        top_margin,
        bottom_margin,
        margins_can_collapse_through,
        oof_candidates,
        oof_positioning_area,
    } = before;
    let taffy::Baselines { first, last } = *baselines;
    if *size != after.size
        || *top_margin != after.top_margin
        || *bottom_margin != after.bottom_margin
        || *margins_can_collapse_through != after.margins_can_collapse_through
        || *oof_candidates != after.oof_candidates
        || *oof_positioning_area != after.oof_positioning_area
    {
        Moved::Answer
    } else if first != after.baselines.first {
        Moved::First
    } else if last != after.baselines.last {
        Moved::Last
    } else {
        Moved::Nothing
    }
}

#[cfg(any(test, feature = "testing"))]
crate::engine::engine_local! {
    [Fresh] static BOUNDARY_SIZE_ONLY: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    [Fresh] static BOUNDARY_WHOLE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Judge a relayout boundary laid out alone by the size its parent fixed
/// only, as before issue 1033 (so its change never goes up), on this
/// thread: a deliberately broken variant for the referees that must catch
/// it; the setting it had.
#[cfg(any(test, feature = "testing"))]
pub fn set_boundary_size_only(on: bool) -> bool {
    BOUNDARY_SIZE_ONLY.replace(on)
}

/// Whether [`set_boundary_size_only`] is on, on this thread.
#[inline]
pub(super) fn boundary_size_only() -> bool {
    #[cfg(any(test, feature = "testing"))]
    // A first boundary edit must not allocate slots for disabled
    // diagnostic variants (issue 1125). Only the setters create them.
    return BOUNDARY_SIZE_ONLY
        .try_initialized(std::cell::Cell::get)
        .unwrap_or(false);
    #[cfg(not(any(test, feature = "testing")))]
    false
}

/// Judge a relayout boundary laid out alone as BASELINE-STALE r1 did: its
/// change goes up whenever any part of its answer moved, read by its parent
/// or not, and the answer it is compared with is found by its exact input
/// only, on this thread: a deliberately broken variant for the cost tests
/// that must catch it; the setting it had.
#[cfg(any(test, feature = "testing"))]
pub fn set_boundary_whole_answer(on: bool) -> bool {
    BOUNDARY_WHOLE.replace(on)
}

/// Whether [`set_boundary_whole_answer`] is on, on this thread.
#[inline]
pub(super) fn boundary_whole_answer() -> bool {
    #[cfg(any(test, feature = "testing"))]
    return BOUNDARY_WHOLE.try_initialized(std::cell::Cell::get).unwrap_or(false);
    #[cfg(not(any(test, feature = "testing")))]
    false
}

#[cfg(any(test, feature = "testing"))]
crate::engine::engine_local! {
    [Fresh] static GRID_UNKEYED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Leave a table group's and row's column grid out of its cache key, on
/// this thread (a deliberately broken variant of D468 A1, for the table
/// referees that must catch it: a group or row hits an answer made on
/// another grid); the setting it had.
#[cfg(any(test, feature = "testing"))]
pub fn set_grid_unkeyed(on: bool) -> bool {
    GRID_UNKEYED.replace(on)
}

#[inline]
fn grid_unkeyed() -> bool {
    #[cfg(any(test, feature = "testing"))]
    return GRID_UNKEYED.try_initialized(std::cell::Cell::get).unwrap_or(false);
    #[cfg(not(any(test, feature = "testing")))]
    false
}

/// Grids a node keeps ids for (D468 A1): a table asked at a few widths in
/// one pass writes a few grids; an older one's answers miss for good.
const GRIDS: usize = 4;

#[cfg(any(test, feature = "testing"))]
crate::engine::engine_local! {
    [Fresh] static DROP_MARGINS: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Drop a size answer that carries margins instead of keeping it, as
/// Taffy's cache does, on this thread (a deliberately broken variant, issue
/// 95, for the referees that must catch it); the setting it had.
#[cfg(any(test, feature = "testing"))]
pub fn set_drop_margin_answers(on: bool) -> bool {
    DROP_MARGINS.replace(on)
}

/// Whether [`set_drop_margin_answers`] is on, on this thread.
#[inline]
fn drop_margin_answers() -> bool {
    #[cfg(any(test, feature = "testing"))]
    return DROP_MARGINS.get();
    #[cfg(not(any(test, feature = "testing")))]
    false
}

/// A node's cached results.
#[derive(Clone, Debug, Default)]
pub struct NodeCache {
    // Content widths survive switches of the size/placement cache's mode.
    pub(super) intrinsic: super::intrinsic::Store,
    // An invalidated final answer stays available for outcome comparison only.
    layout: Option<(Identity, Answer)>,
    layout_valid: bool,
    sizes: Vec<(Identity, Probe)>,
    previous_sizes: Vec<(Identity, Probe)>,
    /// Which of `sizes` were used since the replacing hand last passed them.
    used: u32,
    hand: usize,
    overflow_pass: u64,
    // D443. The first projected question of the current user run.
    asked_in: u32,
    first: u8,
    /// The id of the table grid the node holds now (D468 A1; 0 for none),
    /// in every key this cache makes and compares ([`NodeCache::id`]).
    grid: u32,
    /// The grids it has ids for, by value, the newest last, at most
    /// [`GRIDS`]; and the last id given. Ids are never reused, so an
    /// answer keyed on a grid dropped from here misses for good.
    grids: Vec<(u32, std::sync::Arc<super::typed::Grid>)>,
    last_grid: u32,
    /// An answer since the last clear is not here (replaced, or never
    /// kept): the entries no longer list everything the parent was told.
    lost: bool,
    /// Bumped by each clear: answers kept elsewhere under the same
    /// generation are still the node's answers.
    generation: u32,
    /// Bumped by each final layout kept, and when its subtree is placed
    /// anew for no answer it keeps ([`NodeCache::unplace`]): the node's
    /// children are placed for the final layout kept under the same serial.
    serial: u32,
    /// Its subtree is placed for the final layout `layout` holds.
    placed: bool,
    /// A leaf whose measure reads the width alone
    /// ([`super::MeasureReads::width_alone`]): what it measured at the last
    /// two widths given, the newer second. Kept in place, not on the heap:
    /// a text is measured at its max- and min-content widths, then at the
    /// width it is given, which its final layout asks again.
    measures: [Option<(u64, Measured)>; 2],
}

/// Distinct measures a node with a typed parent may run in a pass: two
/// (ADR-0027, "Counts (L2)").
#[cfg(any(test, feature = "testing"))]
pub const STRICT_MEASURES: usize = 2;

/// The widths D087 named for the root of a bridge region (a typed node
/// whose parent is a CSS container): `Unbounded`, and its CSS parent's
/// min- and max-content widths and its final one, or the parent's own
/// `min-width`. No longer a count the gate holds (D397: how many distinct
/// widths CSS asks above a typed root is set by the CSS algorithms and the
/// chain above it); it sizes [`KEPT`], the measures a node's counters keep
/// apart (D095, rule 5).
#[cfg(any(test, feature = "testing"))]
pub const ROOT_WIDTHS: usize = 4;

/// The tripwire on a node at a region root or below it (D397 (c)): at most
/// this many distinct finite widths among its measures, and apart this many
/// distinct finite heights among its measures and probes. Not a budget: it
/// is above the worst of 24,000 generator seeds (5,
/// `docs/m10/l2-counts-c-seedscan.txt`); a node past it is the architect's
/// finding, with its questions, and the tripwire is not raised.
#[cfg(any(test, feature = "testing"))]
pub const ROOT_FINITE_CEILING: usize = CEILING;

/// [`ROOT_FINITE_CEILING`]'s value, where the counters are kept.
#[cfg(any(test, feature = "testing"))]
const CEILING: usize = 8;

/// The distinct measures a node keeps apart (D095, rule 5): as many as a
/// node below a region's root ran under D095's counts (19) and one more, so
/// a node past its bound is seen with each question kept, run twice or not.
/// A node that runs more is a fault of its own ("more measures than its
/// counters keep").
#[cfg(all(debug_assertions, any(test, feature = "testing")))]
const KEPT: usize = 4 * ROOT_WIDTHS + 4;

/// The distinct heights a node's min-content probes are kept apart at:
/// `Unbounded`, the [`ROOT_FINITE_CEILING`] finite ones, and one more, so a
/// node past the tripwire is seen with its probes kept.
#[cfg(all(debug_assertions, any(test, feature = "testing")))]
const PROBES: usize = CEILING + 2;

/// How many times a node's own algorithm ran since its cache was last
/// cleared, by kind (ADR-0027, "Counts (L2)"): the measures, one count per
/// distinct input, the layouts, and the min-content questions apart.
/// Counted in debug builds only (release keeps zeros, holds no questions
/// and does nothing). Measures are keyed by the input as the node's
/// algorithm reads it (`Node::asked`: a typed node's own limits), with the
/// kind of height asked, so schedules that asked different questions are
/// told apart (ADR-0039 rule 3). The budget and the repeat rule count one
/// question per height: a known and an at-most height of one value are
/// one, probes alike (issue 96).
#[cfg(any(test, feature = "testing"))]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Passes {
    #[cfg(debug_assertions)]
    keys: [Option<BudgetQuestion>; KEPT],
    /// Exact raw-run verdict for a live pass. Manually populated D397
    /// summaries retain the legacy one-question-per-height rule.
    #[cfg(debug_assertions)]
    observed: Option<ObservedRuns>,
    #[cfg(debug_assertions)]
    runs: [u8; KEPT],
    /// The height each kept measure answered, shown with its question.
    #[cfg(debug_assertions)]
    answers: [Option<u32>; KEPT],
    /// Distinct measures past the ones kept.
    #[cfg(debug_assertions)]
    more: u8,
    /// The heights its min-content probes ran at (D091, rule 4), each with
    /// its runs, and the heights past the ones kept.
    #[cfg(debug_assertions)]
    probe_heights: [Option<(Kind, u32)>; PROBES],
    #[cfg(debug_assertions)]
    probe_runs: [u8; PROBES],
    #[cfg(debug_assertions)]
    probes_more: u8,
    /// Final layouts.
    pub layouts: u8,
    /// Size probes of its width at its min-content ("The bridge"), at
    /// every height.
    pub min_content: u8,
}

#[cfg(all(debug_assertions, any(test, feature = "testing")))]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct ObservedRuns {
    cold: bool,
    measures: usize,
    repeated: bool,
}

/// The bound a node is held to ([`Passes::fault`], D095 rules 1 and 3 as
/// D397 keeps them). Each question run once and one layout in all three
/// in every subtree, including nested baseline rows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg(any(test, feature = "testing"))]
pub enum Bound {
    /// A node with a typed parent and no CSS container above it: at
    /// `Unbounded` and at most two finite heights (its parent's share in
    /// its measure pass and in its layout pass), a width alone and both
    /// sizes at each; no min-content probe.
    Strict,
    /// The root of a bridge region (D397): at each (width, height) cell a
    /// width alone and both sizes at most, the height counted where its
    /// width reads its height; one probe per height; under the
    /// [`ROOT_FINITE_CEILING`] tripwire.
    RegionRoot,
    /// A node below the root of a bridge region whose root was asked
    /// `region` questions ([`Passes::region`]): one measure per question
    /// and its own width alone, never fewer than the strict two, and one
    /// more per finite height where its width reads its height (D085,
    /// D086); one probe per height; the cell limit and the
    /// [`ROOT_FINITE_CEILING`] tripwire as at its root (D397). From the
    /// root, not the parent: it does not grow with depth.
    Below(usize),
}

/// A cell of a node's measures ([`Passes::cells`]): a width (`None`
/// inside for `Unbounded`) and a height, each where counted.
#[cfg(debug_assertions)]
#[derive(Clone, Copy, PartialEq, Eq)]
#[cfg(any(test, feature = "testing"))]
struct Cell {
    mode: SizingMode,
    width: Option<Option<u32>>,
    proposal: Option<Identity>,
    height: Option<(Kind, u32)>,
}

/// A height as a probe is compared with the heights a node was asked at:
/// a known and an at-most height of one value are one height.
#[cfg(debug_assertions)]
#[cfg(any(test, feature = "testing"))]
fn height_of(k: (Kind, u32)) -> (Kind, u32) {
    match k {
        (Kind::Definite, v) => (Kind::Known, v),
        other => other,
    }
}

// D397 cells describe a projected width and height. Their budgets survive
// until IMA-GATES. Exact request repetition is observed separately.
#[cfg(all(debug_assertions, any(test, feature = "testing")))]
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
struct BudgetQuestion {
    mode: SizingMode,
    kind: [Kind; 2],
    space: [u32; 2],
    axis: u16,
    identity: Identity,
}

#[cfg(all(debug_assertions, any(test, feature = "testing")))]
impl BudgetQuestion {
    fn from_projection(p: &LayoutInput, projection: TraceKey) -> Self {
        let identity = projection.0;
        let (x, w) = axis_key(p.known_dimensions.width, p.available_space.width);
        let (y, h) = axis_key(
            p.known_dimensions.height.filter(|_| identity.reads.has(Reads::HEIGHT)),
            if identity.reads.has(Reads::LIMIT) {
                p.available_space.height
            } else {
                AvailableSpace::MaxContent
            },
        );
        Self {
            mode: p.sizing_mode,
            kind: [x, y],
            space: [w, h],
            axis: identity.axis(),
            identity,
        }
    }
}

/// A kept question as the budget and the repeat rule count it: its height
/// as [`height_of`] has it, so they read one question per height, as
/// [`Passes::finite_heights`] does (issue 96: an `AtMost(10)` and an
/// `Exact(10)` counted apart were two measures at one height). The kept
/// key itself holds the kind asked, so two schedules that asked one
/// height in two kinds are told apart (ADR-0039 rule 3).
#[cfg(debug_assertions)]
#[cfg(any(test, feature = "testing"))]
fn counted(key: BudgetQuestion) -> BudgetQuestion {
    let mut key = key;
    let (kind, _) = height_of((key.kind[1], key.space[1]));
    key.kind[1] = kind;
    key
}

#[cfg(any(test, feature = "testing"))]
impl Passes {
    /// Count a run of the node's algorithm for `input`.
    pub fn record(&mut self, input: &LayoutInput) {
        self.record_projection(input, TraceKey::observed(input, Reads::ALL));
    }

    pub(super) fn record_projection(&mut self, input: &LayoutInput, projection: TraceKey) {
        #[cfg(debug_assertions)]
        match input.run_mode {
            RunMode::PerformHiddenLayout => {}
            RunMode::PerformLayout => {
                self.layouts = self.layouts.saturating_add(1);
            }
            RunMode::ComputeSize
                if input.known_dimensions.width.is_none()
                    && input.available_space.width == AvailableSpace::MinContent =>
            {
                self.min_content = self.min_content.saturating_add(1);
                let h = axis_key(input.known_dimensions.height, input.available_space.height);
                if let Some(at) = self.probe_heights.iter().position(|k| *k == Some(h)) {
                    if let Some(n) = self.probe_runs.get_mut(at) {
                        *n = n.saturating_add(1);
                    }
                } else if let Some(at) = self.probe_heights.iter().position(Option::is_none) {
                    if let (Some(k), Some(n)) = (self.probe_heights.get_mut(at), self.probe_runs.get_mut(at)) {
                        *k = Some(h);
                        *n = 1;
                    }
                } else {
                    self.probes_more = self.probes_more.saturating_add(1);
                }
            }
            RunMode::ComputeSize => {
                let key = BudgetQuestion::from_projection(input, projection);
                if let Some(at) = self.keys.iter().position(|k| *k == Some(key)) {
                    if let Some(n) = self.runs.get_mut(at) {
                        *n = n.saturating_add(1);
                    }
                } else if let Some(at) = self.keys.iter().position(Option::is_none) {
                    if let (Some(k), Some(n)) = (self.keys.get_mut(at), self.runs.get_mut(at)) {
                        *k = Some(key);
                        *n = 1;
                    }
                } else {
                    self.more = self.more.saturating_add(1);
                }
            }
        }
        #[cfg(not(debug_assertions))]
        let _ = (&self, input, projection);
    }

    /// Note the height a run of its algorithm for `input` answered: kept
    /// for a measure (not a probe at its min-content, not a layout), where
    /// [`Passes::record`] keeps its key.
    pub fn answered(&mut self, input: &LayoutInput, height: f32) {
        self.answer_projection(input, TraceKey::observed(input, Reads::ALL), height);
    }

    pub(super) fn answer_projection(&mut self, input: &LayoutInput, projection: TraceKey, height: f32) {
        #[cfg(debug_assertions)]
        if input.run_mode == RunMode::ComputeSize
            && !(input.known_dimensions.width.is_none() && input.available_space.width == AvailableSpace::MinContent)
        {
            let key = BudgetQuestion::from_projection(input, projection);
            if let Some(at) = self.keys.iter().position(|k| *k == Some(key))
                && let Some(a) = self.answers.get_mut(at)
            {
                *a = Some(height.to_bits());
            }
        }
        #[cfg(not(debug_assertions))]
        let _ = (&self, input, projection, height);
    }
}

#[cfg(any(test, feature = "testing"))]
impl Passes {
    /// The distinct finite heights its measures were asked at, and with
    /// `probes` its min-content probes too (D095): a known and an at-most
    /// height of one value are one; a min- or max-content height is a
    /// keyword, not a size, and is not counted.
    #[cfg(debug_assertions)]
    fn finite_heights(&self, probes: bool) -> usize {
        let measured = self.keys.iter().flatten().map(|k| (k.kind[1], k.space[1]));
        let probed = self.probe_heights.iter().flatten().copied().filter(|_| probes);
        let mut seen: Vec<(Kind, u32)> = Vec::new();
        for h in measured.chain(probed).map(height_of) {
            if h.0 == Kind::Known && !seen.contains(&h) {
                seen.push(h);
            }
        }
        seen.len()
    }

    /// Its measures by cell, each a width alone and both sizes counted:
    /// a cell is a width (`Unbounded` one of its own, else the bits of
    /// `AtMost(w)` and `Exact(w)`) where `widths`, and a height where
    /// `heights`.
    #[cfg(debug_assertions)]
    fn cells(&self, widths: bool, heights: bool) -> Vec<(Cell, (u8, u8))> {
        let mut cells: Vec<(Cell, (u8, u8))> = Vec::new();
        // The live budget counts executions, even when distinct raw
        // requests project to the same cell. Off checks raw repetition
        // separately and retains its strict limit on distinct proposals.
        let cold = self.observed.is_some_and(|runs| runs.cold);
        for (k, runs) in self.keys.iter().zip(self.runs) {
            let Some(k) = k else { continue };
            let count = if cold { 1 } else { runs };
            let w = (k.kind[0] != Kind::MaxContent).then_some(k.space[0]);
            let cell = Cell {
                mode: k.mode,
                width: widths.then_some(w),
                // B carries the producing run's projection, including both
                // collapse modes and any containing block it consulted.
                // In synthetic traces the caller can suppress height.
                // Where cells are not split by width (a strict node's
                // rule, D095), neither are its proposals.
                proposal: (k.axis == 3).then(|| {
                    let id = if widths { k.identity } else { k.identity.without_width() };
                    if heights {
                        id
                    } else {
                        id.masked(Reads(id.reads.0 & !(Reads::HEIGHT | Reads::LIMIT)))
                    }
                }),
                height: heights.then(|| height_of((k.kind[1], k.space[1]))),
            };
            let i = cells.iter().position(|(c, _)| *c == cell).unwrap_or_else(|| {
                cells.push((cell, (0, 0)));
                cells.len().saturating_sub(1)
            });
            if let Some((_, (alone, both))) = cells.get_mut(i) {
                if k.axis == 1 {
                    *alone = alone.saturating_add(count);
                } else {
                    *both = both.saturating_add(count);
                }
            }
        }
        cells
    }

    /// Where a cell holds a second width alone or second both sizes.
    #[cfg(debug_assertions)]
    fn crowded(&self, widths: bool, heights: bool) -> Option<String> {
        let axis = |h: (Kind, u32)| match h.0 {
            Kind::MaxContent => "U".to_owned(),
            Kind::MinContent => "min".to_owned(),
            _ => f32::from_bits(h.1).to_string(),
        };
        self.cells(widths, heights)
            .into_iter()
            .find(|(_, (a, b))| *a > 1 || *b > 1)
            .map(|(c, _)| {
                let w = c
                    .width
                    .map(|w| w.map_or("U".to_owned(), |w| f32::from_bits(w).to_string()));
                let at = [
                    w.map(|w| format!("width {w}")),
                    c.height.map(|h| format!("height {}", axis(h))),
                ];
                format!(
                    "a second question of one kind at {}",
                    at.into_iter().flatten().collect::<Vec<_>>().join(", ")
                )
            })
    }

    /// Its kept questions by [`counted`] key, each with its runs: the
    /// questions at one height in two kinds are one.
    #[cfg(debug_assertions)]
    fn counted_runs(&self) -> Vec<(BudgetQuestion, usize)> {
        let mut out: Vec<(BudgetQuestion, usize)> = Vec::new();
        for (k, n) in self.keys.iter().zip(self.runs) {
            let Some(k) = k.map(counted) else { continue };
            match out.iter_mut().find(|(c, _)| *c == k) {
                Some((_, runs)) => *runs = runs.saturating_add(usize::from(n)),
                None => out.push((k, usize::from(n))),
            }
        }
        out
    }

    /// Whether one height was probed twice, in one kind or in two.
    #[cfg(debug_assertions)]
    fn probed_twice(&self) -> bool {
        let mut seen: Vec<((Kind, u32), u8)> = Vec::new();
        for (h, n) in self.probe_heights.iter().zip(self.probe_runs) {
            let Some(h) = h.map(height_of) else { continue };
            match seen.iter_mut().find(|(s, _)| *s == h) {
                Some((_, runs)) => *runs = runs.saturating_add(n),
                None => seen.push((h, n)),
            }
        }
        seen.iter().any(|&(_, n)| n > 1)
    }

    #[cfg(debug_assertions)]
    pub(super) fn observe_measure(&mut self, raw: &LayoutInput, repeated: bool) {
        let runs = self.observed.get_or_insert_with(ObservedRuns::default);
        runs.cold = PRECISION.get() == Precision::Off;
        runs.repeated |= repeated;
        let min_content =
            raw.known_dimensions.width.is_none() && raw.available_space.width == AvailableSpace::MinContent;
        if !repeated && !min_content {
            runs.measures = runs.measures.saturating_add(1);
        }
    }

    /// Distinct executed measure requests. Min-content probes are counted separately.
    #[must_use]
    pub fn measures(&self) -> usize {
        #[cfg(debug_assertions)]
        if let Some(runs) = self.observed {
            return runs.measures;
        }
        self.budget_measures()
    }

    // D397 charges one per height in a projected cell (issue 96).
    fn budget_measures(&self) -> usize {
        #[cfg(debug_assertions)]
        return self.counted_runs().len().saturating_add(usize::from(self.more));
        #[cfg(not(debug_assertions))]
        0
    }

    pub(super) fn read_block(&self) -> bool {
        #[cfg(debug_assertions)]
        return self.keys.iter().flatten().any(|k| k.identity.block_read());
        #[cfg(not(debug_assertions))]
        false
    }

    /// Whether one height was asked twice: a measure ran twice at the same
    /// input, or at one height in two kinds (its answer was not kept).
    #[must_use]
    pub fn repeated(&self) -> bool {
        #[cfg(debug_assertions)]
        return match self.observed {
            // Off is judged only on full, unprojected requests. On the
            // live path, two different requests can execute one cell twice.
            Some(runs) => runs.repeated || (!runs.cold && self.runs.iter().any(|&n| n > 1)),
            None => self.counted_runs().iter().any(|&(_, n)| n > 1),
        };
        #[cfg(not(debug_assertions))]
        false
    }

    /// What a region's root was asked, for the nodes below it
    /// ([`Bound::Below`]): its distinct measures, its min-content probes
    /// and its layouts (the width it was laid out at is a width it was
    /// asked, and a stretch carries it down).
    #[must_use]
    pub fn region(&self) -> usize {
        self.budget_measures()
            .saturating_add(usize::from(self.min_content))
            .saturating_add(usize::from(self.layouts))
    }

    /// The distinct finite widths its measures were asked at: `AtMost(w)`
    /// and `Exact(w)` are one width `w`.
    #[cfg(debug_assertions)]
    fn finite_widths(&self) -> usize {
        let mut finite: Vec<u32> = self
            .keys
            .iter()
            .flatten()
            .filter(|k| k.kind[0] != Kind::MaxContent)
            .map(|k| k.space[0])
            .collect();
        finite.sort_unstable();
        finite.dedup();
        finite.len()
    }

    /// Where a node at a region root or below it breaks the bridge rules
    /// D397 keeps for both: more measures than its counters keep, the
    /// [`ROOT_FINITE_CEILING`] tripwire on its finite widths or on the
    /// finite heights of its measures and probes (D397 (c)), or a second
    /// width alone or both sizes in one (width, height) cell, the height
    /// counted where its width reads its height (D397 (b)).
    #[cfg(debug_assertions)]
    fn bridge_fault(&self, reads_height: bool) -> Option<String> {
        if self.more > 0 {
            return Some("more measures than its counters keep".to_owned());
        }
        let widths = self.finite_widths();
        if widths > ROOT_FINITE_CEILING {
            return Some(format!(
                "{widths} finite widths, past the tripwire of {ROOT_FINITE_CEILING} (D397: the architect's finding)"
            ));
        }
        let heights = self.finite_heights(true);
        if heights > ROOT_FINITE_CEILING {
            return Some(format!(
                "{heights} finite heights measured and probed, past the tripwire of {ROOT_FINITE_CEILING} \
                 (D397: the architect's finding)"
            ));
        }
        if self.observed.is_some_and(|runs| runs.cold) {
            return None;
        }
        self.crowded(true, reads_height)
    }

    /// The measures it ran, in typed limits, run counts past one marked:
    /// `W` a width alone, `B` both sizes, `H` a height; each axis `=v`
    /// known, `<=v` at most, `U` max-content, `min` min-content.
    #[must_use]
    pub fn questions(&self) -> String {
        #[cfg(debug_assertions)]
        {
            let axis = |kind: Kind, bits: u32| match kind {
                Kind::Known => format!("={}", f32::from_bits(bits)),
                Kind::Definite => format!("<={}", f32::from_bits(bits)),
                Kind::MaxContent => "U".to_owned(),
                Kind::MinContent => "min".to_owned(),
            };
            let mut out: Vec<String> = self
                .keys
                .iter()
                .zip(self.runs)
                .zip(self.answers)
                .filter_map(|((k, n), answer)| {
                    let k = (*k)?;
                    let what = match k.axis {
                        1 => "W",
                        2 => "H",
                        _ => "B",
                    };
                    let [w, h] = k.space;
                    let [kw, kh] = k.kind;
                    let twice = if n > 1 { format!(" ran {n}x") } else { String::new() };
                    let gave = answer.map(|a| format!(" -> {}", f32::from_bits(a))).unwrap_or_default();
                    Some(format!("{what}({} x {}){gave}{twice}", axis(kw, w), axis(kh, h)))
                })
                .collect();
            if self.more > 0 {
                out.push(format!("{} more", self.more));
            }
            // Its min-content probes, by height (`M`).
            for (h, n) in self.probe_heights.iter().zip(self.probe_runs) {
                if let Some((kind, bits)) = *h {
                    let twice = if n > 1 { format!(" ran {n}x") } else { String::new() };
                    out.push(format!("M(min x {}){twice}", axis(kind, bits)));
                }
            }
            if self.probes_more > 0 {
                out.push(format!("{} more probes", self.probes_more));
            }
            format!("[{}]", out.join(", "))
        }
        #[cfg(not(debug_assertions))]
        String::new()
    }

    /// What breaks `bound` on it, if anything (D095 as D397 keeps it): past
    /// its measures or its min-content probes, a question run twice, or more
    /// than one layout. D430 counts heights when width or baselines read them.
    #[must_use]
    pub fn fault(&self, bound: Bound, reads_height: bool) -> Option<String> {
        let layouts = 1;
        let measures = self.measure_fault(bound, reads_height).map(|f| format!(" ({f})"));
        let probes = self.probe_fault(bound);
        let laid = self.layouts > layouts;
        let repeated = self.repeated();
        (measures.is_some() || repeated || laid || probes.is_some()).then(|| {
            format!(
                "{} measures{}{}, {} layouts{}, {} min-content questions{}: {}",
                self.measures(),
                measures.unwrap_or_default(),
                if repeated { " (one run twice)" } else { "" },
                self.layouts,
                if laid {
                    format!(" ({layouts} allowed)")
                } else {
                    String::new()
                },
                self.min_content,
                probes.map(|p| format!(" ({p})")).unwrap_or_default(),
                self.questions()
            )
        })
    }

    /// Where its measures break `bound` (D095 rules 1 and 3, D397); the
    /// cell limit (b) applies at every bridge node.
    fn measure_fault(&self, bound: Bound, reads_height: bool) -> Option<String> {
        #[cfg(debug_assertions)]
        {
            let heights = self.finite_heights(false);
            match bound {
                // Its parent's share of a fill or fit in its measure pass
                // and in its layout pass: two finite heights and
                // `Unbounded`, a width alone and both sizes at each.
                Bound::Strict if heights > 2 => Some(format!("{heights} finite heights, 2 allowed")),
                Bound::Strict => self.crowded(false, true),
                Bound::RegionRoot => self.bridge_fault(reads_height),
                Bound::Below(_) if self.observed.is_some_and(|runs| runs.cold) => self.bridge_fault(reads_height),
                Bound::Below(region) => {
                    let extra = if reads_height { heights } else { 0 };
                    let most = STRICT_MEASURES.max(region.saturating_add(1)).saturating_add(extra);
                    if self.budget_measures() > most {
                        Some(format!("{most} allowed"))
                    } else {
                        self.bridge_fault(reads_height)
                    }
                }
            }
        }
        #[cfg(not(debug_assertions))]
        {
            let _ = (bound, reads_height);
            None
        }
    }

    /// Where its min-content probes break `bound` (D095, rule 4, its count
    /// of heights now the tripwire of [`Passes::bridge_fault`]): any on a
    /// strict node, or one height probed twice.
    fn probe_fault(&self, bound: Bound) -> Option<String> {
        let none = bound == Bound::Strict;
        #[cfg(debug_assertions)]
        {
            if none && self.min_content > 0 {
                return Some("a probe on a strict node".to_owned());
            }
            if self.probes_more > 0 {
                return Some("more probe heights than its counters keep".to_owned());
            }
            (self.observed.is_none() && self.probed_twice()).then(|| "one height probed twice".to_owned())
        }
        #[cfg(not(debug_assertions))]
        {
            (none && self.min_content > 0).then(|| "a probe on a strict node".to_owned())
        }
    }
}

/// A width given, as [`NodeCache::measured`] keys it.
fn width_key(width: AvailableSpace, exact: bool) -> u64 {
    let key = match width {
        AvailableSpace::Definite(w) => u64::from(w.to_bits()),
        AvailableSpace::MinContent => 1 << 32,
        AvailableSpace::MaxContent => 2 << 32,
    };
    key | (u64::from(exact) << 34)
}

#[cfg(any(test, feature = "testing"))]
impl<S: super::NodeStyle, L> super::Node<S, L> {
    /// Number of size probes still present, for comparison with an observed cold pass.
    pub fn measure_entries(&self) -> usize {
        self.cache.sizes.len()
    }
}

impl NodeCache {
    pub(super) fn patch_candidate(&mut self, slot: usize, old: taffy::OofCandidate, new: taffy::OofCandidate) -> bool {
        if !self.layout_valid {
            return false;
        }
        let Some(candidate) = self
            .layout
            .as_mut()
            .and_then(|(_, answer)| answer.output.oof_candidates.as_mut_slice().get_mut(slot))
        else {
            return false;
        };
        if *candidate != old {
            return false;
        }
        *candidate = new;
        true
    }

    pub(super) fn patch_overflow(&mut self, rect: taffy::Rect<f32>) {
        #[cfg(test)]
        if super::overflow::SKIP_CACHE_PATCH.get() {
            return;
        }
        if self.layout_valid
            && let Some((_, answer)) = self.layout.as_mut()
        {
            answer.output.scrollable_overflow_rect = rect;
        }
    }

    /// A fixed both-axis probe can share a relayout boundary only if
    /// every such answer is covered by the one placement it will recheck.
    pub(super) fn covered_by(&self, input: &LayoutInput) -> bool {
        let key = self.id(input, Reads::ALL);
        !self.lost && self.intrinsic.is_empty() && self.sizes.iter().all(|(k, _)| k.matches(key))
    }

    /// Whether it holds a final layout its subtree is placed for.
    pub fn has_layout(&self) -> bool {
        self.placed && self.layout.is_some()
    }

    /// An uncached placement displaced the cached layout. Its answer
    /// remains available to verification, but cannot restore placements.
    pub fn unplace(&mut self) {
        if self.placed {
            self.placed = false;
            self.serial = self.serial.wrapping_add(1);
        }
    }

    /// Whether both the layout and size caches are empty.
    pub fn is_empty(&self) -> bool {
        !self.layout_valid && self.sizes.is_empty() && self.intrinsic.is_empty()
    }

    /// Which clear the answers it gives date from.
    pub fn generation(&self) -> u32 {
        self.generation
    }

    /// Which final layout its node's children are placed for.
    pub fn serial(&self) -> u32 {
        self.serial
    }

    /// The tail of the same vector is this pass's overflow. Trim at
    /// invalidation or lazily at the first access of the following pass
    /// (a resize need not explicitly clear unchanged descendants).
    #[inline]
    pub(super) fn begin_pass(&mut self, pass: u64) {
        if self.overflow_pass != pass {
            self.overflow_pass = pass;
            self.asked_in = 0;
            self.first = 0;
            if self.sizes.len() > MEASURE_SLOTS {
                self.evict_sizes();
            }
        }
    }

    #[cold]
    fn evict_sizes(&mut self) {
        for extra in MEASURE_SLOTS..self.sizes.len() {
            while self.is_marked(self.hand) {
                self.unmark(self.hand);
                self.hand = self.hand.saturating_add(1) % MEASURE_SLOTS;
            }
            let at = self.hand;
            if let Some((slots, tail)) = self.sizes.split_at_mut_checked(extra)
                && let (Some(old), Some(new)) = (slots.get_mut(at), tail.first_mut())
            {
                std::mem::swap(old, new);
            }
            self.mark(at);
            self.hand = self.hand.saturating_add(1) % MEASURE_SLOTS;
            self.lost = true;
        }
        self.sizes.truncate(MEASURE_SLOTS);
    }

    #[cfg(any(test, feature = "testing"))]
    pub(super) fn discard_probes(&mut self) {
        self.sizes.clear();
        self.used = 0;
        self.hand = 0;
    }

    /// Every measure its leaf answered that it keeps, for a referee.
    #[cfg(any(test, feature = "testing"))]
    pub(super) fn kept_measures(&self) -> impl Iterator<Item = Measured> + '_ {
        self.measures.iter().flatten().map(|&(_, m)| m)
    }

    /// What its leaf measured at `width` since the last clear.
    pub fn measured(&self, width: AvailableSpace, exact: bool) -> Option<Measured> {
        let key = width_key(width, exact);
        self.measures.iter().flatten().find(|(k, _)| *k == key).map(|&(_, m)| m)
    }

    /// Keep what its leaf measured at `width` (the older of the two goes).
    pub fn keep_measured(&mut self, width: AvailableSpace, exact: bool, m: Measured) {
        let [_, newer] = self.measures;
        self.measures = [newer, Some((width_key(width, exact), m))];
    }

    /// Discard saved layouts and measurements and advance the cache generation.
    /// A key for `input` under the grid the node holds now (D468 A1).
    #[inline]
    fn id(&self, input: &LayoutInput, reads: Reads) -> Identity {
        Identity::new(input, reads).gridded(self.grid)
    }

    /// The node now holds `grid` (its table's, D468 A1; `None` outside a
    /// table): every key made from here on carries its id. An equal grid,
    /// by value, has the id it had, so its answers hit again; a new one
    /// gets a new id. Nothing is evicted.
    pub(super) fn set_grid(&mut self, grid: Option<&std::sync::Arc<super::typed::Grid>>) {
        let Some(grid) = grid else {
            self.grid = 0;
            return;
        };
        if let Some(&(id, _)) = self
            .grids
            .iter()
            .find(|(_, held)| std::sync::Arc::ptr_eq(held, grid) || **held == **grid)
        {
            self.grid = id;
            return;
        }
        // 0 is no grid; a wrap after 2^32 grids on one node would reuse.
        self.last_grid = self.last_grid.wrapping_add(1).max(1);
        if self.grids.len() >= GRIDS {
            self.grids.remove(0);
        }
        self.grids.push((self.last_grid, std::sync::Arc::clone(grid)));
        self.grid = self.last_grid;
    }

    /// Forgets every answer: the node's style or content changed. Sizes
    /// asked before are kept aside for one pass (`previous_sizes`), and a
    /// new generation starts.
    pub fn clear(&mut self) {
        self.intrinsic.clear();
        if self.sizes.len() > MEASURE_SLOTS {
            self.evict_sizes();
        }
        self.measures = [None, None];
        self.generation = self.generation.wrapping_add(1);
        self.layout_valid = false;
        if !self.sizes.is_empty() {
            std::mem::swap(&mut self.previous_sizes, &mut self.sizes);
            self.sizes.clear();
        }
        self.used = 0;
        self.hand = 0;
        self.lost = false;
        self.placed = false;
    }

    pub(super) fn lost_answer(&self) -> bool {
        self.lost
    }

    /// Note an answer given without being kept, or one of a node inside read
    /// past this one (a table reads its cells through their row and group):
    /// its own answers agreeing would not show that what was read still holds.
    pub fn lose(&mut self) {
        self.lost = true;
    }

    /// The answers since the last clear if complete and safe to replay
    /// locally. Otherwise the parent must supply fresh proposals.
    pub fn take_check(&mut self) -> Option<Vec<Answer>> {
        // A local check has no new parent proposal. Replaying a history
        // of widths (e.g. before and after a resize) would do more work
        // than the parent actually asks for in this pass. Let the parent
        // supply its current questions if a kind has multiple candidates.
        let ambiguous = match self.sizes.as_slice() {
            [] | [_] => false,
            [(a, _), (b, _)] => a.axis() == b.axis(),
            _ => true,
        };
        // Replaying only measures and placements would omit a contribution
        // the parent saw. Let it supply the new questions in that case.
        if self.lost || self.is_empty() || ambiguous || !self.intrinsic.is_empty() {
            self.clear();
            return None;
        }
        // The final answer includes the complete B answer at its proposal.
        // Verify it once, retaining a separate check whenever the probe
        // covered a wider set of inputs or came from a different context.
        let covered = |key: &Identity, probe: &Probe| {
            self.layout_valid
                && self.layout.as_ref().is_some_and(|(k, layout)| {
                    key.axis() == 3
                        && key.placement().matches(*k)
                        && key.reads == k.reads
                        && probe.in_flow == layout.in_flow
                        && probe.output == SizeAnswer::of(&layout.output)
                })
        };
        let mut out: Vec<Answer> = self
            .sizes
            .iter()
            .filter(|(k, a)| !covered(k, a))
            .map(|(_, a)| Answer {
                input: a.input,
                wants_baselines: a.wants_baselines,
                output: a.output.output(),
                in_flow: a.in_flow,
            })
            .collect();
        if self.layout_valid {
            out.extend(self.layout.take().map(|(_, a)| a));
        }
        self.clear();
        Some(out)
    }

    /// Restore the final answer from an abandoned verification for attribution
    /// only. It cannot satisfy a subsequent layout request.
    pub(super) fn unverified(&mut self, answer: Answer) {
        if self.layout.is_none() && answer.input.run_mode == RunMode::PerformLayout {
            self.layout = Some((self.id(&answer.input, Reads::ALL), answer));
        }
    }

    /// Retired placements are available only for attributing a change.
    pub(super) fn final_answer(&self, input: &LayoutInput) -> Option<&LayoutOutput> {
        let want = self.id(input, Reads::ALL);
        self.layout
            .as_ref()
            .filter(|(k, a)| k.matches(want) && (!boundary_whole_answer() || a.input == *input))
            .map(|(_, a)| &a.output)
    }

    pub(super) fn same_output(&self, input: &LayoutInput, output: &LayoutOutput, wanted: bool) -> bool {
        match input.run_mode {
            RunMode::PerformLayout => self.layout.as_ref().is_some_and(|(_, a)| a.output == *output),
            RunMode::ComputeSize => {
                let key = self.id(input, Reads::ALL).demand(wanted);
                self.sizes
                    .iter()
                    .chain(&self.previous_sizes)
                    .find(|(k, _)| k.matches(key))
                    .is_some_and(|(_, a)| a.output == SizeAnswer::of(output))
            }
            RunMode::PerformHiddenLayout => false,
        }
    }

    fn placement(&self, want: Identity) -> Option<&(Identity, Answer)> {
        self.layout
            .as_ref()
            .filter(|(k, _)| self.layout_valid && k.matches(want.placement()))
    }

    /// Whether the question already has an answer, without marking it used.
    pub(super) fn has(&self, input: &LayoutInput) -> bool {
        let key = self
            .id(input, Reads::ALL)
            .demand(input.run_mode == RunMode::PerformLayout);
        match input.run_mode {
            RunMode::PerformLayout => self.placed && self.placement(key).is_some(),
            RunMode::ComputeSize => self.placement(key).is_some() || self.sizes.iter().any(|(k, _)| k.matches(key)),
            RunMode::PerformHiddenLayout => false,
        }
    }

    #[cfg(test)]
    pub(super) fn get(&mut self, input: &LayoutInput) -> Option<Hit> {
        self.lookup(input, false, input.axis == RequestedAxis::Both)
    }
    pub(super) fn lookup(&mut self, input: &LayoutInput, ignore_mask: bool, wanted: bool) -> Option<Hit> {
        if !self.layout_valid && (input.run_mode != RunMode::ComputeSize || self.sizes.is_empty()) {
            return None;
        }
        let want = self.id(input, Reads::ALL).demand(wanted);
        if input.run_mode == RunMode::PerformHiddenLayout {
            return None;
        }
        let place = input.run_mode == RunMode::PerformLayout;
        // D418. A placed answer also supplies the full B answer, at
        // precisely the same proposal on every field it consumed.
        if (!place || self.placed)
            && let Some((id, a)) = self.placement(want)
        {
            return Some(Hit {
                output: if place {
                    a.output.clone()
                } else {
                    let mut out = SizeAnswer::of(&a.output).output();
                    if !wanted {
                        out.baselines = taffy::Baselines::NONE;
                    }
                    out
                },
                reads: id.reads,
                #[cfg(any(test, feature = "testing"))]
                source: a.input,
            });
        }
        if place {
            return None;
        }
        let at = self.sizes.iter().position(|(k, _)| {
            let mut id = *k;
            if ignore_mask {
                id.reads = Reads::default();
            }
            id.matches(want)
        })?;
        self.mark(at);
        let (id, a) = self.sizes.get(at)?;
        Some(Hit {
            output: a.output.output(),
            reads: id.reads,
            #[cfg(any(test, feature = "testing"))]
            source: a.input,
        })
    }

    /// Keep one answer for this projection across mode switches.
    pub(super) fn store(
        &mut self,
        input: &super::domain::Asked,
        output: &super::domain::Sealed,
        in_flow: bool,
        reads: Reads,
    ) {
        self.store_for(input, output, in_flow, reads, input.input().axis == RequestedAxis::Both);
    }

    /// [`NodeCache::store`] for a unit test: `input` admitted and `output`
    /// sealed here.
    #[cfg(test)]
    pub(super) fn put(&mut self, input: &LayoutInput, output: &LayoutOutput, in_flow: bool, reads: Reads) {
        let (input, output) = (
            super::domain::Asked::admit(*input),
            super::domain::Sealed::seal(output.clone()),
        );
        self.store(&input, &output, in_flow, reads);
    }

    /// The one way an answer is kept: under an admitted question, sealed
    /// (ADR-0055 §7, M1 and M2).
    pub(super) fn store_for(
        &mut self,
        input: &super::domain::Asked,
        output: &super::domain::Sealed,
        in_flow: bool,
        reads: Reads,
        wanted: bool,
    ) {
        let input = &input.input();
        let output = output.output();
        #[cfg(any(test, feature = "testing"))]
        let reads = match PRECISION.get() {
            Precision::Broken => Reads(reads.0 & !(Reads::LIMIT | Reads::HEIGHT)),
            Precision::Off => Reads::ALL,
            Precision::On => reads,
        };
        let key = self.id(input, reads).demand(wanted);
        match input.run_mode {
            RunMode::PerformLayout => {
                if self.layout_valid && self.layout.as_ref().is_some_and(|(k, _)| !k.matches(key)) {
                    self.lost = true;
                }
                self.serial = self.serial.wrapping_add(1);
                self.placed = true;
                self.layout_valid = true;
                self.layout = Some((
                    key,
                    Answer {
                        input: *input,
                        wants_baselines: true,
                        output: output.clone(),
                        in_flow,
                    },
                ));
            }
            RunMode::ComputeSize => {
                // Kept with its margins ([`SizeAnswer`], issue 95); the
                // broken variant drops it as Taffy does.
                if drop_margin_answers()
                    && (output.margins_can_collapse_through
                        || output.top_margin != CollapsibleMarginSet::ZERO
                        || output.bottom_margin != CollapsibleMarginSet::ZERO)
                {
                    self.lost = true;
                    return;
                }
                let answer = Probe {
                    input: *input,
                    wants_baselines: wanted,
                    output: SizeAnswer::of(output),
                    in_flow,
                };
                debug_assert!(
                    !self.sizes.iter().any(|(k, _)| k.matches(key)),
                    "duplicate projected measure {key:?} at {input:?}"
                );
                if self.sizes.capacity() == 0 {
                    self.sizes.reserve_exact(4);
                }
                self.sizes.push((key, answer));
                self.mark(self.sizes.len().saturating_sub(1));
            }
            RunMode::PerformHiddenLayout => {}
        }
    }

    fn bit(at: usize) -> u32 {
        u32::try_from(at).ok().and_then(|s| 1_u32.checked_shl(s)).unwrap_or(0)
    }

    fn mark(&mut self, at: usize) {
        self.used |= Self::bit(at);
    }

    fn unmark(&mut self, at: usize) {
        self.used &= !Self::bit(at);
    }

    fn is_marked(&self, at: usize) -> bool {
        self.used & Self::bit(at) != 0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use taffy::Line;

    fn measure(width: f32, parent: Option<f32>) -> LayoutInput {
        LayoutInput {
            run_mode: RunMode::ComputeSize,
            sizing_mode: SizingMode::InherentSize,
            axis: RequestedAxis::Both,
            known_dimensions: Size {
                width: Some(width),
                height: None,
            },
            known_dimensions_are_definite: Size {
                width: true,
                height: true,
            },
            parent_size: Size {
                width: parent,
                height: None,
            },
            available_space: Size {
                width: AvailableSpace::MaxContent,
                height: AvailableSpace::MaxContent,
            },
            vertical_margins_are_collapsible: Line::FALSE,
        }
    }

    fn perform(width: f32, height: f32, parent: (f32, f32)) -> LayoutInput {
        LayoutInput {
            run_mode: RunMode::PerformLayout,
            known_dimensions: Size {
                width: Some(width),
                height: Some(height),
            },
            parent_size: Size {
                width: Some(parent.0),
                height: Some(parent.1),
            },
            ..measure(width, None)
        }
    }

    fn out(v: f32) -> LayoutOutput {
        LayoutOutput::from_outer_size(Size { width: v, height: v })
    }

    const NONE: Reads = Reads(127 & !(Reads::X | Reads::Y));
    const BOTH: Reads = Reads::ALL;

    #[test]
    fn baseline_answers_keep_both_lines_and_detect_a_change_to_either() {
        let mut output = out(20.0);
        output.baselines.first = Some(5.0);
        output.baselines.last = Some(15.0);
        let answer = SizeAnswer::of(&output);
        assert_eq!(answer.output().baselines, output.baselines);
        for first in [false, true] {
            let mut changed = output.clone();
            if first {
                changed.baselines.first = None;
            } else {
                changed.baselines.last = None;
            }
            assert_ne!(SizeAnswer::of(&changed), answer);
        }
    }

    #[test]
    fn every_subset_of_getters_keys_exactly_its_own_fields() {
        type Field = (u8, fn(super::super::In<'_>), fn(&mut LayoutInput));
        let fields: [Field; 7] = [
            (
                Reads::LIMIT,
                |p| {
                    p.available_height();
                },
                |p| p.available_space.height = AvailableSpace::MinContent,
            ),
            (
                Reads::DEFINITE,
                |p| {
                    p.block_definite();
                },
                |p| p.known_dimensions_are_definite.height = false,
            ),
            (
                Reads::X,
                |p| {
                    p.parent_width();
                },
                |p| p.parent_size.width = Some(0.),
            ),
            (
                Reads::Y,
                |p| {
                    p.parent_height();
                },
                |p| p.parent_size.height = Some(0.),
            ),
            (
                Reads::START,
                |p| {
                    p.start();
                },
                |p| p.vertical_margins_are_collapsible.start = true,
            ),
            (
                Reads::END,
                |p| {
                    p.end();
                },
                |p| p.vertical_margins_are_collapsible.end = true,
            ),
            (
                Reads::HEIGHT,
                |p| {
                    p.known_height();
                },
                |p| p.known_dimensions.height = Some(0.),
            ),
        ];
        let base = measure(80., None);
        for bits in 0..=Reads::ALL.0 {
            let recorder = std::cell::Cell::default();
            let input = super::super::In::new(super::super::domain::Asked::admit(base), &recorder);
            for (bit, read, _) in fields {
                if bits & bit != 0 {
                    read(input);
                }
            }
            assert_eq!(recorder.get(), Reads(bits));
            let mut cache = NodeCache::default();
            cache.put(&base, &out(12.), false, recorder.get());
            // A second run of this node may consume a different subset.
            cache.put(&measure(90., None), &out(16.), false, Reads(bits ^ Reads::ALL.0));
            for (bit, _, change) in fields {
                let mut next = base;
                change(&mut next);
                let hit = bits & bit == 0;
                assert_eq!(cache.get(&next).is_some(), hit);
                next.known_dimensions.width = Some(90.);
                assert_eq!(cache.get(&next).is_some(), !hit);
            }
            input.taffy();
            assert_eq!(recorder.get(), Reads::ALL);
        }
    }

    #[test]
    fn baseline_key_keeps_available_height_even_when_size_is_free() {
        let mut cache = NodeCache::default();
        let p = measure(80.0, None);
        let mut other = p;
        other.available_space.height = AvailableSpace::Definite(20.0);
        cache.put(&p, &out(8.), false, NONE);
        assert!(cache.get(&other).is_none());
        cache.clear();
        cache.put(&p, &out(8.), false, Reads(NONE.0 & !Reads::LIMIT));
        assert!(cache.get(&other).is_some());
    }

    #[test]
    fn baseline_measure_reuses_a_matching_layout() {
        let mut cache = NodeCache::default();
        let mut input = perform(20.0, 20.0, (40.0, 40.0));
        let mut output = out(20.0);
        output.baselines.first = Some(5.0);
        output.baselines.last = Some(15.0);
        cache.put(&input, &output, true, BOTH);
        input.run_mode = RunMode::ComputeSize;
        assert_eq!(cache.get(&input).map(|h| h.output.baselines), Some(output.baselines));
        input.parent_size.height = Some(30.0);
        assert!(cache.get(&input).is_none());
    }

    #[test]
    fn a_node_that_reads_no_percentage_keeps_its_layout_when_its_parent_grows() {
        let mut c = NodeCache::default();
        c.put(&perform(100.0, 20.0, (100.0, 5000.0)), &out(1.0), false, NONE);
        assert!(c.get(&perform(100.0, 20.0, (100.0, 5020.0))).is_some());

        assert!(c.get(&perform(101.0, 20.0, (100.0, 5000.0))).is_none());
    }

    #[test]
    #[cfg(debug_assertions)]
    #[should_panic(expected = "duplicate projected")]
    fn keys_duplicate_insert_faults() {
        let mut c = NodeCache::default();
        for _ in 0..2 {
            c.put(&measure(66., None), &out(1.), false, NONE);
        }
    }

    /// Keep the answer to a size probe at `width` as a batched child's run
    /// keeps it: no baseline demanded (`compute`'s `Request::new(input,
    /// false)`), which is the demand [`NodeCache::has`] asks with (D445).
    fn probe(c: &mut NodeCache, width: f32, v: f32) {
        c.store_for(
            &super::super::domain::Asked::admit(measure(width, None)),
            &super::super::domain::Sealed::seal(out(v)),
            false,
            NONE,
            false,
        );
    }

    /// A parent's lookup of that probe, marking it used.
    fn ask(c: &mut NodeCache, width: f32) -> bool {
        c.lookup(&measure(width, None), false, false).is_some()
    }

    #[test]
    fn keys_overflow_lasts_until_trim() {
        let mut c = NodeCache::default();
        for resize in 0..1000_u16 {
            let pass = u64::from(resize) + 1;
            c.begin_pass(pass);
            assert!(c.sizes.len() <= MEASURE_SLOTS);
            let start = f32::from(resize) * 20.;
            for offset in 0..20_u16 {
                let w = start + f32::from(offset);
                probe(&mut c, w, w);
            }
            c.begin_pass(pass);
            for offset in 0..20_u16 {
                assert!(c.has(&measure(start + f32::from(offset), None)));
            }
        }
        c.clear();
        assert_eq!(c.previous_sizes.len(), MEASURE_SLOTS);
    }

    #[test]
    fn more_probes_than_slots_keep_the_ones_used_since() {
        let mut c = NodeCache::default();
        for i in 0..MEASURE_SLOTS {
            probe(&mut c, f32::from(u16::try_from(i).unwrap()), 1.0);
        }
        assert!(ask(&mut c, 3.0));
        probe(&mut c, 100.0, 2.0);
        probe(&mut c, 101.0, 2.0);
        assert!(ask(&mut c, 100.0));
        assert_eq!(c.sizes.len(), MEASURE_SLOTS + 2);
        c.begin_pass(1);
        assert_eq!(c.sizes.len(), MEASURE_SLOTS);
        assert!(c.has(&measure(100.0, None)));
    }

    #[test]
    fn baseline_verification_defers_historical_widths_to_the_parent() {
        let mut c = NodeCache::default();
        for width in [374.0, 274.0] {
            c.put(&measure(width, None), &out(width), false, NONE);
        }
        assert!(c.take_check().is_none());
        assert!(c.is_empty());
    }

    #[test]
    fn the_answers_are_checked_only_while_all_are_kept() {
        let mut c = NodeCache::default();
        c.put(&measure(1.0, None), &out(1.0), false, NONE);
        c.put(&perform(1.0, 1.0, (1.0, 1.0)), &out(1.0), false, NONE);
        assert_eq!(c.take_check().map(|a| a.len()), Some(2));
        assert!(c.is_empty());
        c.put(&perform(1.0, 1.0, (1.0, 1.0)), &out(1.0), false, NONE);
        c.put(&perform(2.0, 1.0, (1.0, 1.0)), &out(1.0), false, NONE);
        assert!(c.take_check().is_none(), "the first final layout was replaced");
        for i in 0..=MEASURE_SLOTS {
            c.put(
                &measure(f32::from(u16::try_from(i).unwrap()), None),
                &out(1.0),
                false,
                NONE,
            );
        }
        assert!(
            c.take_check().is_none(),
            "multiple historical proposals require the parent"
        );
    }

    #[test]
    fn an_answer_that_reads_no_available_height_serves_every_one() {
        let free = Reads(NONE.0 & !Reads::LIMIT);
        let probe = |height: AvailableSpace| LayoutInput {
            axis: RequestedAxis::Vertical,
            available_space: Size {
                width: AvailableSpace::Definite(100.0),
                height,
            },
            ..measure(100.0, None)
        };
        let mut c = NodeCache::default();
        c.put(&probe(AvailableSpace::MinContent), &out(1.0), false, free);
        assert!(c.get(&probe(AvailableSpace::MaxContent)).is_some());
        assert!(c.get(&probe(AvailableSpace::Definite(24.0))).is_some());

        let known = LayoutInput {
            known_dimensions: Size {
                width: Some(100.0),
                height: Some(24.0),
            },
            ..probe(AvailableSpace::MinContent)
        };
        assert!(c.get(&known).is_none(), "a known height is read");
    }

    #[test]
    fn a_width_that_reads_no_height_serves_every_height() {
        let free = Reads(NONE.0 & !(Reads::HEIGHT | Reads::LIMIT));
        let width = |known: Option<f32>, height: AvailableSpace| LayoutInput {
            axis: RequestedAxis::Horizontal,
            known_dimensions: Size {
                width: None,
                height: known,
            },
            available_space: Size {
                width: AvailableSpace::MinContent,
                height,
            },
            ..measure(0.0, None)
        };
        let mut c = NodeCache::default();
        c.put(&width(None, AvailableSpace::MaxContent), &out(1.0), false, free);
        assert!(c.get(&width(Some(20.0), AvailableSpace::Definite(20.0))).is_some());

        let height = LayoutInput {
            axis: RequestedAxis::Vertical,
            ..width(None, AvailableSpace::MaxContent)
        };
        assert!(c.get(&height).is_none(), "a width probe answers no height probe");
    }

    #[test]
    fn an_unplaced_final_layout_answers_no_final_layout_but_is_still_checked() {
        let mut c = NodeCache::default();
        let input = perform(100.0, 20.0, (100.0, 20.0));
        c.put(&input, &out(1.0), false, NONE);
        let serial = c.serial();
        assert!(c.get(&input).is_some());
        c.unplace();
        assert_ne!(c.serial(), serial, "a memo of the final layout misses too");
        assert!(c.get(&input).is_none());
        assert!(!c.has(&input) && !c.has_layout());
        assert_eq!(c.take_check().map(|a| a.len()), Some(1));
        c.put(&input, &out(1.0), false, NONE);
        assert!(c.get(&input).is_some(), "laid out again, it is placed");
    }

    #[test]
    fn a_known_size_and_an_available_space_never_share_a_key() {
        // Frontiers 6.1: a known width `1.5` and an available `Definite(-1.0)`
        // once folded to the same `u32`; Taffy's block intrinsic sizing can
        // probe a child at a negative available width.
        let available = |width: AvailableSpace, parent: Option<f32>| LayoutInput {
            known_dimensions: Size {
                width: None,
                height: None,
            },
            available_space: Size {
                width,
                height: AvailableSpace::MaxContent,
            },
            ..measure(0.0, parent)
        };
        let mut c = NodeCache::default();
        c.put(&measure(1.5, None), &out(1.0), false, NONE);
        assert!(c.get(&measure(1.5, None)).is_some());
        assert!(c.get(&available(AvailableSpace::Definite(-1.0), None)).is_none());
        // And every kind against every other, at the bits that once met.
        let kinds = [-1.0_f32, 1.5, f32::INFINITY, f32::NEG_INFINITY]
            .into_iter()
            .flat_map(|v| [measure(v, None), available(AvailableSpace::Definite(v), None)])
            .chain([
                available(AvailableSpace::MinContent, None),
                available(AvailableSpace::MaxContent, None),
                available(AvailableSpace::MaxContent, Some(f32::INFINITY)),
            ])
            .collect::<Vec<_>>();
        for (i, a) in kinds.iter().enumerate() {
            for (j, b) in kinds.iter().enumerate() {
                assert_eq!(
                    Identity::new(a, BOTH).matches(Identity::new(b, BOTH)),
                    i == j,
                    "{a:?} against {b:?}"
                );
            }
        }
    }

    #[test]
    fn another_mode_misses_and_keeps_previous_probes() {
        let mut c = NodeCache::default();
        c.put(&measure(1.0, None), &out(1.0), false, NONE);
        let other = LayoutInput {
            sizing_mode: SizingMode::ContentSize,
            ..measure(1.0, None)
        };
        assert!(c.get(&other).is_none());
        c.put(&other, &out(2.0), false, NONE);
        assert!(c.get(&measure(1.0, None)).is_some());
        assert!(c.get(&other).is_some());
    }

    /// Issue 1033: what moved between two final layouts, from what any
    /// parent reads (its size) to what none does (its scrollable overflow,
    /// which goes up through the overflow union). The answer kept past a
    /// clear is found as a hit is: for its question asked again in a form it
    /// answers (another parent size, read by nothing), not for another
    /// (review r1, F1).
    #[test]
    fn a_final_answer_moves_by_what_a_parent_reads_of_it() {
        let before = out(10.0);
        let mut overflow = before.clone();
        overflow.scrollable_overflow_rect.bottom = 40.0;
        assert_eq!(moved(&before, &overflow), Moved::Nothing);
        let mut last = before.clone();
        last.baselines.last = Some(9.0);
        assert_eq!(moved(&before, &last), Moved::Last);
        let mut first = last;
        first.baselines.first = Some(7.0);
        assert_eq!(moved(&before, &first), Moved::First);
        assert_eq!(moved(&before, &out(11.0)), Moved::Answer);
        let mut c = NodeCache::default();
        let asked = perform(10.0, 10.0, (100.0, 100.0));
        c.put(&asked, &before, false, NONE);
        c.clear();
        assert_eq!(c.final_answer(&asked), Some(&before));
        assert_eq!(c.final_answer(&perform(10.0, 10.0, (500.0, 100.0))), Some(&before));
        assert_eq!(c.final_answer(&perform(10.0, 12.0, (100.0, 100.0))), None);
    }

    /// A two-column grid 100 wide: `(offset, width)` of each column.
    fn grid(columns: [(f32, f32); 2]) -> std::sync::Arc<super::super::typed::Grid> {
        std::sync::Arc::new(super::super::typed::Grid::admitted(columns.to_vec()))
    }

    const A: [(f32, f32); 2] = [(0.0, 40.0), (40.0, 60.0)];
    const B: [(f32, f32); 2] = [(0.0, 70.0), (70.0, 30.0)];

    /// D468 A1: a table row's answers are keyed on its grid by value. A
    /// table asked at two widths in one pass writes two grids, and the row
    /// keeps an answer under each: going back to the first hits it, and
    /// nothing is evicted. An equal grid in another `Arc` has the same id.
    #[test]
    fn a_row_keeps_an_answer_per_grid() {
        let mut c = NodeCache::default();
        let (a, b) = (grid(A), grid(B));
        let asked = measure(100.0, Some(100.0));
        c.set_grid(Some(&a));
        c.put(&asked, &out(10.0), false, NONE);
        c.set_grid(Some(&b));
        assert!(c.get(&asked).is_none(), "an answer on grid a hit on grid b");
        c.put(&asked, &out(20.0), false, NONE);
        c.set_grid(Some(&grid(A)));
        assert_eq!(c.get(&asked).map(|h| h.output.size.height), Some(10.0));
        c.set_grid(Some(&b));
        assert_eq!(c.get(&asked).map(|h| h.output.size.height), Some(20.0));
        c.set_grid(None);
        assert!(c.get(&asked).is_none(), "a row out of its table hit a grid's answer");
    }

    /// The broken variant the table referees must catch: with the grid out
    /// of the key, the row hits the answer made on the other grid.
    #[test]
    fn unkeyed_grid_hits_the_other_grids_answer() {
        let old = set_grid_unkeyed(true);
        let mut c = NodeCache::default();
        let asked = measure(100.0, Some(100.0));
        c.set_grid(Some(&grid(A)));
        c.put(&asked, &out(10.0), false, NONE);
        c.set_grid(Some(&grid(B)));
        let hit = c.get(&asked).map(|h| h.output.size.height);
        set_grid_unkeyed(old);
        assert_eq!(hit, Some(10.0));
    }
}
