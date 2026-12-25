//! Taffy's algorithms as the seeded layout tests' oracle, on a tree of
//! their own, with the places where Chrome lays out otherwise put
//! right where a node is dispatched (ADR-0027, "Bugs L2 fixes"; the
//! fixtures `chrome_one_pass/fill_in_hug_row` and `percent_indefinite`).
//! gui's engine fixes them inside its algorithms (`engine/row.rs`,
//! `engine/flex.rs`); this works them out from Taffy's own answers alone:
//!
//! - A single-line row whose width is not known is as wide as it fits
//!   (CSS Sizing 3 §5.1, fit-content): when the width Taffy gives it is wider
//!   than a definite space, the space, but not less than its min-content.
//! - Such a row is then laid out at that width as a known one, as it is
//!   when one of its items reads its width (a percentage): the item's
//!   height is measured at the width it gets.
//! - A single-line column asked its size whose items read its width is
//!   sized at its width the same way, within its own min and max width
//!   (`chrome_layout/flex_column_percent`).
//! - A column item's `width: max-content` wraps its content within its
//!   `max-width` (`chrome_layout/flex_column_keyword_limit`).
//!
//! - Overflowing stretched wrap-reverse lines go to flex-start. The four Chrome
//!   row/column and LTR/RTL cases are in `chrome_layout/engine/scroll_inflow`.
//!
//! - At an intrinsic limit, use the two extreme Taffy answers for
//!   shrink-to-fit. The Chrome 145 controls live in
//!   `typed_layout/intrinsic_chrome.html`. See `nowrap`, `wrap`, `column`,
//!   `columnWrap`, `gridAuto`, `percent`, `textLimit`, `keywordCross`,
//!   `autoCross`, `basisFloor`, `clear` and `bfc`. In a wrapping column
//!   Taffy forms lines at the widest item's contribution. In balanced
//!   rows the existing Taffy line-count rule still applies.
//!
//! `the_oracle_is_taffy_where_no_exception_applies` compares unaffected
//! trees with an unmodified TaffyTree, bit for bit.

#![allow(dead_code, reason = "each test uses what it needs")]

use taffy::prelude::*;
use taffy::{
    BlockContext, Cache, CacheTree, CompactLength, DetailedGridInfo, DetailedLayoutInfo, FlexWrap, Layout,
    LayoutBlockContainer, LayoutContainingBlock, LayoutFlexboxContainer, LayoutGridContainer, LayoutInput,
    LayoutOutput, LayoutPartialTree, MaybeResolve, RequestedAxis, RunMode, SizingMode, TraversePartialTree,
    TraverseTree, compute_block_layout, compute_cached_layout, compute_flexbox_layout, compute_grid_layout,
    compute_hidden_layout, compute_oof_layout, compute_root_layout,
};

type Style = taffy::Style<String>;

#[path = "scrollable_overflow.rs"]
pub mod scrollable_overflow;

// A text box wraps at the width left after its own inline limits.
// Taffy's max-content proposal shapes first and applies max-width later.
pub fn leaf<C>(
    measure: MeasureFn<C>,
    mut input: LayoutInput,
    id: NodeId,
    mut ctx: Option<&mut C>,
    style: &Style,
) -> LayoutOutput {
    if input.known_dimensions.width.is_none()
        && !matches!(input.available_space.width, AvailableSpace::Definite(_))
        && input.axis != RequestedAxis::Horizontal
        && !(input.run_mode == RunMode::PerformLayout
            && input.available_space.width == AvailableSpace::MaxContent
            && input.sizing_mode == SizingMode::InherentSize
            && !style.size.width.is_sizing_keyword())
    {
        let mut probe = input;
        probe.run_mode = RunMode::ComputeSize;
        probe.axis = RequestedAxis::Horizontal;
        let width = measure(probe, id, ctx.as_deref_mut(), style).size.width;
        input.known_dimensions.width = Some(width);
        input.available_space.width = AvailableSpace::Definite(width);
    }
    measure(input, id, ctx, style)
}

