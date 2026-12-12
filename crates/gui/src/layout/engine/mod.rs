//! The retained layout tree (ADR-0014): nodes kept across frames, laid out
//! by Taffy's algorithms through its low-level traits, each node holding its
//! own cache, and only what changed laid out again.
//!
//! - **Ownership is the island.** A node owns its children (`Vec<Node>`),
//!   so any set of disjoint subtrees can be borrowed `&mut` at once, which
//!   is what lets layout run in parallel in safe Rust, with no lock or
//!   atomic per node. Taffy's algorithms see one node and its children at a
//!   time (`TraversePartialTree`): a node's id is its index in its parent,
//!   [`SELF`] the node itself, and out-of-flow descendants bubbling up from
//!   a child get ids of their own in the node's `foreign` table.
//! - **Style through traits.** A node's style type implements Taffy's style
//!   traits ([`NodeStyle`]); nothing is converted to `taffy::Style`.
//! - **Cache keyed by what was read** ([`cache::NodeCache`]).
//! - **Relayout boundaries by Flutter's rule.** A parent that, since its
//!   cache was last cleared, asked a child only for a final layout at a size
//!   it fixed (both known dimensions, no baseline) never used the child's
//!   content. A change inside such a child then lays the child out alone
//!   with that input, and goes no further up ([`Node::settle`]) unless its
//!   answer differs from the one the parent used in a part the parent read
//!   (its first baseline: issue 1033, `cache::moved`). Whether it
//!   holds is decided from what the algorithms did, each layout, not from
//!   style, so a wrong boundary cannot be declared.
//! - **Parallel.** Dirty boundaries lay out as parallel jobs, shallowest
//!   first; and when a parent's algorithm asks one of many alike children
//!   for something no cache holds, the same question is put to all of them
//!   at once on the pool (siblings in a list or table are asked the same).
//!   Every result is a pure function of the subtree and its input, so the
//!   layout is bit-identical whatever the thread count or job order
//!   ([`Schedule`]).

pub(crate) mod attr;
mod axes;
mod balance;
mod block;
pub mod cache;
#[cfg(test)]
mod cache_precision_tests;
pub mod calc;
mod flex;
mod flex_item;
mod grid;
mod inline;
mod intrinsic;
mod leaf;
mod overflow;
#[cfg(test)]
mod position_tests;
mod ratio;
mod row;
mod sizing;
mod stack;
#[cfg(any(test, feature = "testing"))]
mod trace;
#[cfg(any(test, feature = "testing"))]
pub use trace::{Question, QuestionKind, TraceVariant, cold_answer, same_request, trace_ask};
pub mod typed;

#[cfg(any(test, feature = "testing"))]
pub use cache::{
    Bound, Precision, ROOT_FINITE_CEILING, ROOT_WIDTHS, STRICT_MEASURES, set_boundary_size_only,
    set_boundary_whole_answer, set_drop_margin_answers, set_precision,
};
#[cfg(any(test, feature = "testing"))]
pub use cache::{Passes, TraceKey};
#[cfg(any(test, feature = "testing"))]
pub use flex::set_layout_baseline_probe;
pub use leaf::Measured;
#[cfg(any(test, feature = "testing"))]
pub use leaf::compute as compute_leaf;
#[cfg(any(test, feature = "testing"))]
pub use ratio::set_layout_ratio_probe;
#[cfg(test)]
pub(crate) use ratio::test_ratio;
pub use ratio::{Ratio, StyleView};
#[cfg(any(test, feature = "testing"))]
pub use stack::set_memo_min;
#[cfg(any(test, feature = "testing"))]
pub use typed::{Align, Anchor, Child, Edge, Lay, LineKind, MAX_WEIGHT, Offset, Place, Slot, SlotMut, weight};
pub use typed::{Item, Typed};
#[cfg(any(test, feature = "testing"))]
pub use typed::{check_passes, check_passes_split};

use taffy::{
    AvailableSpace, BlockContainerStyle, BlockItemStyle, CacheTree, CheapCloneStr, CoreStyle, Display,
    FlexboxContainerStyle, FlexboxItemStyle, GridContainerStyle, GridItemStyle, Layout, LayoutContainingBlock,
    LayoutGridContainer, LayoutInput, LayoutOutput, LayoutPartialTree, NodeId, OofItemStyle, RunMode, Size,
    TraversePartialTree,
};

use block::{BlockContext, BlockFormattingContext};
use cache::NodeCache;

/// A node's own id in its view.
pub const SELF: u64 = u64::MAX;
/// Ids from here on name out-of-flow descendants a child passed up.
const FOREIGN: u64 = 1 << 48;

/// What Taffy reads a node's style through.
pub trait NodeStyle: Sized + PartialEq + 'static {
    /// Identifier type shared by the node's CSS grid names.
    type Ident: CheapCloneStr + Send + Sync;
    /// Borrowed style exposing the layout properties of this node to Taffy.
    type Ref<'a>: CoreStyle<CustomIdent = Self::Ident>
        + BlockContainerStyle
        + BlockItemStyle
        + FlexboxContainerStyle
        + FlexboxItemStyle
        + GridContainerStyle
        + GridItemStyle
        + OofItemStyle
    where
        Self: 'a;

    /// Borrow this node's current layout properties.
    fn view(&self) -> StyleView<Self::Ref<'_>>;
    /// Which algorithm lays its children out.
    fn display(&self) -> Display;
    /// Whether an intrinsic width treats this node's content as empty.
    fn width_ignores_content(&self) -> bool {
        false
    }
    /// Which axes of its parent's size its own percentages read.
    fn reads_parent(&self) -> Size<bool>;
    /// Whether, as a container, it aligns its children on their baselines,
    /// or, as an item, it is aligned on its own.
    fn baseline(&self) -> bool;
    /// The value of a `calc()` handle this style type made.
    fn calc(handle: *const (), basis: f32) -> f32;

    /// Run `run` on each node of `groups`: on the calling thread by default
    /// (a style that may not leave its thread), else each group on the
    /// layout pool with [`parallel`]. Results are summed either way.
    ///
    /// Sealed (issue 100): its [`Token`] is one only this crate names, so
    /// no style outside it overrides or calls it (an override that skipped
    /// a group would leave its nodes unlaid). A style outside the crate
    /// keeps this default; overriding it does not compile:
    ///
    /// ```compile_fail,E0050
    /// use gui::layout::engine::{Job, Measure, Node, NodeStyle, Stats};
    /// #[derive(PartialEq)]
    /// struct Mine(taffy::Style<String>);
    /// impl NodeStyle for Mine {
    ///     type Ident = String;
    ///     type Ref<'a> = &'a taffy::Style<String>;
    ///     fn view(&self) -> gui::layout::engine::StyleView<&taffy::Style<String>> { self.0.view() }
    ///     fn display(&self) -> taffy::Display { self.0.display }
    ///     fn reads_parent(&self) -> taffy::Size<bool> { taffy::Size { width: false, height: false } }
    ///     fn baseline(&self) -> bool { false }
    ///     fn calc(_: *const (), _: f32) -> f32 { 0.0 }
    ///     fn run_jobs<L: Measure>(_: &mut [Vec<&mut Node<Self, L>>], _: &mut L::Cx, _: &Job<'_, Self, L>) -> Stats {
    ///         Stats::default()
    ///     }
    /// }
    /// ```
    ///
    /// The same style without the override compiles:
    ///
    /// ```
    /// use gui::layout::engine::NodeStyle;
    /// #[derive(PartialEq)]
    /// struct Mine(taffy::Style<String>);
    /// impl NodeStyle for Mine {
    ///     type Ident = String;
    ///     type Ref<'a> = &'a taffy::Style<String>;
    ///     fn view(&self) -> gui::layout::engine::StyleView<&taffy::Style<String>> { self.0.view() }
    ///     fn display(&self) -> taffy::Display { self.0.display }
    ///     fn reads_parent(&self) -> taffy::Size<bool> { taffy::Size { width: false, height: false } }
    ///     fn baseline(&self) -> bool { false }
    ///     fn calc(_: *const (), _: f32) -> f32 { 0.0 }
    /// }
    /// ```
    fn run_jobs<L: Measure>(
        groups: &mut [Vec<&mut Node<Self, L>>],
        cx: &mut L::Cx,
        run: &Job<'_, Self, L>,
        _: Token,
    ) -> Stats {
        let mut stats = Stats::default();
        for job in groups.iter_mut().flatten() {
            stats.add(run(job, cx));
        }
        stats
    }

    /// Run `plan` on each of `chunks`, a container's planning step
    /// (ADR-0039, amended by D098): on the calling thread by default (a
    /// style that may not leave its thread), else on the layout pool with
    /// [`plan_parallel`]. Planning runs no layout, so the outcome is the
    /// same either way.
    ///
    /// Sealed as [`NodeStyle::run_jobs`] is (issue 100: an override that
    /// skipped or reordered chunks would leave items unplanned); overriding
    /// it does not compile:
    ///
    /// ```compile_fail,E0050
    /// use gui::layout::engine::{Measure, NodeStyle, PlanChunk};
    /// #[derive(PartialEq)]
    /// struct Mine(taffy::Style<String>);
    /// impl NodeStyle for Mine {
    ///     type Ident = String;
    ///     type Ref<'a> = &'a taffy::Style<String>;
    ///     fn view(&self) -> gui::layout::engine::StyleView<&taffy::Style<String>> { self.0.view() }
    ///     fn display(&self) -> taffy::Display { self.0.display }
    ///     fn reads_parent(&self) -> taffy::Size<bool> { taffy::Size { width: false, height: false } }
    ///     fn baseline(&self) -> bool { false }
    ///     fn calc(_: *const (), _: f32) -> f32 { 0.0 }
    ///     fn plan_jobs<'a, L: Measure, I: Send, C: Sync>(
    ///         _: &mut [PlanChunk<'a, Self, L, I, C>],
    ///         _: fn(&mut PlanChunk<'a, Self, L, I, C>),
    ///     ) {
    ///     }
    /// }
    /// ```
    fn plan_jobs<'a, L: Measure, I: Send, C: Sync>(
        chunks: &mut [PlanChunk<'a, Self, L, I, C>],
        plan: fn(&mut PlanChunk<'a, Self, L, I, C>),
        _: Token,
    ) {
        for chunk in chunks {
            plan(chunk);
        }
    }
}

/// The seal on [`NodeStyle`]'s scheduling hooks (issue 100).
mod seal {
    /// The last argument of [`super::NodeStyle::run_jobs`] and
    /// [`super::NodeStyle::plan_jobs`]: a value only this crate makes and
    /// names (the type is public in a private module, as std's sealed
    /// methods have it), so a style outside the crate can neither override
    /// those methods nor call them.
    #[derive(Clone, Copy, Debug)]
    pub struct Token(pub(in crate::layout) ());
}

pub(crate) use seal::Token;

/// The token that lets this crate call [`NodeStyle`]'s sealed hooks.
pub(crate) const TOKEN: Token = Token(());

/// One parallel job: lay out a node with a thread's measuring context.
pub type Job<'a, S, L> = dyn Fn(&mut Node<S, L>, &mut <L as Measure>::Cx) -> Stats + Sync + 'a;

/// One chunk of a container's planning step (ADR-0039, amended by D098):
/// a run of its children and the slots of the same run of the items it
/// resolves for them and of the questions it will put to them, plus what
/// every chunk shares, read-only. A job reads its children's styles and
/// cache generations and writes only its own slots: it runs no layout or
/// measure, takes no measuring context and changes no node (the children
/// come `&mut` only because a node may be sent, not shared, between
/// threads).
pub struct PlanChunk<'a, S: NodeStyle, L, I, C> {
    pub(crate) children: &'a mut [Node<S, L>],
    pub(crate) items: &'a mut [I],
    pub(crate) asks: &'a mut [[Option<LayoutInput>; 2]],
    pub(crate) shared: &'a C,
    /// Every child of the chunk is one the container takes (else the
    /// chunk stops at the first that is not).
    pub(crate) taken: bool,
}

/// Run `plan` on each of `chunks` on the layout pool ([`NodeStyle::plan_jobs`]
/// for a style that can move between threads): here, in order, where
/// [`parallel`] would run its groups here (on a pool thread, in a cold
/// frame).
pub fn plan_parallel<T: Send>(chunks: &mut [T], plan: fn(&mut T)) {
    use rayon::prelude::*;
    let pool = pool();
    #[cfg(debug_assertions)]
    let here = pool.current_thread_index().is_some() || crate::engine::is_cold() || attr::scripted();
    #[cfg(not(debug_assertions))]
    let here = pool.current_thread_index().is_some() || attr::scripted();
    if here {
        chunks.iter_mut().for_each(plan);
        return;
    }
    DISPATCHED.with(|d| d.set(true));
    pool.install(|| chunks.par_iter_mut().for_each(plan));
}

/// Run `run` on each node of `groups`, a group to a job on the layout
/// pool, with that thread's measuring context ([`NodeStyle::run_jobs`] for
/// a style that can move between threads). Called from a job already on
/// the pool (a batch inside a subtree a batch laid out), the groups run
/// here in order with that job's context, `cx`: the pool is busy with the
/// outer batch, and a nested job stolen by a thread whose context its own
/// job holds would need a context made for it. In a cold frame too, they
/// run here.
pub fn parallel<S: NodeStyle + Send, L: Measure>(
    groups: &mut [Vec<&mut Node<S, L>>],
    cx: &mut L::Cx,
    run: &Job<'_, S, L>,
) -> Stats {
    use rayon::prelude::*;
    let pool = pool();
    // A cold frame lays out on its own thread only: the pool threads'
    // text systems are live caches no cold frame enters. So does a pass on
    // a test's scripted span clock, so its records are its workload's alone
    // ([`attr::scripted`], issue 925).
    #[cfg(debug_assertions)]
    let here = pool.current_thread_index().is_some() || crate::engine::is_cold() || attr::scripted();
    #[cfg(not(debug_assertions))]
    let here = pool.current_thread_index().is_some() || attr::scripted();
    if here {
        let mut stats = Stats::default();
        for job in groups.iter_mut().flatten() {
            stats.add(run(job, cx));
        }
        return stats;
    }
    DISPATCHED.with(|d| d.set(true));
    #[cfg(test)]
    HANDED.with(|h| h.set(h.get().saturating_add(1)));
    // The jobs' ops are recorded where they run, for the cause they
    // inherit here, and charged here once they are back (FIELD-ATTR).
    let carry = attr::carry();
    let since = attr::clock();
    let (stats, ran) = pool.install(|| {
        groups
            .par_iter_mut()
            .map(|group| {
                L::Cx::with_worker(|cx| {
                    attr::adopt(carry);
                    let mut stats = Stats::default();
                    for job in group.iter_mut() {
                        stats.add(run(job, cx));
                    }
                    stats.work = stats.work.saturating_add(cx.take_work());
                    row::release_scratch();
                    grid::release_scratch();
                    (stats, attr::take_foreign())
                })
            })
            .reduce(
                || (Stats::default(), Vec::new()),
                |(mut a, mut ran_a), (b, mut ran_b)| {
                    a.add(b);
                    ran_a.append(&mut ran_b);
                    (a, ran_a)
                },
            )
    });
    attr::waited(since);
    attr::absorb(&ran);
    stats
}

/// What a leaf's measure reads of the space it is given, besides its width.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MeasureReads {
    /// Its answer reads the available height (definite, min- or max-content).
    pub available_height: bool,
    /// Its width reads the height it is given, known or available (an
    /// image keeps its ratio).
    pub width_reads_height: bool,
    /// Either content baseline depends on the known or available height.
    pub baseline_reads_height: bool,
    /// Its whole answer is a function of width. The leaf measures once
    /// per width, with a distinct key for known widths if it
    /// [`reads them differently`](Measure::reads_known_width).
    pub width_alone: bool,
}

impl MeasureReads {
    /// It may read anything.
    pub const ALL: Self = Self {
        available_height: true,
        width_reads_height: true,
        baseline_reads_height: true,
        width_alone: false,
    };
    /// It reads no height: neither the available one, nor, for its width,
    /// the one it is given.
    pub const WIDTH_ONLY: Self = Self {
        available_height: false,
        width_reads_height: false,
        baseline_reads_height: false,
        width_alone: false,
    };
    /// Text: it breaks lines in the width it is given and reads no height.
    pub const TEXT: Self = Self {
        available_height: false,
        width_reads_height: false,
        baseline_reads_height: false,
        width_alone: true,
    };
}

