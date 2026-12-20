//! A grid of rows laid out by Taffy's grid algorithm step for step, the
//! case a table row or a form is (ADR-0014).
//!
//! Taffy's `compute_grid_layout` is general: named lines and areas, the
//! placement of items anywhere, `repeat()`, spans, baselines, the detailed
//! grid information for out-of-flow children. A row of a table uses none of
//! it, and pays for all of it on each of the three runs its parent asks for
//! (a min-content and a max-content probe of its height, then its final
//! layout). This is that algorithm for one case, every step it takes there
//! kept in Taffy's order of float operations, so the result is
//! bit-identical; what it allocates is kept between runs.
//!
//! It takes a left-to-right grid with no areas and no line names, its width
//! known, its columns an explicit list of fixed tracks or `minmax(<fixed>,
//! <n>fr)`, no explicit rows and `auto` implicit ones, `grid-auto-flow:
//! row`, and every child either `display: none` or in flow, auto-placed with
//! a span of one, with no sizing keyword, no baseline alignment and
//! nothing out of flow inside it. Columns then size without
//! asking any item anything (a fixed or `fr` track reads no content), and
//! each item fills the next cell in order. Anything else is Taffy's own
//! algorithm, before any child was asked.
//!
//! It also records whether its answer read the available height (Taffy's
//! cache assumes it does). Without a known or preferred height the space
//! available to the rows is that height, read in two places only:
//!
//! - Resolving intrinsic track sizes, an `auto` minimum takes an item's
//!   minimum contribution under a definite space and the larger of it and
//!   the item's (limited) min-content contribution under a min- or
//!   max-content one (`resolve_intrinsic_track_sizes`, the span-1 path).
//! - Maximising tracks hands free space to tracks whose growth limit
//!   exceeds their base size (`maximise_tracks`): all of it under
//!   max-content, none under min-content, the space left under a definite
//!   one.
//!
//! The grid declares the available block limit because row maximisation reads it.
//!
//! An item's `aspect-ratio` is its own to resolve (`ratio.rs`), where
//! Taffy's grid carries it through the item's size, min and max as definite
//! sizes: the item is given its stretched width (within its min and max,
//! which its ratio carries into an `auto` axis only), and its ratio gives
//! its height, at least what its content needs; `normal` does not stretch
//! it in the block axis.

use std::cell::RefCell;

use taffy::style_helpers::TaffyZero;
use taffy::{
    AlignContent, AlignContentKeyword, AlignItems, AlignItemsKeyword, AlignSelf, AvailableSpace, Baselines,
    BoxGenerationMode, BoxSizing, CompactLength, Contain, CoreStyle, Dimension, Direction,
    ExpandedMaxTrackSizingFunction, ExpandedMinTrackSizingFunction, GenericGridTemplateComponent, GridAutoFlow,
    GridContainerStyle, GridItemStyle, GridPlacement, Layout, LayoutInput, LayoutOutput, LengthPercentage,
    LengthPercentageAuto, Line, MaxTrackSizingFunction, MaybeMath, MaybeResolve, MinTrackSizingFunction, NodeId,
    OofCandidates, OofPositioningArea, Overflow, Point, Position, Rect, RequestedAxis, ResolveOrZero, RunMode, Size,
    SizingMode,
};

use super::ratio::{Ratio, geometry, initial_block_size, of, transferred_min_max, with_ratio};
use super::{Measure, NodeStyle, View};
use crate::convert::usize_to_f32;

/// Taffy's `MAX_GRID_TRACKS`: past it Taffy clamps placements, which this does not.
const MAX_TRACKS: usize = 10_000;

/// One track or gutter (Taffy's `GridTrack`, without what this case never sets).
#[derive(Clone, Copy, Debug)]
struct Track {
    min: MinTrackSizingFunction,
    max: MaxTrackSizingFunction,
    collapsed: bool,
    offset: f32,
    base: f32,
    growth: f32,
    incurred: f32,
    base_planned: f32,
    growth_planned: f32,
}

impl Track {
    fn new(min: MinTrackSizingFunction, max: MaxTrackSizingFunction) -> Self {
        Self {
            min,
            max,
            collapsed: false,
            offset: 0.0,
            base: 0.0,
            growth: 0.0,
            incurred: 0.0,
            base_planned: 0.0,
            growth_planned: 0.0,
        }
    }

    fn gutter(gap: LengthPercentage) -> Self {
        Self::new(MinTrackSizingFunction::from(gap), MaxTrackSizingFunction::from(gap))
    }

    fn collapse(&mut self) {
        self.collapsed = true;
        self.min = MinTrackSizingFunction::ZERO;
        self.max = MaxTrackSizingFunction::ZERO;
    }

    /// `fit_content_limited_growth_limit`: no track here is `fit-content()`.
    fn limited_growth(&self) -> f32 {
        self.growth.min(f32::INFINITY)
    }
}

/// One grid item: its style as Taffy's `GridItem` keeps it, and what it
/// answered in this run (its block-axis contributions, without margins).
#[derive(Clone, Copy, Debug)]
struct Item {
    child: usize,
    /// Its row and column track (an index into the track lists, gutters included).
    row: usize,
    col: usize,
    overflow: Point<Overflow>,
    box_sizing: BoxSizing,
    size: Size<Dimension>,
    min_size: Size<LengthPercentageAuto>,
    max_size: Size<LengthPercentageAuto>,
    padding: Rect<LengthPercentage>,
    border: Rect<LengthPercentage>,
    margin: Rect<LengthPercentageAuto>,
    /// Its ratio: its own to resolve (`ratio.rs`); it carries its min and
    /// max only into an `auto` axis.
    preferred: Option<Ratio>,
    align_self: AlignSelf,
    justify_self: AlignSelf,
    crosses_flexible_column: bool,
    area: Option<Size<Option<f32>>>,
    known: Option<Known>,
    min_content: Option<f32>,
    max_content: Option<f32>,
    minimum: Option<f32>,
    /// Its contributions to its row, margins included: its minimum, its
    /// limited min-content one (none for a scroll container), its
    /// max-content one; and the cache generation of the child that gave them.
    min_contribution: f32,
    limited_contribution: Option<f32>,
    max_contribution: f32,
    generation: u32,
    y: f32,
    height: f32,
    baseline: Option<f32>,
}

/// A grid area size and the size the item is measured at in it.
type Known = (Size<Option<f32>>, Size<Option<f32>>);

/// What a run works in, kept between runs (one per nesting level and thread).
#[derive(Default)]
struct Scratch {
    items: Vec<Item>,
    columns: Vec<Track>,
    rows: Vec<Track>,
    /// Where a batch puts them ahead (ADR-0039), one per item: its min-
    /// and max-content height probes at its column's width, in that
    /// order, as [`contribute`] asks them ([`content_input`]), and its
    /// final layout, as [`run`] asks it ([`placement`]). Empty where none
    /// is put ahead.
    asks: Vec<[Option<LayoutInput>; 2]>,
    places: Vec<Option<Placement>>,
}

crate::engine::parts_whole!(Scratch);

/// What a grid keeps from its last run, so the next (its final layout
/// after its size probes, as a column asks them) does not ask its children
/// their contributions again: its items' contributions to their rows (its
/// columns, sized from its style and width alone, are sized again). Neither depends on the height
/// the grid is given (its rows are `auto`: no track reads it, and an item
/// is measured under min- and max-content alone); the height only decides,
/// as the rows are sized from the contributions again, which of an item's
/// two it adds. It stands while the grid's style and children are
/// unchanged (dropped when they change), its columns are sized for the same
/// width, and no item's cache was cleared since it answered (its
/// generation). Only plain numbers are kept: Taffy's track and length
/// values may not leave their thread.
#[derive(Debug, Default)]
pub struct Memo {
    /// `None`: nothing kept.
    key: Option<[u32; 3]>,
    items: Vec<Contribution>,
}

impl Memo {
    /// Drop what is kept (its grid's style or children changed).
    pub fn clear(&mut self) {
        self.key = None;
        self.items.clear();
    }
}

/// An item's contributions to its row, margins included, and the cache
/// generation of the child that gave them.
#[derive(Clone, Copy, Debug)]
struct Contribution {
    minimum: f32,
    limited: Option<f32>,
    max: f32,
    generation: u32,
}

/// What the columns and the contributions were found from.
fn memo_key(c: &Constants) -> [u32; 3] {
    let bits = |v: Option<f32>| v.map_or(u32::MAX, f32::to_bits);
    let space = match c.available_grid_space.width {
        AvailableSpace::Definite(v) => v.to_bits(),
        AvailableSpace::MinContent => u32::MAX - 1,
        AvailableSpace::MaxContent => u32::MAX - 2,
    };
    [bits(c.inner_node_size.width), bits(c.inner_min_size.width), space]
}

/// Fill `s`'s items' contributions from `view`'s memo, if it stands for
/// this run (`s` as [`accept`] filled it).
fn recall<S: NodeStyle, L: Measure>(view: &mut View<'_, S, L>, c: &Constants, s: &mut Scratch) -> bool {
    let memo = &view.node.grid;
    let kids = &view.node.children;
    if memo.key != Some(memo_key(c))
        || memo.items.len() != s.items.len()
        || !s
            .items
            .iter()
            .zip(&memo.items)
            .all(|(i, m)| kids.get(i.child).is_some_and(|k| k.cache.generation() == m.generation))
    {
        return false;
    }
    for (i, m) in s.items.iter_mut().zip(&memo.items) {
        i.min_contribution = m.minimum;
        i.limited_contribution = m.limited;
        i.max_contribution = m.max;
        i.generation = m.generation;
    }
    // Their size answers are used again: the grid uses more of each item
    // than a final layout at a size it fixed (none is a boundary).
    for item in &s.items {
        if let Some(k) = view.node.children.get_mut(item.child) {
            k.parent_use.record(false);
        }
    }
    true
}

/// Keep what this run found for the next.
fn remember<S: NodeStyle, L: Measure>(view: &mut View<'_, S, L>, c: &Constants, s: &Scratch) {
    let memo = &mut view.node.grid;
    memo.key = Some(memo_key(c));
    memo.items.clear();
    memo.items.extend(s.items.iter().map(|i| Contribution {
        minimum: i.min_contribution,
        limited: i.limited_contribution,
        max: i.max_contribution,
        generation: i.generation,
    }));
}

