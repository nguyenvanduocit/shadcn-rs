//! Width-only contribution queries (ADR-0055 §1).

#![expect(clippy::arithmetic_side_effects, reason = "f32 layout arithmetic")]

/// A changed viewport can introduce a new height without invalidating
/// descendant style or content. One entry inline in the ordinary case.
#[derive(Clone, Debug, Default)]
pub(super) struct Store(smallvec::SmallVec<[Entry; 1]>);

#[derive(Clone, Debug)]
struct Entry {
    block: Option<u32>,
    widths: Widths,
    pass: u64,
    recent: bool,
}

impl Store {
    pub(super) fn clear(&mut self) {
        *self = Self::default();
    }

    pub(super) fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    fn get(&mut self, key: Option<u32>, pass: u64) -> Option<Widths> {
        let entry = self.0.iter_mut().find(|e| e.block == key)?;
        entry.pass = pass;
        entry.recent = true;
        Some(entry.widths)
    }

    fn keep(&mut self, block: Option<u32>, widths: Widths, pass: u64) {
        // Lazy input invalidation. Second chance only considers prior
        // passes, even if this pass needs more than the usual budget.
        if self.0.len() >= super::cache::MEASURE_SLOTS {
            for _ in 0..2 {
                let mut count = self.0.len();
                self.0.retain(|e| {
                    if count < super::cache::MEASURE_SLOTS || e.pass == pass || std::mem::take(&mut e.recent) {
                        true
                    } else {
                        count = count.saturating_sub(1);
                        false
                    }
                });
                if count < super::cache::MEASURE_SLOTS {
                    break;
                }
            }
        }
        self.0.push(Entry {
            block,
            widths,
            pass,
            recent: true,
        });
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Widths {
    pub min: f32,
    pub max: f32,
}

use super::{Measure, Node, NodeStyle, RunStats, Schedule, View, axes, ratio, typed};
use taffy::GridContainerStyle as _;
use taffy::{
    AvailableSpace, BoxSizing, CoreStyle, Display, FlexboxContainerStyle, LayoutInput, LayoutOutput, MaybeMath,
    MaybeResolve, Overflow, RequestedAxis, ResolveOrZero, RunMode, Size, SizingMode,
};

impl Widths {
    pub(super) fn fixed(width: f32) -> Self {
        Self { min: width, max: width }
    }

    /// The pair as an answer leaves the node (ADR-0055 §7, M2): both
    /// widths admitted, one branch for the two.
    #[inline(always)]
    fn sealed(self) -> Self {
        let [min, max] = super::domain::seal_pair([self.min, self.max]);
        Self { min, max }
    }

    pub(super) fn select(self, space: AvailableSpace) -> f32 {
        match space {
            AvailableSpace::MinContent => self.min,
            AvailableSpace::MaxContent => self.max,
            AvailableSpace::Definite(w) => w.max(self.min).min(self.max),
        }
    }

    fn output(self, input: LayoutInput) -> LayoutOutput {
        LayoutOutput::from_outer_size(Size {
            width: self.select(input.available_space.width),
            height: 0.0,
        })
    }
}

/// A width algorithm can read styles and ask for child contributions.
/// No child placement or size proposal can be issued through this interface.
pub(super) struct IntrinsicCx<'a, S: NodeStyle, L: Measure> {
    children: &'a mut [Node<S, L>],
    worker: &'a mut L::Cx,
    stats: &'a mut RunStats,
    schedule: Schedule,
    block: Option<f32>,
}

impl<'a, S: NodeStyle, L: Measure> IntrinsicCx<'a, S, L> {
    /// The intrinsic questions a table asks of one row's cells
    /// (`typed::table`): `children` are the row's, asked with no block size,
    /// so each pair is kept in the cell's own cache as any container's is.
    pub(super) fn over(
        children: &'a mut [Node<S, L>],
        worker: &'a mut L::Cx,
        stats: &'a mut RunStats,
        schedule: Schedule,
    ) -> Self {
        Self {
            children,
            worker,
            stats,
            schedule,
            block: None,
        }
    }

    /// Its children and the run's worker, counters and schedule, for a
    /// table, whose cells are its children's children.
    pub(super) fn parts(&mut self) -> (&mut [Node<S, L>], &mut L::Cx, &mut RunStats, Schedule) {
        (&mut *self.children, &mut *self.worker, &mut *self.stats, self.schedule)
    }
}

impl<S: NodeStyle, L: Measure> IntrinsicCx<'_, S, L> {
    pub(super) fn children(&self) -> &[Node<S, L>] {
        self.children
    }

