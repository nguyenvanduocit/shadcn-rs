//! Each node's layout cache, keyed by the inputs the node reads (ADR-0014).
//!
//! Taffy's own `Cache` compares a final layout's whole `parent_size`, so a
//! node that reads no percentage misses whenever its parent's size moves:
//! benchmark 5.2 saw one row growing 20 px rerun 5 000 sibling rows. An
//! entry here records which axes of the parent size the node read (its own
//! percentages, from its style), and matches on those only, as Ladybird's
//! `fc_run_cache` records what a run did not read. Known dimensions and
//! available space are keyed as Taffy keys them (a known dimension stands
//! for the available space on its axis, which it then makes irrelevant).
//! Taffy's repeated min- and max-content probes are memoized in up to
//! [`MEASURE_SLOTS`] size entries, replaced second-chance.
//!
//! Entries keep the whole input they answered, so a node whose content
//! changed can be laid out again for each of them and its new answers
//! compared with the old ([`NodeCache::take_check`]): when they agree, the
//! parent's results, built from them, stand.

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
enum Kind {
    Known,
    Definite,
    MinContent,
    MaxContent,
}

/// One axis of a key: its kind, and the size's exact bits (0 for min- and
/// max-content). Bits, not values: `-0.0` and `0.0`, or two NaNs of other
/// payloads, are different keys, so such a pair only misses (a node laid
/// out again), never answers for the other.
fn axis_key(known: Option<f32>, available: AvailableSpace) -> (Kind, u32) {
    match (known, available) {
        (Some(v), _) => (Kind::Known, v.to_bits()),
        (None, AvailableSpace::Definite(v)) => (Kind::Definite, v.to_bits()),
        (None, AvailableSpace::MinContent) => (Kind::MinContent, 0),
        (None, AvailableSpace::MaxContent) => (Kind::MaxContent, 0),
    }
}

/// Which of a node's inputs its answers read, beyond what the key always
/// compares (ADR-0014: an entry matches on what was read only).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Reads {
    /// The axes of its parent's size its own percentages read.
    pub parent: Size<bool>,
    /// An answer given with no known height reads the available height:
    /// whether it is definite, min- or max-content, and how much.
    pub available_height: bool,
    /// A width probe (`RequestedAxis::Horizontal`) reads the height it is
    /// given, known or available, in the sizing mode it is asked in (a
    /// node gives the flag of that mode, `Node::reads`: in its content
    /// size its own size, min and max are not read, so a ratio turns a
    /// known height into a width whatever width its style sets, issue 91).
    pub width_reads_height: bool,
    /// A baseline in a both-sizes answer depends on the proposed height.
    pub baseline_reads_height: bool,
    /// A size question at a known height above zero is answered with that
    /// height whatever its width (a typed container's `Exact` height; a
    /// leaf no min, max, padding or border of its own clamps): with a width
    /// that reads no height, the answer at that width and the height known
    /// is its answer (D372).
    pub known_height: bool,
}

impl Reads {
    /// Everything: what Taffy's own cache assumes, but the parent size,
    /// read on the axes `parent` says.
    #[must_use]
    #[cfg(any(test, feature = "testing"))]
    pub const fn all(parent: Size<bool>) -> Self {
        Self {
            parent,
            available_height: true,
            width_reads_height: true,
            baseline_reads_height: true,
            known_height: false,
        }
    }
}

/// Whether the cache answers a both-sizes question at a known height from
/// an answer at the same width (D372), for the referees: as built (`On`),
/// never (`Off`: the cold rebuild a generator judges by), or also on a
/// node whose width or baseline reads its height (`Broken`: the variant they must
/// catch). Per thread: a sequential schedule's.
#[cfg(any(test, feature = "testing"))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Precision {
    /// As built.
    On,
    /// Never: each such question runs.
    Off,
    /// Also where the width reads its height (a deliberately broken variant).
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