/// Buffers kept between runs (on a pool thread, until its job group ends),
/// and the most items one may hold to be kept.
const SPARE: usize = 8;
const SPARE_ITEMS: usize = 256;

crate::engine::engine_local! {
    [Fresh] static SCRATCH: RefCell<Vec<Scratch>> = const { RefCell::new(Vec::new()) };
}

fn take_scratch() -> Scratch {
    SCRATCH
        .with(|s| s.try_borrow_mut().ok().and_then(|mut s| s.pop()))
        .unwrap_or_default()
}

/// Drop this thread's kept buffers: a pool thread lets go of them when its
/// job group ends, so what is held after a pass does not depend on which
/// threads the pool happened to run it on.
pub(super) fn release_scratch() {
    SCRATCH.with(|p| {
        if let Ok(mut p) = p.try_borrow_mut() {
            *p = Vec::new();
        }
    });
}

fn give_scratch(mut s: Scratch) {
    s.items.clear();
    s.columns.clear();
    s.rows.clear();
    s.asks.clear();
    s.places.clear();
    SCRATCH.with(|p| {
        // A few levels of nesting and a run of common size are kept: a
        // deep chain or a huge container takes fresh buffers rather than
        // leaving every pool thread holding its largest.
        if let Ok(mut p) = p.try_borrow_mut()
            && p.len() < SPARE
            && s.items.capacity() <= SPARE_ITEMS
        {
            p.push(s);
        }
    });
}

/// `a + b` as Taffy's `Rect` adds, side by side.
pub(super) fn rect_add(a: Rect<f32>, b: Rect<f32>) -> Rect<f32> {
    Rect {
        left: a.left + b.left,
        right: a.right + b.right,
        top: a.top + b.top,
        bottom: a.bottom + b.bottom,
    }
}

pub(super) fn size_sub(a: Size<f32>, b: Size<f32>) -> Size<f32> {
    Size {
        width: a.width - b.width,
        height: a.height - b.height,
    }
}

fn is_length(v: LengthPercentage) -> bool {
    v.into_raw().tag() == CompactLength::LENGTH_TAG
}

/// Auto-placed with a span of one.
fn auto_span_one<I: taffy::CheapCloneStr>(line: &Line<GridPlacement<I>>) -> bool {
    let one = |p: &GridPlacement<I>| matches!(p, GridPlacement::Auto | GridPlacement::Span(1));
    one(&line.start) && one(&line.end)
}

fn is_baseline(a: AlignItems) -> bool {
    a.keyword == AlignItemsKeyword::Baseline
}

/// Taffy's `apply_alignment_fallback`.
pub(super) fn alignment_fallback(free_space: f32, items: usize, mode: AlignContent) -> AlignContentKeyword {
    let mut keyword = match mode.keyword {
        AlignContentKeyword::Normal => AlignContentKeyword::Stretch,
        keyword => keyword,
    };
    let mut is_safe = mode.is_safe();
    if items <= 1 || free_space <= 0.0 {
        (keyword, is_safe) = match keyword {
            AlignContentKeyword::Stretch | AlignContentKeyword::SpaceBetween => (AlignContentKeyword::FlexStart, true),
            AlignContentKeyword::SpaceAround | AlignContentKeyword::SpaceEvenly => (AlignContentKeyword::Center, true),
            other => (other, is_safe),
        };
    }
    if free_space <= 0.0 && is_safe {
        keyword = AlignContentKeyword::Start;
    }
    keyword
}

/// Taffy's `compute_alignment_offset` (never reversed, no gap: a grid's gaps are tracks).
fn alignment_offset(free_space: f32, items: usize, mode: AlignContentKeyword, first: bool) -> f32 {
    if first {
        match mode {
            AlignContentKeyword::Start
            | AlignContentKeyword::FlexStart
            | AlignContentKeyword::Normal
            | AlignContentKeyword::Stretch
            | AlignContentKeyword::SpaceBetween => 0.0,
            AlignContentKeyword::End | AlignContentKeyword::FlexEnd => free_space,
            AlignContentKeyword::Center => free_space / 2.0,
            AlignContentKeyword::SpaceAround => {
                if free_space >= 0.0 {
                    (free_space / usize_to_f32(items)) / 2.0
                } else {
                    free_space / 2.0
                }
            }
            AlignContentKeyword::SpaceEvenly => {
                if free_space >= 0.0 {
                    free_space / usize_to_f32(items.saturating_add(1))
                } else {
                    free_space / 2.0
                }
            }
        }
    } else {
        let free_space = free_space.max(0.0);
        0.0 + match mode {
            AlignContentKeyword::Start
            | AlignContentKeyword::FlexStart
            | AlignContentKeyword::End
            | AlignContentKeyword::FlexEnd
            | AlignContentKeyword::Center
            | AlignContentKeyword::Normal
            | AlignContentKeyword::Stretch => 0.0,
            AlignContentKeyword::SpaceBetween => free_space / usize_to_f32(items.saturating_sub(1)),
            AlignContentKeyword::SpaceAround => free_space / usize_to_f32(items),
            AlignContentKeyword::SpaceEvenly => free_space / usize_to_f32(items.saturating_add(1)),
        }
    }
}

/// Taffy's `child_first_baseline`.
pub(super) fn child_first_baseline(first: Option<f32>, height: f32, overflow_y: Overflow) -> Option<f32> {
    if overflow_y.is_scroll_container() {
        Some(first.unwrap_or(height).min(height).max(0.0))
    } else {
        first
    }
}

/// The container's resolved box and available space (Taffy's `compute_container_constants`).
struct Constants {
    contain: Contain,
    padding: Rect<f32>,
    border: Rect<f32>,
    padding_border_size: Size<f32>,
    min_size: Size<Option<f32>>,
    max_size: Size<Option<f32>>,
    preferred_size: Size<Option<f32>>,
    scrollbar_gutter: Point<f32>,
    is_scroll_container: bool,
    content_box_inset: Rect<f32>,
    align_content: AlignContent,
    justify_content: AlignContent,
    align_items: AlignItems,
    justify_items: AlignItems,
    available_grid_space: Size<AvailableSpace>,
    outer_node_size: Size<Option<f32>>,
    inner_min_size: Size<Option<f32>>,
    inner_node_size: Size<Option<f32>>,
}

fn constants<S: NodeStyle>(style: &super::ratio::StyleView<S::Ref<'_>>, inputs: &super::In<'_>) -> Constants {
    let calc = S::calc;
    let known_dimensions = inputs.known();
    let parent_size = inputs.parent_of(style);
    let padding = style.padding().resolve_or_zero(parent_size.width, calc);
    let border = style.border().resolve_or_zero(parent_size.width, calc);
    let padding_border = rect_add(padding, border);
    let padding_border_size = padding_border.sum_axes();
    let box_sizing_adjustment = if style.box_sizing() == BoxSizing::ContentBox {
        padding_border_size
    } else {
        Size::ZERO
    };
    let min_size = super::calc::min_size(style.min_size(), parent_size, calc)
        .maybe_add(box_sizing_adjustment);
    let max_size = style
        .max_size()
        .maybe_resolve(parent_size, calc)
        .maybe_add(box_sizing_adjustment);
    let preferred_size = if inputs.sizing_mode() == SizingMode::InherentSize {
        style
            .size()
            .maybe_resolve(parent_size, calc)
            .maybe_add(box_sizing_adjustment)
    } else {
        Size::NONE
    };
    let overflow = style.overflow();
    let scrollbar_width = style.scrollbar_width();
    let scrollbar_gutter = Point {
        x: if overflow.y == Overflow::Scroll {
            scrollbar_width
        } else {
            0.0
        },
        y: if overflow.x == Overflow::Scroll {
            scrollbar_width
        } else {
            0.0
        },
    };
    let is_scroll_container = overflow.x.is_scroll_container() || overflow.y.is_scroll_container();
    let mut content_box_inset = padding_border;
    content_box_inset.bottom += scrollbar_gutter.y;
    // Left to right (the only direction this takes).
    content_box_inset.right += scrollbar_gutter.x;
    let given = known_dimensions.or(preferred_size);
    let constrained = Size {
        width: given.width.map_or(inputs.width(), AvailableSpace::Definite),
        height: given
            .height
            .map_or_else(|| inputs.available_height(), AvailableSpace::Definite),
    }
    .maybe_clamp(min_size, max_size)
    .maybe_max(padding_border_size);
    let available_grid_space = Size {
        width: constrained
            .width
            .map_definite_value(|space| space - content_box_inset.horizontal_axis_sum()),
        height: constrained
            .height
            .map_definite_value(|space| space - content_box_inset.vertical_axis_sum()),
    };
    let outer_node_size = given.maybe_clamp(min_size, max_size).maybe_max(padding_border_size);
    let inner_min_size = min_size.maybe_sub(content_box_inset.sum_axes());
    let inner_node_size = Size {
        width: outer_node_size
            .width
            .map(|space| space - content_box_inset.horizontal_axis_sum()),
        height: outer_node_size
            .height
            .map(|space| space - content_box_inset.vertical_axis_sum()),
    };
    Constants {
        contain: style.contain(),
        padding,
        border,
        padding_border_size,
        min_size,
        max_size,
        preferred_size,
        scrollbar_gutter,
        is_scroll_container,
        content_box_inset,
        align_content: style.grid_align_content(taffy::AbstractAxis::Block),
        justify_content: style.grid_align_content(taffy::AbstractAxis::Inline),
        align_items: GridContainerStyle::align_items(style),
        justify_items: GridContainerStyle::justify_items(style),
        available_grid_space,
        outer_node_size,
        inner_min_size,
        inner_node_size,
    }
}