    /// The preferred inline dimension selects a contribution before
    /// the parent applies its own formatting rules.
    pub(super) fn contribution(&mut self, i: usize, height: Option<f32>) -> Widths {
        let Some(child) = self.children.get(i) else {
            return Widths::default();
        };
        let preferred = child.style.view().size().width;
        #[cfg(any(test, feature = "testing"))]
        let stale = child.trace.variant == super::TraceVariant::StaleKeyword;
        let w = self.child(i, height);
        #[cfg(any(test, feature = "testing"))]
        if stale {
            // Deliberately use the old rule: an auto and a keyword
            // both have no resolved numeric width.
            return w;
        }
        match super::sizing::keyword(preferred, None, None, S::calc) {
            Some(super::sizing::Keyword::Measure(space)) => Widths::fixed(w.select(space)),
            Some(super::sizing::Keyword::Exact(size)) => Widths::fixed(size),
            None => w,
        }
    }

    pub(super) fn child(&mut self, i: usize, height: Option<f32>) -> Widths {
        self.pair(i, proposal(self.block, height))
    }

    pub(super) fn pair(&mut self, i: usize, input: LayoutInput) -> Widths {
        let Some(child) = self.children.get_mut(i) else {
            return Widths::default();
        };
        self.stats.asked.count(&input);
        #[cfg(any(test, feature = "testing"))]
        {
            child.trace.intrinsic_parent = true;
        }
        if child.height_reading_leaf() && child.style.display() != Display::None {
            child.parent_use.record(false);
            let mut max = input;
            max.available_space.width = AvailableSpace::MaxContent;
            let mut min = input;
            min.available_space.width = AvailableSpace::MinContent;
            let (a, b) = leaf_width(
                child,
                max,
                Some(min),
                self.worker,
                self.stats,
                &mut super::Reads::default(),
            );
            return Widths { min: b, max: a.max(b) };
        }
        let pair = query(child, input, self.worker, self.schedule, self.stats);
        // A contribution fixed by style never consulted the child's
        // content. A later fixed placement can still be a boundary.
        if !child.cache.intrinsic.is_empty() {
            child.parent_use.record(false);
        }
        pair
    }
}

#[cfg(any(test, feature = "testing"))]
impl super::cache::user::Run {
    /// The only free user query. There is no proposal parameter and
    /// no way to reach a general size probe through this capability.
    pub fn content_widths<S: NodeStyle, L: Measure>(
        &self,
        children: &mut [Node<S, L>],
        index: usize,
        worker: &mut L::Cx,
        counts: &mut super::Stats,
    ) -> (f32, f32) {
        let mut stats = RunStats {
            pass: self.pass,
            ..RunStats::default()
        };
        let mut cx = IntrinsicCx {
            children,
            worker,
            stats: &mut stats,
            schedule: Schedule::default(),
            block: None,
        };
        let pair = cx.child(index, None);
        counts.add(stats.counts);
        (pair.min, pair.max)
    }
}

fn proposal(parent: Option<f32>, height: Option<f32>) -> LayoutInput {
    LayoutInput {
        axis: RequestedAxis::Horizontal,
        run_mode: RunMode::ComputeSize,
        sizing_mode: SizingMode::InherentSize,
        known_dimensions: Size { width: None, height },
        known_dimensions_are_definite: Size {
            width: true,
            height: true,
        },
        parent_size: Size {
            width: None,
            height: parent,
        },
        available_space: Size {
            width: AvailableSpace::MaxContent,
            height: height.map_or(AvailableSpace::MaxContent, AvailableSpace::Definite),
        },
        vertical_margins_are_collapsible: taffy::Line::FALSE,
    }
}

impl<S: NodeStyle, L: Measure> Node<S, L> {
    #[cfg(any(test, feature = "testing"))]
    /// Number of retained content pairs, for the resize-history referee.
    pub fn intrinsic_entries(&self) -> usize {
        self.cache.intrinsic.0.len()
    }

    pub(super) fn height_reading_leaf(&self) -> bool {
        self.leaf.as_ref().is_some_and(|l| {
            let reads = l.reads();
            reads.available_height || reads.width_reads_height
        }) && self.children.iter().all(|c| c.span_overlay)
    }