/// What an entry was computed from. Kinds and presence sit apart from the
/// bits they qualify, so the key stays 24 bytes (it is in every entry).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Key {
    space: [u32; 2],
    kind: [Kind; 2],
    /// The parent size's bits, 0 where it has none ([`Key::has_parent`]).
    parent: [u32; 2],
    has_parent: [bool; 2],
    /// Dimension definiteness, including the initial block basis of a content probe.
    definite: [bool; 2],
    /// 1 horizontal, 2 vertical, 3 both.
    axis: u8,
    /// A size probe (else a final layout).
    probe: bool,
}

const _: () = assert!(size_of::<Key>() == 24, "a key is in every cache entry");

/// Opaque store identity, for explaining an observed answer.
#[cfg(any(test, feature = "testing"))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TraceKey(Key, u8);

#[cfg(any(test, feature = "testing"))]
impl TraceKey {
    pub(super) fn observed(input: &LayoutInput) -> Self {
        Self(Key::of(input), mode_of(input))
    }
}

pub(super) struct Hit {
    pub output: LayoutOutput,
    #[cfg(any(test, feature = "testing"))]
    pub source: LayoutInput,
}

impl Key {
    fn of(input: &LayoutInput) -> Self {
        let k = input.known_dimensions;
        let a = input.available_space;
        let (w, h) = (axis_key(k.width, a.width), axis_key(k.height, a.height));
        let p = input.parent_size;
        Self {
            space: [w.1, h.1],
            kind: [w.0, h.0],
            parent: [p.width.map_or(0, f32::to_bits), p.height.map_or(0, f32::to_bits)],
            has_parent: [p.width.is_some(), p.height.is_some()],
            definite: [
                input.known_dimensions_are_definite.width || k.width.is_none(),
                super::ratio::block_definite(input),
            ],
            axis: match input.axis {
                RequestedAxis::Horizontal => 1,
                RequestedAxis::Vertical => 2,
                RequestedAxis::Both => 3,
            },
            probe: input.run_mode == RunMode::ComputeSize,
        }
    }

    /// Whether an entry under `self` answers a request under `want`, for a
    /// node whose answers read what `reads` says; `free`: this entry's
    /// answer was found not to read the available height.
    fn answers(&self, want: &Self, reads: Reads, free: bool) -> bool {
        self.same_width(want, reads) && self.answers_at_width(want, reads, free)
    }

    /// Whether a final layout kept under `self` answers a final layout
    /// asked under `want`: the one judgement of "the same question" a hit,
    /// [`NodeCache::has`] and [`NodeCache::final_answer`] share.
    #[inline]
    fn answers_final(&self, want: &Self, reads: Reads, free: bool) -> bool {
        self.answers(want, reads, free) && self.axis == 3
    }

    /// Whether an entry under `self` was asked at the width `want` is: its
    /// limit and kind, whether it is definite, and the parent's width where
    /// its percentages read it.
    #[inline]
    fn same_width(&self, want: &Self, reads: Reads) -> bool {
        self.space[0] == want.space[0]
            && self.kind[0] == want.kind[0]
            && self.definite[0] == want.definite[0]
            && (!reads.parent.width || (self.parent[0] == want.parent[0] && self.has_parent[0] == want.has_parent[0]))
    }

    /// [`Key::answers`] for an entry at `want`'s width ([`Key::same_width`]).
    #[inline]
    fn answers_at_width(&self, want: &Self, reads: Reads, free: bool) -> bool {
        let space = |i: usize| self.space.get(i) == want.space.get(i) && self.kind.get(i) == want.kind.get(i);
        let parent =
            |i: usize| self.parent.get(i) == want.parent.get(i) && self.has_parent.get(i) == want.has_parent.get(i);
        if !(self.axis == 3 || self.axis == want.axis) {
            return false;
        }
        // A width probe of a node whose width reads no height: any height
        // it is given gives the same width.
        if want.probe && want.axis == 1 && !reads.width_reads_height {
            return true;
        }
        // An available height unused for size can still move the line.
        let height = if (free || !reads.available_height)
            && (want.axis != 3 || !reads.baseline_reads_height)
            && self.kind[1] != Kind::Known
            && want.kind[1] != Kind::Known
        {
            true
        } else {
            space(1)
        };
        height && self.definite[1] == want.definite[1] && (!reads.parent.height || parent(1))
    }
}