/// Lay `view`'s node out as a grid for `inputs`, as
/// `taffy::compute_grid_layout` would; `None` when it is not a grid this
/// takes (before any child was asked: Taffy's own algorithm runs).
pub(super) fn compute<S: NodeStyle, L: Measure>(
    view: &mut View<'_, S, L>,
    inputs: super::In<'_>,
) -> Option<LayoutOutput> {
    let c = {
        let style = view.node.style.view();
        constants::<S>(&style, &inputs)
    };
    // Taffy's short-circuits: the size is all that was asked and it is known.
    if inputs.run_mode() == RunMode::ComputeSize && !inputs.wants_baselines() {
        if let Size {
            width: Some(width),
            height: Some(height),
        } = c.outer_node_size
        {
            return Some(LayoutOutput::from_outer_size(Size { width, height }));
        }
        if inputs.axis() == RequestedAxis::Horizontal
            && let Some(width) = c.outer_node_size.width
        {
            return Some(LayoutOutput::from_outer_size(Size { width, height: 0.0 }));
        }
    }
    let mut scratch = take_scratch();
    let out = run(view, &inputs, &c, &mut scratch);
    give_scratch(scratch);
    out
}

/// Read the container's tracks and its children into `s`; whether it is a grid this takes.
fn accept<S: NodeStyle, L: Measure>(view: &View<'_, S, L>, c: &Constants, s: &mut Scratch) -> Option<()> {
    let style = view.node.style.view();
    if style.direction() != Direction::Ltr
        || style.grid_auto_flow() != GridAutoFlow::Row
        || is_baseline(c.align_items)
        || is_baseline(c.justify_items)
    {
        return None;
    }
    // The width sizes the columns without asking any item.
    c.inner_node_size.width?;
    let gap = GridContainerStyle::gap(&style);
    if !is_length(gap.width) || !is_length(gap.height) {
        return None;
    }
    if style
        .grid_template_areas()
        .is_some_and(|a| a.into_iter().next().is_some())
        || style
            .grid_template_column_names()
            .is_some_and(|mut n| n.any(|mut set| set.next().is_some()))
        || style
            .grid_template_row_names()
            .is_some_and(|mut n| n.any(|mut set| set.next().is_some()))
        || style.grid_template_rows().is_some_and(|mut t| t.next().is_some())
        || !style
            .grid_auto_rows()
            .all(|t| t.min_sizing_function().is_auto() && t.max_sizing_function().is_auto())
    {
        return None;
    }
    // Explicit columns: fixed, or `minmax(<fixed>, <n>fr)`.
    s.columns.push(Track::gutter(gap.width));
    let mut count = 0_usize;
    for component in style.grid_template_columns()? {
        let GenericGridTemplateComponent::Single(f) = component else {
            return None;
        };
        let (min, max) = (f.min_sizing_function(), f.max_sizing_function());
        let fixed_min = matches!(
            min.expand(),
            ExpandedMinTrackSizingFunction::Length(_) | ExpandedMinTrackSizingFunction::Percent(_)
        );
        let fixed_or_fr_max = matches!(
            max.expand(),
            ExpandedMaxTrackSizingFunction::Length(_)
                | ExpandedMaxTrackSizingFunction::Percent(_)
                | ExpandedMaxTrackSizingFunction::Fr(_)
        );
        if !fixed_min || !fixed_or_fr_max {
            return None;
        }
        s.columns.push(Track::new(min, max));
        s.columns.push(Track::gutter(gap.width));
        count = count.saturating_add(1);
    }
    if count == 0 || count > MAX_TRACKS {
        return None;
    }
    drop(style);
    // The items, each in the next cell, row by row.
    for (i, child) in view.node.children.iter().enumerate() {
        let cs = child.style.view();
        if cs.box_generation_mode() == BoxGenerationMode::None {
            continue;
        }
        if cs.position().is_out_of_flow()
            || child.subtree_has_positioned()
            || cs.is_replaced()
            || cs.is_compressible_replaced()
            || (cs.size().width.is_sizing_keyword()
                && !(of(&cs).is_some() && cs.size().width == Dimension::fit_content()))
            || cs.size().height.is_sizing_keyword()
            || !auto_span_one(&GridItemStyle::grid_row(&cs))
            || !auto_span_one(&GridItemStyle::grid_column(&cs))
        {
            return None;
        }
        let preferred = of(&cs);
        let align_self = super::ratio::grid_alignment(
            GridItemStyle::align_self(&cs).unwrap_or(c.align_items),
            taffy::AbsoluteAxis::Vertical,
            preferred,
            cs.size(),
        );
        let justify_self = super::ratio::grid_alignment(
            GridItemStyle::justify_self(&cs).unwrap_or(c.justify_items),
            taffy::AbsoluteAxis::Horizontal,
            preferred,
            cs.size(),
        );
        if is_baseline(align_self) || is_baseline(justify_self) {
            return None;
        }
        let k = s.items.len();
        let r = k.checked_div(count)?;
        let col = k.checked_rem(count)?;
        let col = col.checked_mul(2)?.checked_add(1)?;
        let crosses_flexible_column = s.columns.get(col)?.max.is_fr();
        s.items.push(Item {
            child: i,
            row: r.checked_mul(2)?.checked_add(1)?,
            col,
            overflow: cs.overflow(),
            box_sizing: cs.box_sizing(),
            size: cs.size(),
            min_size: cs.min_size(),
            max_size: cs.max_size(),
            padding: cs.padding(),
            border: cs.border(),
            margin: cs.margin(),
            preferred,
            align_self,
            justify_self,
            crosses_flexible_column,
            area: None,
            known: None,
            min_content: None,
            max_content: None,
            minimum: None,
            min_contribution: 0.0,
            limited_contribution: None,
            max_contribution: 0.0,
            generation: 0,
            y: 0.0,
            height: 0.0,
            baseline: None,
        });
    }
    let rows = s.items.len().div_ceil(count);
    if rows == 0 || rows > MAX_TRACKS {
        return None;
    }
    if let Some(first) = s.columns.first_mut() {
        first.collapse();
    }
    if let Some(last) = s.columns.last_mut() {
        last.collapse();
    }
    s.rows.push(Track::gutter(gap.height));
    for _ in 0..rows {
        s.rows.push(Track::new(
            MinTrackSizingFunction::auto(),
            MaxTrackSizingFunction::auto(),
        ));
        s.rows.push(Track::gutter(gap.height));
    }
    if let Some(first) = s.rows.first_mut() {
        first.collapse();
    }
    if let Some(last) = s.rows.last_mut() {
        last.collapse();
    }
    Some(())
}

/// 11.4 Initialise track sizes.
fn initialize(tracks: &mut [Track], basis: Option<f32>, calc: fn(*const (), f32) -> f32) {
    for t in tracks {
        t.base = t.min.definite_value(basis, calc).unwrap_or(0.0);
        t.growth = t.max.definite_value(basis, calc).unwrap_or(f32::INFINITY);
        if t.growth < t.base {
            t.growth = t.base;
        }
    }
}

/// Whether the track sizes are final already (Taffy's skip of the rest of the algorithm).
fn sized(tracks: &[Track], basis: Option<f32>, calc: fn(*const (), f32) -> f32) -> bool {
    tracks
        .iter()
        .all(|t| t.base == t.growth && t.min.definite_value(basis, calc).is_some())
}

fn flush_base(tracks: &mut [Track]) {
    for t in tracks {
        t.base += t.base_planned;
        t.base_planned = 0.0;
    }
}

/// The flush that ends the span-1 step of resolving intrinsic track sizes.
fn flush_growth_span_one(tracks: &mut [Track]) {
    for t in tracks {
        if t.growth_planned > 0.0 {
            t.growth = if t.growth == f32::INFINITY {
                t.growth_planned
            } else {
                t.growth.max(t.growth_planned)
            };
        }
        t.growth_planned = 0.0;
        if t.growth < t.base {
            t.growth = t.base;
        }
    }
}

/// Taffy's `distribute_space_up_to_limits`, as `maximise_tracks` calls it.
fn distribute_up_to_growth(space: f32, tracks: &mut [Track]) -> f32 {
    const THRESHOLD: f32 = 0.01;
    let mut space = space;
    for _ in 0..=tracks.len() {
        if space <= THRESHOLD {
            break;
        }
        let open = |t: &Track| t.base + t.incurred < t.limited_growth();
        let proportion_sum: f32 = tracks.iter().filter(|t| open(t)).map(|_| 1.0).sum();
        if proportion_sum == 0.0 {
            break;
        }
        let Some(min_increase_limit) = tracks
            .iter()
            .filter(|t| open(t))
            .map(|t| (t.limited_growth() - t.base - t.incurred) / 1.0)
            .min_by(f32::total_cmp)
        else {
            break;
        };
        let increase = min_increase_limit.min(space / proportion_sum);
        for t in tracks.iter_mut() {
            let increase = increase * 1.0;
            if increase > 0.0 && t.base + t.incurred + increase <= t.limited_growth() + THRESHOLD {
                t.incurred += increase;
                space -= increase;
            }
        }
    }
    space
}

/// 11.6 Maximise tracks.
fn maximise(tracks: &mut [Track], available: AvailableSpace) {
    let used: f32 = tracks.iter().map(|t| t.base).sum();
    let free = available.compute_free_space(used);
    if free == f32::INFINITY {
        for t in tracks.iter_mut() {
            t.base = t.growth;
        }
    } else if free > 0.0 {
        distribute_up_to_growth(free, tracks);
        for t in tracks.iter_mut() {
            t.base += t.incurred;
            t.incurred = 0.0;
        }
    }
}

/// 11.7.1 Find the size of an fr.
fn find_size_of_fr(tracks: &[Track], space_to_fill: f32) -> f32 {
    if space_to_fill == 0.0 {
        return 0.0;
    }
    let mut hypothetical = f32::INFINITY;
    for _ in 0..=tracks.len() {
        let mut used_space = 0.0;
        let mut naive_flex_factor_sum = 0.0;
        for t in tracks {
            if t.max.is_fr() && t.max.into_raw().value() * hypothetical >= t.base {
                naive_flex_factor_sum += t.max.into_raw().value();
            } else {
                used_space += t.base;
            }
        }
        let leftover = space_to_fill - used_space;
        let flex_factor = f32::max(naive_flex_factor_sum, 1.0);
        let previous = hypothetical;
        hypothetical = leftover / flex_factor;
        let valid = tracks.iter().all(|t| {
            if t.max.is_fr() {
                let f = t.max.into_raw().value();
                f * hypothetical >= t.base || f * previous < t.base
            } else {
                true
            }
        });
        if valid {
            break;
        }
    }
    hypothetical
}