    /// Does the inner pair depend on our own content-box block size?
    /// Ratio transfer, min/max and insets are applied outside this cache.
    pub(super) fn intrinsic_depends_on_block(&self) -> bool {
        if self.height_reading_leaf() {
            return true;
        }
        if self.children.is_empty() {
            return false;
        }
        if self.typed.is_none() && self.leaf.is_none() {
            match self.style.display() {
                Display::Grid => {
                    return self
                        .children
                        .iter()
                        .any(|c| c.intrinsic_depends_on_block() || ratio::of(&c.style.view()).is_some())
                        || self
                            .style
                            .view()
                            .grid_template_rows()
                            .is_some_and(|mut rows| rows.any(|r| r.is_auto_repetition()));
                }
                Display::Flex => {
                    let s = self.style.view();
                    if axes::is_column(s.flex_direction()) && axes::is_multi_line(s.flex_wrap()) {
                        return true;
                    }
                }
                _ => {}
            }
        }
        self.child_totals[3] != 0
    }
}

pub(super) fn horizontal(input: LayoutInput) -> bool {
    input.run_mode == RunMode::ComputeSize && input.axis == RequestedAxis::Horizontal
}

pub(super) fn own<S: NodeStyle, L: Measure>(view: &mut View<'_, S, L>, mut input: LayoutInput) -> LayoutOutput {
    input.axis = RequestedAxis::Horizontal;
    input.run_mode = RunMode::ComputeSize;
    view.stats.asked.count(&input);
    width(view.node, input, view.cx, view.schedule, view.stats)
}

pub(super) fn own_width<S: NodeStyle, L: Measure>(view: &mut View<'_, S, L>, input: LayoutInput) -> f32 {
    own(view, input).size.width
}

pub(super) fn width<S: NodeStyle, L: Measure>(
    node: &mut Node<S, L>,
    input: LayoutInput,
    cx: &mut L::Cx,
    schedule: Schedule,
    stats: &mut RunStats,
) -> LayoutOutput {
    width_with_reads(node, input, cx, schedule, stats, &mut super::Reads::default())
}

// Intrinsic pairs use their own block size. Only direct leaf probes
// can observe the caller's available height.
pub(super) fn width_with_reads<S: NodeStyle, L: Measure>(
    node: &mut Node<S, L>,
    input: LayoutInput,
    cx: &mut L::Cx,
    schedule: Schedule,
    stats: &mut RunStats,
    selected: &mut super::Reads,
) -> LayoutOutput {
    if node.height_reading_leaf() && node.style.display() != Display::None {
        // A replaced fit-content box needs its intrinsic endpoints. A
        // definite measurement tells an image to fill the imposed width
        // instead (Chrome cover-2206).
        if input.available_space.width.is_definite()
            && node.leaf.as_ref().is_some_and(Measure::replaced)
            && node.style.view().size().width.is_sizing_keyword()
        {
            return query(node, input, cx, schedule, stats).output(input);
        }
        let mut other = input;
        let second = match input.available_space.width {
            AvailableSpace::MaxContent => Some(AvailableSpace::MinContent),
            AvailableSpace::MinContent => Some(AvailableSpace::MaxContent),
            AvailableSpace::Definite(_) => None,
        }
        .map(|limit| {
            other.available_space.width = limit;
            other
        });
        let (w, _) = leaf_width(node, input, second, cx, stats, selected);
        return Widths::fixed(w).output(input);
    }
    query(node, input, cx, schedule, stats).output(input)
}