/// The height a both-sizes size question at a known height above zero is
/// answered with from an answer at its width, without a run (D372), on a
/// node whose width and baseline offsets ignore height (D430) and
/// whose answer has the height it is given: that height. `None` for any
/// other question or node.
#[inline]
fn known_height(want: &Key, reads: Reads) -> Option<f32> {
    if !(reads.known_height && want.axis == 3 && want.kind[1] == Kind::Known && want.probe) {
        return None;
    }
    let height = f32::from_bits(want.space[1]);
    #[cfg(any(test, feature = "testing"))]
    let independent = match PRECISION.get() {
        Precision::On => !reads.width_reads_height && !reads.baseline_reads_height,
        Precision::Off => false,
        Precision::Broken => true,
    };
    #[cfg(not(any(test, feature = "testing")))]
    let independent = !reads.width_reads_height && !reads.baseline_reads_height;
    (height > 0.0 && independent).then_some(height)
}

/// The inputs an entry's key leaves out, the same for every entry (as
/// Taffy's `CacheMode`): the sizing mode and which vertical margins collapse.
fn mode_of(input: &LayoutInput) -> u8 {
    let mut m = 0;
    if input.sizing_mode == SizingMode::InherentSize {
        m |= 1;
    }
    if input.vertical_margins_are_collapsible.start {
        m |= 2;
    }
    if input.vertical_margins_are_collapsible.end {
        m |= 4;
    }
    m
}

/// An answer the node gave, and what it was asked.
#[derive(Clone, Debug)]
pub struct Answer<T = LayoutOutput> {
    /// Constraints under which the cached result was computed.
    pub input: LayoutInput,
    /// Result reusable for the corresponding layout input.
    pub output: T,
    /// It was laid out in its parent's block formatting context.
    pub in_flow: bool,
    /// The algorithm that gave it found it read no available height (a
    /// grid whose rows came out the same under any).
    pub free_height: bool,
}

/// What a size question's answer is: its size, and the margins a block
/// hands its parent with it (the sets that collapse at its top and bottom,
/// and whether they collapse through it). Taffy's cache keeps the size
/// alone, so it rebuilds a hit with `from_outer_size` and cannot keep an
/// answer that carries margins (its cache.rs:320-330); such an answer then
/// ran again at each ask, and a batched one at the parent's turn too
/// (issue 95). Kept whole, every size answer is kept, as a final layout's
/// already is. Both baselines are part of the answer. Overflow belongs to placement.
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

    /// Whether no margins collapse at its top or bottom.
    fn margin_free(&self) -> bool {
        self.top_margin == CollapsibleMarginSet::ZERO && self.bottom_margin == CollapsibleMarginSet::ZERO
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
    mode: u8,
    // An invalidated final answer stays available for outcome comparison only.
    layout: Option<(Key, Answer)>,
    layout_valid: bool,
    sizes: Vec<(Key, Probe)>,
    previous_sizes: Vec<(Key, Probe)>,
    /// Which of `sizes` were used since the replacing hand last passed them.
    used: u32,
    hand: usize,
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
    proposal: Option<BudgetQuestion>,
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
    axis: u8,
    parent: [Option<u32>; 2],
    definite: [bool; 2],
}