/// 11.8 Stretch `auto` tracks.
fn stretch_auto(tracks: &mut [Track], axis_min_size: Option<f32>, expansion: AvailableSpace) {
    let count = tracks.iter().filter(|t| t.max.is_auto()).count();
    if count == 0 {
        return;
    }
    let used: f32 = tracks.iter().map(|t| t.base).sum();
    let free = if expansion.is_definite() {
        expansion.compute_free_space(used)
    } else {
        match axis_min_size {
            Some(size) => size - used,
            None => 0.0,
        }
    };
    if free > 0.0 {
        let extra = free / usize_to_f32(count);
        for t in tracks.iter_mut().filter(|t| t.max.is_auto()) {
            t.base += extra;
        }
    }
}

/// The track sizing algorithm for the columns, whose tracks read no item.
fn size_columns(s: &mut Scratch, c: &Constants, calc: fn(*const (), f32) -> f32) -> Option<()> {
    let inner = c.inner_node_size.width?;
    let tracks = s.columns.as_mut_slice();
    let basis = Some(inner).or(c.inner_min_size.width);
    initialize(tracks, basis, calc);
    if sized(tracks, basis, calc) {
        return Some(());
    }
    // 11.5 Resolve intrinsic track sizes. Items in fixed columns, one span-1
    // batch: a fixed minimum and maximum take nothing from them.
    if s.items.iter().any(|i| !i.crosses_flexible_column) {
        flush_growth_span_one(tracks);
    }
    // Items crossing an `fr` column, the flexible batch: none crosses an
    // intrinsic track or one with a content-based minimum, and the space is
    // definite, so only its flushes run.
    if s.items.iter().any(|i| i.crosses_flexible_column) {
        flush_base(tracks);
        flush_base(tracks);
        flush_base(tracks);
        for t in tracks.iter_mut() {
            if t.growth < t.base {
                t.growth = t.base;
            }
        }
    }
    for t in tracks.iter_mut().filter(|t| t.growth == f32::INFINITY) {
        t.growth = t.base;
    }
    maximise(tracks, c.available_grid_space.width);
    // 11.7 Expand flexible tracks (the width is known: a definite space).
    let used: f32 = tracks.iter().map(|t| t.base).sum();
    let free = inner - used;
    let fraction = if free <= 0.0 {
        0.0
    } else {
        find_size_of_fr(tracks, inner)
    };
    for t in tracks.iter_mut().filter(|t| t.max.is_fr()) {
        let f = t.max.into_raw().value();
        t.base = f32::max(t.base, f * fraction);
    }
    if c.justify_content == AlignContent::STRETCH {
        stretch_auto(tracks, c.inner_min_size.width, AvailableSpace::Definite(inner));
    }
    Some(())
}

/// The child's id in the view.
fn id(child: usize) -> NodeId {
    NodeId::new(u64::try_from(child).unwrap_or(u64::MAX))
}

/// `margins_axis_sums_with_baseline_shims` (no shim: no baseline alignment).
fn margin_sums(item: &Item, width: Option<f32>, calc: fn(*const (), f32) -> f32) -> Size<f32> {
    Rect {
        left: item.margin.left.resolve_or_zero(Some(0.0), calc),
        right: item.margin.right.resolve_or_zero(Some(0.0), calc),
        top: item.margin.top.resolve_or_zero(width, calc) + 0.0,
        bottom: item.margin.bottom.resolve_or_zero(width, calc),
    }
    .sum_axes()
}

/// The item's grid area size in the rows' pass (`grid_area_size_cached`).
fn area(
    item: &mut Item,
    rows: &[Track],
    columns: &[Track],
    inner: Size<Option<f32>>,
    calc: fn(*const (), f32) -> f32,
) -> Option<Size<Option<f32>>> {
    if let Some(a) = item.area {
        return Some(a);
    }
    let row = rows.get(item.row)?;
    let height = std::iter::once(fixed_size(row, inner.height, calc)).sum::<Option<f32>>();
    // A track's content alignment adjustment is zero (only gutters get one,
    // and a span-1 item crosses none).
    let width = std::iter::once(Some(columns.get(item.col)?.base).map(|size| size + 0.0)).sum::<Option<f32>>();
    let a = Size { width, height };
    item.area = Some(a);
    Some(a)
}

/// A track's size while its sizes are being found, if its minimum and maximum are one fixed size.
fn fixed_size(t: &Track, basis: Option<f32>, calc: fn(*const (), f32) -> f32) -> Option<f32> {
    let min = t.min.definite_value(basis, calc)?;
    let max = t.max.definite_value(basis, calc)?;
    (min == max).then_some(t.base)
}

/// The size the item is measured at (`known_dimensions_cached`).
fn known(item: &mut Item, area: Size<Option<f32>>, calc: fn(*const (), f32) -> f32) -> Size<Option<f32>> {
    if let Some((a, k)) = item.known
        && a == area
    {
        return k;
    }
    let margins = margin_sums(item, area.width, calc);
    let padding = item.padding.resolve_or_zero(area.width, calc);
    let border = item.border.resolve_or_zero(area.width, calc);
    let padding_border_size = rect_add(padding, border).sum_axes();
    let box_sizing_adjustment = if item.box_sizing == BoxSizing::ContentBox {
        padding_border_size
    } else {
        Size::ZERO
    };
    let inherent = item.size.maybe_resolve(area, calc).maybe_add(box_sizing_adjustment);
    let (min, max) = transferred_min_max(
        item.min_size.maybe_resolve(area, calc),
        item.max_size.maybe_resolve(area, calc),
        item.preferred,
        item.size,
    );
    let min_size = min
        .maybe_add(box_sizing_adjustment)
        .or(padding_border_size.map(Some))
        .maybe_max(padding_border_size);
    let max_size = max.maybe_add(box_sizing_adjustment);
    let minus_margins = area.maybe_sub(margins).maybe_max(Size::ZERO);
    let stretch = |a: AlignSelf| matches!(a.keyword, AlignItemsKeyword::Stretch | AlignItemsKeyword::Normal);
    let width = inherent.width.or_else(|| {
        (!item.margin.left.is_auto() && !item.margin.right.is_auto() && stretch(item.justify_self))
            .then_some(minus_margins.width)
            .flatten()
    });
    let height = inherent.height.or_else(|| {
        (!item.margin.top.is_auto() && !item.margin.bottom.is_auto() && stretch(item.align_self))
            .then_some(minus_margins.height)
            .flatten()
    });
    let k = Size { width, height }.maybe_clamp(min_size, max_size);
    item.known = Some((area, k));
    k
}

/// The item's min- or max-content height, without margins (`min_content_contribution`).
fn content_height<S: NodeStyle, L: Measure>(
    view: &mut View<'_, S, L>,
    item: &mut Item,
    area: Size<Option<f32>>,
    max: bool,
    planned: Option<LayoutInput>,
) -> f32 {
    let calc = S::calc;
    let cached = if max { item.max_content } else { item.min_content };
    if let Some(v) = cached {
        return v;
    }
    let k = known(item, area, calc);
    let mut reads = super::Reads::default();
    let v = match k.height {
        Some(h) => h,
        None => match planned.or_else(|| content_input(item, area, max, calc)) {
            Some(input) => {
                view.child_layout(id(item.child), input.into(), None, &mut reads)
                    .size
                    .height
            }
            None => 0.0,
        },
    };
    if max {
        item.max_content = Some(v);
    } else {
        item.min_content = Some(v);
        // The two probes have identical inline inputs at a known area
        // width. A child with no block limit dependency answers both.
        if area.width.is_some() && !reads.has(super::Reads::LIMIT) {
            item.max_content = Some(v);
        }
    }
    v
}

/// The probe [`content_height`] asks `item` in `area` for its min-content
/// (or, `max`, max-content) height; `None` where its height is known and
/// nothing is asked.
#[inline]
fn content_input(
    item: &mut Item,
    area: Size<Option<f32>>,
    max: bool,
    calc: fn(*const (), f32) -> f32,
) -> Option<LayoutInput> {
    let k = known(item, area, calc);
    if k.height.is_some() {
        return None;
    }
    let width = area.width.map(|w| {
        let margin = item.margin.resolve_or_zero(area.width, calc);
        f32::max(w - margin.horizontal_axis_sum(), 0.0)
    });
    let constraint = if max {
        AvailableSpace::MaxContent
    } else {
        AvailableSpace::MinContent
    };
    Some(LayoutInput {
        known_dimensions: k,
        known_dimensions_are_definite: Size {
            width: true,
            height: true,
        },
        parent_size: area,
        available_space: Size {
            width: width.map_or(constraint, AvailableSpace::Definite),
            height: constraint,
        },
        sizing_mode: SizingMode::InherentSize,
        axis: RequestedAxis::Vertical,
        run_mode: RunMode::ComputeSize,
        vertical_margins_are_collapsible: Line::FALSE,
    })
}