/// A custom leaf need not clamp to its endpoints at a definite width.
/// A parent may need both endpoints in one visit. Keep their actual
/// height-sensitive proposals in the ordinary measure cache, so that
/// a later single-width request reuses exactly the endpoint it asked for.
fn leaf_width<S: NodeStyle, L: Measure>(
    node: &mut Node<S, L>,
    input: LayoutInput,
    second: Option<LayoutInput>,
    cx: &mut L::Cx,
    stats: &mut RunStats,
    selected: &mut super::Reads,
) -> (f32, f32) {
    stats.calls = stats.calls.saturating_add(1);
    let mut ran = false;
    let mut answer = |p: LayoutInput| {
        if let Some(hit) = node.cached(&p, stats.pass, false) {
            *selected = hit.reads;
            return hit.output.size.width;
        }
        ran = true;
        // One miss path (ADR-0055 §7): the lookup re-probed admitted; the
        // run reads the admitted question and its answer is kept sealed.
        let asked = super::domain::Asked::admit(p);
        let mut overflow = taffy::Rect::ZERO;
        let recorder = std::cell::Cell::default();
        let out = super::leaf::compute_recording(
            super::In::new(asked, &recorder),
            &node.style.view(),
            node.leaf
                .as_ref()
                .map_or(super::MeasureReads::WIDTH_ONLY, Measure::reads),
            S::calc,
            node.leaf.as_ref().is_some_and(Measure::replaced),
            &mut overflow,
            |known, space| {
                stats.measures = stats.measures.saturating_add(1);
                node.leaf.as_ref().map_or_else(
                    || super::Measured::size(Size::ZERO),
                    |l| {
                        let (known, space) = l.reads().filter(known, space);
                        super::domain::measured(l.measure(cx, known, space))
                    },
                )
            },
        );
        let sealed = super::domain::Sealed::seal(out);
        *selected = recorder.get();
        #[cfg(any(test, feature = "testing"))]
        {
            node.trace.previous_run = *selected;
            if node.trace.variant == super::TraceVariant::Uncached {
                return sealed.output().size.width;
            }
        }
        node.cache.store(&asked, &sealed, false, *selected);
        sealed.output().size.width
    };
    let b = second.map_or(0., &mut answer);
    let a = answer(input);
    if ran {
        stats.misses = stats.misses.saturating_add(1);
        stats.ran.count(&input);
    }
    #[cfg(any(test, feature = "testing"))]
    node.trace.observe(
        &node.children,
        input,
        super::Request::new(super::domain::Asked::admit(input).input(), false),
        *selected,
        ran,
        &Widths::fixed(a).output(input),
    );
    (a, b)
}

// Resolve before either the size cache or the parallel preflight sees a keyword.
pub(super) fn resolve<S: NodeStyle, L: Measure>(
    node: &mut Node<S, L>,
    mut input: LayoutInput,
    cx: &mut L::Cx,
    schedule: Schedule,
    stats: &mut RunStats,
) -> LayoutInput {
    ratio::project_block_limit(node, &mut input);
    if input.known_dimensions.width.is_some()
        || input.run_mode == RunMode::PerformHiddenLayout
        || matches!(input.available_space.width, AvailableSpace::Definite(_))
        || node.style.display() == Display::None
        // An unbounded viewport and a typed hug also travel as MaxContent.
        // Block flow in an open viewport already asks its children for their
        // contributions. Requiring an exact parent first adds a traversal
        // for the same result (#1128). A styled root keyword is resolved
        // before this adapter. A size question at MaxContent stays one as
        // its layout does, so the size answers as that layout: asked at the
        // pair's width a typed line shares its fills by weight there (seed
        // 1168: 56 measured, 36 laid out) and a leaf with a ratio sizes its
        // height from that width (seed 3000078: 20 measured, 7 laid out).
        || input.available_space.width == AvailableSpace::MaxContent
            && (node.typed.is_some() || (node.leaf.is_some()
                || node.root_space.is_some() && node.style.display() == Display::Block && !node.floats
                    && !node.children.iter().any(|c| c.style.reads_parent().width))
                && input.sizing_mode == SizingMode::InherentSize
                && !node.style.view().size().width.is_sizing_keyword())
        || node.style.display() == Display::Grid && node.intrinsic_depends_on_block()
        || node.height_reading_leaf()
    {
        return input;
    }
    // A definite block size transfers through ratio.rs. Its automatic
    // minimum belongs to the size answer and must see the open inline axis.
    if ratio::of(&node.style.view()).is_some()
        && (input.known_dimensions.height.is_some() || !node.style.view().size().height.is_auto())
    {
        return input;
    }
    let probe = LayoutInput {
        run_mode: RunMode::ComputeSize,
        axis: RequestedAxis::Horizontal,
        ..input
    };
    stats.asked.count(&probe);
    let w = width(node, probe, cx, schedule, stats).size.width;
    input.known_dimensions.width = Some(w);
    input.known_dimensions_are_definite.width = true;
    input.available_space.width = AvailableSpace::Definite(w);
    input
}

struct BoxWidths {
    fixed: Option<f32>,
    transfer: Option<ratio::Transfer>,
    floor: f32,
    min: Option<f32>,
    max: Option<f32>,
    inset: f32,
    block: Option<f32>,
    /// The min-content width of a leaf its percentage width compresses
    /// ([`Measure::percent_width_compresses`]), in place of its content's.
    compressed: Option<f32>,
}