/// The block and grid cold controls use the same Taffy tree as
/// placement. Shrink-to-fit is decided at the two extremes.
pub fn nonflex<T: LayoutGridContainer>(
    tree: &mut T,
    id: NodeId,
    input: LayoutInput,
    style: fn(&T, NodeId) -> &Style,
) -> Result<LayoutInput, LayoutOutput> {
    use taffy::{Clear, Float, MaybeMath, ResolveOrZero};
    let s = style(tree, id);
    let probe = input.axis == RequestedAxis::Horizontal && input.run_mode == RunMode::ComputeSize;
    if s.display == Display::Flex
        || s.display == Display::None
        || input.known_dimensions.width.is_some()
        || tree.child_count(id) == 0
        || !probe && matches!(input.available_space.width, AvailableSpace::Definite(_))
    {
        return Ok(input);
    }
    let grid = s.display == Display::Grid;
    let parent = input.parent_size.width;
    let floor = (s.padding.resolve_or_zero(parent, |_, _| 0.) + s.border.resolve_or_zero(parent, |_, _| 0.))
        .horizontal_axis_sum();
    let extra = if s.box_sizing == taffy::BoxSizing::ContentBox {
        floor
    } else {
        0.
    };
    let gutter = if s.overflow.y == taffy::Overflow::Scroll {
        s.scrollbar_width
    } else {
        0.
    };
    let outer = |w: f32| w + extra;
    let inherent = input.sizing_mode == SizingMode::InherentSize;
    let min = s
        .min_size
        .width
        .maybe_resolve(parent, |_, _| 0.)
        .filter(|_| inherent)
        .map(outer);
    let max = s
        .max_size
        .width
        .maybe_resolve(parent, |_, _| 0.)
        .filter(|_| inherent)
        .map(outer);
    let fixed = s
        .size
        .width
        .maybe_resolve(parent, |_, _| 0.)
        .filter(|_| inherent)
        .map(outer);
    let mut limit = |space| {
        if let Some(w) = fixed {
            return w.maybe_clamp(min, max).max(floor);
        }
        let mut p = LayoutInput {
            run_mode: RunMode::ComputeSize,
            axis: RequestedAxis::Horizontal,
            sizing_mode: SizingMode::ContentSize,
            known_dimensions: Size::NONE,
            parent_size: Size::NONE,
            available_space: Size {
                width: space,
                height: AvailableSpace::MaxContent,
            },
            known_dimensions_are_definite: Size {
                width: true,
                height: true,
            },
            ..LayoutInput::HIDDEN
        };
        if grid {
            return compute_grid_layout(tree, id, p)
                .size
                .width
                .maybe_clamp(min, max)
                .max(floor);
        }
        let mut widest = 0.0_f32;
        let mut left = 0.0_f32;
        let mut right = 0.0_f32;
        for k in tree.child_ids(id).collect::<Vec<_>>() {
            let c = style(tree, k);
            if c.display == Display::None || c.position.is_out_of_flow() {
                continue;
            }
            let margin = c.margin.resolve_or_zero(Some(0.), |_, _| 0.);
            let float = c.float;
            if matches!(c.clear, Clear::Both | Clear::Left) {
                left = 0.;
            }
            if matches!(c.clear, Clear::Both | Clear::Right) {
                right = 0.;
            }
            let independent = c.display != Display::Block
                || c.overflow.x.is_scroll_container()
                || c.overflow.y.is_scroll_container()
                || c.contain.establishes_independent_formatting_context()
                || c.align_content.keyword != taffy::AlignContentKeyword::Normal;
            p.sizing_mode = SizingMode::InherentSize;
            p.available_space.width = match c.size.width.tag() {
                CompactLength::MIN_CONTENT_TAG => AvailableSpace::MinContent,
                CompactLength::MAX_CONTENT_TAG => AvailableSpace::MaxContent,
                CompactLength::FIT_CONTENT_PX_TAG => AvailableSpace::Definite(c.size.width.value()),
                _ => space,
            };
            let w = tree.compute_child_layout(k, p).size.width;
            let outer = w + margin.horizontal_axis_sum();
            if space == AvailableSpace::MinContent {
                widest = widest.max(outer);
                continue;
            }
            match float {
                Float::Left => left += outer.max(0.),
                Float::Right => right += outer.max(0.),
                Float::None => {
                    let m = |x: f32, f: f32| x + if independent { (f - x.max(0.)).max(0.) } else { 0. };
                    widest = widest.max(w + (m(margin.left, left) + m(margin.right, right)));
                    left = 0.;
                    right = 0.;
                }
            }
            widest = widest.max(left + right);
        }
        (widest + floor + gutter).maybe_clamp(min, max).max(floor)
    };
    let lo = limit(AvailableSpace::MinContent);
    let width = match input.available_space.width {
        AvailableSpace::MinContent => lo,
        AvailableSpace::MaxContent => limit(AvailableSpace::MaxContent).max(lo),
        AvailableSpace::Definite(w) => w.min(limit(AvailableSpace::MaxContent)).max(lo),
    };
    if probe {
        return Err(LayoutOutput::from_outer_size(Size { width, height: 0. }));
    }
    let mut exact = input;
    exact.known_dimensions.width = Some(width);
    exact.known_dimensions_are_definite.width = true;
    exact.available_space.width = AvailableSpace::Definite(width);
    Ok(exact)
}

/// Independent exhaustive line partitions for the small balance fixtures.
fn balanced(widths: &[f32], gap: f32, lines: usize) -> (f64, f32) {
    let span = |xs: &[f32]| xs.iter().sum::<f32>() + xs.len().saturating_sub(1) as f32 * gap;
    if lines <= 1 || widths.len() <= 1 {
        let size = span(widths);
        return (f64::from(size).powi(2), size);
    }
    let mut best = (f64::INFINITY, 0.);
    for at in 1..=widths.len() - lines.min(widths.len()) + 1 {
        let w = span(&widths[..at]);
        let (score, widest) = balanced(&widths[at..], gap, lines - 1);
        let cost = score + f64::from(w).powi(2);
        if cost <= best.0 {
            best = (cost, widest.max(w));
        }
    }
    best
}