/// The item's minimum contribution to its row, without margins (`minimum_contribution`).
fn minimum<S: NodeStyle, L: Measure>(
    view: &mut View<'_, S, L>,
    item: &mut Item,
    area: Size<Option<f32>>,
    row: &Track,
    inner: Size<Option<f32>>,
) -> f32 {
    let calc = S::calc;
    if let Some(v) = item.minimum {
        return v;
    }
    let padding = item.padding.resolve_or_zero(area.width, calc);
    let border = item.border.resolve_or_zero(area.width, calc);
    let padding_border_size = rect_add(padding, border).sum_axes();
    let box_sizing_adjustment = if item.box_sizing == BoxSizing::ContentBox {
        padding_border_size
    } else {
        Size::ZERO
    };
    let preferred = item
        .size
        .maybe_resolve(area, calc)
        .maybe_add(box_sizing_adjustment)
        .height
        .map(|size| {
            let (min, max) = (item.min_size.height, item.max_size.height);
            if min.is_auto() && max.is_auto() {
                return size;
            }
            let basis = area.height;
            let adjustment = box_sizing_adjustment.height;
            let min = min.maybe_resolve(basis, calc);
            let max = max.maybe_resolve(basis, calc);
            size.maybe_clamp(min.maybe_add(adjustment), max.maybe_add(adjustment))
        });
    let v = match preferred
        .or_else(|| {
            transferred_min_max(
                item.min_size.maybe_resolve(area.map(|size| size.unwrap_or(0.0)), calc),
                item.max_size.maybe_resolve(area, calc),
                item.preferred,
                item.size,
            )
            .0
            .maybe_add(box_sizing_adjustment)
            .height
        })
        .or_else(|| item.overflow.y.is_scroll_container().then_some(0.0))
    {
        Some(v) => v,
        // The automatic minimum size: content-based in an `auto`-minimum track.
        None if row.min.behaves_as_auto(inner.height) => {
            let min_content = content_height(view, item, area, false, None);
            let limit = row
                .max
                .definite_value(inner.height, calc)
                .map(|v| std::iter::once(v).sum::<f32>());
            min_content.maybe_min(limit.map(|limit| f32::max(limit, padding_border_size.height)))
        }
        None => 0.0,
    };
    item.minimum = Some(v);
    v
}

/// Ask each item its contributions to its row (`auto`, so none reads the
/// grid's height), in document order, as Taffy's span-1 batch asks them.
fn contribute<S: NodeStyle, L: Measure>(
    view: &mut View<'_, S, L>,
    s: &mut Scratch,
    inner: Size<Option<f32>>,
) -> Option<()> {
    let calc = S::calc;
    for item in &mut s.items {
        item.area = None;
    }
    // The cells' probes at their column widths, worked out once
    // ([`content_input`]): put ahead in parallel (ADR-0039), then asked in
    // turn. Where none is put ahead, each is worked out as it is asked.
    let ahead = view.parallel();
    s.asks.clear();
    for item in s.items.iter_mut().filter(|_| ahead) {
        let a = area(item, &s.rows, &s.columns, inner, calc)?;
        s.asks.push([
            if item.min_content.is_none() {
                content_input(item, a, false, calc)
            } else {
                None
            },
            if item.max_content.is_none() {
                content_input(item, a, true, calc)
            } else {
                None
            },
        ]);
    }
    if ahead {
        view.batch(
            s.items
                .iter()
                .zip(&s.asks)
                .flat_map(|(item, pair)| pair.iter().flatten().map(|q| (item.child, *q))),
        );
    }
    for (k, item) in s.items.iter_mut().enumerate() {
        let mut planned = s.asks.get_mut(k).map_or([None; 2], std::mem::take);
        let a = area(item, &s.rows, &s.columns, inner, calc)?;
        let row = *s.rows.get(item.row)?;
        let margins = margin_sums(item, a.width, calc).height;
        let scroll = item.overflow.y.is_scroll_container();
        // Base size (`auto` minimum).
        let minimum_size = minimum(view, item, a, &row, inner) + margins;
        item.limited_contribution = if scroll {
            None
        } else {
            let min_content = content_height(view, item, a, false, planned[0].take()) + margins;
            let limit = row.max.definite_limit(inner.height, calc);
            Some(min_content.maybe_min(limit).max(minimum_size))
        };
        item.min_contribution = minimum_size;
        // Growth limit (`auto` maximum: the max-content contribution). Its
        // min-content contribution is asked first, as Taffy asks it.
        let [min, max] = planned;
        content_height(view, item, a, false, min);
        item.max_contribution = content_height(view, item, a, true, max) + margins;
        item.generation = view.node.children.get(item.child)?.cache.generation();
    }
    Some(())
}

/// The track sizing algorithm for the rows: `auto` tracks, span-1 items.
fn size_rows<S: NodeStyle, L: Measure>(
    view: &mut View<'_, S, L>,
    s: &mut Scratch,
    c: &Constants,
    inner: Size<Option<f32>>,
    recalled: bool,
) -> Option<bool> {
    let calc = S::calc;
    let available = c.available_grid_space.height;
    let basis = inner.height.or(c.inner_min_size.height);
    initialize(&mut s.rows, basis, calc);
    if sized(&s.rows, basis, calc) {
        return Some(true);
    }
    // 11.5 Resolve intrinsic track sizes: one span-1 batch, in document order.
    if !recalled {
        contribute(view, s, inner)?;
    }
    for item in &s.items {
        let minimum_size = item.min_contribution;
        let limited_min_content = item.limited_contribution;
        let space = match (available, limited_min_content) {
            (AvailableSpace::MinContent | AvailableSpace::MaxContent, Some(v)) => v,
            _ => minimum_size,
        };
        let track = s.rows.get_mut(item.row)?;
        track.base = f32::max(track.base, space);
        // Growth limit (`auto` maximum: the max-content contribution).
        track.growth_planned = f32::max(track.growth_planned, item.max_contribution);
    }
    flush_growth_span_one(&mut s.rows);
    for t in s.rows.iter_mut().filter(|t| t.growth == f32::INFINITY) {
        t.growth = t.base;
    }
    let settled = s
        .rows
        .iter()
        .all(|t| t.base.is_finite() && t.base.to_bits() == t.growth.to_bits());
    // At either keyword track sizing has already computed both endpoints.
    // Only maximisation can move a base towards its growth limit.
    maximise(&mut s.rows, available);
    // 11.7 Expand flexible tracks: no row is flexible. 11.8 Stretch `auto` tracks.
    let expansion = inner
        .height
        .map_or(AvailableSpace::MaxContent, AvailableSpace::Definite);
    if c.align_content == AlignContent::STRETCH {
        stretch_auto(&mut s.rows, c.inner_min_size.height, expansion);
    }
    Some(settled)
}

/// Taffy's `align_tracks`, left to right.
fn align_tracks(
    size: f32,
    padding_start: f32,
    border_start: f32,
    tracks: &mut [Track],
    style: AlignContent,
) -> Line<f32> {
    let used: f32 = tracks.iter().map(|t| t.base).sum();
    let free_space = size - used;
    let origin = padding_start + border_start;
    let count = tracks.iter().skip(1).step_by(2).filter(|t| !t.collapsed).count();
    let alignment = alignment_fallback(free_space, count, style);
    let empty = if count == 0 {
        alignment_offset(free_space, count, alignment, true)
    } else {
        0.0
    };
    let mut total = origin + empty;
    let mut bounds = Line {
        start: f32::INFINITY,
        end: f32::NEG_INFINITY,
    };
    let mut seen = false;
    for (i, t) in tracks.iter_mut().enumerate() {
        let open = (i & 1) == 1 && !t.collapsed;
        let first = open && !seen;
        let offset = if open {
            alignment_offset(free_space, count, alignment, first)
        } else {
            0.0
        };
        t.offset = total + offset;
        total = total + offset + t.base;
        if i % 2 == 1 {
            bounds.start = bounds.start.min(t.offset.min(total));
            bounds.end = bounds.end.max(t.offset.max(total));
        }
        if open {
            seen = true;
        }
    }
    if bounds.start > bounds.end {
        Line {
            start: total,
            end: total,
        }
    } else {
        bounds
    }
}

/// Taffy's `resolve_self_alignment_safety`.
fn safety(alignment: AlignItems, overflows: bool) -> AlignItemsKeyword {
    if alignment.is_safe() && overflows {
        AlignItemsKeyword::Start
    } else {
        alignment.keyword
    }
}

/// Taffy's `align_item_within_area`, for an item in flow, left to right.
fn align_within(area: Line<f32>, alignment: AlignSelf, size: f32, margin: Line<Option<f32>>) -> (f32, Line<f32>) {
    let non_auto = Line {
        start: margin.start.unwrap_or(0.0) + 0.0,
        end: margin.end.unwrap_or(0.0),
    };
    let area_size = f32::max(area.end - area.start, 0.0);
    let free_space = f32::max(area_size - size - (non_auto.start + non_auto.end), 0.0);
    let autos = usize::from(margin.start.is_none()).saturating_add(usize::from(margin.end.is_none()));
    let auto_size = if autos > 0 {
        free_space / usize_to_f32(autos)
    } else {
        0.0
    };
    let resolved = Line {
        start: margin.start.unwrap_or(auto_size) + 0.0,
        end: margin.end.unwrap_or(auto_size),
    };
    let overflows = size + (non_auto.start + non_auto.end) > area_size;
    let offset = match safety(alignment, overflows) {
        AlignItemsKeyword::End | AlignItemsKeyword::FlexEnd => area_size - size - resolved.end,
        AlignItemsKeyword::Center => (area_size - size + resolved.start - resolved.end) / 2.0,
        // Start, and what aligns as start (`normal`, `self-start` and
        // `self-end` are resolved before this).
        _ => resolved.start,
    };
    (area.start + offset, resolved)
}

/// Taffy's `relative_offset`, left to right.
fn relative_offset(position: Position, inset: Line<Option<f32>>) -> f32 {
    if position != Position::Relative {
        return 0.0;
    }
    inset.start.or(inset.end.map(|pos| -pos)).unwrap_or(0.0)
}

/// What [`place`] reads of an item's style in its grid area, and the
/// final layout it asks it: worked out once, for the batch and the loop
/// alike (ADR-0039).
#[derive(Clone, Copy, Debug)]
struct Placement {
    input: LayoutInput,
    size: Size<Option<f32>>,
    min_size: Size<Option<f32>>,
    max_size: Size<Option<f32>>,
    horizontal: AlignSelf,
    vertical: AlignSelf,
    margin: Rect<Option<f32>>,
    padding: Rect<f32>,
    border: Rect<f32>,
    overflow: Point<Overflow>,
    contain: Contain,
    scrollbar_width: f32,
    position: Position,
    inset_horizontal: Line<Option<f32>>,
    inset_vertical: Line<Option<f32>>,
}