/// What measures a leaf: text, an image, an input.
pub trait Measure: Send {
    /// Per-worker context used to measure this leaf.
    type Cx: Worker;
    /// Its content size, given the content size known and the space its
    /// content box has, and its baselines from the top of its content box.
    fn measure(&self, cx: &mut Self::Cx, known: Size<Option<f32>>, available: Size<AvailableSpace>) -> Measured;

    /// What [`Measure::measure`] reads (everything, unless it says less):
    /// the layout cache lets one answer stand for every input that differs
    /// only in what it does not read.
    fn reads(&self) -> MeasureReads {
        MeasureReads::ALL
    }

    /// [`Measure::measure`] in two spaces at once, `[max, min]`: what a flex
    /// row asks of an item for its base size (max-content) and its automatic
    /// minimum (min-content). Both answers must equal what two `measure`
    /// calls give, bit for bit; a leaf overrides this when the two share
    /// work. Alongside the answers: the measure passes it took, 1 when it
    /// shared (counted in [`Stats::measures`]), 2 when it measured twice.
    fn measure_pair(
        &self,
        cx: &mut Self::Cx,
        known: Size<Option<f32>>,
        max: Size<AvailableSpace>,
        min: Size<AvailableSpace>,
    ) -> ([Measured; 2], u64) {
        ([self.measure(cx, known, max), self.measure(cx, known, min)], 2)
    }

    /// A replaced element (an image): a size its aspect ratio decides is
    /// not made larger by its content.
    fn replaced(&self) -> bool {
        false
    }

    /// Whether a known width and the same available width can measure differently.
    fn reads_known_width(&self) -> bool {
        false
    }

    /// [`Measure::measure`] for a leaf with children, laid in its content
    /// as atomic inlines (`inline`): `boxes` are their margin boxes, one
    /// to a child, in order, at the size they take in this space. A leaf
    /// that lays none out ignores them.
    fn measure_inline(
        &self,
        cx: &mut Self::Cx,
        known: Size<Option<f32>>,
        available: Size<AvailableSpace>,
        boxes: &[InlineBox],
    ) -> Measured {
        let _ = boxes;
        self.measure(cx, known, available)
    }

    /// Where each of `boxes` (as [`Measure::measure_inline`] has them) has
    /// its margin box's top-left corner in a content box `width` wide, and
    /// whether it shows (a line clamp or a cut can hide it), one to a box;
    /// the content box's corner for each, shown, by default.
    fn place_inline(&self, cx: &mut Self::Cx, width: f32, boxes: &[InlineBox]) -> Vec<(taffy::Point<f32>, bool)> {
        let _ = (cx, width);
        vec![(taffy::Point::ZERO, true); boxes.len()]
    }
}

/// A child laid in its leaf parent's lines as a glyph is (CSS's atomic
/// inline, an `inline-flex` button in a `<p>`): its margin box, and its
/// baseline below that box's top; none puts its bottom margin edge on the
/// line's baseline.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct InlineBox {
    /// Inline margin-box width in logical pixels.
    pub width: f32,
    /// Inline margin-box height in logical pixels.
    pub height: f32,
    /// Baseline below the margin-box top, or `None` to align its bottom edge.
    pub baseline: Option<f32>,
}

/// A measuring context, one per thread.
pub trait Worker {
    /// Run `f` with this thread's context (on a pool thread).
    fn with_worker<R>(f: impl FnOnce(&mut Self) -> R) -> R;

    /// What this context did since asked last, counted into the pass's
    /// [`Stats::work`] (a text system: the pieces it shaped).
    fn take_work(&mut self) -> u64 {
        0
    }
}

impl Worker for () {
    fn with_worker<R>(f: impl FnOnce(&mut Self) -> R) -> R {
        f(&mut ())
    }
}

/// How a layout is spread over threads.
#[derive(Clone, Copy, Debug, Default)]
pub struct Schedule {
    /// Run on the layout pool; else everything on the calling thread.
    pub parallel: bool,
    /// Take sequential jobs last first (the determinism check).
    pub reverse: bool,
}

impl Schedule {
    /// The pipeline's schedule: parallel unless `GUI_LAYOUT_THREADS=1`.
    #[must_use]
    pub fn from_env() -> Self {
        Self {
            parallel: pool().current_num_threads() > 1,
            reverse: false,
        }
    }
}

crate::engine::engine_local! {
    /// This thread handed jobs to the pool since it last asked
    /// ([`take_dispatched`]).
    [Fork] static DISPATCHED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

crate::engine::engine_local! {
    /// The batches this thread handed the pool, cold frames' too (tests).
    #[cfg(test)]
    [Shared("a test's count of what reached the pool threads, which no cold frame enters")]
    static HANDED: std::cell::Cell<u64> = std::cell::Cell::new(0);
}

/// The batches this thread handed the pool so far (tests).
#[cfg(all(test, debug_assertions))]
pub(crate) fn handed() -> u64 {
    HANDED.get()
}

/// Whether this thread handed jobs to the pool since it last asked: a
/// layout pass that did not leaves the pool to whoever did (another
/// thread's tree, which the pool is shared with).
pub(crate) fn take_dispatched() -> bool {
    DISPATCHED.with(std::cell::Cell::take)
}

/// The layout pool: ¾ of the logical cores, at most 8 (as Ladybird's
/// `style_layout_pool`), or `GUI_LAYOUT_THREADS`.
pub fn pool() -> &'static rayon::ThreadPool {
    static POOL: std::sync::OnceLock<rayon::ThreadPool> = std::sync::OnceLock::new();
    POOL.get_or_init(|| {
        let cores = std::thread::available_parallelism().map_or(1, std::num::NonZeroUsize::get);
        let wanted = std::env::var("GUI_LAYOUT_THREADS")
            .ok()
            .and_then(|v| v.parse::<usize>().ok())
            .unwrap_or_else(|| (cores.saturating_mul(3) / 4).clamp(1, 8));
        let pool = rayon::ThreadPoolBuilder::new()
            .num_threads(wanted.max(1))
            .thread_name(|i| format!("gui-layout-{i}"))
            .stack_size(super::STACK)
            .build()
            .or_else(|_| rayon::ThreadPoolBuilder::new().num_threads(1).build())
            .unwrap_or_else(|_| std::process::abort());
        crate::layout::leaf::register_workers(&pool);
        pool
    })
}

/// What one layout did: `compute_child_layout` calls, cache misses (an
/// algorithm ran), leaf measures, final layouts that placed children, and
/// parallel jobs.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct Stats {
    /// Child slots inspected during patch discovery, summary updates and layout job discovery.
    pub scanned: u64,
    /// Containers whose child contributions changed.
    pub overflow_walk: u64,
    /// Total child layout queries, including cache hits.
    pub calls: u64,
    /// Queries that had to run a layout algorithm.
    pub misses: u64,
    /// Calls to leaf content measurement.
    pub measures: u64,
    /// Runs of a container's algorithm for a final layout: each placed the
    /// container's children (`cache::NodeCache::unplace`).
    pub placements: u64,
    /// Layout jobs dispatched to pool workers.
    pub jobs: u64,
    /// What the pool threads' measuring contexts did (`Worker::take_work`).
    pub work: u64,
    /// The min-content questions a CSS parent put to a typed child
    /// (ADR-0027, "The bridge"), counted apart; debug and test builds only.
    pub bridged: u64,
    /// What parents asked their children, by kind: every ask, the cache's
    /// answers included.
    pub asked: Asks,
    /// The asks no cache answered (an algorithm ran), by kind; the root's
    /// own run counts too, as a final placement.
    pub ran: Asks,
}

/// Private traversal state. Every worker carries the root's pass ID
/// while accumulating its own counters.
#[derive(Default)]
struct RunStats {
    counts: Stats,
    pass: u64,
}
impl std::ops::Deref for RunStats {
    type Target = Stats;
    fn deref(&self) -> &Self::Target {
        &self.counts
    }
}
impl std::ops::DerefMut for RunStats {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.counts
    }
}

/// A count to each kind of question a parent puts to a child.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct Asks {
    /// A size probe with an axis at its min-content.
    pub min_content: u64,
    /// A size probe with an axis at its max-content (none at min-content).
    pub max_content: u64,
    /// A size probe in definite space.
    pub definite: u64,
    /// A final layout, which places the child's own children.
    pub placement: u64,
}

impl Asks {
    /// The kind of `input`.
    #[cfg(any(test, debug_assertions))]
    fn of(input: &LayoutInput) -> Kind {
        let space = [input.available_space.width, input.available_space.height];
        if input.run_mode == RunMode::PerformLayout {
            Kind::Placement
        } else if space.contains(&AvailableSpace::MinContent) {
            Kind::MinContent
        } else if space.contains(&AvailableSpace::MaxContent) {
            Kind::MaxContent
        } else {
            Kind::Definite
        }
    }

    /// Count one ask of `input`; a hidden layout (it measures nothing and
    /// keeps nothing) is no ask. Counted in debug and test builds only: in a
    /// release build the counts stay zero and the question costs nothing
    /// (the counters are a measure for L0 and the tests; nothing in release
    /// reads them).
    fn count(&mut self, input: &LayoutInput) {
        #[cfg(any(test, debug_assertions))]
        if input.run_mode != RunMode::PerformHiddenLayout {
            let n = match Self::of(input) {
                Kind::MinContent => &mut self.min_content,
                Kind::MaxContent => &mut self.max_content,
                Kind::Definite => &mut self.definite,
                Kind::Placement => &mut self.placement,
            };
            *n = n.saturating_add(1);
        }
        #[cfg(not(any(test, debug_assertions)))]
        let _ = (&self, input);
    }

    /// All the kinds.
    #[must_use]
    pub const fn total(&self) -> u64 {
        self.min_content
            .saturating_add(self.max_content)
            .saturating_add(self.definite)
            .saturating_add(self.placement)
    }

    fn add(&mut self, o: Self) {
        self.min_content = self.min_content.saturating_add(o.min_content);
        self.max_content = self.max_content.saturating_add(o.max_content);
        self.definite = self.definite.saturating_add(o.definite);
        self.placement = self.placement.saturating_add(o.placement);
    }
}

#[cfg(any(test, debug_assertions))]
enum Kind {
    MinContent,
    MaxContent,
    Definite,
    Placement,
}

impl Stats {
    /// Add `o`'s counts to these.
    pub fn add(&mut self, o: Self) {
        self.scanned = self.scanned.saturating_add(o.scanned);
        self.overflow_walk = self.overflow_walk.saturating_add(o.overflow_walk);
        self.asked.add(o.asked);
        self.ran.add(o.ran);
        self.calls = self.calls.saturating_add(o.calls);
        self.misses = self.misses.saturating_add(o.misses);
        self.measures = self.measures.saturating_add(o.measures);
        self.placements = self.placements.saturating_add(o.placements);
        self.jobs = self.jobs.saturating_add(o.jobs);
        self.work = self.work.saturating_add(o.work);
        self.bridged = self.bridged.saturating_add(o.bridged);
    }
}

/// How far a change inside a node reaches ([`Node::settle`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum Change {
    /// Cached layout of this node and its descendants remains valid.
    #[default]
    None,
    /// Something inside must lay out again, at a boundary below: the
    /// parent's own layout stands.
    Inner,
    /// The node's layout as its parent sees it may change: the parent lays out again.
    Outer,
}

/// Fewest nodes a subtree has to be worth a job of its own, and fewest in
/// all for a parallel batch (Ladybird's `parallel_layout` thresholds).
const JOB_NODES: u32 = 16;
const BATCH_NODES: u32 = 128;

/// The questions a parent puts to one child in one batch
/// ([`View::batch`]): a flex item's base size and its min-content size.
const BATCHED: usize = 2;

/// What the parent's cached results depend on. An empty set of questions
/// cannot establish a relayout boundary from a previous pass's input.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ParentUse {
    Unasked,
    FixedOnly,
    Other,
}

/// The children, by index, whose first baselines a container's last final
/// layout read for its own first baseline (issue 1033), as [`ParentUse`]
/// records what it read of their sizes. A container builds its baseline
/// from one child's first baseline (Taffy's flexbox and grid rules, CSS
/// Flexbox 1 §8.5, CSS Grid 2 §11.8) or from the first child that has one
/// (a typed container, a block), and reads no child's last baseline.
/// A baseline-aligned container reads every child's, but none of its
/// children is then a relayout boundary (`View::child_layout`, `fixed`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct BaselineRead {
    /// The first index read.
    from: u32,
    /// One past the last index read.
    to: u32,
}

impl BaselineRead {
    /// Every child's: what an algorithm that does not say reads.
    const ALL: Self = Self { from: 0, to: u32::MAX };

    /// No child's: a container with no child to take a baseline from.
    const NONE: Self = Self { from: 0, to: 0 };

    /// Child `i`'s alone.
    fn one(i: usize) -> Self {
        let from = u32::try_from(i).unwrap_or(u32::MAX);
        Self {
            from,
            to: from.saturating_add(1),
        }
    }

    /// The children before `end`.
    fn before(end: usize) -> Self {
        Self {
            from: 0,
            to: u32::try_from(end).unwrap_or(u32::MAX),
        }
    }

    /// Whether child `i`'s first baseline was read.
    fn reads(self, i: usize) -> bool {
        u32::try_from(i).is_ok_and(|i| (self.from..self.to).contains(&i))
    }
}

impl ParentUse {
    fn record(&mut self, fixed: bool) {
        if !fixed {
            *self = Self::Other;
        } else if *self == Self::Unasked {
            *self = Self::FixedOnly;
        }
    }
}

/// What a node's answers read of the height it is given, and what its
/// answer at a known height is ([`Node::heights_read`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Heights {
    /// An answer with no known height reads the available height.
    available: bool,
    /// Its width reads the height it is given in a question of its
    /// inherent size (a typed parent's).
    width: bool,
    /// The same in a question of its content size (a CSS parent's probes).
    content_width: bool,
    /// Its baseline offset can change at a different height (D430).
    baseline: bool,
    /// Its answer to a size question at a known height has that height
    /// ([`cache::Reads::known_height`]).
    known: bool,
}

/// Child contributions to its parent's subtree count, float and positioned
/// flags, and three height dependency predicates used by typed, grid and flex.
#[derive(Default, Debug, Clone, Copy)]
struct ChildSummary {
    count: u32,
    floats: bool,
    positioned: bool,
    width_reads_height: bool,
    flow_width_reads_height: bool,
    row_reads_height: bool,
    baseline_reads_height: bool,
    intrinsic_block: bool,
}

impl ChildSummary {
    fn counts(self) -> [u64; 8] {
        [
            self.count.into(),
            self.floats.into(),
            self.positioned.into(),
            self.width_reads_height.into(),
            self.flow_width_reads_height.into(),
            self.row_reads_height.into(),
            self.baseline_reads_height.into(),
            self.intrinsic_block.into(),
        ]
    }
}