/// CSS intrinsic inline sizes where Chrome differs from Taffy 0.15.1.
/// Ask Taffy to size each item independently at the requested extreme.
/// This oracle has no access to the retained tree, its pairs, or its keys.
fn flex_limit<T: LayoutFlexboxContainer>(
    tree: &mut T,
    id: NodeId,
    input: LayoutInput,
    style: fn(&T, NodeId) -> &Style,
    style_mut: fn(&mut T, NodeId) -> &mut Style,
) -> f32 {
    use taffy::{MaybeMath, ResolveOrZero};
    let parent = input.parent_size.width;
    let definite = |d: Dimension| d.maybe_resolve(parent, |_, _| 0.);
    let s = style(tree, id);
    let row = matches!(s.flex_direction, FlexDirection::Row | FlexDirection::RowReverse);
    let wrap = s.flex_wrap != FlexWrap::NoWrap;
    let lines = if matches!(s.flex_wrap, FlexWrap::Balance | FlexWrap::BalanceReverse) {
        usize::from(s.flex_line_count)
    } else {
        1
    };
    let gap = s.gap.width.resolve_or_zero(Some(0.), |_, _| 0.);
    let pad = |s: &Style, against: Option<f32>| {
        (s.padding.resolve_or_zero(against, |_, _| 0.) + s.border.resolve_or_zero(against, |_, _| 0.))
            .horizontal_axis_sum()
    };
    let floor = pad(s, parent);
    let inset = floor
        + if s.overflow.y == taffy::Overflow::Scroll {
            s.scrollbar_width
        } else {
            0.
        };
    let adjust = if s.box_sizing == taffy::BoxSizing::ContentBox {
        floor
    } else {
        0.
    };
    let outer = |w: f32| (w + adjust).max(floor);
    let inherent = input.sizing_mode == SizingMode::InherentSize;
    let min = inherent
        .then(|| s.min_size.width.maybe_resolve(parent, |_, _| 0.))
        .flatten()
        .map(outer);
    let max = inherent
        .then(|| s.max_size.width.maybe_resolve(parent, |_, _| 0.))
        .flatten()
        .map(outer);
    if let Some(w) = definite(s.size.width).filter(|_| inherent) {
        return outer(w).maybe_clamp(min, max);
    }
    let hpad = (s.padding.resolve_or_zero(parent, |_, _| 0.) + s.border.resolve_or_zero(parent, |_, _| 0.))
        .vertical_axis_sum();
    let hextra = if s.box_sizing == taffy::BoxSizing::ContentBox {
        hpad
    } else {
        0.
    };
    let height = input
        .known_dimensions
        .height
        .or_else(|| {
            s.size
                .height
                .maybe_resolve(input.parent_size.height, |_, _| 0.)
                .filter(|_| inherent)
                .map(|h| h + hextra)
        })
        .maybe_clamp(
            s.min_size
                .height
                .maybe_resolve(input.parent_size.height, |_, _| 0.)
                .filter(|_| inherent)
                .map(|h| h + hextra),
            s.max_size
                .height
                .maybe_resolve(input.parent_size.height, |_, _| 0.)
                .filter(|_| inherent)
                .map(|h| h + hextra),
        );
    let mut extreme = |space| {
        let mut widths = Vec::new();
        let kids: Vec<_> = tree.child_ids(id).collect();
        for child in kids {
            let item = style(tree, child);
            if item.display == Display::None || item.position.is_out_of_flow() {
                continue;
            }
            let margin = item.margin.resolve_or_zero(Some(0.), |_, _| 0.).horizontal_axis_sum();
            let preferred = item.size.width;
            let limit = match preferred.tag() {
                CompactLength::MIN_CONTENT_TAG => AvailableSpace::MinContent,
                CompactLength::MAX_CONTENT_TAG => AvailableSpace::MaxContent,
                CompactLength::FIT_CONTENT_PX_TAG => AvailableSpace::Definite(preferred.value()),
                _ => space,
            };
            let query = LayoutInput {
                run_mode: RunMode::ComputeSize,
                axis: RequestedAxis::Horizontal,
                sizing_mode: SizingMode::InherentSize,
                known_dimensions: Size::NONE,
                known_dimensions_are_definite: Size {
                    width: true,
                    height: true,
                },
                parent_size: Size::NONE,
                available_space: Size {
                    width: limit,
                    height: AvailableSpace::MaxContent,
                },
                ..LayoutInput::HIDDEN
            };
            let mut width = tree.compute_child_layout(child, query).size.width;
            let item = style(tree, child);
            // Chrome 145, review_flex. An inflexible base is a border
            // box constrained by the hypothetical main-size limits.
            if row && !(wrap && space == AvailableSpace::MinContent) {
                let padding = pad(item, None);
                let extra = if item.box_sizing == taffy::BoxSizing::ContentBox {
                    padding
                } else {
                    0.
                };
                let length = |d: Dimension| d.maybe_resolve(None, |_, _| 0.).map(|v| (v + extra).max(padding));
                if let Some(base) =
                    length(item.flex_basis).or_else(|| length(preferred).filter(|_| item.flex_basis.is_auto()))
                {
                    let lo = item.min_size.width.maybe_resolve(None, |_, _| 0.).map(|v| v + extra);
                    let hi = item.max_size.width.maybe_resolve(None, |_, _| 0.).map(|v| v + extra);
                    let auto = lo.is_none() && !item.overflow.x.is_scroll_container();
                    let grow = item.flex_grow;
                    let shrink = item.flex_shrink;
                    let floor = if auto {
                        let mut smallest = query;
                        smallest.available_space.width = AvailableSpace::MinContent;
                        smallest.sizing_mode = SizingMode::ContentSize;
                        let cap = length(preferred);
                        tree.compute_child_layout(child, smallest)
                            .size
                            .width
                            .maybe_min(cap)
                            .maybe_min(hi)
                    } else {
                        lo.unwrap_or(0.)
                    };
                    let hypothetical = base.maybe_min(hi).max(floor).max(padding);
                    if grow == 0. && width > base || shrink == 0. && width < base {
                        width = hypothetical;
                    }
                }
            }
            widths.push(width + margin);
        }
        let widest = widths.iter().copied().fold(0., f32::max);
        if !row && wrap && space == AvailableSpace::MaxContent {
            // The wrapping column is the single exception needing lines.
            let mut p = input;
            p.parent_size = Size::NONE;
            p.known_dimensions.height = height;
            p.available_space.height = height.map_or(AvailableSpace::MaxContent, AvailableSpace::Definite);
            p.known_dimensions_are_definite = Size {
                width: true,
                height: true,
            };
            p.sizing_mode = SizingMode::ContentSize;
            p.available_space.width = AvailableSpace::Definite(widest + inset);
            p.run_mode = RunMode::ComputeSize;
            p.axis = RequestedAxis::Horizontal;
            // Cross-axis limits constrain the outer result, not the
            // sum of line widths that forms its content contribution.
            let bounds = (style(tree, id).min_size.width, style(tree, id).max_size.width);
            style_mut(tree, id).min_size.width = auto();
            style_mut(tree, id).max_size.width = auto();
            let measured = compute_flexbox_layout(tree, id, p).size.width;
            (style_mut(tree, id).min_size.width, style_mut(tree, id).max_size.width) = bounds;
            return measured.maybe_clamp(min, max).max(floor);
        }
        let content = if row && (!wrap || space == AvailableSpace::MaxContent) {
            if lines > 1 {
                balanced(&widths, gap, lines).1
            } else {
                widths.iter().sum::<f32>() + widths.len().saturating_sub(1) as f32 * gap
            }
        } else {
            widest
        };
        (content.max(0.) + inset).maybe_clamp(min, max).max(floor)
    };
    let lo = extreme(AvailableSpace::MinContent);
    match input.available_space.width {
        AvailableSpace::MinContent => lo,
        AvailableSpace::MaxContent => extreme(AvailableSpace::MaxContent).max(lo),
        AvailableSpace::Definite(w) => w.min(extreme(AvailableSpace::MaxContent)).max(lo),
    }
}