/// Taffy's `align_and_position_item` for item `item`, in flow, up to the
/// question it asks: its style resolved in its grid area `area`.
#[inline]
fn placement<S: NodeStyle, L: Measure>(view: &View<'_, S, L>, item: &Item, area: Rect<f32>) -> Option<Placement> {
    let calc = S::calc;
    let cb = Size {
        width: area.right - area.left,
        height: area.bottom - area.top,
    };
    let child = view.node.children.get(item.child)?;
    let style = child.style.view();
    let overflow = style.overflow();
    let contain = style.contain();
    let scrollbar_width = style.scrollbar_width();
    let item_direction = style.direction();
    let justify_self = item
        .justify_self
        .resolve_self_relative(item_direction, Direction::Ltr, true);
    let align_self = item
        .align_self
        .resolve_self_relative(item_direction, Direction::Ltr, false);
    let position = style.position();
    let inset = style.inset();
    let inset_horizontal = inset
        .horizontal_components()
        .map(|size| size.resolve_to_option(cb.width, calc));
    let inset_vertical = inset
        .vertical_components()
        .map(|size| size.resolve_to_option(cb.height, calc));
    let padding = style.padding().map(|p| p.resolve_or_zero(Some(cb.width), calc));
    let border = style.border().map(|p| p.resolve_or_zero(Some(cb.width), calc));
    let padding_border_size = rect_add(padding, border).sum_axes();
    let box_sizing_adjustment = if style.box_sizing() == BoxSizing::ContentBox {
        padding_border_size
    } else {
        Size::ZERO
    };
    let size_style = style.size();
    let inherent = size_style.maybe_resolve(cb, calc).maybe_add(box_sizing_adjustment);
    let (min, max) = transferred_min_max(
        style.min_size().maybe_resolve(cb, calc),
        style.max_size().maybe_resolve(cb, calc),
        item.preferred,
        size_style,
    );
    let min_size = min
        .maybe_add(box_sizing_adjustment)
        .or(padding_border_size.map(Some))
        .maybe_max(padding_border_size);
    let max_size = max.maybe_add(box_sizing_adjustment);
    let horizontal = match justify_self.keyword {
        AlignItemsKeyword::Normal if inherent.width.is_some() => AlignSelf::START,
        AlignItemsKeyword::Normal => AlignSelf::STRETCH,
        _ => justify_self,
    };
    // An item with a ratio is not stretched in the block axis by `normal`
    // (css-grid-1 §6.2): its ratio gives its height from its width.
    let vertical = match align_self.keyword {
        AlignItemsKeyword::Normal if inherent.height.is_some() => AlignSelf::START,
        AlignItemsKeyword::Normal => AlignSelf::STRETCH,
        _ => align_self,
    };
    let margin = style.margin().map(|m| m.resolve_to_option(cb.width, calc));
    drop(style);
    let minus_margins = Size {
        width: cb.width.maybe_sub(margin.left).maybe_sub(margin.right).max(0.0),
        height: (cb.height.maybe_sub(margin.top).maybe_sub(margin.bottom) - 0.0).max(0.0),
    };
    let width = inherent.width.or_else(|| {
        (margin.left.is_some() && margin.right.is_some() && horizontal == AlignSelf::STRETCH)
            .then_some(minus_margins.width)
    });
    let height = inherent.height.or_else(|| {
        (margin.top.is_some() && margin.bottom.is_some() && vertical == AlignSelf::STRETCH)
            .then_some(minus_margins.height)
    });
    let width = width.or_else(|| {
        if height.is_none() && item.min_size.height.is_auto() {
            super::ratio::grid_intrinsic_width(item.preferred, item.minimum, box_sizing_adjustment, max_size.width)
        } else {
            None
        }
    });
    let size = Size { width, height }.maybe_clamp(min_size, max_size);
    // Transfer constrains stretch. The item's own limits already
    // constrain its answer, including its content-based minimum.
    let max_size = if item.preferred.is_some() {
        item.max_size.maybe_resolve(cb, calc).maybe_add(box_sizing_adjustment)
    } else {
        max_size
    };
    Some(Placement {
        input: LayoutInput {
            known_dimensions: size,
            known_dimensions_are_definite: Size {
                width: true,
                height: true,
            },
            parent_size: cb.map(Some),
            available_space: minus_margins.map(AvailableSpace::Definite),
            sizing_mode: SizingMode::InherentSize,
            axis: RequestedAxis::Both,
            run_mode: RunMode::PerformLayout,
            vertical_margins_are_collapsible: Line::FALSE,
        },
        size,
        min_size,
        max_size,
        horizontal,
        vertical,
        margin,
        padding,
        border,
        overflow,
        contain,
        scrollbar_width,
        position,
        inset_horizontal,
        inset_vertical,
    })
}

/// Taffy's `align_and_position_item` for item `item`, in flow, from the
/// question on (`p`, [`placement`]); returns its scrollable overflow
/// contribution, and fills its position, height and baseline.
fn place<S: NodeStyle, L: Measure>(
    view: &mut View<'_, S, L>,
    item: &mut Item,
    order: u32,
    area: Rect<f32>,
    c: &Constants,
    p: Placement,
) -> Option<Rect<f32>> {
    let Placement {
        input,
        size,
        min_size,
        max_size,
        horizontal,
        vertical,
        margin,
        padding,
        border,
        overflow,
        contain,
        scrollbar_width,
        position,
        inset_horizontal,
        inset_vertical,
    } = p;
    let dry = input.run_mode == RunMode::ComputeSize;
    let mut out = if dry {
        view.child_baseline(id(item.child), input)
    } else {
        view.child_output(id(item.child), input, None)
    };
    // Something out of flow came up after all: Taffy records its grid for it.
    if !out.oof_candidates.take().is_empty() {
        return None;
    }
    let Size { width, height } = size.unwrap_or(out.size).maybe_clamp(min_size, max_size);
    let (x, x_margin) = align_within(
        Line {
            start: area.left,
            end: area.right,
        },
        horizontal,
        width,
        margin.horizontal_components(),
    );
    let (y, y_margin) = align_within(
        Line {
            start: area.top,
            end: area.bottom,
        },
        vertical,
        height,
        margin.vertical_components(),
    );
    item.y = y;
    item.height = height;
    item.baseline = child_first_baseline(out.baselines.first, height, overflow.y);
    if dry {
        return Some(Rect::ZERO);
    }
    let location = Point {
        x: x + relative_offset(position, inset_horizontal),
        y: y + relative_offset(position, inset_vertical),
    };
    let layout = Layout {
        order,
        location,
        size: Size { width, height },
        scrollable_overflow_rect: out.scrollable_overflow_rect,
        scrollbar_size: Size {
            width: if overflow.y == Overflow::Scroll {
                scrollbar_width
            } else {
                0.0
            },
            height: if overflow.x == Overflow::Scroll {
                scrollbar_width
            } else {
                0.0
            },
        },
        padding,
        border,
        margin: Rect {
            left: x_margin.start,
            right: x_margin.end,
            top: y_margin.start,
            bottom: y_margin.end,
        },
    };
    if let Some(child) = view.node.children.get_mut(item.child) {
        child.moved |= child.layout.set(&layout);
    }
    let origin = Point {
        x: location.x - c.border.left,
        y: location.y - c.border.top,
    };
    let size = Size { width, height };
    let full = view.node.record_overflow(
        item.child,
        super::overflow::Frame {
            origin,
            size,
            overflow,
            contain,
            scroll: c.is_scroll_container.into(),
            child: view.node.child_space(item.child, false, border),
        },
        out.scrollable_overflow_rect,
        true,
    );
    Some(full)
}