/// One retained layout node.
#[derive(Debug)]
pub struct Node<S: NodeStyle, L> {
    /// Layout properties supplied to the node's algorithm.
    pub style: S,
    /// Intrinsic content measurer for a leaf, if present.
    pub leaf: Option<L>,
    /// Children participating in layout, in declared order.
    pub children: Vec<Node<S, L>>,
    /// A text-range child placed by its paragraph after measuring.
    pub(crate) span_overlay: bool,
    /// Its retained children that take no space (`display: none`), in
    /// declared order (ADR-0026, "As built (K4e)"): no algorithm reads
    /// them, nor does [`Node::count`]; they keep their identity and state.
    pub offstage: Vec<Node<S, L>>,
    /// The owner's handle on what it keeps beside the node.
    pub user: u32,
    /// A typed container (ADR-0027): laid out by [`typed`] and only by it,
    /// whatever its style's `display`. A change to it is a change of style.
    pub typed: Option<Typed>,
    /// Actual child of a list column selected by its planned pivot key,
    /// and its content coordinate in extent units.
    pub(crate) list_origin: Option<(usize, i64)>,
    /// Its slot in its parent, when the parent is typed: written by the
    /// parent's [`typed::Lay`] only. A change to it is a change of style.
    pub item: Item,
    /// A typed container's children as its last run saw them (kept for
    /// their capacity).
    cells: Vec<typed::Member>,
    overflow_union: overflow::Union,
    scroll_reversed: (bool, bool),
    /// The parent run and coordinates in which this in-flow box was placed.
    overflow_frame: Option<(u64, overflow::Frame)>,
    /// A positioned box can contribute to a more distant ancestor.
    hoisted_frame: Option<overflow::Hoisted>,
    placement: Option<Box<Placement<S::Ident>>>,
    place_slots: Vec<overflow::Hoisted>,
    anchor_routes: std::collections::BTreeMap<(usize, u64), (NodeId, Option<usize>)>,
    anchor_moves: Vec<(taffy::OofCandidate, taffy::OofCandidate)>,
    /// Claimed boxes contribute after the end padding of the in-flow union.
    positioned_union: Option<Box<overflow::Union>>,
    /// Candidates placed against the viewport, following the root box's own hoisted children.
    initial_block: Option<Box<InitialBlock>>,
    /// Job results still on their way back to a containing block.
    overflow_deltas: Vec<overflow::Delta>,
    /// A changed positioned box's placement must be computed again.
    reposition: bool,
    cache: NodeCache,
    #[cfg(any(test, feature = "testing"))]
    trace: trace::Trace,
    layout: Layout,
    #[cfg(any(test, feature = "testing"))]
    rounded: Layout,
    hoisted: Vec<NodeId>,
    foreign: Vec<(usize, u64)>,
    /// The last final-layout input its parent gave it.
    input: Option<LayoutInput>,
    parent_use: ParentUse,
    /// Lay out alone with `input` (a change inside a boundary).
    relayout: bool,
    /// A node below lays out alone.
    pending: bool,
    dirty_slots: smallvec::SmallVec<[usize; 1]>,
    queued: bool,
    discovery_scans: u64,
    accounted: ChildSummary,
    child_totals: [u64; 8],
    /// Nodes in its subtree, itself included.
    count: u32,
    /// Its layout changed since [`Node::take_moved`].
    moved: bool,
    /// An atomic inline its paragraph's line clamp or cut hides
    /// ([`Node::inline_hidden`]).
    inline_hidden: bool,
    /// Its current run of its own algorithm for a final layout.
    run: u64,
    /// The parent's run that last gave it its final layout.
    placed_in: u64,
    /// A float is in its subtree (as last settled).
    floats: bool,
    /// This box's own membership at the previous settle.
    was_out_of_flow: bool,
    /// Its parent's item list needs rebuilding when it accounts this slot.
    flow_membership_changed: bool,
    /// Its content changed: lay it out again for each answer in `check`
    /// and compare (the parent's results stand if all agree).
    verify: bool,
    check: Vec<cache::Answer>,
    /// Its check failed: its parent's results built on it are stale.
    failed: bool,
    /// Laid out alone as a relayout boundary, its answer moved in its
    /// first baseline only: its parent's results are stale if its last
    /// final layout read that baseline ([`Node::baseline_read`]).
    baseline_moved: bool,
    /// Which children's first baselines its last final layout read for its
    /// own (issue 1033): all, unless its algorithm says fewer.
    baseline_read: BaselineRead,
    /// Its last layout was in its parent's block formatting context.
    in_flow: bool,
    /// The space it was last laid out in as a root.
    root_space: Option<Size<AvailableSpace>>,
    /// A pass as a root began and has not returned: one that unwound (a
    /// measure panicked) left flags cleared and results half written, so
    /// the next pass starts cold.
    in_pass: bool,
    /// The questions its parent is about to ask it, in order, put to it
    /// ahead in a parallel batch ([`View::batch`]); taken as it runs.
    batched: [Option<LayoutInput>; BATCHED],
    /// A grid's tracks as last laid out, where its out-of-flow children find their grid area.
    info: taffy::DetailedLayoutInfo<S::Ident>,
    /// A flex column's items' answers (its own style and children unchanged since).
    stack: Option<Box<stack::Memo>>,
    /// A grid's tracks and its items' contributions from its last run
    /// (its own style and children unchanged since).
    grid: grid::Memo,
    /// A leaf with children: its children's boxes in its lines, as its
    /// last final layout laid them ([`inline`]).
    inline: Vec<InlineBox>,
    /// What its answers read of the height it is given (as last settled,
    /// [`Node::heights_read`]): the available height, its width in a
    /// question of its inherent size and in one of its content size, and
    /// whether its answer at a known height is that height.
    reads_available_height: bool,
    width_reads_height: bool,
    content_width_reads_height: bool,
    baseline_reads_height: bool,
    known_height: bool,
    /// The answer its own algorithm just gave read no available height
    /// (found as it ran; taken when the answer is cached).
    free_answer: bool,
    /// The component path that made it (ADR-0051 §3.1): where its layout
    /// runs are charged. Written once, by its owner.
    pub(crate) site: crate::profile::site::Site,
    pub(crate) row_stamp: attr::RowStamp,
    /// What marked it this pass ([`Node::mark_cause`]): valid for pass
    /// `cause_pass` alone (class 37).
    cause: crate::profile::Cause,
    cause_pass: u32,
    pub(crate) shape_key: Option<u64>,
    /// Its children whose layout its own runs changed, so far: a final
    /// layout that moved none, at the size it had, changed nothing.
    moves: u32,
}

#[derive(Debug, PartialEq)]
struct StaticStyle<I: CheapCloneStr> {
    generation: taffy::BoxGenerationMode,
    grid_row: taffy::Line<taffy::GridPlacement<I>>,
    grid_column: taffy::Line<taffy::GridPlacement<I>>,
    grid_align: Option<taffy::AlignSelf>,
    grid_justify: Option<taffy::AlignSelf>,
    direction: taffy::Direction,
    align: Option<taffy::AlignSelf>,
    justify: Option<taffy::AlignSelf>,
    flex_align: Option<taffy::AlignSelf>,
    display: Display,
}

#[derive(Debug)]
struct Placement<I: CheapCloneStr> {
    run: u64,
    candidate: taffy::OofCandidate,
    area: taffy::OofPositioningArea,
    style: StaticStyle<I>,
}

#[derive(Debug)]
struct InitialBlock {
    owner: u64,
    start: usize,
    union: overflow::Union,
}

/// The viewport where definite, else the root's padding box, as in Taffy's
/// compute_root_layout. Origins are in the root's border-box coordinates.
#[expect(
    clippy::arithmetic_side_effects,
    reason = "componentwise f32 border and padding-box geometry"
)]
fn initial_block_area(layout: &Layout, available: Size<AvailableSpace>) -> taffy::OofPositioningArea {
    let inset = layout.border
        + taffy::Rect {
            right: layout.scrollbar_size.width,
            bottom: layout.scrollbar_size.height,
            ..taffy::Rect::ZERO
        };
    let padding_box = layout.size - inset.sum_axes();
    let axis = |space, scrollbar: f32, location: f32, fallback| match space {
        AvailableSpace::Definite(v) => ((v - scrollbar).max(0.0), -location),
        _ => fallback,
    };
    let (width, x) = axis(
        available.width,
        layout.scrollbar_size.width,
        layout.location.x,
        (padding_box.width, inset.left),
    );
    let (height, y) = axis(
        available.height,
        layout.scrollbar_size.height,
        layout.location.y,
        (padding_box.height, inset.top),
    );
    taffy::OofPositioningArea {
        size: Size { width, height },
        offset: taffy::Point { x, y },
    }
}

/// Names each final-layout run of an algorithm (compared, never ordered):
/// each thread leases blocks of its own, so the threads of a parallel
/// layout do not contend for one.
static NEXT_RUN: crate::engine::IdKind = crate::engine::IdKind::new("layout run");

/// A name no other run has had.
fn next_run() -> u64 {
    crate::engine::unique_id(&NEXT_RUN)
}

impl<S: NodeStyle, L: Measure> Node<S, L> {
    fn index_candidate(&mut self, id: NodeId, slot: Option<usize>) {
        if let Some(at) = u64::from(id).checked_sub(FOREIGN).and_then(|v| usize::try_from(v).ok())
            && let Some(&key) = self.foreign.get(at)
        {
            self.anchor_routes.insert(key, (id, slot));
        }
    }

    /// Translate the candidate just as this parent did when it adopted the
    /// child's layout output. Match the old value before changing its cache.
    fn move_anchor(&mut self, child: usize, mut old: taffy::OofCandidate, mut new: taffy::OofCandidate) -> bool {
        let Some(&(id, slot)) = self.anchor_routes.get(&(child, u64::from(old.node))) else {
            return false;
        };
        let Some(c) = self.children.get(child) else {
            return false;
        };
        let offset = c.layout.location;
        for candidate in [&mut old, &mut new] {
            candidate.node = id;
            candidate.static_position.x.area.start += offset.x;
            candidate.static_position.x.area.end += offset.x;
            candidate.static_position.y.area.start += offset.y;
            candidate.static_position.y.area.end += offset.y;
        }
        if let Some(slot) = slot {
            if !self.cache.patch_candidate(slot, old, new) {
                return false;
            }
            if self.initial_block.is_none() {
                self.anchor_moves.push((old, new));
                return true;
            }
        }
        let run = self.run;
        let initial = self.initial_block.as_ref().map(|b| b.owner);
        let Some(c) = self.resolve_mut(u64::from(id)) else {
            return false;
        };
        let Some(p) = c.placement.as_mut() else { return false };
        let Some(target) = c.hoisted_frame else { return false };
        if p.candidate != old || !(run == target.owner || initial == Some(target.owner)) {
            return false;
        }
        p.candidate = new;
        self.place_slots.push(target);
        true
    }

    fn static_style(&self) -> StaticStyle<S::Ident> {
        let s = self.style.view();
        StaticStyle {
            generation: s.box_generation_mode(),
            grid_row: GridItemStyle::grid_row(&s),
            grid_column: GridItemStyle::grid_column(&s),
            grid_align: GridItemStyle::align_self(&s),
            grid_justify: GridItemStyle::justify_self(&s),
            direction: s.direction(),
            align: BlockItemStyle::align_self(&s),
            justify: BlockItemStyle::justify_self(&s),
            flex_align: FlexboxItemStyle::align_self(&s),
            display: self.style.display(),
        }
    }

    fn remember_candidates(&mut self, candidates: &taffy::OofCandidates, claims: taffy::ContainingBlockClaims) {
        let run = self.run;
        for candidate in candidates.as_slice() {
            if claims.for_position(candidate.position)
                && let Some(c) = self.resolve_mut(u64::from(candidate.node))
            {
                let p = Placement {
                    run,
                    candidate: *candidate,
                    area: taffy::OofPositioningArea {
                        size: Size::ZERO,
                        offset: taffy::Point::ZERO,
                    },
                    style: c.static_style(),
                };
                match &mut c.placement {
                    Some(stored) => **stored = p,
                    None => c.placement = Some(Box::new(p)),
                }
            }
        }
    }

    fn index_hoisted(&mut self, area: taffy::OofPositioningArea, start: usize, owner: u64) -> overflow::Union {
        let style = self.style.view();
        let rtl = style.direction().is_rtl();
        let overflow = style.overflow();
        let scroll = overflow.x.is_scroll_container() || overflow.y.is_scroll_container();
        let clip = overflow::ScrollClip::flex(scroll, self.scroll_reversed, area.size);
        drop(style);
        let mut index = overflow::Union::default();
        let run = self.run;
        for slot in start..self.hoisted.len() {
            let Some(&id) = self.hoisted.get(slot) else { continue };
            let Some(c) = self.resolve_mut(u64::from(id)) else {
                continue;
            };
            let l = c.layout;
            let style = c.style.view();
            let origin = taffy::Point {
                x: if rtl {
                    area.size.width - (l.location.x - area.offset.x) - l.size.width
                } else {
                    l.location.x - area.offset.x
                },
                y: l.location.y - area.offset.y,
            };
            let frame = overflow::Frame {
                origin,
                size: l.size,
                overflow: style.overflow(),
                contain: style.contain(),
                scroll: clip,
                child: overflow::ChildSpace::new(l.border, rtl, style.direction().is_rtl()),
            };
            c.hoisted_frame = Some(overflow::Hoisted { owner, slot, frame });
            if let Some(p) = c.placement.as_mut() {
                if p.run == run && p.candidate.node == id {
                    p.area = area;
                } else {
                    // A nested candidate surfaced during placement. Its previous
                    // owner's static position cannot be reused in this run.
                    c.placement = None;
                }
            }
            index.positioned_edge(slot, frame.contribution(l.scrollable_overflow_rect), true);
        }
        index
    }

    fn child_space(&self, index: usize, rtl: bool, border: taffy::Rect<f32>) -> overflow::ChildSpace {
        let child_rtl = self
            .children
            .get(index)
            .is_some_and(|c| c.style.view().direction().is_rtl());
        overflow::ChildSpace::new(border, rtl, child_rtl)
    }

    #[cfg_attr(any(debug_assertions, test), track_caller)]
    fn record_overflow(
        &mut self,
        index: usize,
        frame: overflow::Frame,
        rect: taffy::Rect<f32>,
        in_flow: bool,
    ) -> taffy::Rect<f32> {
        if let Some(child) = self.children.get_mut(index) {
            child.overflow_frame = Some((self.run, frame));
        }
        self.overflow_union.record(index, frame, rect, in_flow)
    }

    /// Create a retained node with this style and optional leaf measurer, initially without children.
    pub fn new(style: S, leaf: Option<L>) -> Self {
        Self {
            style,
            leaf,
            children: Vec::new(),
            span_overlay: false,
            offstage: Vec::new(),
            user: 0,
            typed: None,
            list_origin: None,
            item: Item::default(),
            cells: Vec::new(),
            overflow_union: overflow::Union::default(),
            scroll_reversed: (false, false),
            overflow_frame: None,
            hoisted_frame: None,
            placement: None,
            place_slots: Vec::new(),
            anchor_routes: Default::default(),
            anchor_moves: Vec::new(),
            positioned_union: None,
            initial_block: None,
            overflow_deltas: Vec::new(),
            reposition: false,
            cache: NodeCache::default(),
            #[cfg(any(test, feature = "testing"))]
            trace: trace::Trace::default(),
            layout: Layout::with_order(0),
            #[cfg(any(test, feature = "testing"))]
            rounded: Layout::with_order(0),
            hoisted: Vec::new(),
            foreign: Vec::new(),
            input: None,
            parent_use: ParentUse::Other,
            relayout: false,
            pending: false,
            dirty_slots: Default::default(),
            queued: false,
            discovery_scans: 0,
            accounted: Default::default(),
            child_totals: Default::default(),
            count: 1,
            moved: true,
            run: 0,
            placed_in: 0,
            info: taffy::DetailedLayoutInfo::None,
            floats: false,
            was_out_of_flow: false,
            flow_membership_changed: false,
            verify: false,
            check: Vec::new(),
            failed: false,
            baseline_moved: false,
            baseline_read: BaselineRead::ALL,
            in_flow: false,
            root_space: None,
            in_pass: false,
            batched: [None; BATCHED],
            stack: None,
            grid: grid::Memo::default(),
            inline_hidden: false,
            inline: Vec::new(),
            reads_available_height: true,
            width_reads_height: true,
            content_width_reads_height: true,
            baseline_reads_height: true,
            known_height: false,
            free_answer: false,
            site: crate::profile::site::Site::ROOT,
            row_stamp: attr::RowStamp::default(),
            cause: crate::profile::Cause::UNKNOWN,
            cause_pass: 0,
            shape_key: None,
            moves: 0,
        }
    }

    /// Mark it for `cause` this pass ([`attr`]): the first mark of a pass
    /// wins; a mark of an earlier pass is gone.
    pub(crate) fn mark_cause(&mut self, cause: crate::profile::Cause) {
        if cause == crate::profile::Cause::UNKNOWN {
            return;
        }
        let pass = attr::pass();
        if self.cause_pass != pass {
            self.cause = crate::profile::Cause::UNKNOWN;
            self.cause_pass = pass;
        }
        self.cause.mark(cause);
    }