/// Lay flex node `id` out as Taffy does, with a single-line row whose width
/// is not known sized and laid out as Chrome does (the module's comment).
pub fn flexbox<T: LayoutFlexboxContainer + CacheTree>(
    tree: &mut T,
    id: NodeId,
    inputs: LayoutInput,
    style: fn(&T, NodeId) -> &Style,
    style_mut: fn(&mut T, NodeId) -> &mut Style,
    layout: fn(&T, NodeId) -> &Layout,
) -> LayoutOutput {
    flexbox_counted(tree, id, inputs, style, style_mut, layout).0
}

/// [`flexbox`], with an indicator for the control-tree comparison.
fn flexbox_counted<T: LayoutFlexboxContainer + CacheTree>(
    tree: &mut T,
    id: NodeId,
    inputs: LayoutInput,
    style: fn(&T, NodeId) -> &Style,
    style_mut: fn(&mut T, NodeId) -> &mut Style,
    layout: fn(&T, NodeId) -> &Layout,
) -> (LayoutOutput, bool) {
    // Chrome never resolves a percentage against a negative content box:
    // a box whose padding, border and scrollbar gutter take more than its
    // width has 0 inside, and its items' percentages of that width resolve
    // against 0 (chrome_layout/percent_of_negative_content_box: the items'
    // 5% margins are 0 in a row whose content box Taffy makes -6 px).
    // Taffy resolves them against the negative width, so each item's plain
    // percentages of the width are written as 0 px for the dispatch.
    if !negative_content_width(style(tree, id), inputs) {
        return flexbox_dispatched(tree, id, inputs, style, style_mut, layout);
    }
    let kids: Vec<NodeId> = tree.child_ids(id).collect();
    let kept: Vec<Style> = kids.iter().map(|&k| style(tree, k).clone()).collect();
    for &k in &kids {
        zero_width_percentages(style_mut(tree, k));
        tree.cache_clear(k);
    }
    let (output, _) = flexbox_dispatched(tree, id, inputs, style, style_mut, layout);
    for (&k, s) in kids.iter().zip(kept) {
        *style_mut(tree, k) = s;
        tree.cache_clear(k);
    }
    (output, true)
}

/// Whether `s`'s content box is narrower than 0 under `inputs`: its width
/// known, else its own size style as Taffy's flexbox sizes it
/// (`clamped_style_size`, floored at its padding and border).
fn negative_content_width(s: &Style, inputs: LayoutInput) -> bool {
    use taffy::ResolveOrZero;
    let parent = inputs.parent_size.width;
    let pb = (s.padding.resolve_or_zero(parent, |_, _| 0.) + s.border.resolve_or_zero(parent, |_, _| 0.))
        .horizontal_axis_sum();
    let styled = (inputs.sizing_mode == SizingMode::InherentSize)
        .then(|| s.size.width.maybe_resolve(parent, |_, _| 0.))
        .flatten()
        .map(|w| {
            if s.box_sizing == BoxSizing::ContentBox {
                w + pb
            } else {
                w
            }
            .max(pb)
        });
    let gutter = if s.overflow.y == taffy::Overflow::Scroll {
        s.scrollbar_width
    } else {
        0.
    };
    inputs
        .known_dimensions
        .width
        .or(styled)
        .is_some_and(|w| w - pb - gutter < 0.)
}

/// `s`'s plain percentages of its parent's width resolved against 0:
/// margins, padding and border (all four sides, as Taffy resolves them),
/// the horizontal insets and the width and its limits.
fn zero_width_percentages(s: &mut Style) {
    fn pct(raw: CompactLength) -> bool {
        raw.tag() == CompactLength::PERCENT_TAG
    }
    fn lp(x: &mut LengthPercentage) {
        if pct(x.into_raw()) {
            *x = LengthPercentage::length(0.);
        }
    }
    fn lpa(x: &mut LengthPercentageAuto) {
        if pct(x.into_raw()) {
            *x = LengthPercentageAuto::length(0.);
        }
    }
    for x in [
        &mut s.margin.left,
        &mut s.margin.right,
        &mut s.margin.top,
        &mut s.margin.bottom,
    ] {
        lpa(x);
    }
    for x in [
        &mut s.padding.left,
        &mut s.padding.right,
        &mut s.padding.top,
        &mut s.padding.bottom,
    ] {
        lp(x);
    }
    for x in [
        &mut s.border.left,
        &mut s.border.right,
        &mut s.border.top,
        &mut s.border.bottom,
    ] {
        lp(x);
    }
    lpa(&mut s.inset.left);
    lpa(&mut s.inset.right);
    lpa(&mut s.min_size.width);
    lpa(&mut s.max_size.width);
    if pct(s.size.width.into_raw()) {
        s.size.width = Dimension::length(0.);
    }
}