#[expect(clippy::too_many_lines, reason = "Taffy's algorithm, step by step, in its order")]
fn run<S: NodeStyle, L: Measure>(
    view: &mut View<'_, S, L>,
    inputs: &super::In<'_>,
    c: &Constants,
    s: &mut Scratch,
) -> Option<LayoutOutput> {
    let calc = S::calc;
    accept(view, c, s)?;
    size_columns(s, c, calc)?;
    let recalled = recall(view, c, s);
    let mut inner = c.inner_node_size;
    let column_sum: f32 = s.columns.iter().map(|t| t.base).sum();
    inner.width = inner.width.or(Some(column_sum));
    let settled = size_rows(view, s, c, inner, recalled)?;
    // Sizing the rows leaves nothing a next run's sizing would read (it
    // sets each base and growth limit afresh, and ends with nothing planned).
    if !recalled {
        remember(view, c, s);
    }
    let row_sum: f32 = s.rows.iter().map(|t| t.base).sum();
    let given = inputs.known().or(c.preferred_size);
    let inset = c.content_box_inset;
    // Its tracks' sum plus its insets: admitted before its items are
    // placed in it (the fixed point, D462 (3)).
    let sum = |x: f32| super::domain::admit(x, super::domain::Site::Sum);
    let border_box = Size {
        width: sum(given
            .width
            .unwrap_or_else(|| column_sum + inset.horizontal_axis_sum())
            .maybe_clamp(c.min_size.width, c.max_size.width)
            .max(c.padding_border_size.width)),
        height: sum(given
            .height
            .unwrap_or_else(|| row_sum + inset.vertical_axis_sum())
            .maybe_clamp(c.min_size.height, c.max_size.height)
            .max(c.padding_border_size.height)),
    };
    let dry = inputs.run_mode() == RunMode::ComputeSize;
    if dry && (!inputs.wants_baselines() || c.contain.suppresses_baseline()) {
        let answer = LayoutOutput::from_outer_size(border_box);
        // The two keywords use the same limited contribution. If no
        // row can grow, this traversal proved both answers. Keep each
        // under its own projection, including the original keyword.
        if settled
            && inputs.axis() == RequestedAxis::Vertical
            && given.height.is_none()
            && inputs.available_height() == AvailableSpace::MaxContent
        {
            use taffy::CacheTree as _;
            let mut min = inputs.contribution();
            min.available_space.height = AvailableSpace::MinContent;
            if !view.node.has_answer(min) {
                view.reads = inputs.recorded();
                view.cache_store(NodeId::new(super::SELF), &min, answer.clone());
            }
        }
        return Some(answer);
    }
    let content_box = Size {
        width: f32::max(0.0, border_box.width - inset.horizontal_axis_sum()),
        height: f32::max(0.0, border_box.height - inset.vertical_axis_sum()),
    };
    // Neither axis sizes again: the width was known, no column is intrinsic
    // and no track or gap is a percentage of the height.

    // 8. Track alignment.
    // (The scrollbar gutter Taffy works out here moves the end, which aligning reads not.)
    let columns = align_tracks(
        content_box.width,
        c.padding.left + 0.0,
        c.border.left,
        &mut s.columns,
        c.justify_content,
    );
    let rows = align_tracks(
        content_box.height,
        c.padding.top,
        c.border.top,
        &mut s.rows,
        c.align_content,
    );

    // 9. Size, align and position the items.
    let mut overflow_rect = Rect::ZERO;
    if !dry && c.is_scroll_container {
        // Track alignment includes the grid lines bounding empty cells.
        let bounds = Rect {
            left: columns.start - c.border.left,
            right: columns.end - c.border.left + c.padding.right,
            top: rows.start - c.border.top,
            bottom: rows.end - c.border.top + c.padding.bottom,
        };
        overflow_rect = overflow_rect.union(view.node.overflow_union.record_inflow(bounds));
    }
    let cell = |item: &Item, rows: &[Track], columns: &[Track]| {
        Some(Rect {
            top: rows.get(item.row)?.offset,
            bottom: rows.get(item.row.checked_add(1)?)?.offset,
            left: columns.get(item.col)?.offset,
            right: columns.get(item.col.checked_add(1)?)?.offset,
        })
    };
    if dry {
        // Same tracks as size and placement, without publishing cells.
        // This fast path accepts only auto placement and no baseline groups.
        let mut answer = LayoutOutput::from_outer_size(border_box);
        if let Some(first) = s.items.first_mut() {
            let area = cell(first, &s.rows, &s.columns)?;
            let mut p = placement(view, first, area)?;
            p.input.run_mode = RunMode::ComputeSize;
            place(view, first, 0, area, c, p)?;
            answer.baselines = Baselines::from_first(Some(first.y + first.baseline.unwrap_or(first.height)));
        }
        return Some(answer);
    }
    // The cells' final layouts, worked out once ([`placement`]): put ahead
    // in parallel (ADR-0039), then asked in turn. Where none is put ahead,
    // each is worked out as it is asked.
    let ahead = view.parallel();
    s.places.clear();
    for item in s.items.iter().filter(|_| ahead) {
        let area = cell(item, &s.rows, &s.columns)?;
        s.places.push(Some(placement(view, item, area)?));
    }
    if ahead {
        view.batch(
            s.items
                .iter()
                .zip(&s.places)
                .filter_map(|(item, p)| p.map(|p| (item.child, p.input))),
        );
    }
    for (order, item) in s.items.iter_mut().enumerate() {
        let area = cell(item, &s.rows, &s.columns)?;
        let p = match s.places.get_mut(order).and_then(Option::take) {
            Some(p) => p,
            None => placement(view, item, area)?,
        };
        let contribution = place(view, item, u32::try_from(order).ok()?, area, c, p)?;
        overflow_rect = overflow_rect.union(contribution);
    }
    // Hidden children and their descendants receive whole, zeroed layouts.
    let mut next = s.items.iter().map(|i| i.child).peekable();
    for child in 0..view.node.children.len() {
        if next.next_if_eq(&child).is_some() {
            continue;
        }
        view.child_output(id(child), LayoutInput::HIDDEN, None);
    }
    // What out-of-flow children would read: none is inside it.
    view.node.info = taffy::DetailedLayoutInfo::None;

    let position_inset = rect_add(
        c.border,
        Rect {
            left: 0.0,
            right: c.scrollbar_gutter.x,
            top: 0.0,
            bottom: c.scrollbar_gutter.y,
        },
    );
    let baseline = if c.contain.suppresses_baseline() {
        view.node.baseline_read = super::BaselineRead::NONE;
        None
    } else {
        // The first item is in the first row, and none is aligned by its
        // baseline: its first baseline is the one child's it read (issue 1033).
        let first = s.items.first()?;
        view.node.baseline_read = super::BaselineRead::one(first.child);
        Some(first.y + first.baseline.unwrap_or(first.height))
    };
    let mut output = LayoutOutput::from_sizes_and_baselines(border_box, overflow_rect, Baselines::from_first(baseline));
    output.oof_candidates = OofCandidates::new();
    output.oof_positioning_area = Some(OofPositioningArea {
        size: size_sub(border_box, position_inset.sum_axes()),
        offset: Point {
            x: position_inset.left,
            y: position_inset.top,
        },
    });
    Some(output)
}

/// Taffy's own grid (`compute_grid_layout`), for what [`compute`] does not
/// take, with the container's own ratio resolved as `ratio.rs` has it:
/// Taffy takes the ratio's size as definite, so it is asked first for the
/// content's size without it (a content-size probe, which does not read
/// the preferred size the ratio is carried from), and then laid out at the
/// larger.
pub(super) fn fallback<S: NodeStyle, L: Measure>(view: &mut View<'_, S, L>, inputs: super::In<'_>) -> LayoutOutput {
    let mut out = fallback_layout(view, inputs);
    if inputs.run_mode() == RunMode::PerformLayout {
        // Taffy owns the general grid algorithm. Read its final placements in
        // the same padding-box coordinates as grid/alignment.rs.
        let style = view.node.style.view();
        let rtl = style.direction().is_rtl();
        let overflow = style.overflow();
        let scroll = overflow.x.is_scroll_container() || overflow.y.is_scroll_container();
        let border = style.border().resolve_or_zero(inputs.parent_width(), S::calc);
        let padding = style.padding().resolve_or_zero(inputs.parent_width(), S::calc);
        drop(style);
        if view.node.children.is_empty() {
            // Even with no items the padding box belongs to the grid.
            view.node.overflow_union.record_inflow(taffy::Rect {
                left: 0.,
                top: 0.,
                right: (out.size.width
                    - border.horizontal_axis_sum()
                    - if overflow.y == Overflow::Scroll {
                        view.node.style.view().scrollbar_width()
                    } else {
                        0.
                    })
                .max(0.),
                bottom: (out.size.height
                    - border.vertical_axis_sum()
                    - if overflow.x == Overflow::Scroll {
                        view.node.style.view().scrollbar_width()
                    } else {
                        0.
                    })
                .max(0.),
            });
        }
        if scroll && let taffy::DetailedLayoutInfo::Grid(info) = &view.node.info {
            let axis = |tracks: &taffy::DetailedGridTracksInfo<S::Ident>| {
                let empty = tracks.empty_axis_line.unwrap_or_default();
                tracks
                    .positions
                    .iter()
                    .map(|t| (t.start.min(t.end), t.end.max(t.start)))
                    .reduce(|a, b| (a.0.min(b.0), a.1.max(b.1)))
                    .unwrap_or((empty, empty))
            };
            let (left, right) = axis(&info.columns);
            let (top, bottom) = axis(&info.rows);
            let (left, right) = if rtl {
                (
                    out.size.width - right - border.right,
                    out.size.width - left - border.right + padding.left,
                )
            } else {
                (left - border.left, right - border.left + padding.right)
            };
            view.node.overflow_union.record_inflow(Rect {
                left,
                right,
                top: top - border.top,
                bottom: bottom - border.top + padding.bottom,
            });
        }
        for (i, c) in view.node.children.iter_mut().enumerate() {
            if c.style.display() == taffy::Display::None || c.out_of_flow() {
                continue;
            }
            let l = c.layout;
            let style = c.style.view();
            let origin = Point {
                x: if rtl {
                    out.size.width - (l.location.x + l.size.width) - border.right
                } else {
                    l.location.x - border.left
                },
                y: l.location.y - border.top,
            };
            let frame = super::overflow::Frame {
                origin,
                size: l.size,
                overflow: style.overflow(),
                contain: style.contain(),
                scroll: scroll.into(),
                child: super::overflow::ChildSpace::new(l.border, rtl, style.direction().is_rtl()),
            };
            c.overflow_frame = Some((view.node.run, frame));
            view.node
                .overflow_union
                .record(i, frame, l.scrollable_overflow_rect, true);
        }
        out.scrollable_overflow_rect = view.node.overflow_union.rect();
    }
    out
}

/// The adapter type controls what the pinned track sizer can ask.
pub(super) fn size_tracks(tree: &mut impl taffy::LayoutGridContainer, input: LayoutInput) -> LayoutOutput {
    taffy::compute_grid_layout(tree, NodeId::new(super::SELF), input)
}

/// Taffy 0.15.1, grid/mod.rs (step 2) and explicit_grid.rs. Detailed
/// tracks expose max(template, areas), but omit the resolved repeat
/// count. Resolve it only for a percentage baseline spanning auto-repeat.
/// The first copy pays one fewer gutter, subsequent copies pay all of them.
fn row_repetitions<S: NodeStyle>(grid: &super::ratio::StyleView<S::Ref<'_>>, input: LayoutInput) -> usize {
    use taffy::{GenericGridTemplateComponent as Part, GenericRepetition, RepetitionCount, TrackSizingFunction};
    let recorder = std::cell::Cell::default();
    let c = constants::<S>(grid, &super::In::projecting(input, &recorder));
    let bound = c.outer_node_size.height.or(c.max_size.height);
    let Some(height) = bound.or(c.min_size.height) else {
        return 1;
    };
    let inner = height
        .maybe_clamp(c.min_size.height, c.max_size.height)
        .max(c.padding_border_size.height)
        - c.content_box_inset.vertical_axis_sum();
    let track = |t: TrackSizingFunction| {
        let min = t.min.definite_value(Some(inner), S::calc);
        t.max
            .definite_value(Some(inner), S::calc)
            .map(|v| v.maybe_max(min))
            .or(min)
            .unwrap_or(0.)
    };
    let mut fixed = 0.;
    let mut count = 0_usize;
    let mut rows_per_copy = 0_usize;
    let mut repeated = 0.;
    for part in grid.grid_template_rows().into_iter().flatten() {
        match part {
            Part::Single(t) => {
                count = count.saturating_add(1);
                fixed += track(t);
            }
            Part::Repeat(r) => match r.count() {
                RepetitionCount::Count(n) => {
                    count = count.saturating_add(r.tracks().len().saturating_mul(usize::from(n)));
                    fixed += r.tracks().map(track).sum::<f32>() * f32::from(n);
                }
                _ => {
                    rows_per_copy = r.tracks().len();
                    repeated = r.tracks().map(track).sum();
                }
            },
        }
    }
    let gap = grid.gap().height.resolve_or_zero(Some(inner), S::calc);
    let first =
        fixed + repeated + usize_to_f32(count.min(MAX_TRACKS).saturating_add(rows_per_copy).saturating_sub(1)) * gap;
    if first > inner {
        return 1;
    }
    let more = (inner - first) / (repeated + usize_to_f32(rows_per_copy) * gap);
    let copies = if bound.is_some() { more.floor() } else { more.ceil() };
    usize::try_from(crate::convert::f32_to_u32(copies))
        .unwrap_or(MAX_TRACKS)
        .saturating_add(1)
}