    /// What marked it this pass, if anything did.
    pub(crate) fn marked_cause(&self) -> crate::profile::Cause {
        if self.cause_pass == attr::pass() {
            self.cause
        } else {
            crate::profile::Cause::UNKNOWN
        }
    }

    /// `input` as its own algorithm reads it, the form its cache and its
    /// counters key it by (ADR-0027, "Amended (L2 r2, D084)", E1). A typed
    /// container reads its limits only: a height it is not given is
    /// `Unbounded` whatever the CSS parent said of it (definite, min- or
    /// max-content), and a width it is asked alone is the same at any
    /// height unless its width reads one. Whether a known size is definite
    /// it does not read. So the CSS intrinsic probes that differ only there
    /// are one question, answered once. Inline containment gives every
    /// content-based width question the same width before either path.
    #[inline(always)]
    fn asked(&self, mut input: LayoutInput) -> LayoutInput {
        #[cfg(any(test, feature = "testing"))]
        if self.trace.variant == TraceVariant::DropWidth && input.run_mode == RunMode::ComputeSize {
            input.known_dimensions.width = Some(1.0);
            input.available_space.width = AvailableSpace::Definite(1.0);
        }
        if input.known_dimensions.width.is_none()
            && self.style.width_ignores_content()
            && self.style.display() != Display::None
        {
            input.known_dimensions.width = Some(ratio::width_without_content(&self.style.view(), &input, S::calc));
            input.known_dimensions_are_definite.width = true;
        }
        if self.typed.is_some() && !self.children.is_empty() && self.style.display() != Display::None {
            self.asked_typed(input)
        } else {
            input
        }
    }

    /// [`Node::asked`] for a typed container.
    fn asked_typed(&self, mut input: LayoutInput) -> LayoutInput {
        // A height asked alone is both sizes asked (`typed::run` computes
        // both for it).
        if input.axis == taffy::RequestedAxis::Vertical {
            input.axis = taffy::RequestedAxis::Both;
        }
        let width_only = input.run_mode == RunMode::ComputeSize
            && input.axis == taffy::RequestedAxis::Horizontal
            && !self.width_reads_height;
        if width_only {
            input.known_dimensions.height = None;
        }
        // Its own size, min and max are all it reads of the sizing mode
        // (`typed::frame`): with none set, the two modes are one.
        let style = self.style.view();
        if style.size() == Size::auto() && style.min_size() == Size::auto() && style.max_size() == Size::auto() {
            input.sizing_mode = taffy::SizingMode::InherentSize;
        }
        // The parent's size on an axis its own percentages do not read.
        let reads = self.style.reads_parent();
        if !reads.width {
            input.parent_size.width = None;
        }
        if !reads.height {
            input.parent_size.height = None;
        }
        input.known_dimensions_are_definite = Size {
            width: true,
            height: true,
        };
        // Its width and height as `typed::frame` resolves them (D091,
        // rule 2): two inputs its own size, min and max clamp to one limit
        // are one question.
        // Percentage height is consumed by resolution. Its basis only
        // survives for min/max. A width-only question must drop the
        // unused basis before resolution too, so projection is idempotent.
        let drop_basis = input.sizing_mode == taffy::SizingMode::ContentSize
            || (!style.min_size().height.into_raw().uses_percentage()
                && !style.max_size().height.into_raw().uses_percentage());
        if width_only && drop_basis {
            input.parent_size.height = None;
        }
        let mut projected = typed::limits(&style, input, S::calc);
        if drop_basis {
            projected.parent_size.height = None;
        }
        projected
    }

    /// Read the cached answer, observing the selected entry when tracing.
    fn cached(&mut self, input: &LayoutInput) -> Option<LayoutOutput> {
        #[cfg(any(test, feature = "testing"))]
        {
            self.trace.sync();
            if self.trace.variant == TraceVariant::Uncached {
                return None;
            }
        }
        let hit = self.cache.get(input, self.reads(input.sizing_mode))?;
        #[cfg(any(test, feature = "testing"))]
        {
            if self.trace.variant == TraceVariant::KeyHeight
                && hit.source.available_space.height != input.available_space.height
            {
                return None;
            }
            self.trace.served = Some(hit.source);
        }
        Some(hit.output)
    }

    /// Whether the cache can answer the projected input.
    fn has_answer(&self, input: LayoutInput) -> bool {
        if intrinsic::horizontal(input) && !self.height_reading_leaf() {
            return intrinsic::has_pair(self, input);
        }
        let input = self.asked(input);
        self.cache.has(&input, self.reads(input.sizing_mode))
    }

    /// What its answers read in a question in `mode`, for its cache
    /// ([`cache::Reads`]): its width's reading of the height is that mode's
    /// (issue 91).
    fn reads(&self, mode: taffy::SizingMode) -> cache::Reads {
        cache::Reads {
            parent: self.style.reads_parent(),
            available_height: self.reads_available_height,
            width_reads_height: match mode {
                taffy::SizingMode::InherentSize => self.width_reads_height,
                taffy::SizingMode::ContentSize => self.content_width_reads_height,
            },
            baseline_reads_height: self.baseline_reads_height,
            known_height: self.known_height,
        }
    }

    /// What its answers read of the height, as last settled.
    fn heights(&self) -> Heights {
        Heights {
            available: self.reads_available_height,
            width: self.width_reads_height,
            content_width: self.content_width_reads_height,
            baseline: self.baseline_reads_height,
            known: self.known_height,
        }
    }

    fn set_heights(&mut self, h: Heights) {
        self.reads_available_height = h.available;
        self.width_reads_height = h.width;
        self.content_width_reads_height = h.content_width;
        self.baseline_reads_height = h.baseline;
        self.known_height = h.known;
    }

    /// What its answers read of the height ([`Heights`]), from its style,
    /// its leaf and its children as settled. Each is a property of the
    /// algorithm that lays it out, read from its source:
    ///
    /// - A leaf ([`leaf::compute`], Taffy's `compute_leaf_layout` ported)
    ///   passes the available height to the measure and nowhere else, and
    ///   its width is the measured width unless the style's aspect ratio
    ///   derives it from the height. A width its style sets as a length is
    ///   its width in a question of its inherent size, whatever the measure
    ///   or the ratio would make of a height (issue 91); a question of its
    ///   content size does not read its style's size.
    /// - A leaf with children ([`inline`]) gives it to them: it reads it.
    /// - A flex row (`compute_flexbox_layout`, single-line): the available
    ///   height becomes each item's available height, and the known height
    ///   of a stretched item whose height is not a length, but only in its
    ///   width probes (flex base size, min-content size). Such a row reads it
    ///   only through items that read it: an item reading the available
    ///   height, or a stretched one whose width probes read the height.
    /// - Anything else reads it.
    fn heights_read(&self) -> Heights {
        let style = self.style.view();
        // `display: none`: zero, whatever it is given.
        if self.style.display() == Display::None {
            return Heights {
                available: false,
                width: false,
                content_width: false,
                baseline: false,
                known: false,
            };
        }
        // A typed container reads no available height: a height it is not
        // given is `Unbounded` (`typed::frame`, and `Node::asked`, which
        // keys it so). Its width is its children's widths (a row's sum, a
        // column's or a stack's widest, each asked width-alone in its
        // inherent size, `typed::question`): it reads a height only where
        // one of theirs does, in either size it is asked. A known height is
        // `Exact` once asked (`typed::limits`, within its own min and max
        // and above its padding), and its answer's (`typed::outer`) where
        // its own algorithm lays it out (a child in flow).
        if let Some(typed) = self.typed
            && !self.children.is_empty()
        {
            let width = self.child_totals[3] != 0;
            let offset = typed.kind == typed::Kind::Column
                && (typed.reverse
                    || !matches!(
                        FlexboxContainerStyle::justify_content(&style).keyword,
                        taffy::AlignContentKeyword::Normal
                            | taffy::AlignContentKeyword::Start
                            | taffy::AlignContentKeyword::FlexStart
                    ));
            return Heights {
                available: false,
                width,
                content_width: width,
                baseline: offset || self.child_totals[6] != 0,
                known: true,
            };
        }
        if self.children.is_empty() {
            let m = self.leaf.as_ref().map_or(MeasureReads::WIDTH_ONLY, Measure::reads);
            let ratio = ratio::of(&style).is_some();
            let content_width = m.width_reads_height || m.available_height || ratio;
            // Read only where the measure or the ratio reads the height.
            let set = || matches!(style.size().width.expand(), taffy::style::ExpandedDimension::Length(_));
            // Its answer at a known height is that height unless its own
            // min or max height clamps it, a ratio carries a width limit
            // into one (`ratio::transferred_min_max`), or its padding and border floor
            // it (`leaf::compute`'s `clamped_size` and last `maybe_max`).
            // A zero length (one comparison; a zero percent, rare, counts
            // as not flat, so its answers run).
            let flat = |v: taffy::LengthPercentage| v == <taffy::LengthPercentage as taffy::prelude::TaffyZero>::ZERO;
            let (padding, border) = (style.padding(), style.border());
            let known = style.min_size().height.is_auto()
                && style.max_size().height.is_auto()
                && !(ratio && (!style.min_size().width.is_auto() || !style.max_size().width.is_auto()))
                && [padding.top, padding.bottom, border.top, border.bottom]
                    .into_iter()
                    .all(flat);
            return Heights {
                available: m.available_height,
                width: content_width && !set(),
                content_width,
                baseline: m.baseline_reads_height,
                known,
            };
        }
        let (available, width) = self.container_heights_read();
        Heights {
            available,
            width,
            content_width: width,
            baseline: true,
            known: false,
        }
    }

    /// [`Node::heights_read`] for a node with children laid out by a CSS
    /// algorithm: whether its answers read the available height, and its
    /// width the height it is given (in either size it is asked).
    fn container_heights_read(&self) -> (bool, bool) {
        let style = self.style.view();
        // Any child's width as it reads a height (in flow).
        let items_read = || self.child_totals[4] != 0;
        // A grid sizes its columns before its rows; its height reaches its
        // columns only through an item whose width reads the height it is
        // given (Taffy's column re-run when a min-content contribution
        // changes, `compute/grid/mod.rs` 351-393), or through rows it
        // repeats to fill it (`auto-fill`, `auto-fit`), which place items.
        if self.leaf.is_none() && self.style.display() == Display::Grid && ratio::of(&style).is_none() {
            use taffy::GridContainerStyle as _;
            let repeats = style
                .grid_template_rows()
                .is_some_and(|mut rows| rows.any(|r| r.is_auto_repetition()));
            return (true, repeats || items_read());
        }
        let row = matches!(
            style.flex_direction(),
            taffy::FlexDirection::Row | taffy::FlexDirection::RowReverse
        );
        // A leaf with children ([`inline`]) reads it: it gives it to them.
        // A column-wrap's width is its lines', and how many lines it has
        // is its height's: its width reads it.
        if self.leaf.is_some()
            || self.style.display() != Display::Flex
            || ratio::of(&style).is_some()
            || (style.flex_wrap() != taffy::FlexWrap::NoWrap && !row)
        {
            return (true, true);
        }
        // A row-wrap's width is its widest line's or its items' (main axis,
        // `flex.rs` `determine_container_main_size`), each item probed for
        // its width at a height: the line's available cross, which the
        // multi-line path makes the known height of a stretched item
        // without a ratio (`flex.rs`, `determine_flex_base_size`, the
        // `ckd.set_cross` under `child.preferred.is_none() || definite`)
        // and leaves the available height of any other. Either way the
        // width reads a height only through an item whose width reads one:
        // the single-line row's rule (D091, rule 5). Its own height (the
        // lines' cross sizes, the divided cross space) it is not this
        // precise about: it reads the available height.
        if style.flex_wrap() != taffy::FlexWrap::NoWrap {
            return (true, items_read());
        }
        // A single-line flex container's width is its items' widths, each
        // probed at the height it gives them (known where stretched or
        // flexed, else available): it reads a height only through an item
        // whose width reads one (D084: else every typed container above a
        // CSS one asks its width at each height).
        let width = items_read();
        if !row {
            return (true, width);
        }
        (self.child_totals[5] != 0, width)
    }

    /// A leaf with children: their boxes in its lines as its last final
    /// layout laid them, one to a child ([`Measure::measure_inline`]).
    #[must_use]
    pub fn inline_boxes(&self) -> &[InlineBox] {
        &self.inline
    }

    /// Its layout: size and place in its parent (the containing block for
    /// an out-of-flow box), fractional.
    #[must_use]
    pub fn layout(&self) -> &Layout {
        &self.layout
    }

    fn leaf_overflow_at(&self, layout: &Layout) -> taffy::Rect<f32> {
        leaf::cover_padding_box(
            self.overflow_union.base,
            layout.size,
            layout.border,
            layout.scrollbar_size,
        )
    }

    fn publish_overflow(&mut self, out: &LayoutOutput) {
        // A typed line can stretch a leaf after its cached layout. Verification
        // and local relayout must publish against that same placed box.
        let rect = if self.children.is_empty() && self.layout.size != out.size {
            self.leaf_overflow_at(&self.layout)
        } else {
            out.scrollable_overflow_rect
        };
        self.moved |= rect != self.layout.scrollable_overflow_rect;
        self.layout.scrollable_overflow_rect = rect;
    }

    /// Reversed axes of the retained overflow rect, in inline-start coordinates.
    #[must_use]
    pub fn scroll_reversed(&self) -> (bool, bool) {
        self.scroll_reversed
    }

    /// Its layout as [`Node::round`] snapped it.
    #[must_use]
    #[cfg(any(test, feature = "testing"))]
    pub fn rounded(&self) -> &Layout {
        &self.rounded
    }

    /// An atomic inline on a line its paragraph's clamp hides, or past the
    /// text its cut keeps: neither it nor its subtree paints or is hit.
    #[must_use]
    pub fn inline_hidden(&self) -> bool {
        self.inline_hidden
    }

    /// Whether its layout changed since the last call.
    pub fn take_moved(&mut self) -> bool {
        std::mem::take(&mut self.moved)
    }

    /// Whether its layout changed since [`Node::take_moved`] was last called.
    #[must_use]
    pub fn moved(&self) -> bool {
        self.moved
    }

    /// The run of its own algorithm that last placed its children: another
    /// than the one seen means its children may have moved.
    #[must_use]
    pub fn run(&self) -> u64 {
        self.run
    }

    /// Nodes in its subtree, as last settled.
    #[must_use]
    #[cfg(any(test, feature = "testing"))]
    pub fn count(&self) -> u32 {
        self.count
    }

    /// What its own algorithm ran in the latest root pass
    /// ([`Passes`]; zeros in a release build).
    #[must_use]
    #[cfg(any(test, feature = "testing"))]
    pub fn passes(&self) -> Passes {
        if self.trace.valid() {
            self.trace.summary
        } else {
            Passes::default()
        }
    }

    /// Whether its width reads the height it is given in a question of its
    /// inherent size (a typed parent's), as last settled
    /// (`Node::heights_read`): its cache answers a width probe at any
    /// height from one entry when it does not.
    #[must_use]
    #[cfg(any(test, feature = "testing"))]
    pub fn width_reads_height(&self) -> bool {
        self.width_reads_height
    }

    /// Whether its width reads the height it is given in a question of its
    /// content size (a CSS parent's probes), as last settled.
    #[must_use]
    #[cfg(any(test, feature = "testing"))]
    pub fn content_width_reads_height(&self) -> bool {
        self.content_width_reads_height
    }

    /// Whether its parent fixed its size and used nothing else of it.
    #[must_use]
    pub fn is_boundary(&self) -> bool {
        let boundary = self.parent_use == ParentUse::FixedOnly && self.input.is_some();
        // A typed node's parent fixes its size only by a final layout at a
        // known width and height (ADR-0027: a strictly typed node is a
        // relayout boundary by its slot, and by nothing else).
        debug_assert!(
            !boundary
                || self.typed.is_none()
                || self
                    .input
                    .is_some_and(|i| i.known_dimensions.width.is_some() && i.known_dimensions.height.is_some()),
            "a typed relayout boundary whose size its parent did not fix"
        );
        boundary
    }