impl BoxWidths {
    /// The pair's frame, from its question admitted (ADR-0055 §7, M1):
    /// every pair query and pair key reads it.
    fn resolve<S: NodeStyle, L: Measure>(node: &Node<S, L>, input: LayoutInput) -> Self {
        let input = super::domain::Asked::admit(input).input();
        let style = node.style.view();
        let parent = input.parent_size;
        let padding = style.padding().resolve_or_zero(parent.width, S::calc);
        let border = style.border().resolve_or_zero(parent.width, S::calc);
        let pb = (padding + border).sum_axes();
        let adjust = if style.box_sizing() == BoxSizing::ContentBox {
            pb
        } else {
            Size::ZERO
        };
        let inherent = input.sizing_mode == SizingMode::InherentSize;
        let preferred = ratio::of(&style);
        let (min, max) = if inherent || preferred.is_some() {
            ratio::transferred_min_max(
                super::calc::min_size(style.min_size(), parent, S::calc),
                style.max_size().maybe_resolve(parent, S::calc),
                preferred,
                style.size(),
            )
        } else {
            (Size::NONE, Size::NONE)
        };
        let min = min.maybe_add(adjust);
        let max = max.maybe_add(adjust);
        let mut size = input.known_dimensions;
        if inherent {
            size = size.or(style.size().maybe_resolve(parent, S::calc).maybe_add(adjust));
        }
        let height = size.height.maybe_clamp(min.height, max.height).maybe_max(pb.height);
        let transfer = preferred
            .filter(|_| size.width.is_none() && height.is_some())
            .and_then(|r| {
                let limits = (
                    super::calc::min_size(style.min_size(), parent, S::calc).maybe_add(adjust),
                    style.max_size().maybe_resolve(parent, S::calc).maybe_add(adjust),
                );
                ratio::Transfer::find(
                    &style,
                    r,
                    (size, input.sizing_mode),
                    adjust,
                    limits,
                    pb,
                    node.leaf.as_ref().is_some_and(Measure::replaced),
                )
            });
        let fixed = size.width.or_else(|| {
            node.style
                .width_ignores_content()
                .then(|| ratio::width_without_content(&node.style, &input))
        });
        let scrollbar = |overflow| {
            if overflow == Overflow::Scroll && node.typed.is_none() {
                style.scrollbar_width()
            } else {
                0.0
            }
        };
        // The percentage is of nothing, whatever width the containing block
        // has: a container that has one asks the same content width as the
        // field's automatic minimum. The pixels of a calc() stay.
        let width = style.size().width;
        let compressed = (width.into_raw().uses_percentage()
            && node.leaf.as_ref().is_some_and(Measure::percent_width_compresses))
        .then(|| width.maybe_resolve(Some(0.0), S::calc).unwrap_or(0.0) + adjust.width);
        // The block size the pair is asked at: a question derived from the
        // style, admitted as the input above is (D462 `Asked`).
        let block = height.map(|h| {
            super::domain::admit(
                (h - pb.height - scrollbar(style.overflow().x)).max(0.0),
                super::domain::Site::Asked,
            )
        });
        Self {
            transfer,
            floor: pb.width,
            fixed: fixed.map(|w| w.maybe_clamp(min.width, max.width).max(pb.width)),
            min: min.width,
            max: max.width,
            inset: pb.width + scrollbar(style.overflow().y),
            block,
            compressed,
        }
    }

    /// Content plus insets, within the limits (sealed where [`query`]
    /// returns it).
    fn outer(&self, widths: Widths) -> Widths {
        if let Some(t) = &self.transfer {
            return Widths::fixed(t.settle(widths.min + self.inset));
        }
        let within = |w: f32| w.maybe_clamp(self.min, self.max).max(self.floor);
        // A calc() that adds more than the field's own width does not make
        // it wider than its content, so its max-content width is as it was.
        let min = self
            .compressed
            .map_or(widths.min + self.inset, |w| w.min(widths.max + self.inset));
        Widths {
            min: within(min),
            max: within(widths.max + self.inset),
        }
    }
}

/// Worker preflight must check the pair store for a width request.
pub(super) fn has_pair<S: NodeStyle, L: Measure>(node: &Node<S, L>, input: LayoutInput) -> bool {
    if node.cache.intrinsic.is_empty() {
        return false;
    }
    let key = if node.intrinsic_depends_on_block() {
        BoxWidths::resolve(node, input).block.map(f32::to_bits)
    } else {
        None
    };
    node.cache.intrinsic.0.iter().any(|e| e.block == key)
}