/// The width of a grid's columns with no items in them, at an indefinite
/// width: its explicit tracks at their fixed breadths (the minimum ones at
/// `min_content`, else the larger of the two), an `auto-fill` repetition
/// once and an `auto-fit` one collapsed, and the gaps between the tracks
/// (CSS Grid §7.2.3, §11; Blink sizes a size-contained grid's explicit
/// tracks without its items). What [`super::ratio::width_without_content`]
/// adds for a grid, so a marked grid answers as its emptied twin (D261).
pub(super) fn empty_columns<G: GridContainerStyle>(
    grid: &G,
    min_content: bool,
    calc: fn(*const (), f32) -> f32,
) -> f32 {
    use taffy::{GenericGridTemplateComponent as Part, GenericRepetition, RepetitionCount, TrackSizingFunction};
    let track = |t: TrackSizingFunction| {
        let min = t.min.definite_value(None, calc).unwrap_or(0.);
        if min_content {
            min
        } else {
            t.max.definite_value(None, calc).map_or(min, |max| max.max(min))
        }
    };
    let (mut width, mut count) = (0., 0_usize);
    for part in grid.grid_template_columns().into_iter().flatten() {
        match part {
            Part::Single(t) => {
                count = count.saturating_add(1);
                width += track(t);
            }
            Part::Repeat(r) => {
                let copies = match r.count() {
                    RepetitionCount::Count(n) => usize::from(n),
                    RepetitionCount::AutoFill => 1,
                    RepetitionCount::AutoFit => 0,
                };
                count = count.saturating_add(r.tracks().len().saturating_mul(copies));
                width += r.tracks().map(track).sum::<f32>() * usize_to_f32(copies);
            }
        }
    }
    let gap = grid.gap().width.resolve_or_zero(None, calc);
    width + usize_to_f32(count.min(MAX_TRACKS).saturating_sub(1)) * gap
}

/// Dry cell proposals in Taffy's in-flow order, paired with the placement
/// map by index. OOF layout and hidden items are outside that map.
#[derive(Default)]
pub(super) struct Dry {
    height: f32,
    cells: Vec<(NodeId, LayoutInput, f32)>,
    items: Vec<taffy::DetailedGridItemsInfo>,
    leading_rows: usize,
    explicit_rows: usize,
}

impl Dry {
    pub(super) fn cell(&mut self, id: NodeId, input: LayoutInput) {
        self.cells.push((id, input, 0.0));
    }

    pub(super) fn placed(&mut self, id: NodeId, height: f32) {
        if let Some((last, _, h)) = self.cells.last_mut()
            && *last == id
        {
            *h = height;
        }
    }

    pub(super) fn tracks<I: taffy::CheapCloneStr>(&mut self, info: taffy::DetailedGridInfo<I>) {
        if let (Some(start), Some(end)) = (info.rows.positions.first(), info.rows.positions.last()) {
            self.height = end.end - start.start;
        }
        self.leading_rows = usize::from(info.rows.negative_implicit_tracks);
        self.explicit_rows = usize::from(info.rows.explicit_tracks);
        self.items = info.items;
    }

    /// GridItem::has_cyclic_block_size_dependency in Taffy 0.15.1.
    /// A percentage block size cannot contribute to a group that sizes
    /// its own row. DetailedGridInfo gives the resolved spans but omits
    /// the track kinds. All candidates start on the same line, so one
    /// scan of the declarations serves every span, only for percentages.
    fn first_dependent_row<S: NodeStyle>(
        &self,
        grid: &super::ratio::StyleView<S::Ref<'_>>,
        row: u16,
        input: LayoutInput,
    ) -> Option<u16> {
        use taffy::{GenericGridTemplateComponent as Part, GenericRepetition, RepetitionCount, TrackSizingFunction};
        fn fixed_count(repeat: &impl GenericRepetition) -> Option<usize> {
            match repeat.count() {
                RepetitionCount::Count(n) => Some(usize::from(n).saturating_mul(repeat.tracks().len())),
                _ => None,
            }
        }
        let mut line = 0_u16;
        let mut dependent = |track: TrackSizingFunction| {
            line = line.saturating_add(1);
            (line >= row && (track.min.is_intrinsic() || track.max.is_intrinsic() || track.max.is_fr())).then_some(line)
        };
        // Implicit rows cycle backwards before the template and forwards
        // after it. The default implicit track is auto.
        let implicit = grid.grid_auto_rows();
        let offset = implicit
            .len()
            .saturating_sub(self.leading_rows.checked_rem(implicit.len()).unwrap_or(0));
        let auto = implicit.cycle().chain(std::iter::repeat(taffy::prelude::auto()));
        if let Some(found) = auto
            .clone()
            .skip(offset)
            .take(self.leading_rows)
            .find_map(&mut dependent)
        {
            return Some(found);
        }
        let template = grid.grid_template_rows().into_iter().flatten();
        let mut left = self.explicit_rows;
        for part in template {
            if left == 0 {
                break;
            }
            let found = match part {
                Part::Single(track) => {
                    left = left.saturating_sub(1);
                    dependent(track)
                }
                Part::Repeat(r) => {
                    let n = fixed_count(&r)
                        .unwrap_or_else(|| row_repetitions::<S>(grid, input).saturating_mul(r.tracks().len()))
                        .min(left);
                    left = left.saturating_sub(n);
                    r.tracks().cycle().take(n).find_map(&mut dependent)
                }
            };
            if found.is_some() {
                return found;
            }
        }
        let last = self.items.iter().map(|p| p.row_end).max()?;
        // Area-only tracks start the same auto-row cycle as positive implicit tracks.
        let trailing = usize::from(last)
            .saturating_sub(1)
            .saturating_sub(self.leading_rows)
            .saturating_sub(self.explicit_rows.saturating_sub(left));
        auto.take(trailing).find_map(dependent)
    }

    fn line<S: NodeStyle, L: Measure>(&self, view: &mut View<'_, S, L>, proposal: LayoutInput) -> Option<f32> {
        let row = self.items.iter().map(|p| p.row_start).min()?;
        let align = GridContainerStyle::align_items(&view.node.style.view());
        let mut dependent = None;
        let mut cells = self.items.iter().zip(&self.cells).filter(|(p, _)| p.row_start == row);
        // Prefer the first participant in the baseline-sharing group.
        // With none, use the first in-flow child of this occupied row.
        let fallback = cells.clone().next()?;
        let (_, &(id, input, height)) = cells
            .find(|(item, (id, _, _))| {
                let style = view.get(*id).style.view();
                let margin = style.margin();
                is_baseline(GridItemStyle::align_self(&style).unwrap_or(align))
                    && !margin.top.is_auto()
                    && !margin.bottom.is_auto()
                    && (!style.size().height.into_raw().uses_percentage()
                        || dependent
                            .get_or_insert_with(|| {
                                self.first_dependent_row::<S>(&view.node.style.view(), row, proposal)
                            })
                            .is_none_or(|first| item.row_end <= first))
            })
            .unwrap_or(fallback);
        let overflow = view.get(id).style.view().overflow().y;
        let answer = view.child_baseline(id, input);
        Some(child_first_baseline(answer.baselines.first, height, overflow).unwrap_or(height))
    }
}

/// Taffy exposes the selected first-row baseline only after alignment.
/// Run that arithmetic in a dry view: child proposals are measures, and
/// neither cell placements nor detailed tracks reach the retained tree.
fn grid_answer<S: NodeStyle, L: Measure>(
    view: &mut View<'_, S, L>,
    mut inputs: LayoutInput,
) -> (LayoutOutput, Option<f32>) {
    if inputs.run_mode != RunMode::ComputeSize
        || inputs.axis != RequestedAxis::Both
        || (!view.wants_baselines && of(&view.node.style.view()).is_none())
    {
        return (size_tracks(view, inputs), None);
    }
    let mut dry = Dry::default();
    inputs.run_mode = RunMode::PerformLayout;
    let mut pass = View {
        node: view.node,
        cx: view.cx,
        stats: view.stats,
        grid_measure: Some(&mut dry),
        ..*view
    };
    let mut output = size_tracks(&mut pass, inputs);
    if view.wants_baselines
        && let Some(y) = output.baselines.first
        && let Some(line) = dry.line(view, inputs)
    {
        output.baselines = Baselines::from_first(Some(y + line));
    }
    (super::cache::SizeAnswer::of(&output).output(), Some(dry.height))
}

fn fallback_layout<S: NodeStyle, L: Measure>(view: &mut View<'_, S, L>, inputs: super::In<'_>) -> LayoutOutput {
    if of(&view.node.style.view()).is_none() {
        return grid_answer(view, inputs.taffy()).0;
    }
    let (styled, ratio) = geometry(view, &inputs, super::intrinsic::own_width);
    let Some(ratio) = ratio else {
        return grid_answer(view, inputs.taffy()).0;
    };
    let basis = initial_block_size(&inputs, Some(ratio));
    with_ratio(view, inputs.sized(styled), ratio, &mut |view, mut inputs, last| {
        if !last && ratio.axis == taffy::AbsoluteAxis::Vertical {
            inputs = inputs.measuring(RequestedAxis::Both).sized(Size {
                height: basis,
                ..inputs.known()
            });
        } else if !last {
            return (super::intrinsic::own(view, inputs.contribution()), None);
        }
        let (out, rows) = grid_answer(view, inputs.taffy());
        (out, rows.map(|h| h + ratio.floor))
    })
}