    fn discard_check(&mut self) {
        for answer in self.check.drain(..) {
            self.cache.unverified(answer);
        }
    }

    /// Drop its cached results (its own layout must run again).
    pub fn invalidate(&mut self) {
        self.cache.clear();
        // What the children's results were used for went with the cache.
        for c in &mut self.children {
            c.parent_use = ParentUse::Unasked;
        }
    }

    /// Settle a node its owner has patched: `style` whether its own style
    /// changed, `content` whether its leaf or its list of children did,
    /// `children` the furthest any child's change reaches. Returns how far
    /// this node's reaches, for its parent.
    ///
    /// A changed style may change what the parent reads of the node besides
    /// its answers (margins, flex factors, alignment): the parent lays out
    /// again. A change inside only changes its answers: the node is laid
    /// out again alone, at the size its parent fixed when it used nothing
    /// else (Flutter's relayout boundary), else for every answer it gave,
    /// compared with the old ones, and the parent lays out again only if
    /// one differs (as Blink stops at a box whose size did not change).
    pub fn settle(&mut self, style: bool, content: bool, children: Change) -> Change {
        let had_positioned = self.subtree_has_positioned();
        let membership_changed = self.reindex_children();
        if children != Change::None {
            // What its changed children were marked for reaches it (§3.2).
            if let Some(cause) = self
                .dirty_slots
                .iter()
                .filter_map(|&i| self.children.get(i))
                .map(Self::marked_cause)
                .find(|c| *c != crate::profile::Cause::UNKNOWN)
            {
                self.mark_cause(cause);
            }
        }
        self.finish_settle(style, content || membership_changed, children, had_positioned)
    }

    fn account_child(&mut self, i: usize) -> bool {
        let container = self.style.view();
        let align_items = FlexboxContainerStyle::align_items(&container);
        let Some(c) = self.children.get_mut(i) else {
            return false;
        };
        self.discovery_scans = self
            .discovery_scans
            .saturating_add(1)
            .saturating_add(std::mem::take(&mut c.discovery_scans));
        let item = c.style.view();
        let flow = !item.position().is_out_of_flow() && c.style.display() != Display::None;
        let align = FlexboxItemStyle::align_self(&item).unwrap_or(align_items);
        let stretch = flex::stretches(
            taffy::FlexDirection::Row,
            item.margin().map(taffy::LengthPercentageAuto::is_auto),
            align,
            item.size().height,
        );
        let new = ChildSummary {
            count: c.count,
            floats: c.floats,
            positioned: c.subtree_has_positioned(),
            // A typed parent asks its children their inherent size; a CSS
            // parent's probes ask their content size too, where a width
            // reads a height wherever it does in their inherent size.
            width_reads_height: c.width_reads_height,
            flow_width_reads_height: flow && c.content_width_reads_height,
            // Contributions ask for inherent widths. A child's block
            // dependency reaches us only via a percentage or a stretch.
            // Grid accounts separately for its track sizing probes.
            intrinsic_block: flow
                && !matches!(item.size().width.expand(), taffy::style::ExpandedDimension::Length(_))
                && (c.intrinsic_depends_on_block() || ratio::of(&item).is_some())
                && (c.style.reads_parent().height
                    || if let Some(t) = self.typed {
                        t.kind == typed::Kind::Row
                            && matches!(
                                c.item.slot,
                                typed::Slot::Hug | typed::Slot::Fit(_) | typed::Slot::Fill(_)
                            )
                            && c.item.align.unwrap_or_else(|| typed::alignment(align_items.keyword))
                                == typed::Align::Stretch
                            && item.size().height.is_auto()
                    } else {
                        self.style.display() == Display::Flex
                            && axes::is_row(container.flex_direction())
                            && !axes::is_multi_line(container.flex_wrap())
                            && stretch
                    }),
            // Any in-flow child can supply the first line. Account for
            // changes here so a single edit never scans all the siblings.
            baseline_reads_height: self.typed.is_some_and(|t| {
                use typed::{Align, Kind, Slot};
                if c.style.display() == Display::None || matches!(c.item.slot, Slot::Overlay(_)) {
                    return false;
                }
                if c.style.reads_parent().height || ratio::of(&item).is_some() {
                    return true;
                }
                match t.kind {
                    Kind::Column => matches!(c.item.slot, Slot::Fill(_) | Slot::Fit(_) | Slot::Spacer),
                    Kind::Stack => match c.item.slot {
                        Slot::Child(p) => matches!(p.y, Align::Center | Align::End),
                        Slot::Matching => true,
                        _ => false,
                    },
                    Kind::Row => match c.item.align.unwrap_or_else(|| typed::alignment(align_items.keyword)) {
                        Align::Center | Align::End => true,
                        Align::Stretch => c.baseline_reads_height,
                        Align::Start => false,
                    },
                }
            }),
            row_reads_height: flow && (c.reads_available_height || stretch && c.content_width_reads_height),
        };
        let old = std::mem::replace(&mut c.accounted, new);
        for ((total, old), new) in self.child_totals.iter_mut().zip(old.counts()).zip(new.counts()) {
            *total = total.saturating_sub(old).saturating_add(new);
        }
        std::mem::take(&mut c.flow_membership_changed)
    }

    fn reindex_children(&mut self) -> bool {
        let mut membership_changed = false;
        self.child_totals = [0; 8];
        self.dirty_slots.clear();
        for i in 0..self.children.len() {
            if let Some(c) = self.children.get_mut(i) {
                c.accounted = ChildSummary::default();
                c.queued = c.pending || c.verify || c.relayout || c.reposition;
                if c.queued {
                    self.dirty_slots.push(i);
                }
            }
            membership_changed |= self.account_child(i);
        }
        membership_changed
    }

    /// Settle a child edit against the parent's unchanged slot order and style.
    pub fn settle_child(&mut self, i: usize, change: Change) -> Change {
        if i >= self.children.len() {
            return self.settle(false, true, change);
        }
        let had_positioned = self.subtree_has_positioned();
        let membership_changed = self.account_child(i);
        if change != Change::None
            && let Some(c) = self.children.get(i).map(Self::marked_cause)
        {
            self.mark_cause(c);
        }
        if change != Change::None
            && let Some(c) = self.children.get_mut(i)
            && !std::mem::replace(&mut c.queued, true)
        {
            self.dirty_slots.push(i);
        }
        self.finish_settle(false, membership_changed, change, had_positioned)
    }

    fn finish_settle(&mut self, style: bool, content: bool, children: Change, had_positioned: bool) -> Change {
        self.count = u32::try_from(self.child_totals[0].saturating_add(1)).unwrap_or(u32::MAX);
        // What its answers read changed: its cached answers, and its
        // parent's built on them, were matched on what it read before.
        let reads = self.heights_read();
        let style = style || reads != self.heights();
        self.set_heights(reads);
        self.floats = self.style.view().float().is_floated() || self.child_totals[1] != 0;
        // Out-of-flow boxes inside it before or after the change: one that
        // left or joined its containing block's list is not laid out alone.
        let own = self.out_of_flow();
        let switched = std::mem::replace(&mut self.was_out_of_flow, own) != own;
        self.flow_membership_changed |= switched;
        let has_positioned = self.subtree_has_positioned();
        let positioning_changed = switched || had_positioned != has_positioned;
        let positioned_before_or_after = had_positioned || has_positioned;
        if switched {
            self.hoisted_frame = None;
            self.placement = None;
        }
        // Slot and style changes can move a positioned descendant even if
        // every in-flow size still agrees. Its containing block must place it.
        self.reposition |= (style && own)
            || (positioned_before_or_after && content && !self.children.is_empty())
            || positioning_changed;
        // Whatever this node's own change, a child that changed inside is
        // laid out (or checked) before it, else its flags would outlive the pass.
        if children != Change::None {
            self.pending = true;
        }
        if style {
            self.relayout = false;
        }
        if style || content {
            // Its items' answers were kept for this style and these children.
            self.stack = None;
            self.grid.clear();
        }
        // A box in its parent's block formatting context with a float in it
        // places that float for its siblings (and alone, in a context of
        // its own, would place it elsewhere), and one an out-of-flow box
        // joined or left changes its containing block's list: either way
        // its parent lays out again.
        let goes_up = (self.floats && self.in_flow) || positioning_changed;
        if style
            && !goes_up
            && self.hoisted_frame.is_some()
            && self
                .placement
                .as_ref()
                .is_some_and(|p| p.style == self.static_style() && p.candidate.position == self.style.view().position())
        {
            self.invalidate();
            self.verify = false;
            self.discard_check();
            return Change::Inner;
        }
        if style || content || children == Change::Outer {
            if goes_up {
                self.invalidate();
                self.verify = false;
                self.discard_check();
                return Change::Outer;
            }
            if !style && !positioned_before_or_after && self.is_boundary() {
                self.invalidate();
                self.relayout = true;
                return Change::Inner;
            }
            // A verified answer includes the unclaimed candidates and their
            // static positions. The rect of a claimed box travels separately.
            if !style && !self.verify {
                if let Some(check) = self.cache.take_check() {
                    self.invalidate();
                    self.check = check;
                    self.verify = true;
                    return Change::Inner;
                }
            } else if !style {
                // Checked already this pass: the old answers stand as they were.
                self.invalidate();
                return Change::Inner;
            }
            self.invalidate();
            self.verify = false;
            self.discard_check();
            // With no complete set of answers to verify, the containing
            // block owes this box a placement even if its flow parent
            // verifies unchanged. Keep that obligation across Change::Outer.
            self.reposition |= self.out_of_flow();
            return Change::Outer;
        }
        if children == Change::Inner {
            return Change::Inner;
        }
        Change::None
    }

    /// [`Self::settle`] for a node patched while it is not laid out (it,
    /// or an ancestor, takes no space: ADR-0026, "As built (K4e)"). No
    /// layout runs to take up a check of its old answers or a relayout
    /// alone, so whatever changed drops its cached results outright: shown
    /// again, it lays out afresh, as a node Chrome makes a layout object
    /// for again. One that did not change keeps its cache.
    pub fn settle_unlaid(&mut self, style: bool, content: bool, children: Change) -> Change {
        let change = self.settle(style, content, children);
        if change == Change::None {
            return Change::None;
        }
        self.invalidate();
        self.verify = false;
        self.discard_check();
        self.relayout = false;
        self.stack = None;
        self.grid.clear();
        Change::Outer
    }

    /// Recount every subtree (a tree built directly, not settled).
    #[cfg(any(test, feature = "testing"))]
    pub fn recount(&mut self) -> u32 {
        self.count = self
            .children
            .iter_mut()
            .fold(1_u32, |n, c| n.saturating_add(c.recount()));
        self.reindex_children();
        let reads = self.heights_read();
        if reads != self.heights() {
            // Its answers were matched on what it read before.
            self.invalidate();
            self.set_heights(reads);
        }
        self.floats = self.style.view().float().is_floated() || self.children.iter().any(|c| c.floats);
        self.was_out_of_flow = self.out_of_flow();
        self.count
    }

    /// Lay this tree out as a root in `available`: first what changed
    /// inside, bottom up (boundaries laid out alone, changed nodes checked
    /// against their old answers), then from the root down whatever that
    /// left without a cached result.
    pub fn compute_root(&mut self, available: Size<AvailableSpace>, cx: &mut L::Cx, schedule: Schedule) -> Stats {
        #[cfg(any(test, feature = "testing"))]
        let _scope = self.trace.begin();
        self.compute_pass(available, cx, schedule)
    }

    fn compute_pass(&mut self, available: Size<AvailableSpace>, cx: &mut L::Cx, schedule: Schedule) -> Stats {
        let mut stats = RunStats {
            counts: Stats {
                scanned: std::mem::take(&mut self.discovery_scans),
                ..Stats::default()
            },
            ..RunStats::default()
        };
        // The last pass unwound part-way: a job had cleared its node's
        // flags before it ran, an algorithm had cleared a cache it never
        // refilled, a parent kept results built on children it had not
        // reached. Which of them is unknowable from here, so all of it
        // goes: the tree lays out as a cold one does.
        if std::mem::take(&mut self.in_pass) {
            self.unwind();
        }
        // Nothing changed: nothing to ask.
        let clean = !(self.pending || self.verify || self.relayout || self.reposition);
        let same_space = self.root_space == Some(available);
        if clean && self.cache.has_layout() && same_space {
            return stats.counts;
        }
        stats.pass = next_run();
        self.in_pass = true;
        if !same_space && self.pending {
            self.invalidate();
        }
        self.root_space = Some(available);
        self.parent_use = ParentUse::Other;
        if relayout(self, cx, schedule, &mut stats)
            || !self.overflow_deltas.is_empty()
            || !self.place_slots.is_empty()
            || !self.anchor_moves.is_empty()
        {
            self.invalidate();
        }
        self.reposition = false;
        self.anchor_moves.clear();
        self.place_slots.clear();
        self.overflow_deltas.clear();
        // Local jobs have updated the indices. A run that changed the root's
        // candidates cleared initial_block, and a failed placement cleared
        // the final cache. Otherwise every viewport-owned slot is still placed.
        if same_space && self.initial_block.is_some() && self.cache.has_layout() {
            self.in_pass = false;
            return stats.counts;
        }
        let mut view = View {
            node: &mut *self,
            cx: &mut *cx,
            schedule,
            stats: &mut stats,
            placing_root: true,
            grid_measure: None,
            oof_area: taffy::Size::NONE,
        };
        view.oof_area = available.into_options();
        taffy::compute_root_layout(&mut view, NodeId::new(SELF), available);
        self.in_pass = false;
        stats.counts
    }

    /// Drop everything a pass keeps, in the whole subtree: after one that
    /// unwound, its next pass is a cold one.
    fn unwind(&mut self) {
        #[cfg(any(test, feature = "testing"))]
        {
            self.trace.raw = None;
            self.trace.served = None;
        }
        for c in &mut self.children {
            c.unwind();
        }
        self.invalidate();
        self.pending = false;
        self.queued = false;
        self.dirty_slots.clear();
        self.verify = false;
        self.relayout = false;
        self.failed = false;
        self.overflow_deltas.clear();
        self.reposition = false;
        self.hoisted_frame = None;
        self.placement = None;
        self.anchor_moves.clear();
        self.anchor_routes.clear();
        self.place_slots.clear();
        self.initial_block = None;
        self.discard_check();
        self.stack = None;
        self.grid.clear();
        self.cells.clear();
        self.batched = [None; BATCHED];
        self.root_space = None;
    }

    /// The node `id` names in this node's view.
    #[must_use]
    pub fn resolve(&self, id: NodeId) -> Option<&Self> {
        let id = u64::from(id);
        if id == SELF {
            return Some(self);
        }
        if id >= FOREIGN {
            let &(child, inner) = self.foreign.get(usize::try_from(id.saturating_sub(FOREIGN)).ok()?)?;
            return self.children.get(child)?.resolve(NodeId::new(inner));
        }
        self.children.get(usize::try_from(id).ok()?)
    }

    fn resolve_mut(&mut self, id: u64) -> Option<&mut Self> {
        if id == SELF {
            return Some(self);
        }
        if id >= FOREIGN {
            let &(child, inner) = self.foreign.get(usize::try_from(id.saturating_sub(FOREIGN)).ok()?)?;
            return self.children.get_mut(child)?.resolve_mut(inner);
        }
        self.children.get_mut(usize::try_from(id).ok()?)
    }

    /// The out-of-flow boxes it is the containing block of, as its view names them.
    #[must_use]
    pub fn hoisted(&self) -> &[NodeId] {
        &self.hoisted
    }

    fn out_of_flow(&self) -> bool {
        let s = self.style.view();
        s.position().is_out_of_flow() && self.style.display() != Display::None
    }

    fn subtree_has_positioned(&self) -> bool {
        self.was_out_of_flow || self.child_totals[2] != 0
    }

    /// Snap the tree's layout to whole pixels as Taffy's `round_layout`
    /// does, into [`Node::rounded`] (what Taffy's fixtures expect; `gui`
    /// itself lays out in fractions, ADR-0006).
    #[cfg(any(test, feature = "testing"))]
    pub fn round(&mut self) {
        round(self, 0.0, 0.0);
    }
}