#[cfg(all(debug_assertions, any(test, feature = "testing")))]
impl BudgetQuestion {
    fn from_limits(p: &LayoutInput) -> Self {
        let width = axis_key(p.known_dimensions.width, p.available_space.width);
        let height = axis_key(p.known_dimensions.height, p.available_space.height);
        Self {
            mode: p.sizing_mode,
            kind: [width.0, height.0],
            space: [width.1, height.1],
            axis: match p.axis {
                RequestedAxis::Horizontal => 1,
                RequestedAxis::Vertical => 2,
                RequestedAxis::Both => 3,
            },
            parent: [p.parent_size.width, p.parent_size.height].map(|v| v.map(f32::to_bits)),
            definite: [
                p.known_dimensions.width.is_none() || p.known_dimensions_are_definite.width,
                super::ratio::block_definite(p),
            ],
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
                let key = BudgetQuestion::from_limits(input);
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
        let _ = (&self, input);
    }

    /// Note the height a run of its algorithm for `input` answered: kept
    /// for a measure (not a probe at its min-content, not a layout), where
    /// [`Passes::record`] keeps its key.
    pub fn answered(&mut self, input: &LayoutInput, height: f32) {
        #[cfg(debug_assertions)]
        if input.run_mode == RunMode::ComputeSize
            && !(input.known_dimensions.width.is_none() && input.available_space.width == AvailableSpace::MinContent)
        {
            let key = BudgetQuestion::from_limits(input);
            if let Some(at) = self.keys.iter().position(|k| *k == Some(key))
                && let Some(a) = self.answers.get_mut(at)
            {
                *a = Some(height.to_bits());
            }
        }
        #[cfg(not(debug_assertions))]
        let _ = (&self, input, height);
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
                proposal: (widths && k.axis == 3).then(|| {
                    let mut key = *k;
                    // A zero height can change collapse-through. D372
                    // derives positive known heights only.
                    if !heights && key.kind[1] == Kind::Known && f32::from_bits(key.space[1]) > 0.0 {
                        key.kind[1] = Kind::MaxContent;
                        key.space[1] = 0;
                        key.definite[1] = true;
                    }
                    key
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
        let key = Key::of(input);
        !self.lost
            && self.intrinsic.is_empty()
            && self
                .sizes
                .iter()
                .all(|(k, a)| *k == key && mode_of(&a.input) == mode_of(input))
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

    #[cfg(any(test, feature = "testing"))]
    pub(super) fn evict_sizes(&mut self) {
        self.sizes.clear();
        self.used = 0;
        self.hand = 0;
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
    pub fn clear(&mut self) {
        self.intrinsic.clear();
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

    /// Note an answer given without being kept.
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
            [(a, _), (b, _)] => a.axis == b.axis,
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
        let covered = |key: &Key, probe: &Probe| {
            self.layout_valid
                && self.layout.as_ref().is_some_and(|(k, layout)| {
                    key.axis == 3
                        && *key == (Key { probe: true, ..*k })
                        && mode_of(&probe.input) == mode_of(&layout.input)
                        && probe.in_flow == layout.in_flow
                        && (!probe.free_height || layout.free_height)
                        && probe.output == SizeAnswer::of(&layout.output)
                })
        };
        let mut out: Vec<Answer> = self
            .sizes
            .iter()
            .filter(|(k, a)| !covered(k, a))
            .map(|(_, a)| Answer {
                input: a.input,
                output: a.output.output(),
                in_flow: a.in_flow,
                free_height: a.free_height,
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
            self.layout = Some((Key::of(&answer.input), answer));
        }
    }

    /// The final layout it gave for `input` (as its own algorithm reads
    /// it), kept past a clear: the answer its parent used, which a relayout
    /// boundary laid out alone is judged against ([`moved`]). Found as a
    /// hit is ([`Key::answers_final`]), so a question its parent asked again
    /// in another form the entry answers (a resize it reads nothing of)
    /// finds it (review r1, F1).
    pub(super) fn final_answer(&self, input: &LayoutInput, reads: Reads) -> Option<&LayoutOutput> {
        if mode_of(input) != self.mode {
            return None;
        }
        let want = Key::of(input);
        self.layout
            .as_ref()
            .filter(|(k, a)| {
                k.answers_final(&want, reads, a.free_height)
                    // r1's broken variant also found it by its exact input.
                    && (!boundary_whole_answer() || a.input == *input)
            })
            .map(|(_, a)| &a.output)
    }

    /// Compare a miss to the previous final layout or the matching size
    /// probe. Retired answers never take part in cache lookup.
    pub(super) fn same_output(&self, input: &LayoutInput, output: &LayoutOutput, reads: Reads) -> bool {
        match input.run_mode {
            RunMode::PerformLayout => self.layout.as_ref().is_some_and(|(_, a)| a.output == *output),
            RunMode::ComputeSize => {
                let key = Key::of(input);
                self.sizes
                    .iter()
                    .chain(&self.previous_sizes)
                    .find(|(k, a)| mode_of(&a.input) == mode_of(input) && k.answers(&key, reads, a.free_height))
                    .is_some_and(|(_, a)| a.output == SizeAnswer::of(output))
            }
            RunMode::PerformHiddenLayout => false,
        }
    }

    /// Whether it holds a result for `input` (nothing marked used).
    pub fn has(&self, input: &LayoutInput, reads: Reads) -> bool {
        if mode_of(input) != self.mode {
            return false;
        }
        let want = Key::of(input);
        match input.run_mode {
            RunMode::PerformLayout => self
                .layout
                .as_ref()
                .is_some_and(|(k, a)| self.placed && k.answers_final(&want, reads, a.free_height)),
            RunMode::ComputeSize => {
                self.matching_layout(&want, reads).is_some()
                    || self.sizes.iter().any(|(k, a)| k.answers(&want, reads, a.free_height))
                    || self.at_known_height(&want, reads).is_some()
            }
            RunMode::PerformHiddenLayout => false,
        }
    }

    /// A placement carries the complete measure at the same proposal.
    fn matching_layout(&self, want: &Key, reads: Reads) -> Option<&Answer> {
        let (k, a) = self.layout.as_ref()?;
        (self.layout_valid && k.answers_final(want, reads, a.free_height)).then_some(a)
    }

    /// The answer to `want`, a size question no entry answers, from an
    /// entry at its width (D372): where [`known_height`] gives the height,
    /// the first complete entry at its width, including the baselines.
    /// Where it is, and the answer's
    /// size. Its first test inline, the rest out of line.
    #[inline]
    fn at_known_height(&self, want: &Key, reads: Reads) -> Option<(usize, Size<f32>)> {
        if !(want.axis == 3 && want.kind[1] == Kind::Known && reads.known_height) {
            return None;
        }
        self.width_at_known_height(want, reads)
    }

    /// [`NodeCache::at_known_height`] past its first test.
    #[inline(never)]
    fn width_at_known_height(&self, want: &Key, reads: Reads) -> Option<(usize, Size<f32>)> {
        let height = known_height(want, reads)?;
        // Only from an entry with no margins: the nodes this is asked of (a
        // typed container, a leaf: `Node::heights_read`) answer none, and
        // at a height above zero nothing collapses through them, which is
        // the answer `LayoutOutput::from_outer_size` builds. One that did
        // carry margins runs (review L2-COUNTS-B r1, B4).
        let at = self
            .sizes
            .iter()
            .position(|(k, a)| k.same_width(want, reads) && k.axis == 3 && a.output.margin_free())?;
        let (_, a) = self.sizes.get(at)?;
        Some((
            at,
            Size {
                width: a.output.size.width,
                height,
            },
        ))
    }

    /// [`NodeCache::at_known_height`]'s answer, marked used and kept as a
    /// run's answer would be: the answers checked after a change are every
    /// one it gave.
    #[inline]
    fn answer_at_known_height(&mut self, input: &LayoutInput, want: &Key, reads: Reads) -> Option<Hit> {
        let (at, size) = self.at_known_height(want, reads)?;
        let entry = &self.sizes.get(at)?.1;
        let in_flow = entry.in_flow;
        #[cfg(any(test, feature = "testing"))]
        let source = entry.input;
        let mut output = entry.output.output();
        output.size = size;
        output.margins_can_collapse_through = false;
        self.mark(at);
        self.store(input, &output, in_flow, false);
        Some(Hit {
            output,
            #[cfg(any(test, feature = "testing"))]
            source,
        })
    }

    /// Whether the result cached for `input` was found to read no available
    /// height ([`Answer::free_height`]).
    pub fn is_free(&self, input: &LayoutInput, reads: Reads) -> bool {
        let want = Key::of(input);
        match input.run_mode {
            RunMode::PerformLayout => self
                .layout
                .as_ref()
                .is_some_and(|(k, a)| self.placed && k.answers_final(&want, reads, a.free_height) && a.free_height),
            RunMode::ComputeSize => self
                .sizes
                .iter()
                .find(|(k, a)| k.answers(&want, reads, a.free_height))
                .map(|(_, a)| a.free_height)
                .unwrap_or_else(|| self.matching_layout(&want, reads).is_some_and(|a| a.free_height)),
            RunMode::PerformHiddenLayout => false,
        }
    }

    /// The result cached for `input`, for a node whose answers read what `reads` says.
    pub(super) fn get(&mut self, input: &LayoutInput, reads: Reads) -> Option<Hit> {
        if mode_of(input) != self.mode {
            return None;
        }
        let want = Key::of(input);
        match input.run_mode {
            RunMode::PerformLayout => self
                .layout
                .as_ref()
                .filter(|(k, a)| self.placed && k.answers_final(&want, reads, a.free_height))
                .map(|(_, a)| Hit {
                    output: a.output.clone(),
                    #[cfg(any(test, feature = "testing"))]
                    source: a.input,
                }),
            RunMode::ComputeSize => {
                if let Some(found) = self
                    .sizes
                    .iter()
                    .position(|(k, a)| k.answers(&want, reads, a.free_height))
                {
                    self.mark(found);
                    return self.sizes.get(found).map(|(_, a)| Hit {
                        output: a.output.output(),
                        #[cfg(any(test, feature = "testing"))]
                        source: a.input,
                    });
                }
                if let Some(a) = self.matching_layout(&want, reads) {
                    return Some(Hit {
                        output: SizeAnswer::of(&a.output).output(),
                        #[cfg(any(test, feature = "testing"))]
                        source: a.input,
                    });
                }
                // Only on a miss, before a run (D372): a hit pays nothing.
                self.answer_at_known_height(input, &want, reads)
            }
            RunMode::PerformHiddenLayout => None,
        }
    }

    /// Keep `output` as the answer to `input`; `free_height`: the algorithm
    /// found it read no available height ([`Answer::free_height`]).
    pub fn store(&mut self, input: &LayoutInput, output: &LayoutOutput, in_flow: bool, free_height: bool) {
        if input.run_mode == RunMode::PerformHiddenLayout {
            return;
        }
        let mode = mode_of(input);
        if mode != self.mode {
            let had = !self.is_empty();
            // What its leaf measured does not depend on the sizing mode
            // (the same content, the same width): the answers a parent's
            // pair measure kept stand.
            let measures = self.measures;
            let intrinsic = std::mem::take(&mut self.intrinsic);
            self.clear();
            self.intrinsic = intrinsic;
            self.measures = measures;
            self.lost = had;
            self.mode = mode;
        }
        let key = Key::of(input);
        match input.run_mode {
            RunMode::PerformLayout => {
                if self.layout_valid && self.layout.as_ref().is_some_and(|(k, _)| *k != key) {
                    self.lost = true;
                }
                self.serial = self.serial.wrapping_add(1);
                self.placed = true;
                self.layout_valid = true;
                self.layout = Some((
                    key,
                    Answer {
                        input: *input,
                        output: output.clone(),
                        in_flow,
                        free_height,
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
                    output: SizeAnswer::of(output),
                    in_flow,
                    free_height,
                };
                if let Some(at) = self.sizes.iter().position(|(k, _)| *k == key) {
                    if let Some(slot) = self.sizes.get_mut(at) {
                        slot.1 = answer;
                    }
                    self.mark(at);
                    return;
                }
                if self.sizes.len() < MEASURE_SLOTS {
                    if self.sizes.capacity() == 0 {
                        self.sizes.reserve_exact(4);
                    }
                    self.sizes.push((key, answer));
                    let at = self.sizes.len().saturating_sub(1);
                    self.mark(at);
                    return;
                }
                // Second chance: pass over the entries used since the hand last
                // came by, clearing their marks, and replace the first unused one.
                while self.is_marked(self.hand) {
                    self.unmark(self.hand);
                    self.hand = (self.hand.saturating_add(1)) % MEASURE_SLOTS;
                }
                let at = self.hand;
                if let Some(slot) = self.sizes.get_mut(at) {
                    *slot = (key, answer);
                }
                self.lost = true;
                self.mark(at);
                self.hand = (self.hand.saturating_add(1)) % MEASURE_SLOTS;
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

    const NONE: Reads = Reads::all(Size {
        width: false,
        height: false,
    });
    const BOTH: Reads = Reads::all(Size {
        width: true,
        height: true,
    });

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
    fn baseline_key_keeps_available_height_even_when_size_is_free() {
        let mut cache = NodeCache::default();
        let p = measure(80.0, None);
        let mut other = p;
        other.available_space.height = AvailableSpace::Definite(20.0);
        let reads = Reads {
            available_height: false,
            width_reads_height: false,
            baseline_reads_height: true,
            ..NONE
        };
        cache.store(&p, &out(8.0), false, true);
        assert!(cache.get(&other, reads).is_none());
        assert!(
            cache
                .get(
                    &other,
                    Reads {
                        baseline_reads_height: false,
                        ..reads
                    }
                )
                .is_some()
        );
    }

    #[test]
    fn baseline_measure_reuses_a_matching_layout() {
        let mut cache = NodeCache::default();
        let mut input = perform(20.0, 20.0, (40.0, 40.0));
        let mut output = out(20.0);
        output.baselines.first = Some(5.0);
        output.baselines.last = Some(15.0);
        cache.store(&input, &output, true, false);
        input.run_mode = RunMode::ComputeSize;
        assert_eq!(
            cache.get(&input, BOTH).map(|h| h.output.baselines),
            Some(output.baselines)
        );
        input.parent_size.height = Some(30.0);
        assert!(cache.get(&input, BOTH).is_none());
    }

    #[test]
    fn a_node_that_reads_no_percentage_keeps_its_layout_when_its_parent_grows() {
        let mut c = NodeCache::default();
        c.store(&perform(100.0, 20.0, (100.0, 5000.0)), &out(1.0), false, false);
        assert!(c.get(&perform(100.0, 20.0, (100.0, 5020.0)), NONE).is_some());
        assert!(c.get(&perform(100.0, 20.0, (100.0, 5020.0)), BOTH).is_none());
        assert!(c.get(&perform(101.0, 20.0, (100.0, 5000.0)), NONE).is_none());
    }

    #[test]
    fn more_probes_than_slots_keep_the_ones_used_since() {
        let mut c = NodeCache::default();
        for i in 0..MEASURE_SLOTS {
            c.store(
                &measure(f32::from(u16::try_from(i).unwrap()), None),
                &out(1.0),
                false,
                false,
            );
        }
        assert!(c.get(&measure(3.0, None), NONE).is_some());
        c.store(&measure(100.0, None), &out(2.0), false, false);
        c.store(&measure(101.0, None), &out(2.0), false, false);
        assert!(c.get(&measure(100.0, None), NONE).is_some());
        assert_eq!(c.sizes.len(), MEASURE_SLOTS);
    }

    #[test]
    fn baseline_verification_defers_historical_widths_to_the_parent() {
        let mut c = NodeCache::default();
        for width in [374.0, 274.0] {
            c.store(&measure(width, None), &out(width), false, false);
        }
        assert!(c.take_check().is_none());
        assert!(c.is_empty());
    }

    #[test]
    fn the_answers_are_checked_only_while_all_are_kept() {
        let mut c = NodeCache::default();
        c.store(&measure(1.0, None), &out(1.0), false, false);
        c.store(&perform(1.0, 1.0, (1.0, 1.0)), &out(1.0), false, false);
        assert_eq!(c.take_check().map(|a| a.len()), Some(2));
        assert!(c.is_empty());
        c.store(&perform(1.0, 1.0, (1.0, 1.0)), &out(1.0), false, false);
        c.store(&perform(2.0, 1.0, (1.0, 1.0)), &out(1.0), false, false);
        assert!(c.take_check().is_none(), "the first final layout was replaced");
        for i in 0..=MEASURE_SLOTS {
            c.store(
                &measure(f32::from(u16::try_from(i).unwrap()), None),
                &out(1.0),
                false,
                false,
            );
        }
        assert!(c.take_check().is_none(), "a probe was replaced");
    }

    #[test]
    fn an_answer_that_reads_no_available_height_serves_every_one() {
        let free = Reads {
            available_height: false,
            ..NONE
        };
        let probe = |height: AvailableSpace| LayoutInput {
            axis: RequestedAxis::Vertical,
            available_space: Size {
                width: AvailableSpace::Definite(100.0),
                height,
            },
            ..measure(100.0, None)
        };
        let mut c = NodeCache::default();
        c.store(&probe(AvailableSpace::MinContent), &out(1.0), false, false);
        assert!(c.get(&probe(AvailableSpace::MaxContent), free).is_some());
        assert!(c.get(&probe(AvailableSpace::Definite(24.0)), free).is_some());
        assert!(c.get(&probe(AvailableSpace::MaxContent), NONE).is_none());
        let known = LayoutInput {
            known_dimensions: Size {
                width: Some(100.0),
                height: Some(24.0),
            },
            ..probe(AvailableSpace::MinContent)
        };
        assert!(c.get(&known, free).is_none(), "a known height is read");
    }

    #[test]
    fn a_width_that_reads_no_height_serves_every_height() {
        let free = Reads {
            available_height: false,
            width_reads_height: false,
            ..NONE
        };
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
        c.store(&width(None, AvailableSpace::MaxContent), &out(1.0), false, false);
        assert!(
            c.get(&width(Some(20.0), AvailableSpace::Definite(20.0)), free)
                .is_some()
        );
        assert!(
            c.get(&width(Some(20.0), AvailableSpace::Definite(20.0)), NONE)
                .is_none()
        );
        let height = LayoutInput {
            axis: RequestedAxis::Vertical,
            ..width(None, AvailableSpace::MaxContent)
        };
        assert!(c.get(&height, free).is_none(), "a width probe answers no height probe");
    }

    #[test]
    fn an_unplaced_final_layout_answers_no_final_layout_but_is_still_checked() {
        let mut c = NodeCache::default();
        let input = perform(100.0, 20.0, (100.0, 20.0));
        c.store(&input, &out(1.0), false, false);
        let serial = c.serial();
        assert!(c.get(&input, NONE).is_some());
        c.unplace();
        assert_ne!(c.serial(), serial, "a memo of the final layout misses too");
        assert!(c.get(&input, NONE).is_none());
        assert!(!c.has(&input, NONE) && !c.has_layout());
        assert_eq!(c.take_check().map(|a| a.len()), Some(1));
        c.store(&input, &out(1.0), false, false);
        assert!(c.get(&input, NONE).is_some(), "laid out again, it is placed");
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
        c.store(&measure(1.5, None), &out(1.0), false, false);
        assert!(c.get(&measure(1.5, None), BOTH).is_some());
        assert!(c.get(&available(AvailableSpace::Definite(-1.0), None), BOTH).is_none());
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
                assert_eq!(Key::of(a) == Key::of(b), i == j, "{a:?} against {b:?}");
            }
        }
    }

    #[test]
    fn another_mode_misses_and_storing_under_it_drops_the_rest() {
        let mut c = NodeCache::default();
        c.store(&measure(1.0, None), &out(1.0), false, false);
        let other = LayoutInput {
            sizing_mode: SizingMode::ContentSize,
            ..measure(1.0, None)
        };
        assert!(c.get(&other, NONE).is_none());
        c.store(&other, &out(2.0), false, false);
        assert!(c.get(&measure(1.0, None), NONE).is_none());
        assert!(c.get(&other, NONE).is_some());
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
        c.store(&asked, &before, false, false);
        c.clear();
        assert_eq!(c.final_answer(&asked, NONE), Some(&before));
        assert_eq!(
            c.final_answer(&perform(10.0, 10.0, (500.0, 100.0)), NONE),
            Some(&before)
        );
        assert_eq!(c.final_answer(&perform(10.0, 12.0, (100.0, 100.0)), NONE), None);
    }
}