fn query<S: NodeStyle, L: Measure>(
    node: &mut Node<S, L>,
    input: LayoutInput,
    worker: &mut L::Cx,
    schedule: Schedule,
    stats: &mut RunStats,
) -> Widths {
    stats.calls = stats.calls.saturating_add(1);
    #[cfg(any(test, feature = "testing"))]
    if node.trace.variant == super::TraceVariant::Uncached
        && let Some(replay) = &node.trace.replay
        && let Some((_, pair)) = replay
            .widths
            .iter()
            .find(|(p, _)| super::trace::same_request(p, &input))
    {
        return *pair;
    }
    let frame = BoxWidths::resolve(node, input);
    let block = frame.block.filter(|_| node.intrinsic_depends_on_block());
    #[cfg(any(test, feature = "testing"))]
    let block = if node.trace.variant == super::TraceVariant::IntrinsicHeight {
        input.available_space.height.into_option()
    } else {
        block
    };
    let key = block.map(f32::to_bits);
    let cached = node.cache.intrinsic.get(key, stats.pass);
    #[cfg(any(test, feature = "testing"))]
    let bypass = node.trace.variant == super::TraceVariant::Uncached;
    #[cfg(not(any(test, feature = "testing")))]
    let bypass = false;
    let mut ran = false;
    let widths = if node.style.display() == Display::None {
        Widths::default()
    } else if let Some(w) = frame.fixed {
        Widths::fixed(w)
    } else if let Some(t) = frame.transfer.filter(|t| !t.content_minimum) {
        Widths::fixed(t.size)
    } else if node.leaf.is_none() && node.children.is_empty() && node.style.display() != Display::Grid {
        // A box without any content has only its insets and limits.
        frame.outer(Widths::default())
    } else if let Some(pair) = cached.filter(|_| !bypass) {
        frame.outer(pair)
    } else {
        ran = true;
        stats.misses = stats.misses.saturating_add(1);
        stats.ran.count(&input);
        #[cfg(any(test, feature = "testing"))]
        let _caller = super::trace::Trace::pair(proposal(None, block));
        let pair = content(node, block, worker, schedule, stats);
        if !bypass {
            node.cache.intrinsic.keep(key, pair, stats.pass);
        }
        frame.outer(pair)
    }
    .sealed();
    #[cfg(any(test, feature = "testing"))]
    if bypass && let Some(replay) = &mut node.trace.replay {
        replay.widths.push((input, widths));
    }
    #[cfg(any(test, feature = "testing"))]
    node.trace.observe(
        &node.children,
        input,
        super::Request::new(proposal(None, block), false),
        super::Reads::ALL,
        ran,
        &widths.output(input),
    );
    #[cfg(any(test, feature = "testing"))]
    if let Some(q) = node.trace.last() {
        q.pair = Some([widths.min, widths.max]);
    }
    #[cfg(not(any(test, feature = "testing")))]
    let _ = ran;
    widths
}