#[cfg(any(test, feature = "testing"))]
fn round<S: NodeStyle, L: Measure>(node: &mut Node<S, L>, x: f32, y: f32) {
    let u = node.layout;
    let mut l = u;
    let (cx, cy) = (x + u.location.x, y + u.location.y);
    l.location.x = cx.round() - x.round();
    l.location.y = cy.round() - y.round();
    l.size.width = (cx + u.size.width).round() - cx.round();
    l.size.height = (cy + u.size.height).round() - cy.round();
    node.rounded = l;
    for c in &mut node.children {
        if !c.out_of_flow() {
            round(c, cx, cy);
        }
    }
    let hoisted = node.hoisted.clone();
    for id in hoisted {
        if let Some(c) = node.resolve_mut(u64::from(id)) {
            round(c, cx, cy);
        }
    }
}

/// Re-run the positioning algorithm for a slot owned by this containing block.
fn replace_positioned<S: NodeStyle, L: Measure>(
    node: &mut Node<S, L>,
    target: overflow::Hoisted,
    initial: bool,
    cx: &mut L::Cx,
    schedule: Schedule,
    stats: &mut RunStats,
) -> Option<bool> {
    let id = *node.hoisted.get(target.slot)?;
    let c = node.resolve(id)?;
    let p = c.placement.as_ref()?;
    let (candidate, area) = (p.candidate, p.area);
    if candidate.node != id || c.hoisted_frame?.owner != target.owner {
        return None;
    }
    let old = target.frame.contribution(c.layout.scrollable_overflow_rect);
    let direction = node.style.view().direction();
    let claims = if initial {
        taffy::ContainingBlockClaims::ALL
    } else {
        node.style.view().is_containing_block()
    };
    let mut view = View {
        node,
        cx,
        schedule,
        stats,
        placing_root: false,
        grid_measure: None,
        oof_area: taffy::Size::NONE,
    };
    view.oof_area = area.size.map(Some);
    let out = taffy::compute_oof_layout_for_area(&mut view, NodeId::new(SELF), &[candidate], area, direction, claims);
    if out.hoisted != [id] || !out.unclaimed.is_empty() {
        return None;
    }
    let c = node.resolve_mut(u64::from(id))?;
    let l = c.layout;
    let x = l.location.x - area.offset.x;
    let style = c.style.view();
    let frame = overflow::Frame {
        origin: taffy::Point {
            x: if direction.is_rtl() {
                area.size.width - x - l.size.width
            } else {
                x
            },
            y: l.location.y - area.offset.y,
        },
        size: l.size,
        overflow: style.overflow(),
        contain: style.contain(),
        child: overflow::ChildSpace::new(l.border, direction.is_rtl(), style.direction().is_rtl()),
        ..target.frame
    };
    drop(style);
    c.hoisted_frame = Some(overflow::Hoisted { frame, ..target });
    let full = frame.contribution(l.scrollable_overflow_rect);
    let index = if initial {
        &mut node.initial_block.as_mut()?.union
    } else {
        node.positioned_union.as_deref_mut()?
    };
    index.positioned_edge(target.slot, old, false);
    index.positioned_edge(target.slot, full, true);
    if !initial {
        node.overflow_union.positioned = index.rect();
    }
    Some(old != full)
}

/// A pending child's placement and overflow work survives even when
/// its parent's size check succeeds. Route it in the parent's coordinate
/// system, whether the child ran locally or awaits a new proposal.
fn collect_child_work<S: NodeStyle, L: Measure>(node: &mut Node<S, L>, i: usize, deferred: bool) -> bool {
    let mut stale = false;
    let read = node.baseline_read.reads(i);
    let Some(c) = node.children.get_mut(i) else { return true };
    // A boundary's first baseline moved: stale only if read (issue 1033).
    stale |= std::mem::take(&mut c.baseline_moved) && read;
    let mut moves = std::mem::take(&mut c.anchor_moves);
    for (old, new) in moves.drain(..) {
        stale |= !node.move_anchor(i, old, new);
    }
    let Some(c) = node.children.get_mut(i) else { return true };
    c.anchor_moves = moves;
    let failed = std::mem::take(&mut c.failed) || (deferred && c.out_of_flow());
    let reposition = std::mem::take(&mut c.reposition);
    node.place_slots.append(&mut c.place_slots);
    if (reposition || failed)
        && c.out_of_flow()
        && let Some(target) = c.hoisted_frame
        && c.placement
            .as_ref()
            .is_some_and(|p| p.candidate.position == c.style.view().position() && p.style == c.static_style())
    {
        node.place_slots.push(target);
    } else {
        stale |= failed;
        node.reposition |= reposition || (failed && c.out_of_flow());
    }
    node.overflow_deltas.append(&mut c.overflow_deltas);
    stale
}

fn defer_to_parent<S: NodeStyle, L: Measure>(node: &mut Node<S, L>) {
    // Invalidate only the pending paths. The next top-down visit supplies
    // their actual proposals, including those of fixed-size boundaries.
    while let Some(i) = node.dirty_slots.pop() {
        if let Some(child) = node.children.get_mut(i) {
            child.queued = false;
            defer_to_parent(child);
            child.discard_check();
            child.verify = false;
            child.relayout = false;
            child.invalidate();
            // The parent already owes a fresh answer. If it cannot route
            // a moved anchor, its containing block must place it again.
            if collect_child_work(node, i, true) {
                node.reposition = true;
            }
        }
    }
    node.pending = false;
}

/// Lay out what changed in `node`'s subtree, deepest first: children that
/// wait as jobs (in parallel when there are enough), then the node itself
/// if it changed or a child's answers did. Returns whether its own answers
/// may have changed (its parent's results are then stale).
fn relayout<S: NodeStyle, L: Measure>(
    node: &mut Node<S, L>,
    cx: &mut L::Cx,
    schedule: Schedule,
    stats: &mut RunStats,
) -> bool {
    let mut stale = false;
    // A retained proposal is safe for a lone job, or independent
    // boundaries. With several jobs an in-flow sibling's answer may
    // change the space available to the others before they are placed.
    if node.pending
        && (node.cache.is_empty()
            || node.dirty_slots.len() > 1
                && node.dirty_slots.iter().any(|&i| {
                    node.children
                        .get(i)
                        .is_some_and(|c| !c.out_of_flow() && !c.is_boundary())
                }))
    {
        // A float context deliberately kept no placement. With no
        // local answer to replay, a deferred edit still needs its parent.
        stale = !node.cache.is_empty() || node.cache.lost_answer();
        defer_to_parent(node);
    }
    if node.pending {
        node.pending = false;
        // Preserve the index and the pre-job rect while jobs borrow disjoint
        // children on the pool. The sparse return path also handles reverse
        // schedules without a second scan over the parent's children.
        let mut changed = smallvec::SmallVec::<[(usize, taffy::Rect<f32>); 1]>::new();
        node.dirty_slots.sort_unstable();
        let mut remaining = &mut node.children[..];
        let mut offset = 0;
        let mut jobs = Vec::new();
        for i in node.dirty_slots.drain(..) {
            let Some(at) = i.checked_sub(offset) else { continue };
            let Some((_, right)) = remaining.split_at_mut_checked(at) else {
                break;
            };
            let Some((child, rest)) = right.split_first_mut() else {
                break;
            };
            remaining = rest;
            child.queued = false;
            #[cfg(any(test, feature = "testing"))]
            {
                child.trace.intrinsic_parent = false;
            }
            offset = i.saturating_add(1);
            stats.scanned = stats.scanned.saturating_add(1);
            if child.relayout || child.verify || child.pending || child.reposition {
                changed.push((i, child.layout.scrollable_overflow_rect));
                jobs.push(child);
            }
        }
        if schedule.reverse {
            jobs.reverse();
        }
        let pass = stats.pass;
        stats.add(jobs_run(jobs, cx, schedule, &|job, cx| {
            let mut s = RunStats {
                pass,
                ..RunStats::default()
            };
            job.failed = relayout(job, cx, schedule, &mut s);
            s.counts
        }));
        let mut overflow_self = false;
        for (i, old) in changed {
            stale |= collect_child_work(node, i, false);
            let Some(c) = node.children.get_mut(i) else { continue };
            let new = c.layout.scrollable_overflow_rect;
            if old != new {
                if c.out_of_flow()
                    && let Some(target) = c.hoisted_frame
                {
                    node.overflow_deltas.push(overflow::Delta { target, old, new });
                } else if let Some((_, frame)) = c.overflow_frame.filter(|(epoch, _)| *epoch == node.run) {
                    overflow_self |= node.overflow_union.replace(i, frame, old, new);
                } else {
                    stale = true;
                }
            }
        }
        if let Some(index) = node.positioned_union.as_mut() {
            overflow_self |= index.apply_hoisted(node.run, &mut node.overflow_deltas);
            node.overflow_union.positioned = index.rect();
        }
        if let Some(icb) = node.initial_block.as_mut() {
            let changed = icb.union.apply_hoisted(icb.owner, &mut node.overflow_deltas);
            stats.overflow_walk = stats.overflow_walk.saturating_add(u64::from(changed));
        }
        let mut slots = std::mem::take(&mut node.place_slots);
        slots.sort_unstable_by_key(|target| (target.owner, target.slot));
        slots.dedup_by_key(|target| (target.owner, target.slot));
        slots.retain(|target| {
            let initial = node.initial_block.as_ref().is_some_and(|icb| icb.owner == target.owner);
            if !initial && target.owner != node.run {
                return true;
            }
            match replace_positioned(node, *target, initial, cx, schedule, stats) {
                Some(changed) => overflow_self |= changed && !initial,
                None => stale = true,
            }
            false
        });
        node.place_slots = slots;
        stale |= node.reposition;

        if overflow_self && !stale {
            stats.overflow_walk = stats.overflow_walk.saturating_add(1);
            let rect = node.overflow_union.rect();
            node.cache.patch_overflow(rect);
            node.moved |= rect != node.layout.scrollable_overflow_rect;
            node.layout.scrollable_overflow_rect = rect;
        }
    }
    // The root has no parent to protect by rechecking its old layout.
    // Its viewport proposal below is the sole owner of root placement.
    if node.root_space.is_some() && (node.verify || stale || node.relayout) {
        node.verify = false;
        node.relayout = false;
        node.discard_check();
        return true;
    }
    let mut outer = false;
    if node.verify || stale {
        let check = if node.verify {
            Some(std::mem::take(&mut node.check))
        } else {
            node.cache.take_check()
        };
        node.verify = false;
        node.invalidate();
        match check {
            // An out-of-flow box inside is laid out by its containing block,
            // whose answers carry its overflow: the node's own answers
            // agreeing says nothing about it, so the change goes up.
            Some(check) => outer = !verify(node, check, cx, schedule, stats) || node.reposition,
            None if node.is_boundary() && !node.subtree_has_positioned() => node.relayout = true,
            None => outer = true,
        }
    }
    if node.relayout {
        node.relayout = false;
        if let Some(input) = node.input {
            // A boundary's own job: its parent's question, asked again.
            stats.asked.count(&input);
            // Its parent fixed its size, but may have read its first
            // baseline: what moved goes up as far as the parent read it
            // (issue 1033).
            let asked = node.asked(input);
            let before = node.cache.final_answer(&asked, node.reads(asked.sizing_mode)).cloned();
            let out = compute(node, input, None, cx, schedule, stats);
            let moved = before.map_or(cache::Moved::Answer, |b| cache::moved(&b, &out));
            if cache::boundary_whole_answer() {
                outer |= moved != cache::Moved::Nothing;
            } else if !cache::boundary_size_only() {
                outer |= moved == cache::Moved::Answer;
                node.baseline_moved = moved == cache::Moved::First;
            }
            node.publish_overflow(&out);
        }
    }
    outer
}

/// Lay `node` out again for each answer it gave; whether every new answer
/// equals the old, stopping at the first that does not. Final layouts run
/// last, so its children are left placed for the one its parent used.
fn verify<S: NodeStyle, L: Measure>(
    node: &mut Node<S, L>,
    mut check: Vec<cache::Answer>,
    cx: &mut L::Cx,
    schedule: Schedule,
    stats: &mut RunStats,
) -> bool {
    check.sort_by_key(|a| a.input.run_mode == RunMode::PerformLayout);
    let mut answers = check.into_iter();
    while let Some(answer) = answers.next() {
        // Each answer checked is its question asked again.
        stats.asked.count(&answer.input);
        // Its run's outcome is this answer's sameness (§3.3).
        let output = if answer.in_flow {
            // Laid out in a block formatting context that had no floats (a
            // box in one with floats is never cached): a fresh one is the same.
            let mut bfc = BlockFormattingContext::new();
            let mut root = bfc.root_block_context();
            let mut ctx = root.sub_context(0.0, [0.0, 0.0]);
            compute_against(
                node,
                answer.input,
                Some(&mut ctx),
                cx,
                schedule,
                stats,
                Some(&answer.output),
            )
        } else {
            compute_against(node, answer.input, None, cx, schedule, stats, Some(&answer.output))
        };
        // An old answer that read no available height may have answered the
        // parent under other heights too: it stands only if the new one is as free.
        let same = match answer.input.run_mode {
            // The complete measure includes both lines and all margins.
            RunMode::ComputeSize => cache::SizeAnswer::of(&output) == cache::SizeAnswer::of(&answer.output),
            _ => {
                let mut previous = answer.output;
                node.publish_overflow(&output);
                if previous.oof_candidates != output.oof_candidates {
                    let before = previous.oof_candidates.as_mut_slice();
                    let after = output.oof_candidates.as_slice();
                    if before.len() == after.len()
                        && before
                            .iter()
                            .zip(after)
                            .all(|(a, b)| a.node == b.node && a.order == b.order && a.position == b.position)
                    {
                        for (a, b) in before.iter_mut().zip(after) {
                            if a != b {
                                node.anchor_moves.push((*a, *b));
                                *a = *b;
                            }
                        }
                    }
                }
                cache::moved(&previous, &output) == cache::Moved::Nothing
            }
        } && (!answer.free_height
            || node.cache.is_free(&answer.input, node.reads(answer.input.sizing_mode)));
        // One answer differs: the parent lays out again, asking what it
        // needs (what this run found is cached for it).
        if !same {
            for remaining in answers {
                node.cache.unverified(remaining);
            }
            node.anchor_moves.clear();
            return false;
        }
    }
    true
}

/// Run `run` on each of `jobs`: on the layout pool when there are enough
/// of them, grouped so each job is worth sending, else here in order.
fn jobs_run<'a, S: NodeStyle, L: Measure>(
    jobs: Vec<&'a mut Node<S, L>>,
    cx: &mut L::Cx,
    schedule: Schedule,
    run: &Job<'_, S, L>,
) -> Stats {
    let total = jobs.iter().fold(0_u32, |n, j| n.saturating_add(j.count));
    if !schedule.parallel || jobs.len() < 2 || total < BATCH_NODES {
        let mut stats = Stats::default();
        for job in jobs {
            stats.add(run(job, cx));
        }
        return stats;
    }
    // Groups of at least `JOB_NODES` nodes, at most a few per thread.
    let threads = u32::try_from(pool().current_num_threads()).unwrap_or(1).max(1);
    let size = total.checked_div(threads.saturating_mul(4)).unwrap_or(0).max(JOB_NODES);
    let mut groups: Vec<Vec<&'a mut Node<S, L>>> = Vec::new();
    let mut current: Vec<&'a mut Node<S, L>> = Vec::new();
    let mut weight = 0_u32;
    for job in jobs {
        weight = weight.saturating_add(job.count);
        current.push(job);
        if weight >= size {
            groups.push(std::mem::take(&mut current));
            weight = 0;
        }
    }
    if !current.is_empty() {
        groups.push(current);
    }
    #[cfg(any(test, feature = "testing"))]
    let pass = trace::current();
    #[cfg(any(test, feature = "testing"))]
    let run = &|node: &mut Node<S, L>, cx: &mut L::Cx| {
        let _scope = trace::enter(pass.clone());
        run(node, cx)
    };
    let mut stats = S::run_jobs(&mut groups, cx, run, TOKEN);
    stats.jobs = stats
        .jobs
        .saturating_add(u64::try_from(groups.len()).unwrap_or(u64::MAX));
    stats
}