/// Whether an in-flow item of `id` reads its container's width: a
/// percentage in its width, its limits, its horizontal insets, its
/// margins, padding or border, or its flex basis (the engine's
/// `row::items_read_width`).
fn items_read_width<T: LayoutFlexboxContainer>(tree: &T, id: NodeId, style: fn(&T, NodeId) -> &Style) -> bool {
    tree.child_ids(id).any(|n| {
        let c = style(tree, n);
        let pct = |x: CompactLength| x.uses_percentage();
        !c.position.is_out_of_flow()
            && c.display != Display::None
            && (pct(c.size.width.into_raw())
                || pct(c.min_size.width.into_raw())
                || pct(c.max_size.width.into_raw())
                || pct(c.inset.left.into_raw())
                || pct(c.inset.right.into_raw())
                || [c.margin.left, c.margin.right, c.margin.top, c.margin.bottom]
                    .iter()
                    .any(|m| pct(m.into_raw()))
                || [c.padding.left, c.padding.right, c.padding.top, c.padding.bottom]
                    .iter()
                    .chain([c.border.left, c.border.right, c.border.top, c.border.bottom].iter())
                    .any(|m| pct(m.into_raw()))
                || pct(c.flex_basis.into_raw()))
    })
}

/// `width` held to `s`'s own minimum and maximum width, `box-sizing`
/// adjusted, in any sizing mode.
fn own_width_limits(s: &Style, inputs: LayoutInput, width: f32) -> f32 {
    use taffy::{MaybeMath, ResolveOrZero};
    let parent = inputs.parent_size.width;
    let adjust = if s.box_sizing == BoxSizing::ContentBox {
        (s.padding.resolve_or_zero(parent, |_, _| 0.) + s.border.resolve_or_zero(parent, |_, _| 0.))
            .horizontal_axis_sum()
    } else {
        0.
    };
    let min = s.min_size.width.maybe_resolve(parent, |_, _| 0.).maybe_add(adjust);
    let max = s.max_size.width.maybe_resolve(parent, |_, _| 0.).maybe_add(adjust);
    width.maybe_clamp(min, max)
}

/// [`flexbox_counted`] under Taffy's own percentage bases.
fn flexbox_dispatched<T: LayoutFlexboxContainer>(
    tree: &mut T,
    id: NodeId,
    inputs: LayoutInput,
    style: fn(&T, NodeId) -> &Style,
    style_mut: fn(&mut T, NodeId) -> &mut Style,
    layout: fn(&T, NodeId) -> &Layout,
) -> (LayoutOutput, bool) {
    // A column item's `width: max-content` is bounded by its `max-width`
    // before its height is measured: Chrome wraps its content there
    // (chrome_layout/flex_column_keyword_limit, the same boxes as
    // max-content). Taffy measures at max-content and clamps the width
    // after. Where the max-content width exceeds `max-width: M`, the used
    // width is M: the item is laid out at `width: M`.
    let column = matches!(
        style(tree, id).flex_direction,
        FlexDirection::Column | FlexDirection::ColumnReverse
    );
    let mut bounded = Vec::new();
    if column {
        let kids: Vec<NodeId> = tree.child_ids(id).collect();
        for n in kids {
            let bound = {
                let c = style(tree, n);
                let px = |l: CompactLength| (l.tag() == CompactLength::LENGTH_TAG).then(|| l.value());
                let edges = [c.padding.left, c.padding.right, c.border.left, c.border.right].map(|e| px(e.into_raw()));
                match (px(c.max_size.width.into_raw()), edges) {
                    (Some(max), [Some(pl), Some(pr), Some(bl), Some(br)])
                        if !c.position.is_out_of_flow()
                            && c.display != Display::None
                            && c.size.width.into_raw().tag() == CompactLength::MAX_CONTENT_TAG =>
                    {
                        let limit = if c.box_sizing == taffy::BoxSizing::ContentBox {
                            max + pl + pr + bl + br
                        } else {
                            max
                        };
                        Some((max, limit, c.size.width))
                    }
                    _ => None,
                }
            };
            let Some((max, limit, width)) = bound else {
                continue;
            };
            let natural = tree
                .compute_child_layout(
                    n,
                    LayoutInput {
                        run_mode: RunMode::ComputeSize,
                        axis: RequestedAxis::Horizontal,
                        sizing_mode: SizingMode::ContentSize,
                        known_dimensions: Size::NONE,
                        parent_size: Size::NONE,
                        available_space: Size::MAX_CONTENT,
                        known_dimensions_are_definite: Size {
                            width: true,
                            height: true,
                        },
                        ..LayoutInput::HIDDEN
                    },
                )
                .size
                .width;
            if natural <= limit {
                continue;
            }
            style_mut(tree, n).size.width = Dimension::length(max);
            bounded.push((n, width));
        }
    }
    let (out, adjusted) = flexbox_limited(tree, id, inputs, style, style_mut, layout);
    let rewritten = !bounded.is_empty();
    for (n, width) in bounded {
        style_mut(tree, n).size.width = width;
    }
    (out, adjusted || rewritten)
}