fn content<S: NodeStyle, L: Measure>(
    node: &mut Node<S, L>,
    block: Option<f32>,
    worker: &mut L::Cx,
    schedule: Schedule,
    stats: &mut RunStats,
) -> Widths {
    let style = node.style.view();
    let mut cx = IntrinsicCx {
        children: &mut node.children,
        worker,
        stats,
        schedule,
        block,
    };
    if cx.children.iter().all(|c| c.span_overlay)
        && !(node.style.display() == Display::Grid && node.leaf.is_none() && node.typed.is_none())
    {
        let Some(leaf) = &node.leaf else {
            return Widths::default();
        };
        let known = Size {
            width: None,
            height: block,
        };
        let height = block.map_or(AvailableSpace::MaxContent, AvailableSpace::Definite);
        let max = Size {
            width: AvailableSpace::MaxContent,
            height,
        };
        let min = Size {
            width: AvailableSpace::MinContent,
            height,
        };
        let (_, min) = leaf.reads().filter(known, min);
        let (known, max) = leaf.reads().filter(known, max);
        let ([a, b], passes) = leaf.measure_pair(cx.worker, known, max, min);
        let (a, b) = (super::domain::measured(a), super::domain::measured(b));
        cx.stats.measures = cx.stats.measures.saturating_add(passes);
        if leaf.reads().width_alone {
            node.cache.keep_measured(max.width, false, a);
            node.cache.keep_measured(min.width, false, b);
        }
        return Widths {
            min: b.size.width,
            max: a.size.width.max(b.size.width),
        };
    }
    if let Some(t) = node.typed {
        return match t.kind {
            typed::Kind::Table => typed::table::intrinsic(&mut cx, &style),
            typed::Kind::TableRow => typed::table::row_intrinsic(&mut cx),
            typed::Kind::Row | typed::Kind::Column | typed::Kind::TableRows | typed::Kind::Stack => {
                typed::intrinsic(&mut cx, t.kind, &style, proposal(None, block), &mut node.cells)
            }
        };
    }
    if let Some(leaf) = &node.leaf {
        return inline_widths(&mut cx, leaf);
    }
    match node.style.display() {
        Display::Block | Display::FlowRoot => super::block::intrinsic(&mut cx),
        Display::Flex if axes::is_row(style.flex_direction()) || !axes::is_multi_line(style.flex_wrap()) => {
            super::flex::intrinsic(&mut cx, &style, block)
        }
        Display::None => Widths::default(),
        Display::Grid => grid_widths(&mut cx, &node.style),
        Display::Flex => {
            // Only a wrapping column's maximum needs line formation.
            #[cfg(any(test, feature = "testing"))]
            let _owner = node.trace.start(proposal(None, block));
            let Widths { min, max: widest } = super::flex::intrinsic(&mut cx, &style, block);
            let block_inset = (style.padding().resolve_or_zero(None, S::calc)
                + style.border().resolve_or_zero(None, S::calc))
            .vertical_axis_sum()
                + if style.overflow().x == Overflow::Scroll {
                    style.scrollbar_width()
                } else {
                    0.
                };
            drop(style);
            #[cfg(any(test, feature = "testing"))]
            let previous = std::mem::replace(&mut node.trace.intrinsic_run, true);
            let mut view = View {
                node,
                cx: worker,
                stats,
                schedule,
                placing_root: false,
                wants_baselines: false,
                reads: super::Reads::default(),
                grid_measure: None,
                oof_area: Size::NONE,
            };
            let inset = BoxWidths::resolve(view.node, proposal(None, block)).inset;
            // Blink's multiline column algorithm gives the items the
            // widest contribution as available inline space. The column
            // itself stays open so its lines can add up to more than it.
            let mut p = proposal(None, block.map(|h| h + block_inset));
            p.available_space.width = AvailableSpace::Definite(widest + inset);
            p.sizing_mode = SizingMode::ContentSize;
            let max = super::flex::column_wrap_width(&mut view, p);
            #[cfg(any(test, feature = "testing"))]
            {
                node.trace.intrinsic_run = previous;
            }
            Widths { min, max: max.max(min) }
        }
    }
}

fn inline_widths<S: NodeStyle, L: Measure>(cx: &mut IntrinsicCx<'_, S, L>, leaf: &L) -> Widths {
    // The two shaping passes see the same objects, at their respective
    // contributions. No object's line height or placement is needed.
    let mut boxes = Vec::new();
    let mut maxima = Vec::new();
    for i in 0..cx.children.len() {
        let Some(c) = cx.children.get(i) else { continue };
        if c.span_overlay {
            continue;
        }
        let (pair, margin) = if c.style.display() == Display::None {
            (Widths::default(), 0.)
        } else {
            let margin = c
                .style
                .view()
                .margin()
                .resolve_or_zero(None, S::calc)
                .horizontal_axis_sum();
            (cx.child(i, None), margin)
        };
        boxes.push(super::InlineBox {
            width: pair.min + margin,
            ..Default::default()
        });
        maxima.push(pair.max + margin);
    }
    let mut measure = |width, objects: &[super::InlineBox]| {
        cx.stats.measures = cx.stats.measures.saturating_add(1);
        let (known, space) = leaf.reads().filter(
            Size {
                width: None,
                height: cx.block,
            },
            Size {
                width,
                height: cx.block.map_or(AvailableSpace::MaxContent, AvailableSpace::Definite),
            },
        );
        super::domain::measured(leaf.measure_inline(cx.worker, known, space, objects))
            .size
            .width
    };
    let min = measure(AvailableSpace::MinContent, &boxes);
    for (b, width) in boxes.iter_mut().zip(maxima) {
        b.width = width;
    }
    let max = measure(AvailableSpace::MaxContent, &boxes);
    Widths { min, max: max.max(min) }
}