/// Lay `node` out for `input`, from its cache when it holds the answer.
fn compute<S: NodeStyle, L: Measure>(
    node: &mut Node<S, L>,
    input: LayoutInput,
    block: Option<&mut BlockContext<'_>>,
    cx: &mut L::Cx,
    schedule: Schedule,
    stats: &mut RunStats,
) -> LayoutOutput {
    compute_against(node, input, block, cx, schedule, stats, None)
}

fn compute_against<S: NodeStyle, L: Measure>(
    node: &mut Node<S, L>,
    input: LayoutInput,
    block: Option<&mut BlockContext<'_>>,
    cx: &mut L::Cx,
    schedule: Schedule,
    stats: &mut RunStats,
    previous: Option<&LayoutOutput>,
) -> LayoutOutput {
    if intrinsic::horizontal(input) {
        #[cfg(any(test, feature = "testing"))]
        if node.trace.variant == TraceVariant::IntrinsicLayout {
            let layout = LayoutInput {
                run_mode: RunMode::PerformLayout,
                axis: taffy::RequestedAxis::Both,
                ..input
            };
            let placed = compute(node, layout, None, cx, schedule, stats);
            return LayoutOutput::from_outer_size(Size {
                width: placed.size.width,
                height: 0.,
            });
        }
        return intrinsic::width(node, input, cx, schedule, stats);
    }
    #[cfg(any(test, feature = "testing"))]
    let raw = {
        let raw = node.trace.raw.take().unwrap_or(input);
        node.trace.intrinsic_run = node.trace.intrinsic_parent || trace::intrinsic(raw);
        raw
    };
    stats.calls = stats.calls.saturating_add(1);
    let input = intrinsic::resolve(node, input, cx, schedule, stats);
    let input = node.asked(input);
    let mut view = View {
        node,
        cx,
        schedule,
        stats,
        placing_root: false,
        grid_measure: None,
        oof_area: taffy::Size::NONE,
    };
    if input.run_mode == RunMode::PerformHiddenLayout {
        let out = taffy::compute_hidden_layout(&mut view, NodeId::new(SELF));
        #[cfg(any(test, feature = "testing"))]
        view.node.trace.observe(&view.node.children, raw, input, true, &out);
        return out;
    }
    // In a block formatting context with floats, a box's layout reads where
    // they are, and one with floats in it places them for its siblings:
    // neither is in a cache key, so such a box lays out each time.
    view.node.in_flow = block.is_some();
    if block.as_ref().is_some_and(|b| b.has_floats() || view.node.floats) {
        view.node.cache.lose();
        // A final layout not kept places the subtree for itself: the one
        // kept from an earlier run no longer answers as a final layout.
        if input.run_mode == RunMode::PerformLayout {
            view.node.cache.unplace();
        }
        let out = run(&mut view, input, block, previous);
        #[cfg(any(test, feature = "testing"))]
        view.node.trace.observe(&view.node.children, raw, input, true, &out);
        return out;
    }
    #[cfg(any(test, feature = "testing"))]
    let mut ran = false;
    let out = taffy::compute_cached_layout(&mut view, NodeId::new(SELF), input, |view, _, input| {
        #[cfg(any(test, feature = "testing"))]
        {
            ran = true;
        }
        run(view, input, block, previous)
    });
    #[cfg(any(test, feature = "testing"))]
    view.node.trace.observe(&view.node.children, raw, input, ran, &out);
    out
}

/// Lay `node` out for `input`, outside any block formatting context, its
/// cache just found not to hold the answer: its own algorithm runs and the
/// answer is kept (`compute` without looking it up a second time).
fn compute_missed<S: NodeStyle, L: Measure>(
    node: &mut Node<S, L>,
    input: LayoutInput,
    cx: &mut L::Cx,
    schedule: Schedule,
    stats: &mut RunStats,
) -> LayoutOutput {
    #[cfg(any(test, feature = "testing"))]
    let raw = {
        let raw = node.trace.raw.take().unwrap_or(input);
        node.trace.intrinsic_run = node.trace.intrinsic_parent || trace::intrinsic(raw);
        raw
    };
    stats.calls = stats.calls.saturating_add(1);
    let input = node.asked(input);
    let mut view = View {
        node,
        cx,
        schedule,
        stats,
        placing_root: false,
        grid_measure: None,
        oof_area: taffy::Size::NONE,
    };
    view.node.in_flow = false;
    let output = run(&mut view, input, None, None);
    #[cfg(any(test, feature = "testing"))]
    view.node.trace.observe(&view.node.children, raw, input, true, &output);
    view.cache_store(NodeId::new(SELF), &input, output.clone());
    output
}

/// Run `view`'s node's own algorithm for `input` (a cache miss).
fn run<S: NodeStyle, L: Measure>(
    view: &mut View<'_, S, L>,
    input: LayoutInput,
    block: Option<&mut BlockContext<'_>>,
    previous: Option<&LayoutOutput>,
) -> LayoutOutput {
    view.stats.misses = view.stats.misses.saturating_add(1);
    // The op (ADR-0051 §3.3): charged at the node's site, for its mark
    // this pass or the cause of the run that asked it.
    let mut op = attr::open_row(
        crate::profile::Op::LayoutRun,
        view.node.site,
        view.node.cause,
        view.node.cause_pass,
        view.node.row_stamp,
    );
    // What its answer is compared with: the answer being checked, else
    // (a final layout) the size it was last placed at.
    op.resume_shape(view.node.shape_key);
    let moves = view.node.moves;
    let output = run_own(view, input, block);
    if op.active() {
        view.node.shape_key = op.shape_key();
    }
    let still = view.node.moves == moves || input.run_mode != RunMode::PerformLayout;
    op.unchanged(
        op.active()
            && still
            && previous.map_or_else(
                || {
                    view.node
                        .cache
                        .same_output(&input, &output, view.node.reads(input.sizing_mode))
                },
                |old| {
                    if input.run_mode == RunMode::ComputeSize {
                        cache::SizeAnswer::of(&output) == cache::SizeAnswer::of(old)
                    } else {
                        output == *old
                    }
                },
            ),
    );
    output
}

/// [`run`]'s algorithm, its op opened.
fn run_own<S: NodeStyle, L: Measure>(
    view: &mut View<'_, S, L>,
    input: LayoutInput,
    block: Option<&mut BlockContext<'_>>,
) -> LayoutOutput {
    view.stats.ran.count(&input);
    view.node.free_answer = false;
    let placements = view.stats.placements;
    let old_origin = view.node.scroll_reversed;
    if input.run_mode == RunMode::PerformLayout {
        // The ids out-of-flow descendants get here are named afresh by each
        // final layout. A size probe keeps them: the final layout cached
        // still hands them out, and a probe names nothing it keeps.
        view.node.foreign.clear();
        view.node.anchor_routes.clear();
        view.node.hoisted.clear();
        view.node.initial_block = None;
        view.node.overflow_union = overflow::Union::default();
        view.node.positioned_union = None;
        view.node.scroll_reversed = (false, false);
        view.node.relayout = false;
        view.node.run = next_run();
        // Its algorithm says which children's baselines it reads, or all.
        view.node.baseline_read = BaselineRead::ALL;
    }
    let me = NodeId::new(SELF);
    let inlines = view.node.children.iter().any(|child| !child.span_overlay);
    // Both-axis probes need the baseline-contributing item at its resolved
    // proposal. The size-only shortcuts remain for single-axis questions.
    let guides = input.run_mode == RunMode::ComputeSize && input.axis == taffy::RequestedAxis::Both;
    let mut output = match (view.node.style.display(), !inlines) {
        (Display::None, _) => taffy::compute_hidden_layout(view, me),
        // A typed container: its own algorithm, named by its caller
        // (ADR-0027), and no other.
        (_, false) if view.node.typed.is_some() => typed::compute(view, input),
        // A leaf with children lays them in its content (a paragraph
        // holding elements): an inline formatting context.
        (_, false) if view.node.leaf.is_some() => inline::compute(view, input),
        (Display::Block, false) => block::compute(view, input, block),
        (Display::FlowRoot, false) => block::compute(view, input, None),
        // A container with its own ratio is the general algorithms' (its
        // size depends on its content: `ratio.rs`).
        (Display::Flex, false) if ratio::of(&view.node.style.view()).is_some() => flex::compute(view, input),
        (Display::Flex, false) => match row::compute(view, input) {
            Some(out) => out,
            None => match stack::compute(view, input) {
                Some(out) => out,
                None => flex::compute(view, input),
            },
        },
        (Display::Grid, true) if view.node.leaf.is_none() && view.node.typed.is_none() => grid::fallback(view, input),
        (Display::Grid, false) if guides || ratio::of(&view.node.style.view()).is_some() => grid::fallback(view, input),
        (Display::Grid, false) => match grid::compute(view, input) {
            Some(out) => out,
            None => grid::fallback(view, input),
        },
        (_, true) => {
            let View { node, cx, stats, .. } = view;
            let style = node.style.view();
            let cache = &mut node.cache;
            let leaf = node.leaf.as_ref();
            let alone = leaf.is_some_and(|l| l.reads().width_alone);
            #[cfg(any(test, feature = "testing"))]
            let alone = alone && node.trace.variant != TraceVariant::Uncached;
            leaf::compute_recording(
                input,
                &style,
                S::calc,
                leaf.is_some_and(Measure::replaced),
                &mut node.overflow_union.base,
                |known, available| match leaf {
                    Some(leaf) => {
                        let width = known.width.map_or(available.width, AvailableSpace::Definite);
                        let exact = known.width.is_some() && leaf.reads_known_width();
                        if alone && let Some(m) = cache.measured(width, exact) {
                            return m;
                        }
                        stats.measures = stats.measures.saturating_add(1);
                        let m = leaf.measure(cx, known, available);
                        if alone {
                            cache.keep_measured(width, exact, m);
                        }
                        m
                    }
                    None => Measured::size(Size::ZERO),
                },
            )
        }
    };
    if input.run_mode == RunMode::PerformLayout {
        #[cfg(any(debug_assertions, test))]
        view.node.overflow_union.finish();
        view.node.moved |= old_origin != view.node.scroll_reversed;
        if output.oof_candidates.is_empty() {
            taffy::compute_oof_layout(view, me, &mut output);
        } else {
            let claims = view.node.style.view().is_containing_block();
            view.node.remember_candidates(&output.oof_candidates, claims);
            for c in output.oof_candidates.as_slice() {
                if claims.for_position(c.position) {
                    view.node.index_candidate(c.node, None);
                }
            }
            // Positioned descendants are unioned after the in-flow end padding.
            let inflow = std::mem::replace(&mut output.scrollable_overflow_rect, taffy::Rect::ZERO);
            view.oof_area = output
                .oof_positioning_area
                .map_or(Size::NONE, |area| area.size.map(Some));
            taffy::compute_oof_layout(view, me, &mut output);
            view.node.overflow_union.positioned = output.scrollable_overflow_rect;
            if let Some(area) = output.oof_positioning_area
                && !view.node.hoisted.is_empty()
            {
                let union = view.node.index_hoisted(area, 0, view.node.run);
                output.scrollable_overflow_rect = union.rect();
                view.node.overflow_union.positioned = output.scrollable_overflow_rect;
                view.node.positioned_union = Some(Box::new(union));
            }
            for (i, c) in output.oof_candidates.as_slice().iter().enumerate() {
                view.node.index_candidate(c.node, Some(i));
            }
            output.scrollable_overflow_rect = inflow.union(output.scrollable_overflow_rect);
        }
        if !view.node.children.is_empty() {
            view.stats.placements = view.stats.placements.saturating_add(1);
        }
    } else if view.stats.placements != placements {
        // A probe that placed something below: the final layout cached
        // is no longer what the subtree shows.
        view.node.cache.unplace();
    }
    output
}

/// One node and its children, as Taffy's algorithms see them.
struct View<'a, S: NodeStyle, L: Measure> {
    node: &'a mut Node<S, L>,
    cx: &'a mut L::Cx,
    schedule: Schedule,
    stats: &'a mut RunStats,
    /// Only Taffy's outer compute_root_layout adapter places against the viewport.
    placing_root: bool,
    /// In a dry Taffy grid pass capture the row span instead of publishing tracks.
    grid_measure: Option<f32>,
    oof_area: Size<Option<f32>>,
}