/// [`flexbox_dispatched`] once an item's width keyword is held to its
/// maximum.
fn flexbox_limited<T: LayoutFlexboxContainer>(
    tree: &mut T,
    id: NodeId,
    inputs: LayoutInput,
    style: fn(&T, NodeId) -> &Style,
    style_mut: fn(&mut T, NodeId) -> &mut Style,
    layout: fn(&T, NodeId) -> &Layout,
) -> (LayoutOutput, bool) {
    // Chrome resolves the intrinsic width before placing children.
    let mut inputs = inputs;
    let mut adjusted = false;
    let s = style(tree, id);
    let row = matches!(s.flex_direction, FlexDirection::Row | FlexDirection::RowReverse);
    let probe = inputs.run_mode == RunMode::ComputeSize && inputs.axis == RequestedAxis::Horizontal;
    let fit = row
        && s.flex_wrap == FlexWrap::NoWrap
        && !(inputs.sizing_mode == SizingMode::InherentSize
            && s.size
                .width
                .maybe_resolve(inputs.parent_size.width, |_, _| 0.)
                .is_some());
    // So is a single-line column asked its size whose items read its width
    // (a percentage): Chrome lays it out at its inline size, so a
    // `max-width: 100%` item resolves against the column's width
    // (chrome_layout/flex_column_percent), held to the column's own
    // minimum and maximum width, which a content-size question leaves to
    // its parent.
    let column = !row
        && s.flex_wrap == FlexWrap::NoWrap
        && inputs.run_mode == RunMode::ComputeSize
        && s.aspect_ratio.is_none()
        && !(inputs.sizing_mode == SizingMode::InherentSize
            && s.size
                .width
                .maybe_resolve(inputs.parent_size.width, |_, _| 0.)
                .is_some())
        && items_read_width(tree, id, style);
    if inputs.known_dimensions.width.is_none()
        && tree.child_count(id) > 0
        && (probe || fit || column || !matches!(inputs.available_space.width, AvailableSpace::Definite(_)))
    {
        let width = flex_limit(tree, id, inputs, style, style_mut);
        let width = if column && !probe {
            own_width_limits(style(tree, id), inputs, width)
        } else {
            width
        };
        if probe {
            return (LayoutOutput::from_outer_size(Size { width, height: 0. }), true);
        }
        inputs.known_dimensions.width = Some(width);
        inputs.known_dimensions_are_definite.width = true;
        inputs.available_space.width = AvailableSpace::Definite(width);
        adjusted = true;
    }
    // D439. Chrome 145 uses the unflexed line under both block keywords
    // (intrinsic_chrome.html, columnBasis). Let Taffy lay the items out
    // with both flex factors frozen to obtain the hypothetical sizes.
    let s = style(tree, id);
    if !row
        && s.flex_wrap == FlexWrap::NoWrap
        && inputs.known_dimensions.height.is_none()
        && (inputs.sizing_mode == SizingMode::ContentSize
            || s.size
                .height
                .maybe_resolve(inputs.parent_size.height, |_, _| 0.)
                .is_none())
        && tree.child_count(id) > 0
    {
        inputs.available_space.height = AvailableSpace::MaxContent;
        use taffy::{MaybeMath, ResolveOrZero};
        let parent = inputs.parent_size.width;
        let pb = (s.padding.resolve_or_zero(parent, |_, _| 0.) + s.border.resolve_or_zero(parent, |_, _| 0.))
            .vertical_axis_sum();
        let inset = pb
            + if s.overflow.x == taffy::Overflow::Scroll {
                s.scrollbar_width
            } else {
                0.
            };
        let adjust = if s.box_sizing == BoxSizing::ContentBox { pb } else { 0. };
        let min = s
            .min_size
            .height
            .maybe_resolve(inputs.parent_size.height, |_, _| 0.)
            .maybe_add(adjust);
        let max = s
            .max_size
            .height
            .maybe_resolve(inputs.parent_size.height, |_, _| 0.)
            .maybe_add(adjust);
        let gap = s.gap.height.resolve_or_zero(Some(0.), |_, _| 0.);
        let items: Vec<_> = tree
            .child_ids(id)
            .filter_map(|n| {
                let c = style(tree, n);
                (!c.position.is_out_of_flow() && c.display != Display::None).then_some((n, c.flex_grow, c.flex_shrink))
            })
            .collect();
        for &(n, _, _) in &items {
            let c = style_mut(tree, n);
            c.flex_grow = 0.;
            c.flex_shrink = 0.;
        }
        let trial = LayoutInput {
            run_mode: RunMode::PerformLayout,
            axis: RequestedAxis::Both,
            ..inputs
        };
        compute_flexbox_layout(tree, id, trial);
        let mut height = 0.;
        for &(n, grow, shrink) in &items {
            let l = layout(tree, n);
            height += l.size.height
                + style(tree, n)
                    .margin
                    .resolve_or_zero(inputs.known_dimensions.width, |_, _| 0.)
                    .vertical_axis_sum();
            let c = style_mut(tree, n);
            c.flex_grow = grow;
            c.flex_shrink = shrink;
        }
        let total = height + gap * items.len().saturating_sub(1) as f32 + inset;
        inputs.known_dimensions.height = Some(total.maybe_clamp(min, max).max(pb));
        inputs.known_dimensions_are_definite.height = false;
        adjusted = true;
    }
    let s = style(tree, id);
    // Chrome's wrap-reverse goldens: overflowing stretch aligns to flex-start.
    // Taffy 0.15.1 makes stretch implicitly safe. Compare the same line's
    // two possible alignments to measure the actual signed free space.
    if inputs.run_mode == RunMode::PerformLayout
        && matches!(s.flex_wrap, FlexWrap::WrapReverse | FlexWrap::BalanceReverse)
        && (s.overflow.x.is_scroll_container() || s.overflow.y.is_scroll_container())
        && matches!(s.align_content, AlignContent::NORMAL | AlignContent::STRETCH)
    {
        let first = tree.child_ids(id).find(|&n| {
            let c = style(tree, n);
            c.display != Display::None && !c.position.is_out_of_flow()
        });
        if let Some(first) = first {
            let align = s.align_content;
            let row = matches!(s.flex_direction, FlexDirection::Row | FlexDirection::RowReverse);
            let rtl = s.direction.is_rtl();
            let cross = |tree: &T| {
                let p = layout(tree, first).location;
                if row {
                    p.y
                } else if rtl {
                    -p.x
                } else {
                    p.x
                }
            };
            style_mut(tree, id).align_content = AlignContent::FLEX_END;
            compute_flexbox_layout(tree, id, inputs);
            let end = cross(tree);
            style_mut(tree, id).align_content = AlignContent::FLEX_START;
            let start = compute_flexbox_layout(tree, id, inputs);
            style_mut(tree, id).align_content = align;
            if cross(tree) < end {
                return (start, true);
            }
        }
    }
    (compute_flexbox_layout(tree, id, inputs), adjusted)
}