fn grid_widths<S: NodeStyle, L: Measure>(cx: &mut IntrinsicCx<'_, S, L>, style: &S) -> Widths {
    let s = style.view();
    let inset = (s.padding().resolve_or_zero(None, S::calc) + s.border().resolve_or_zero(None, S::calc)).sum_axes();
    let inline = inset.width
        + if s.overflow().y == Overflow::Scroll {
            s.scrollbar_width()
        } else {
            0.
        };
    let block = inset.height
        + if s.overflow().x == Overflow::Scroll {
            s.scrollbar_width()
        } else {
            0.
        };
    let mut p = proposal(None, cx.block.map(|h| h + block));
    p.sizing_mode = SizingMode::ContentSize;
    let mut columns = Columns { style, cx };
    let mut probe = |width| {
        p.available_space.width = width;
        super::grid::size_tracks(&mut columns, p).size.width - inline
    };
    let min = probe(AvailableSpace::MinContent);
    let max = probe(AvailableSpace::MaxContent);
    Widths { min, max: max.max(min) }
}

/// Taffy 0.15.1 stops after the columns for a horizontal size request
/// (compute/grid/mod.rs:442). Its baseline hook normally asks for placement
/// before this return. The shims affect only block contributions. This
/// adapter has no placements or row metrics to hand out.
struct Columns<'a, 'b, S: NodeStyle, L: Measure> {
    style: &'a S,
    cx: &'a mut IntrinsicCx<'b, S, L>,
}

impl<S: NodeStyle, L: Measure> taffy::TraversePartialTree for Columns<'_, '_, S, L> {
    type ChildIter<'a>
        = super::Children
    where
        Self: 'a;

    fn child_ids(&self, _: taffy::NodeId) -> super::Children {
        super::Children(0..u64::try_from(self.cx.children.len()).unwrap_or(0))
    }

    fn child_count(&self, _: taffy::NodeId) -> usize {
        self.cx.children.len()
    }

    fn get_child_id(&self, _: taffy::NodeId, index: usize) -> taffy::NodeId {
        taffy::NodeId::new(u64::try_from(index).unwrap_or(0))
    }
}

impl<S: NodeStyle, L: Measure> taffy::LayoutPartialTree for Columns<'_, '_, S, L> {
    type CoreContainerStyle<'a>
        = super::StyleView<S::Ref<'a>>
    where
        Self: 'a;
    type CustomIdent = S::Ident;

    fn get_core_container_style(&self, _: taffy::NodeId) -> super::StyleView<S::Ref<'_>> {
        self.style.view()
    }

    fn resolve_calc_value(&self, val: *const (), basis: f32) -> f32 {
        S::calc(val, basis)
    }

    fn set_unrounded_layout(&mut self, _: taffy::NodeId, _: &taffy::Layout) {}

    fn compute_child_layout(&mut self, id: taffy::NodeId, input: LayoutInput) -> LayoutOutput {
        if !horizontal(input) {
            debug_assert_eq!(input.run_mode, RunMode::PerformLayout);
            return LayoutOutput::HIDDEN;
        }
        let Some(child) = self
            .cx
            .children
            .get_mut(usize::try_from(u64::from(id)).unwrap_or(usize::MAX))
        else {
            return LayoutOutput::HIDDEN;
        };
        child.parent_use.record(false);
        self.cx.stats.asked.count(&input);
        #[cfg(any(test, feature = "testing"))]
        {
            child.trace.intrinsic_parent = true;
        }
        width(child, input, self.cx.worker, self.cx.schedule, self.cx.stats)
    }
}

impl<S: NodeStyle, L: Measure> taffy::LayoutGridContainer for Columns<'_, '_, S, L> {
    type GridContainerStyle<'a>
        = super::StyleView<S::Ref<'a>>
    where
        Self: 'a;
    type GridItemStyle<'a>
        = super::StyleView<S::Ref<'a>, true>
    where
        Self: 'a;

    fn get_grid_container_style(&self, _: taffy::NodeId) -> super::StyleView<S::Ref<'_>> {
        self.style.view()
    }

    fn get_grid_child_style(&self, id: taffy::NodeId) -> super::StyleView<S::Ref<'_>, true> {
        self.cx
            .children
            .get(usize::try_from(u64::from(id)).unwrap_or(usize::MAX))
            .map_or(self.style, |c| &c.style)
            .view()
            .general_grid()
    }
}