impl<S: NodeStyle, L: Measure> View<'_, S, L> {
    fn get(&self, id: NodeId) -> &Node<S, L> {
        self.node.resolve(id).unwrap_or(&*self.node)
    }

    /// The id, in this view, of `inner` as child `child`'s view names it.
    fn foreign_id(&mut self, child: usize, inner: u64) -> u64 {
        let at = self
            .node
            .foreign
            .iter()
            .position(|&e| e == (child, inner))
            .unwrap_or_else(|| {
                self.node.foreign.push((child, inner));
                self.node.foreign.len().saturating_sub(1)
            });
        FOREIGN.saturating_add(u64::try_from(at).unwrap_or(0))
    }

    /// Taffy's `LayoutPartialTreeExt::measure_child_size`.
    #[expect(clippy::too_many_arguments, reason = "Taffy's signature")]
    fn measure_child_size(
        &mut self,
        id: NodeId,
        known_dimensions: Size<Option<f32>>,
        parent_size: Size<Option<f32>>,
        available_space: Size<AvailableSpace>,
        sizing_mode: taffy::SizingMode,
        axis: taffy::AbsoluteAxis,
        vertical_margins_are_collapsible: taffy::Line<bool>,
    ) -> f32 {
        self.child_layout(
            id,
            LayoutInput {
                known_dimensions,
                known_dimensions_are_definite: Size {
                    width: true,
                    height: true,
                },
                parent_size,
                available_space,
                sizing_mode,
                axis: axis.into(),
                run_mode: RunMode::ComputeSize,
                vertical_margins_are_collapsible,
            },
            None,
        )
        .size
        .get_abs(axis)
    }

    /// Taffy's `LayoutPartialTreeExt::perform_child_layout`.
    fn perform_child_layout(
        &mut self,
        id: NodeId,
        known_dimensions: Size<Option<f32>>,
        parent_size: Size<Option<f32>>,
        available_space: Size<AvailableSpace>,
        sizing_mode: taffy::SizingMode,
        vertical_margins_are_collapsible: taffy::Line<bool>,
    ) -> LayoutOutput {
        self.child_layout(
            id,
            LayoutInput {
                known_dimensions,
                known_dimensions_are_definite: Size {
                    width: true,
                    height: true,
                },
                parent_size,
                available_space,
                sizing_mode,
                axis: taffy::RequestedAxis::Both,
                run_mode: RunMode::PerformLayout,
                vertical_margins_are_collapsible,
            },
            None,
        )
    }

    fn child_layout(
        &mut self,
        id: NodeId,
        mut input: LayoutInput,
        block: Option<&mut BlockContext<'_>>,
    ) -> LayoutOutput {
        #[cfg(any(test, feature = "testing"))]
        let sent = input;
        let raw = u64::from(id);
        if raw == SELF {
            // Taffy stretches an auto block root to the viewport. When
            // height determines width, leave that width to the box.
            if self.placing_root && !self.node.out_of_flow() {
                let basis = input.parent_size.width;
                let width = self.node.style.view().size().width;
                if let Some(sizing::Keyword::Measure(limit)) = sizing::keyword(width, basis, basis, S::calc) {
                    input.known_dimensions.width = None;
                    input.available_space.width = limit;
                    input.known_dimensions.width = Some(intrinsic::own_width(self, input));
                    input.known_dimensions_are_definite.width = true;
                } else {
                    ratio::root_input(self.node, &mut input);
                }
            }
            // The root's own question: asked as any other (ADR-0027, "one
            // population for `asked` and `ran`").
            self.stats.asked.count(&input);
            #[cfg(any(test, feature = "testing"))]
            {
                // The viewport adapter supplies the root proposal. Cold
                // subtree replay starts at this same boundary.
                self.node.trace.raw = Some(input);
            }
            let output = compute(self.node, input, block, self.cx, self.schedule, self.stats);
            if self.placing_root && input.run_mode == RunMode::PerformLayout {
                self.node
                    .remember_candidates(&output.oof_candidates, taffy::ContainingBlockClaims::ALL);
            }
            return output;
        }
        if raw >= FOREIGN {
            let Some(&(child, inner)) = usize::try_from(raw.saturating_sub(FOREIGN))
                .ok()
                .and_then(|i| self.node.foreign.get(i))
            else {
                return LayoutOutput::HIDDEN;
            };
            let Some(c) = self.node.children.get_mut(child) else {
                return LayoutOutput::HIDDEN;
            };
            let mut view = View {
                node: c,
                cx: &mut *self.cx,
                schedule: self.schedule,
                stats: &mut *self.stats,
                placing_root: false,
                grid_measure: None,
                oof_area: taffy::Size::NONE,
            };
            let mut out = view.child_layout(NodeId::new(inner), input, block);
            self.adopt(child, &mut out);
            return out;
        }
        let Ok(i) = usize::try_from(raw) else {
            return LayoutOutput::HIDDEN;
        };
        self.stats.asked.count(&input);
        let baseline = self.node.style.baseline();
        let run = self.node.run;
        let Some(c) = self.node.children.get_mut(i) else {
            return LayoutOutput::HIDDEN;
        };
        // Hidden placement writes every descendant's Layout, including order.
        // A cached size/output cannot replay those writes.
        if input.run_mode == RunMode::PerformLayout && c.style.display() == Display::None {
            input = LayoutInput::HIDDEN;
        }
        #[cfg(any(test, feature = "testing"))]
        {
            c.trace.intrinsic_parent = self.node.trace.intrinsic_run;
        }
        let parent_input = input;
        // A CSS parent's min-content question to a typed child (ADR-0027,
        // "The bridge"): counted apart.
        #[cfg(any(test, debug_assertions))]
        if self.node.typed.is_none()
            && c.typed.is_some()
            && input.run_mode == RunMode::ComputeSize
            && input.known_dimensions.width.is_none()
            && input.available_space.width == AvailableSpace::MinContent
        {
            self.stats.bridged = self.stats.bridged.saturating_add(1);
        }
        if intrinsic::horizontal(parent_input) {
            c.parent_use.record(false);
            return intrinsic::width(c, parent_input, self.cx, self.schedule, self.stats);
        }
        let input = intrinsic::resolve(c, input, self.cx, self.schedule, self.stats);
        let input = c.asked(input);
        // A block in its parent's formatting context also hands its parent
        // the margins that collapse through it: the parent uses more than
        // its size.
        let fixed = input.axis == taffy::RequestedAxis::Both
            && input.known_dimensions.width.is_some()
            && (parent_input.known_dimensions.width.is_some() || !c.style.width_ignores_content())
            && input.known_dimensions.height.is_some()
            && !input.vertical_margins_are_collapsible.start
            && !input.vertical_margins_are_collapsible.end
            && !baseline
            && !c.style.baseline();
        if input.run_mode == RunMode::PerformLayout {
            let probe = LayoutInput {
                run_mode: RunMode::ComputeSize,
                ..input
            };
            c.parent_use.record(fixed && c.cache.covered_by(&probe));
            // A width supplied by containment is still an answer the
            // parent depends on, so it cannot make a relayout boundary.
            c.input = Some(if fixed { input } else { parent_input });
            c.placed_in = run;
        } else if !fixed
            || c.parent_use == ParentUse::FixedOnly
                && c.input
                    != Some(LayoutInput {
                        run_mode: RunMode::PerformLayout,
                        ..input
                    })
        {
            c.parent_use.record(false);
        }
        // Whether the child's cache was just found not to hold the answer
        // (and nothing has laid it out since): it is not looked up again.
        let mut missed = false;
        if block.is_none() && input.run_mode != RunMode::PerformHiddenLayout {
            if let Some(mut out) = c.cached(&input) {
                #[cfg(any(test, feature = "testing"))]
                c.trace.observe(&c.children, sent, input, false, &out);
                c.in_flow = false;
                self.stats.calls = self.stats.calls.saturating_add(1);
                self.adopt(i, &mut out);
                return out;
            }
            missed = true;
        }
        #[cfg(any(test, feature = "testing"))]
        {
            c.trace.raw = Some(sent);
        }
        let mut out = if missed {
            compute_missed(c, input, self.cx, self.schedule, self.stats)
        } else {
            compute(c, input, block, self.cx, self.schedule, self.stats)
        };
        self.adopt(i, &mut out);
        out
    }

    /// Name the out-of-flow boxes child `child` passed up in this view.
    fn adopt(&mut self, child: usize, out: &mut LayoutOutput) {
        if out.oof_candidates.is_empty() {
            return;
        }
        let ids: Vec<u64> = out
            .oof_candidates
            .as_slice()
            .iter()
            .map(|c| self.foreign_id(child, u64::from(c.node)))
            .collect();
        for (c, id) in out.oof_candidates.as_mut_slice().iter_mut().zip(ids) {
            c.node = NodeId::new(id);
        }
    }

    /// Whether a batch of this node's children may go to the layout pool:
    /// a parallel schedule, and enough nodes below to share out.
    pub(super) fn parallel(&self) -> bool {
        self.schedule.parallel && self.node.count.saturating_sub(1) >= BATCH_NODES
    }

    /// The container's next questions, `asks` (child, the exact input it
    /// is about to ask it, in the order it asks them), put to them ahead
    /// in parallel: the parent then asks each in turn and finds its answer
    /// cached (ADR-0039). The only parallel mechanism there is: a parent
    /// never guesses a question. A child is put at most [`BATCHED`]
    /// questions, in the parent's order, so what each child runs, and in
    /// what order, is what the sequential pass runs, and the work is the
    /// same on every schedule (ADR-0039, D3). Nothing on a sequential
    /// schedule or a tree too small to share out (no allocation there).
    ///
    /// The caller computes `asks` once, into the scratch its loop then
    /// reads, so the batch cannot drift from the questions the loop asks.
    pub(super) fn batch(&mut self, asks: impl Iterator<Item = (usize, LayoutInput)>) {
        if !self.parallel() {
            return;
        }
        // One pass: a question already answered is not put (the child's
        // turn finds it cached either way), so a child whose every
        // question is answered runs nothing, and a pass whose children all
        // answer from their caches sends nothing to the pool.
        let (mut n, mut total) = (0_usize, 0_u32);
        for (i, input) in asks {
            let Some(c) = self.node.children.get_mut(i) else {
                continue;
            };
            // A leaf's measure is short, and its text context is the
            // caller's: asked in turn.
            if c.leaf.is_some() || c.style.display() == Display::None || c.has_answer(input) {
                continue;
            }
            let first = c.batched[0].is_none();
            let Some(slot) = c.batched.iter_mut().find(|b| b.is_none()) else {
                continue;
            };
            *slot = Some(input);
            #[cfg(any(test, feature = "testing"))]
            {
                c.trace.intrinsic_parent = self.node.trace.intrinsic_run;
            }
            if first {
                n = n.saturating_add(1);
                total = total.saturating_add(c.count);
            }
        }
        let chosen: Vec<&mut Node<S, L>> = self
            .node
            .children
            .iter_mut()
            .filter(|c| c.batched[0].is_some())
            .collect();
        if n < 2 || total < BATCH_NODES {
            for c in chosen {
                c.batched = [None; BATCHED];
            }
            return;
        }
        let schedule = self.schedule;
        let pass = self.stats.pass;
        self.stats.add(jobs_run(chosen, self.cx, schedule, &|c, cx| {
            let mut s = RunStats {
                pass,
                ..RunStats::default()
            };
            for input in std::mem::replace(&mut c.batched, [None; BATCHED]).into_iter().flatten() {
                compute(c, input, None, cx, schedule, &mut s);
            }
            s.counts
        }));
    }
}

struct Children(std::ops::Range<u64>);

impl Iterator for Children {
    type Item = NodeId;
    fn next(&mut self) -> Option<NodeId> {
        self.0.next().map(NodeId::new)
    }
}

impl<S: NodeStyle, L: Measure> TraversePartialTree for View<'_, S, L> {
    type ChildIter<'a>
        = Children
    where
        Self: 'a;

    fn child_ids(&self, _: NodeId) -> Children {
        Children(0..u64::try_from(self.node.children.len()).unwrap_or(0))
    }

    fn child_count(&self, _: NodeId) -> usize {
        self.node.children.len()
    }

    fn get_child_id(&self, _: NodeId, index: usize) -> NodeId {
        NodeId::new(u64::try_from(index).unwrap_or(0))
    }
}

impl<S: NodeStyle, L: Measure> LayoutPartialTree for View<'_, S, L> {
    type CoreContainerStyle<'a>
        = StyleView<S::Ref<'a>>
    where
        Self: 'a;
    type CustomIdent = S::Ident;

    fn get_core_container_style(&self, id: NodeId) -> StyleView<S::Ref<'_>> {
        self.get(id).style.view()
    }

    fn resolve_calc_value(&self, val: *const (), basis: f32) -> f32 {
        S::calc(val, basis)
    }

    fn set_unrounded_layout(&mut self, id: NodeId, layout: &Layout) {
        if self.grid_measure.is_some() {
            return;
        }
        let mut moved = false;
        if let Some(n) = self.node.resolve_mut(u64::from(id))
            && n.layout != *layout
        {
            n.layout = *layout;
            n.moved = true;
            moved = true;
        }
        if moved && u64::from(id) != SELF {
            self.node.moves = self.node.moves.wrapping_add(1);
        }
    }

    fn compute_child_layout(&mut self, id: NodeId, mut input: LayoutInput) -> LayoutOutput {
        if input.run_mode == RunMode::PerformLayout
            && u64::from(id) != SELF
            && self.node.style.display() == Display::Grid
        {
            use taffy::prelude::TaffyMinContent;
            // Pinned Taffy 0.15.1 track_sizing::resolve_item_baselines
            // uses MIN_CONTENT on both axes. Actual cell proposals have
            // definite available space (alignment::align_and_position_item).
            if self.grid_measure.is_some() || input.available_space == Size::MIN_CONTENT {
                if self.get(id).style.display() == Display::None {
                    return LayoutOutput::HIDDEN;
                }
                input.run_mode = RunMode::ComputeSize;
            }
        }
        self.child_layout(id, input, None)
    }
}

impl<S: NodeStyle, L: Measure> LayoutContainingBlock for View<'_, S, L> {
    type OofItemStyle<'a>
        = StyleView<S::Ref<'a>>
    where
        Self: 'a;

    fn get_oof_item_style(&self, id: NodeId) -> StyleView<S::Ref<'_>> {
        ratio::positioned(self.get(id).style.view(), self.oof_area, S::calc)
    }

    fn clear_hoisted_children(&mut self, id: NodeId) {
        if let Some(n) = self.node.resolve_mut(u64::from(id)) {
            n.hoisted.clear();
        }
    }

    fn add_hoisted_children(&mut self, id: NodeId, hoisted: &[NodeId]) {
        if let Some(n) = self.node.resolve_mut(u64::from(id)) {
            if self.placing_root
                && let Some(space) = n.root_space
            {
                if let Some(old) = n.initial_block.take() {
                    n.hoisted.truncate(old.start);
                }
                let start = n.hoisted.len();
                n.hoisted.extend_from_slice(hoisted);
                let owner = next_run();
                let area = initial_block_area(&n.layout, space);
                let union = n.index_hoisted(area, start, owner);
                n.initial_block = Some(Box::new(InitialBlock { owner, start, union }));
                return;
            }
            n.hoisted.extend_from_slice(hoisted);
        }
    }

    fn get_detailed_layout_info(&self, id: NodeId) -> &taffy::DetailedLayoutInfo<S::Ident> {
        &self.get(id).info
    }
}

impl<S: NodeStyle, L: Measure> CacheTree for View<'_, S, L> {
    fn cache_get(&mut self, id: NodeId, input: &LayoutInput) -> Option<LayoutOutput> {
        // compute_root_layout probes whether it should publish its ICB hoists.
        // We reach this adapter only when placement is required, even when
        // the root box's algorithm (in its own View) can reuse its answer.
        if self.placing_root && u64::from(id) == SELF {
            return None;
        }
        let n = self.node.resolve_mut(u64::from(id))?;
        n.cached(input)
    }

    fn cache_store(&mut self, id: NodeId, input: &LayoutInput, output: LayoutOutput) {
        if let Some(n) = self.node.resolve_mut(u64::from(id)) {
            #[cfg(any(test, feature = "testing"))]
            if n.trace.variant == TraceVariant::Evict && input.run_mode == RunMode::ComputeSize {
                n.cache.evict_sizes();
            }
            #[cfg(any(test, feature = "testing"))]
            let output = if n.trace.variant == TraceVariant::DropBaseline && input.run_mode == RunMode::ComputeSize {
                LayoutOutput {
                    baselines: taffy::Baselines::NONE,
                    ..output
                }
            } else {
                output
            };
            let in_flow = n.in_flow;
            let free = std::mem::take(&mut n.free_answer);
            n.cache.store(input, &output, in_flow, free);
        }
    }

    fn cache_clear(&mut self, id: NodeId) {
        if let Some(n) = self.node.resolve_mut(u64::from(id)) {
            n.cache.clear();
        }
    }
}

impl<S: NodeStyle, L: Measure> LayoutGridContainer for View<'_, S, L> {
    type GridContainerStyle<'a>
        = StyleView<S::Ref<'a>>
    where
        Self: 'a;
    type GridItemStyle<'a>
        = StyleView<S::Ref<'a>, true>
    where
        Self: 'a;

    fn get_grid_container_style(&self, id: NodeId) -> StyleView<S::Ref<'_>> {
        self.get(id).style.view()
    }

    fn get_grid_child_style(&self, id: NodeId) -> StyleView<S::Ref<'_>, true> {
        // D434, GRID-RATIO #1121. Only Taffy knows the final grid area.
        self.get(id).style.view().general_grid()
    }

    fn set_detailed_grid_info(&mut self, id: NodeId, info: taffy::DetailedGridInfo<S::Ident>) {
        if let Some(height) = self.grid_measure.as_mut() {
            if let (Some(start), Some(end)) = (info.rows.positions.first(), info.rows.positions.last()) {
                *height = end.end - start.start;
            }
        } else if let Some(n) = self.node.resolve_mut(u64::from(id)) {
            n.info = taffy::DetailedLayoutInfo::Grid(Box::new(info));
        }
    }
}

/// Taffy's own style, read as it is: for its fixtures and benchmarks.
impl NodeStyle for taffy::Style<String> {
    type Ident = String;
    type Ref<'a> = &'a Self;

    fn view(&self) -> StyleView<&Self> {
        StyleView::taffy(self)
    }

    fn display(&self) -> Display {
        self.display
    }

    fn reads_parent(&self) -> Size<bool> {
        use taffy::style::CompactLength;
        let reads = |c: CompactLength| c.uses_percentage();
        let x = reads(self.size.width.into_raw())
            || reads(self.min_size.width.into_raw())
            || reads(self.max_size.width.into_raw())
            || reads(self.inset.left.into_raw())
            || reads(self.inset.right.into_raw())
            || [self.margin.left, self.margin.right, self.margin.top, self.margin.bottom]
                .iter()
                .any(|m| reads(m.into_raw()))
            || [
                self.padding.left,
                self.padding.right,
                self.padding.top,
                self.padding.bottom,
            ]
            .iter()
            .chain([self.border.left, self.border.right, self.border.top, self.border.bottom].iter())
            .any(|p| reads(p.into_raw()));
        let y = reads(self.size.height.into_raw())
            || reads(self.min_size.height.into_raw())
            || reads(self.max_size.height.into_raw())
            || reads(self.inset.top.into_raw())
            || reads(self.inset.bottom.into_raw());
        Size { width: x, height: y }
    }

    fn baseline(&self) -> bool {
        self.align_items == taffy::AlignItems::BASELINE
            || self.align_self == Some(taffy::AlignItems::BASELINE)
            || self.justify_items == taffy::AlignItems::BASELINE
            || self.justify_self == Some(taffy::AlignItems::BASELINE)
    }

    fn calc(_: *const (), _: f32) -> f32 {
        0.0
    }
}