/// How a leaf is measured, as `TaffyTree::compute_layout_with_measure` takes it.
pub type MeasureFn<C> = fn(LayoutInput, NodeId, Option<&mut C>, &Style) -> LayoutOutput;

/// `TaffyTree`'s API as the tests use it, over the oracle.
#[derive(Clone)]
pub struct Oracle<C> {
    nodes: Vec<OracleNode<C>>,
    /// Dispatches with a Chrome exception since the last
    /// [`Oracle::overrides`].
    overrides: usize,
    /// Until a layout gives one, a leaf measures nothing.
    measure: MeasureFn<C>,
}

#[derive(Clone)]
struct OracleNode<C> {
    style: Style,
    context: Option<C>,
    children: Vec<NodeId>,
    cache: Cache,
    column: bool,
    layout: Layout,
    flow: taffy::Point<f32>,
    hoisted: Vec<NodeId>,
    info: DetailedLayoutInfo<String>,
}

impl<C> Oracle<C> {
    pub fn new() -> Self {
        Self {
            nodes: Vec::new(),
            overrides: 0,
            measure: |_, _, _, _| LayoutOutput::HIDDEN,
        }
    }

    /// How many Chrome exceptions were applied since the last call.
    pub fn overrides(&mut self) -> usize {
        std::mem::take(&mut self.overrides)
    }

    /// The oracle never rounds (as `TaffyTree::disable_rounding`).
    pub fn disable_rounding(&mut self) {}

    fn push(&mut self, style: Style, children: Vec<NodeId>) -> NodeId {
        self.nodes.push(OracleNode {
            style,
            context: None,
            children,
            cache: Cache::new(),
            column: false,
            layout: Layout::new(),
            flow: taffy::Point::ZERO,
            hoisted: Vec::new(),
            info: DetailedLayoutInfo::None,
        });
        NodeId::from(self.nodes.len() - 1)
    }

    pub fn new_leaf(&mut self, style: Style) -> Result<NodeId, ()> {
        Ok(self.push(style, Vec::new()))
    }

    pub fn new_with_children(&mut self, style: Style, children: &[NodeId]) -> Result<NodeId, ()> {
        if style.display == Display::Flex
            && matches!(
                style.flex_direction,
                FlexDirection::Column | FlexDirection::ColumnReverse
            )
        {
            for &child in children {
                self.node_mut(child).column = true;
            }
        }
        Ok(self.push(style, children.to_vec()))
    }

    pub fn set_node_context(&mut self, id: NodeId, context: Option<C>) -> Result<(), ()> {
        self.node_mut(id).context = context;
        Ok(())
    }

    pub fn compute_layout_with_measure(
        &mut self,
        id: NodeId,
        space: Size<AvailableSpace>,
        measure: MeasureFn<C>,
    ) -> Result<(), ()>
    where
        C: Clone,
    {
        self.measure = measure;
        let mut normal = self.clone();
        for n in &mut normal.nodes {
            n.cache.clear();
            if n.style.position == Position::Relative {
                n.style.inset = Rect::auto();
            }
        }
        compute_root_layout(&mut normal, id, space);
        for (node, laid) in self.nodes.iter_mut().zip(normal.nodes) {
            node.flow = laid.layout.location;
        }
        compute_root_layout(self, id, space);
        Ok(())
    }

    pub fn layout(&self, id: NodeId) -> Result<&Layout, ()> {
        Ok(&self.node(id).layout)
    }

    pub fn expected_layout(&self, id: NodeId, hidden: bool, content: fn(&C, Size<f32>) -> Size<f32>) -> Layout {
        let rect = if hidden {
            Rect::ZERO
        } else {
            scrollable_overflow::model(
                self,
                id,
                |t, n| (&t.node(n).style, &t.node(n).layout, &t.node(n).info),
                |n| self.node(n).flow,
                |n, space| self.node(n).context.as_ref().map_or(Size::ZERO, |c| content(c, space)),
            )
        };
        Layout {
            scrollable_overflow_rect: rect,
            ..self.node(id).layout
        }
    }

    pub fn children(&self, id: NodeId) -> Result<Vec<NodeId>, ()> {
        Ok(self.node(id).children.clone())
    }

    fn node(&self, id: NodeId) -> &OracleNode<C> {
        &self.nodes[usize::from(id)]
    }

    fn node_mut(&mut self, id: NodeId) -> &mut OracleNode<C> {
        &mut self.nodes[usize::from(id)]
    }

    pub fn style_of(&self, id: NodeId) -> &Style {
        &self.node(id).style
    }

    fn layout_child(&mut self, id: NodeId, inputs: LayoutInput, block: Option<&mut BlockContext<'_>>) -> LayoutOutput {
        if inputs.run_mode == RunMode::PerformHiddenLayout {
            self.node_mut(id).layout = Layout::with_order(0);
            return compute_hidden_layout(self, id);
        }
        let mut inputs = inputs;
        if self.node(id).column
            && inputs.axis == RequestedAxis::Vertical
            && inputs.sizing_mode == SizingMode::ContentSize
        {
            let margin = self.node(id).style.margin;
            if (margin.left.is_auto() || margin.right.is_auto()) && self.node(id).style.size.width.is_auto() {
                inputs.known_dimensions.width = None;
            }
            let keyword = self.node(id).style.size.width;
            if keyword == Dimension::min_content() || keyword == Dimension::max_content() {
                inputs.known_dimensions.width = None;
                inputs.available_space.width = if keyword == Dimension::min_content() {
                    AvailableSpace::MinContent
                } else {
                    AvailableSpace::MaxContent
                };
            }
        }
        compute_cached_layout(self, id, inputs, |tree, id, inputs| {
            let inputs = match nonflex(tree, id, inputs, |t, n| &t.node(n).style) {
                Ok(input) => input,
                Err(output) => {
                    tree.overrides += 1;
                    return output;
                }
            };
            let node = tree.node(id);
            let mut output = match (node.style.display, node.children.is_empty()) {
                (Display::None, _) => compute_hidden_layout(tree, id),
                (Display::Block, false) => compute_block_layout(tree, id, inputs, block),
                (Display::FlowRoot, false) => compute_block_layout(tree, id, inputs, None),
                (Display::Flex, false) => {
                    let (output, excepted) = flexbox_counted(
                        tree,
                        id,
                        inputs,
                        Self::style_of,
                        |t, n| &mut t.node_mut(n).style,
                        |t, n| &t.node(n).layout,
                    );
                    tree.overrides += usize::from(excepted);
                    output
                }
                (Display::Grid, false) => compute_grid_layout(tree, id, inputs),
                (_, true) => {
                    let measure = tree.measure;
                    let node = tree.node_mut(id);
                    leaf(measure, inputs, id, node.context.as_mut(), &node.style)
                }
            };
            if inputs.run_mode == RunMode::PerformLayout {
                compute_oof_layout(tree, id, &mut output);
            }
            output
        })
    }
}

impl<C> TraversePartialTree for Oracle<C> {
    type ChildIter<'a>
        = std::iter::Copied<std::slice::Iter<'a, NodeId>>
    where
        C: 'a;
    fn child_ids(&self, id: NodeId) -> Self::ChildIter<'_> {
        self.node(id).children.iter().copied()
    }
    fn child_count(&self, id: NodeId) -> usize {
        self.node(id).children.len()
    }
    fn get_child_id(&self, id: NodeId, index: usize) -> NodeId {
        self.node(id).children[index]
    }
}

impl<C> TraverseTree for Oracle<C> {}

impl<C> LayoutPartialTree for Oracle<C> {
    type CoreContainerStyle<'a>
        = &'a Style
    where
        C: 'a;
    type CustomIdent = String;
    fn get_core_container_style(&self, id: NodeId) -> &Style {
        &self.node(id).style
    }
    fn set_unrounded_layout(&mut self, id: NodeId, layout: &Layout) {
        self.node_mut(id).layout = *layout;
    }
    fn compute_child_layout(&mut self, id: NodeId, inputs: LayoutInput) -> LayoutOutput {
        self.layout_child(id, inputs, None)
    }
}

impl<C> LayoutContainingBlock for Oracle<C> {
    type OofItemStyle<'a>
        = &'a Style
    where
        C: 'a;
    fn get_oof_item_style(&self, id: NodeId) -> &Style {
        &self.node(id).style
    }
    fn clear_hoisted_children(&mut self, id: NodeId) {
        self.node_mut(id).hoisted.clear();
    }
    fn add_hoisted_children(&mut self, id: NodeId, hoisted: &[NodeId]) {
        self.node_mut(id).hoisted.extend_from_slice(hoisted);
    }
    fn get_detailed_layout_info(&self, id: NodeId) -> &DetailedLayoutInfo<String> {
        &self.node(id).info
    }
}

impl<C> CacheTree for Oracle<C> {
    fn cache_get(&mut self, id: NodeId, input: &LayoutInput) -> Option<LayoutOutput> {
        self.node_mut(id).cache.get(input)
    }
    fn cache_store(&mut self, id: NodeId, input: &LayoutInput, output: LayoutOutput) {
        self.node_mut(id).cache.store(input, output);
    }
    fn cache_clear(&mut self, id: NodeId) {
        self.node_mut(id).cache.clear();
    }
}

impl<C> LayoutBlockContainer for Oracle<C> {
    type BlockContainerStyle<'a>
        = &'a Style
    where
        C: 'a;
    type BlockItemStyle<'a>
        = &'a Style
    where
        C: 'a;
    fn get_block_container_style(&self, id: NodeId) -> &Style {
        &self.node(id).style
    }
    fn get_block_child_style(&self, id: NodeId) -> &Style {
        &self.node(id).style
    }
    fn compute_block_child_layout(
        &mut self,
        id: NodeId,
        inputs: LayoutInput,
        block: Option<&mut BlockContext<'_>>,
    ) -> LayoutOutput {
        self.layout_child(id, inputs, block)
    }
}

impl<C> LayoutFlexboxContainer for Oracle<C> {
    type FlexboxContainerStyle<'a>
        = &'a Style
    where
        C: 'a;
    type FlexboxItemStyle<'a>
        = &'a Style
    where
        C: 'a;
    fn get_flexbox_container_style(&self, id: NodeId) -> &Style {
        &self.node(id).style
    }
    fn get_flexbox_child_style(&self, id: NodeId) -> &Style {
        &self.node(id).style
    }
}

impl<C> LayoutGridContainer for Oracle<C> {
    type GridContainerStyle<'a>
        = &'a Style
    where
        C: 'a;
    type GridItemStyle<'a>
        = &'a Style
    where
        C: 'a;
    fn get_grid_container_style(&self, id: NodeId) -> &Style {
        &self.node(id).style
    }
    fn get_grid_child_style(&self, id: NodeId) -> &Style {
        &self.node(id).style
    }
    fn set_detailed_grid_info(&mut self, id: NodeId, info: DetailedGridInfo<String>) {
        self.node_mut(id).info = DetailedLayoutInfo::Grid(Box::new(info));
    }
}
