//! CSS Sizing 4, preferred aspect ratios (D426). The parent supplies
//! constraints, including any axis it imposes. The box transfers once,
//! measures its content at that initial geometry, then places once.
//! Lengths passed between algorithms are border-box sizes. The adjustment
//! is padding plus border for content-box sizing, zero for border-box.

use taffy::{
    AbsoluteAxis, AvailableSpace, BoxSizing, CoreStyle, Dimension, LayoutInput, LayoutOutput, MaybeMath, MaybeResolve,
    RequestedAxis, ResolveOrZero, RunMode, Size, SizingMode,
};

use super::axes::rect_add;

/// Width divided by height. Only this module can read the scalar.
///
/// ```
/// use gui::layout::engine::Ratio;
/// let _ratio = Ratio::natural(60., 30.);
/// ```
///
/// ```compile_fail,E0616
/// use gui::layout::engine::Ratio;
/// let r = Ratio::natural(60., 30.);
/// let width = r.0 * 10.;
/// ```
///
/// ```compile_fail,E0277
/// use gui::layout::engine::Ratio;
/// let r = Ratio::natural(60., 30.);
/// let _ = 10_f32 * r;
/// ```
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ratio(f32);

impl Ratio {
    pub(crate) fn new(value: f32) -> Option<Self> {
        (value.is_finite() && value > 0.).then(|| Self(super::domain::style_ratio(value)))
    }

    /// Natural image dimensions use the same minimum as the image measure.
    /// A ratio is in `[2^-25, 2^25]` (D462 (4)).
    #[must_use]
    pub fn natural(width: f32, height: f32) -> Self {
        Self(super::domain::style_ratio(width.max(1.) / height.max(1.)))
    }

    pub(crate) fn height(self, width: f32) -> f32 {
        transfer(AbsoluteAxis::Vertical, width, self, Size::ZERO)
    }

    pub(crate) fn width(self, height: f32) -> f32 {
        transfer(AbsoluteAxis::Horizontal, height, self, Size::ZERO)
    }
}

/// A borrowed style. Normal algorithms and Taffy's root and absolute
/// adapters see no scalar, even through a CoreStyle method reference.
pub struct StyleView<T, const GENERAL_GRID: bool = false> {
    style: T,
    preferred: Option<Ratio>,
    limits: Option<(Option<f32>, Option<f32>)>,
}

impl<T: CoreStyle> StyleView<T> {
    pub(crate) fn new(style: T, preferred: Option<Ratio>) -> Self {
        Self {
            style,
            preferred,
            limits: None,
        }
    }

    pub(super) fn taffy(style: T) -> Self {
        let preferred = style.aspect_ratio().and_then(Ratio::new);
        Self::new(style, preferred)
    }

    /// D434 exception, removed when GRID-RATIO ports item sizing (#1121).
    pub(super) fn general_grid(self) -> StyleView<T, true> {
        StyleView {
            style: self.style,
            preferred: self.preferred,
            limits: None,
        }
    }
}

pub(super) fn of<T>(view: &StyleView<T>) -> Option<Ratio> {
    view.preferred
}

#[cfg(test)]
pub(crate) fn test_ratio<T: crate::Styled>(value: T, r: f32) -> T {
    value.aspect_ratio(r)
}

#[cfg(test)]
pub(super) fn test_style(mut style: taffy::Style<String>, r: f32) -> taffy::Style<String> {
    style.aspect_ratio = Some(r);
    style
}

/// Convert the opposite dimension to `axis` in the box named by
/// box-sizing (Blink length_utils.cc:283-310).
/// A ratio multiplies, so a length in the domain can leave it here: the
/// result saturates, as Blink's `LayoutUnit` multiply does (ADR-0055 §7).
pub(super) fn transfer(axis: AbsoluteAxis, size: f32, ratio: Ratio, adjustment: Size<f32>) -> f32 {
    let transferred = match axis {
        AbsoluteAxis::Horizontal => (size - adjustment.height).max(0.0) * ratio.0 + adjustment.width,
        AbsoluteAxis::Vertical => (size - adjustment.width).max(0.0) / ratio.0 + adjustment.height,
    };
    super::domain::admit(transferred, super::domain::Site::Ratio)
}

type Dimensions = Size<Option<f32>>;

/// Transfer definite constraints in the sizing box, before adding insets.
/// Only an auto preferred size accepts them. A transferred minimum cannot
/// override the destination's explicit maximum, or vice versa. A conflicting
/// source minimum wins first (Blink length_utils.cc:700-740).
pub(super) fn transferred_min_max(
    min: Dimensions,
    max: Dimensions,
    ratio: Option<Ratio>,
    size: Size<Dimension>,
) -> (Dimensions, Dimensions) {
    // L1-L3 (Blink length_utils.cc:671-720, 788-804). Only a block
    // constraint transfers. A definite height supplies a preferred width
    // whose automatic minimum may outgrow that transfer.
    let Some(r) = ratio.filter(|_| size.width.is_auto() || size.width == Dimension::fit_content()) else {
        return (min, max);
    };
    let lower = min
        .height
        .filter(|v| *v > 0.0)
        .map(|v| transfer(AbsoluteAxis::Horizontal, v, r, Size::ZERO));
    let upper = max
        .height
        .filter(|v| v.is_finite())
        .map(|v| transfer(AbsoluteAxis::Horizontal, v, r, Size::ZERO).maybe_max(lower));
    let lo = lower.maybe_min(max.width).maybe_max(min.width).or(min.width);
    let hi = upper.maybe_min(max.width).or(max.width).maybe_max(lo);
    (Size { width: lo, ..min }, Size { width: hi, ..max })
}

/// Blink flex_layout_algorithm.cc:955-967. Only the content suggestion
/// of a column item takes limits from the cross axis. It does not install
/// a minimum or a maximum on the item's final block size.
pub(super) fn column_content(
    measured: f32,
    preferred: Option<Ratio>,
    min: Dimensions,
    max: Dimensions,
    adjustment: Size<f32>,
) -> f32 {
    let Some(r) = preferred else { return measured };
    let block = |w| transfer(AbsoluteAxis::Vertical, w, r, adjustment);
    measured.maybe_clamp(min.width.map(block), max.width.map(block))
}

/// A ratio with an open inline axis first takes its intrinsic width.
/// Containers ask their own horizontal sizing routine. A leaf already
/// has the same answer from its content measure (L5).
pub(super) fn from_content(known: Dimensions, width: f32) -> Dimensions {
    if known == Size::NONE {
        Size {
            width: Some(width),
            height: None,
        }
    } else {
        known
    }
}

pub(super) fn leaf_limits(
    style: &impl CoreStyle,
    preferred: Option<Ratio>,
    min: Dimensions,
    max: Dimensions,
    adjustment: Size<f32>,
) -> (Dimensions, Dimensions) {
    let (lower, upper) = transferred_min_max(min, max, preferred, style.size());
    (lower.maybe_add(adjustment), upper.maybe_add(adjustment))
}

/// CSS Sizing 4 #aspect-ratio-minimum. Called only with a resolved
/// transfer, so the opposite axis is definite and the dependent axis
/// has no imposed size. The content floor is capped in Transfer::settle.
fn automatic_minimum(style: &impl CoreStyle, axis: AbsoluteAxis, replaced: bool) -> bool {
    let preferred = style.size().get_abs(axis);
    let overflow = match axis {
        AbsoluteAxis::Horizontal => style.overflow().x,
        AbsoluteAxis::Vertical => style.overflow().y,
    };
    !replaced
        && !style.is_replaced()
        && (preferred.is_auto() || preferred.is_content() || (preferred.is_sizing_keyword() && !preferred.is_stretch()))
        && style.min_size().get_abs(axis).is_auto()
        && !overflow.is_scroll_container()
}

/// The bit in the cache key. An absent height is normally open to a
/// definite ratio transfer. A flex column's content probe explicitly
/// asks for an indefinite initial block size (D425).
pub(super) fn block_definite(input: &LayoutInput) -> bool {
    input.known_dimensions_are_definite.height
        || (input.known_dimensions.height.is_none()
            && !(input.run_mode == RunMode::ComputeSize
                && input.axis == RequestedAxis::Vertical
                && input.sizing_mode == SizingMode::ContentSize))
}

/// A column's content-size suggestion for a ratio container uses
/// the same indefinite block basis as its flex basis (D425). The
/// transfer supplies the height. Only the inline limit can change it.
pub(super) fn project_block_limit<S: super::NodeStyle, L: super::Measure>(
    node: &super::Node<S, L>,
    input: &mut LayoutInput,
) {
    if input.run_mode == RunMode::ComputeSize
        && input.axis == RequestedAxis::Vertical
        && input.sizing_mode == SizingMode::ContentSize
        && !block_definite(input)
        && input.known_dimensions.height.is_none()
        && node.leaf.is_none()
        && node.typed.is_none()
        && !node.children.is_empty()
        && of(&node.style.view()).is_some()
    {
        input.available_space.height = AvailableSpace::MaxContent;
    }
}

/// The children's percentage basis, before applying the automatic minimum.
/// An imposed height (e.g. flexed main size or stretched cross size)
/// already occupies the axis and precludes a vertical transfer.
pub(super) fn initial_block_size(input: &super::In<'_>, ratio: Option<Transfer>) -> Option<f32> {
    if !(input.block_definite()
        || (input.known_height().is_none()
            && !(input.run_mode() == RunMode::ComputeSize
                && input.axis() == RequestedAxis::Vertical
                && input.sizing_mode() == SizingMode::ContentSize)))
    {
        return None;
    }
    match ratio {
        Some(r) if r.axis == AbsoluteAxis::Vertical => Some(r.size),
        // A horizontal transfer can start at the box's styled height
        // even when the parent supplied no height.
        Some(r) => Some(r.source),
        None => input.known_height(),
    }
}

/// Contained intrinsic width, in border-box coordinates. Only the width
/// contributed by children is zero (a grid keeps its empty columns). Resolve preferred sizes and transfers
/// before making that width known to the box's algorithm.
pub(super) fn width_without_content<S: super::NodeStyle>(node: &S, input: &LayoutInput) -> f32 {
    let (style, calc) = (node.view(), S::calc);
    // A grid's explicit columns and their gaps stay without its items.
    let empty = if node.display() == taffy::Display::Grid {
        super::grid::empty_columns(&style, input.available_space.width == AvailableSpace::MinContent, calc)
    } else {
        0.
    };
    let parent = input.parent_size;
    let padding = style.padding().resolve_or_zero(parent.width, calc);
    let border = style.border().resolve_or_zero(parent.width, calc);
    let pb = rect_add(padding, border).sum_axes();
    let adjustment = if style.box_sizing() == BoxSizing::ContentBox {
        pb
    } else {
        Size::ZERO
    };
    let size_style = style.size();
    let (preferred, min, max) = if input.sizing_mode == SizingMode::InherentSize {
        (
            size_style.maybe_resolve(parent, calc),
            super::calc::min_size(style.min_size(), parent, calc),
            style.max_size().maybe_resolve(parent, calc),
        )
    } else {
        (Size::NONE, Size::NONE, Size::NONE)
    };
    let ratio = of(&style);
    let width = preferred.width.maybe_add(adjustment.width).or_else(|| {
        let height = input
            .known_dimensions
            .height
            .or(preferred.height.maybe_add(adjustment.height))
            .maybe_clamp(
                min.height.maybe_add(adjustment.height),
                max.height.maybe_add(adjustment.height),
            )
            .maybe_max(pb.height);
        ratio
            .zip(height)
            .map(|(ratio, height)| transfer(AbsoluteAxis::Horizontal, height, ratio, adjustment))
    });
    let (min, max) = transferred_min_max(min, max, ratio, size_style);
    width
        .unwrap_or(pb.width + empty)
        .maybe_clamp(
            min.width.maybe_add(adjustment.width),
            max.width.maybe_add(adjustment.width),
        )
        .max(pb.width)
}

/// All in-flow ratio roots take the viewport as an implicit stretch
/// unless a styled height or sizing keyword determines their width.
pub(super) fn root_input<S: super::NodeStyle, L: super::Measure>(node: &super::Node<S, L>, input: &mut LayoutInput) {
    let style = node.style.view();
    let Some(r) = of(&style) else { return };
    let calc = S::calc;
    // BoxStyle stores the replaced flag on the image measure. A standalone
    // Taffy style may identify a replaced box on the style itself.
    let replaced = style.is_replaced() || node.leaf.as_ref().is_some_and(super::Measure::replaced);
    let size = style.size();
    let parent = input.parent_size;
    if size.width.is_sizing_keyword() || (size.width.is_auto() && replaced) {
        input.known_dimensions.width = None;
        if replaced {
            input.available_space.width = AvailableSpace::MaxContent;
        }
    } else if size.width.is_auto() {
        if size.height.maybe_resolve(parent.height, calc).is_some() || input.known_dimensions.height.is_some() {
            input.known_dimensions.width = None;
            return;
        }
        let adjustment = if style.box_sizing() == BoxSizing::ContentBox {
            let padding = style.padding().resolve_or_zero(parent.width, calc);
            let border = style.border().resolve_or_zero(parent.width, calc);
            rect_add(padding, border).horizontal_axis_sum()
        } else {
            0.0
        };
        let (min, max) = transferred_min_max(
            super::calc::min_size(style.min_size(), parent, calc),
            style.max_size().maybe_resolve(parent, calc),
            Some(r),
            size,
        );
        input.known_dimensions.width = input
            .available_space
            .width
            .into_option()
            .maybe_clamp(min.width.maybe_add(adjustment), max.width.maybe_add(adjustment));
    }
}

/// Initial geometry for block, flex and grid. Content probes omit the
/// preferred size. Limits still constrain the transfer.
pub(super) fn geometry<S: super::NodeStyle, L: super::Measure>(
    view: &mut super::View<'_, S, L>,
    input: &super::In<'_>,
    measure_width: fn(&mut super::View<'_, S, L>, LayoutInput) -> f32,
) -> (Dimensions, Option<Transfer>) {
    let style = view.node.style.view();
    let calc = S::calc;
    let parent = input.parent_of(&style);
    let padding = style.padding().resolve_or_zero(parent.width, calc);
    let border = style.border().resolve_or_zero(parent.width, calc);
    let floor = rect_add(padding, border).sum_axes();
    let adjustment = if style.box_sizing() == BoxSizing::ContentBox {
        floor
    } else {
        Size::ZERO
    };
    let size = style.size();
    let raw_min = super::calc::min_size(style.min_size(), parent, calc);
    let raw_max = style.max_size().maybe_resolve(parent, calc);
    let preferred = of(&style);
    let (min, max) = transferred_min_max(raw_min, raw_max, preferred, size);
    let min = min.maybe_add(adjustment);
    let max = max.maybe_add(adjustment);
    let styled = if input.sizing_mode() == SizingMode::InherentSize {
        size.maybe_resolve(parent, calc)
            .maybe_add(adjustment)
            .maybe_clamp(min, max)
    } else {
        Size::NONE
    };
    // A coincident transferred max and explicit min still leave the
    // percentage basis to the ratio. Only own limits can fix an axis.
    let raw_min = raw_min.maybe_add(adjustment);
    let raw_max = raw_max.maybe_add(adjustment);
    let fixed = raw_min.zip_map(raw_max, |min, max| match (min, max) {
        (Some(min), Some(max)) if max <= min => Some(min),
        _ => None,
    });
    let mut imposed = input.known();
    // Taffy sends the measured height back to an absolute box as known
    // for placement (oof.rs:694-721). A natural height leaves the same
    // dependent axis open as in the measurement.
    if preferred.is_some()
        && style.position().is_out_of_flow()
        && input.run_mode() == RunMode::PerformLayout
        && positioned_height_from_width(&style)
    {
        imposed.height = None;
    }
    let Some(r) = preferred else {
        // A parent-supplied flex target has already been resolved. The
        // padding floor applies to styled sizes, as in row and stack.
        let known = imposed.or(fixed.or(styled).maybe_max(floor));
        return (
            if !matches!(
                view.node.style.display(),
                taffy::Display::Block | taffy::Display::FlowRoot
            ) {
                known
            } else {
                known.maybe_max(floor)
            },
            None,
        );
    };
    let mut known = imposed.or(fixed).or(styled).maybe_max(floor);
    drop(style);
    if known == Size::NONE && !(input.run_mode() == RunMode::ComputeSize && input.axis() == RequestedAxis::Horizontal) {
        let width = measure_width(
            view,
            LayoutInput {
                axis: RequestedAxis::Horizontal,
                run_mode: RunMode::ComputeSize,
                ..input.contribution()
            },
        );
        known = from_content(known, width.maybe_clamp(min.width, max.width).max(floor.width));
    }
    let ratio = Transfer::find(
        &view.node.style.view(),
        r,
        (known, input.sizing_mode()),
        adjustment,
        (raw_min, raw_max),
        floor,
        false,
    );
    (known, ratio)
}

/// The axis a container's ratio sizes, and the size it gives there.
#[derive(Clone, Copy, Debug)]
pub(super) struct Transfer {
    pub axis: AbsoluteAxis,
    source: f32,
    pub size: f32,
    /// An automatic minimum on the ratio axis can grow a non-scroll container.
    pub content_minimum: bool,
    min: Option<f32>,
    max: Option<f32>,
    /// Its padding and border in that axis (the least it can be).
    pub floor: f32,
}

impl Transfer {
    pub(super) fn find(
        style: &impl CoreStyle,
        ratio: Ratio,
        (known, mode): (Dimensions, SizingMode),
        adjustment: Size<f32>,
        (min, max): (Dimensions, Dimensions),
        floor: Size<f32>,
        replaced: bool,
    ) -> Option<Self> {
        let (axis, source) = match (known.width, known.height) {
            (Some(width), None) => (
                AbsoluteAxis::Vertical,
                width.maybe_clamp(min.width, max.width).max(floor.width),
            ),
            (None, Some(height)) if mode == SizingMode::ContentSize || style.size().width.is_auto() => (
                AbsoluteAxis::Horizontal,
                height.maybe_clamp(min.height, max.height).max(floor.height),
            ),
            _ => return None,
        };
        let size = transfer(axis, source, ratio, adjustment);
        let (min, max, floor) = (min.get_abs(axis), max.get_abs(axis), floor.get_abs(axis));
        Some(Self {
            axis,
            source,
            size: size.maybe_clamp(min, max).max(floor),
            content_minimum: automatic_minimum(style, axis, replaced),
            min,
            max,
            floor,
        })
    }

    /// `known` with the ratio's axis set to `size`.
    pub(super) fn set(&self, known: Size<Option<f32>>, size: f32) -> Size<Option<f32>> {
        match self.axis {
            AbsoluteAxis::Horizontal => Size {
                width: Some(size),
                height: known.height,
            },
            AbsoluteAxis::Vertical => Size {
                width: known.width,
                height: Some(size),
            },
        }
    }

    /// The size in its axis once the content needs `content` there.
    pub(super) fn settle(&self, content: f32) -> f32 {
        if self.content_minimum {
            self.size.max(content).maybe_clamp(self.min, self.max).max(self.floor)
        } else {
            self.size
        }
    }
}

#[cfg(any(test, feature = "testing"))]
crate::engine::engine_local! {
    [Fresh] static LAYOUT_RATIO_PROBE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Broken variant for the pass referee. Place at the tentative height too.
#[cfg(any(test, feature = "testing"))]
pub fn set_layout_ratio_probe(on: bool) -> bool {
    LAYOUT_RATIO_PROBE.replace(on)
}

type LayoutRun<'a, V> = dyn FnMut(&mut V, super::In<'_>, bool) -> (LayoutOutput, Option<f32>) + 'a;

/// Measure content at the tentative height (the percentage basis), or
/// min-content at an open width. Only the settled run may place children
/// or join an inherited formatting context. The bool names that final run.
pub(super) fn with_ratio<V>(
    view: &mut V,
    inputs: super::In<'_>,
    ratio: Transfer,
    run: &mut LayoutRun<'_, V>,
) -> LayoutOutput {
    let known = inputs.known();
    let at = |size: f32| inputs.sized(ratio.set(known, size));
    if !ratio.content_minimum {
        return run(view, at(ratio.size), true).0;
    }
    let content = match ratio.axis {
        AbsoluteAxis::Vertical => {
            let probe = at(ratio.size).measuring(RequestedAxis::Vertical);
            #[cfg(any(test, feature = "testing"))]
            let probe = if LAYOUT_RATIO_PROBE.get() && inputs.run_mode() == RunMode::PerformLayout {
                at(ratio.size)
            } else {
                probe
            };
            run(view, probe, false).1.unwrap_or(0.0)
        }
        AbsoluteAxis::Horizontal => {
            run(
                view,
                inputs
                    .measuring(RequestedAxis::Horizontal)
                    .with_width(AvailableSpace::MinContent),
                false,
            )
            .0
            .size
            .width
        }
    };
    run(view, at(ratio.settle(content)), true).0
}

/// Resolve the positioning area's percentages before Taffy freezes
/// the stretched inline size. Never publish a transferred block limit.
pub(super) fn positioned<T: CoreStyle>(
    mut style: StyleView<T>,
    parent: Dimensions,
    calc: fn(*const (), f32) -> f32,
) -> StyleView<T> {
    let mut limits = None;
    if let Some(r) = of(&style)
        && style.size().width.is_auto()
        && style.size().height.maybe_resolve(parent.height, calc).is_none()
    {
        let (min, max) = transferred_min_max(
            super::calc::min_size(style.min_size(), parent, calc),
            style.max_size().maybe_resolve(parent, calc),
            Some(r),
            style.size(),
        );
        limits = Some((min.width, max.width));
    }
    style.limits = limits;
    style
}

macro_rules! forward {
    ($($method:ident -> $ty:ty),+ $(,)?) => {
        $(
            fn $method(&self) -> $ty {
                self.style.$method()
            }
        )+
    };
}

impl<T: taffy::BlockContainerStyle> taffy::BlockContainerStyle for StyleView<T> {
    forward! {
        text_align -> taffy::TextAlign,
        align_content -> taffy::AlignContent,
        justify_items -> taffy::AlignItems,
    }
}

impl<T: taffy::BlockItemStyle> taffy::BlockItemStyle for StyleView<T> {
    forward! {
        is_table -> bool,
        align_self -> Option<taffy::AlignSelf>,
        justify_self -> Option<taffy::AlignSelf>,
        align_content -> taffy::AlignContent,
        float -> taffy::Float,
        clear -> taffy::Clear,
    }
}

impl<T: taffy::FlexboxContainerStyle> taffy::FlexboxContainerStyle for StyleView<T> {
    forward! {
        flex_direction -> taffy::FlexDirection,
        flex_wrap -> taffy::FlexWrap,
        flex_line_count -> u16,
        gap -> Size<taffy::LengthPercentage>,
        align_content -> taffy::AlignContent,
        align_items -> taffy::AlignItems,
        justify_content -> taffy::JustifyContent,
    }
}

impl<T: taffy::FlexboxItemStyle> taffy::FlexboxItemStyle for StyleView<T> {
    forward! {
        flex_basis -> Dimension,
        flex_grow -> f32,
        flex_shrink -> f32,
        align_self -> Option<taffy::AlignSelf>,
    }
}

impl<T: taffy::GridItemStyle, const GRID: bool> taffy::GridItemStyle for StyleView<T, GRID> {
    forward! {
        grid_row -> taffy::Line<taffy::GridPlacement<Self::CustomIdent>>,
        grid_column -> taffy::Line<taffy::GridPlacement<Self::CustomIdent>>,
        align_self -> Option<taffy::AlignSelf>,
        justify_self -> Option<taffy::AlignSelf>,
    }
}

impl<T: CoreStyle, const GRID: bool> CoreStyle for StyleView<T, GRID> {
    type CustomIdent = T::CustomIdent;

    fn aspect_ratio(&self) -> Option<f32> {
        if GRID { self.preferred.map(|r| r.0) } else { None }
    }

    fn min_size(&self) -> Size<taffy::LengthPercentageAuto> {
        let mut min = self.style.min_size();
        if let Some((Some(px), _)) = self.limits {
            min.width = taffy::LengthPercentageAuto::length(px);
        }
        min
    }

    fn max_size(&self) -> Size<taffy::LengthPercentageAuto> {
        let mut max = self.style.max_size();
        if let Some((_, Some(px))) = self.limits {
            max.width = taffy::LengthPercentageAuto::length(px);
        }
        max
    }
    forward! {
        box_generation_mode -> taffy::BoxGenerationMode,
        is_block -> bool,
        is_compressible_replaced -> bool,
        is_replaced -> bool,
        box_sizing -> BoxSizing,
        direction -> taffy::Direction,
        overflow -> taffy::Point<taffy::Overflow>,
        scrollbar_width -> f32,
        position -> taffy::Position,
        inset -> taffy::Rect<taffy::LengthPercentageAuto>,
        is_containing_block -> taffy::ContainingBlockClaims,
        size -> Size<Dimension>,
        margin -> taffy::Rect<taffy::LengthPercentageAuto>,
        padding -> taffy::Rect<taffy::LengthPercentage>,
        border -> taffy::Rect<taffy::LengthPercentage>,
        contain -> taffy::Contain,
    }
}

/// With two inline insets a stretched auto width can supply the
/// definite axis. Two block insets otherwise impose the height under
/// normal alignment. An explicit stretch in both axes fills both.
fn positioned_height_from_width(style: &impl taffy::OofItemStyle) -> bool {
    use taffy::AlignItemsKeyword::{Normal, Stretch};
    let size = style.size();
    if !size.height.is_auto() {
        return false;
    }
    let inset = style.inset();
    let stretches = |align: Option<taffy::AlignSelf>| match align.unwrap_or(taffy::AlignSelf::NORMAL).keyword {
        Stretch => true,
        Normal => !style.is_replaced() && !style.is_table(),
        _ => false,
    };
    let inline = !inset.left.is_auto() && !inset.right.is_auto() && stretches(style.justify_self());
    let block = !inset.top.is_auto() && !inset.bottom.is_auto() && stretches(style.align_self());
    if size.width.is_auto() {
        !block || (inline && !style.align_self().is_some_and(|a| a.keyword == Stretch))
    } else {
        !block
    }
}

impl<T: taffy::OofItemStyle> taffy::OofItemStyle for StyleView<T> {
    forward! {
        is_table -> bool,
        grid_row -> taffy::Line<taffy::GridPlacement<Self::CustomIdent>>,
        grid_column -> taffy::Line<taffy::GridPlacement<Self::CustomIdent>>,
    }

    fn align_self(&self) -> Option<taffy::AlignSelf> {
        let own = self.style.align_self();
        if self.preferred.is_some()
            && own.is_none_or(|a| a.keyword == taffy::AlignItemsKeyword::Normal)
            && positioned_height_from_width(&self.style)
        {
            return Some(taffy::AlignSelf::START);
        }
        own
    }

    fn justify_self(&self) -> Option<taffy::AlignSelf> {
        let own = self.style.justify_self();
        if self.preferred.is_some()
            && self.style.size().width.is_auto()
            && !self.style.size().height.is_auto()
            && own.is_none_or(|a| a.keyword == taffy::AlignItemsKeyword::Normal)
        {
            return Some(taffy::AlignSelf::START);
        }
        own
    }
}

impl<T: taffy::GridContainerStyle> taffy::GridContainerStyle for StyleView<T> {
    type Repetition<'a>
        = T::Repetition<'a>
    where
        Self: 'a;
    type TemplateTrackList<'a>
        = T::TemplateTrackList<'a>
    where
        Self: 'a;
    type AutoTrackList<'a>
        = T::AutoTrackList<'a>
    where
        Self: 'a;
    type TemplateLineNames<'a>
        = T::TemplateLineNames<'a>
    where
        Self: 'a;
    type GridTemplateAreas<'a>
        = T::GridTemplateAreas<'a>
    where
        Self: 'a;
    forward! {
        grid_template_rows -> Option<Self::TemplateTrackList<'_>>,
        grid_template_columns -> Option<Self::TemplateTrackList<'_>>,
        grid_auto_rows -> Self::AutoTrackList<'_>,
        grid_auto_columns -> Self::AutoTrackList<'_>,
        grid_template_areas -> Option<Self::GridTemplateAreas<'_>>,
        grid_template_area_row_count -> u16,
        grid_template_area_column_count -> u16,
        grid_template_column_names -> Option<Self::TemplateLineNames<'_>>,
        grid_template_row_names -> Option<Self::TemplateLineNames<'_>>,
        grid_auto_flow -> taffy::GridAutoFlow,
        gap -> Size<taffy::LengthPercentage>,
        align_content -> taffy::AlignContent,
        justify_content -> taffy::JustifyContent,
        align_items -> taffy::AlignItems,
        justify_items -> taffy::AlignItems,
    }
}

/// A shrink-to-fit grid item can receive a content-based block minimum
/// from its auto track. It participates in the inline minimum (L1).
pub(super) fn grid_intrinsic_width(
    ratio: Option<Ratio>,
    minimum: Option<f32>,
    adjustment: Size<f32>,
    max: Option<f32>,
) -> Option<f32> {
    let size = transfer(AbsoluteAxis::Horizontal, minimum?, ratio?, adjustment);
    Some(size.maybe_min(max))
}

/// A grid's normal alignment leaves the ratio-dependent axis open.
/// Explicit stretch, including that inherited from the grid, still wins.
pub(super) fn grid_alignment(
    alignment: taffy::AlignItems,
    axis: AbsoluteAxis,
    ratio: Option<Ratio>,
    size: Size<Dimension>,
) -> taffy::AlignItems {
    if ratio.is_some()
        && alignment.keyword == taffy::AlignItemsKeyword::Normal
        && (axis == AbsoluteAxis::Vertical || !size.height.is_auto() || size.width == Dimension::fit_content())
    {
        taffy::AlignItems::START
    } else {
        alignment
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use taffy::{LengthPercentageAuto, Overflow};

    #[test]
    fn class58_only_the_general_grid_adapter_exposes_a_scalar() {
        let style = test_style(taffy::Style::default(), 2.0);
        let view = StyleView::taffy(&style);
        let read = <StyleView<_> as CoreStyle>::aspect_ratio;
        assert_eq!(read(&view), None);
        assert_eq!(of(&view), Some(Ratio::natural(60.0, 30.0)));
        assert_eq!(view.general_grid().aspect_ratio(), Some(2.0));
    }

    #[test]
    fn class58_floor_requires_a_dependent_axis_and_all_automatic_minimum_conditions() {
        let mut style = taffy::Style::<String> {
            aspect_ratio: Some(2.0),
            ..Default::default()
        };
        let floor = |style: &taffy::Style<String>, known, replaced| {
            of(&StyleView::taffy(style))
                .and_then(|r| {
                    Transfer::find(
                        style,
                        r,
                        (known, SizingMode::InherentSize),
                        Size::ZERO,
                        (Size::NONE, Size::NONE),
                        Size::ZERO,
                        replaced,
                    )
                })
                .is_some_and(|r| r.content_minimum)
        };
        let known = Size {
            width: Some(60.0),
            height: None,
        };
        assert!(!floor(&style, Size::NONE, false));
        assert!(!floor(
            &style,
            Size {
                height: Some(30.0),
                ..known
            },
            false
        ));
        assert!(!floor(&style, known, true));
        for value in [
            Dimension::auto(),
            Dimension::content(),
            Dimension::min_content(),
            Dimension::max_content(),
            Dimension::fit_content(),
            Dimension::fit_content_px(40.0),
        ] {
            style.size.height = value;
            assert!(floor(&style, known, false), "{value:?}");
        }
        for value in [Dimension::length(40.0), Dimension::percent(0.5), Dimension::stretch()] {
            style.size.height = value;
            assert!(!floor(&style, known, false), "{value:?}");
        }
        style.size.height = Dimension::auto();
        style.min_size.height = LengthPercentageAuto::percent(0.5);
        assert!(!floor(&style, known, false));
        style.min_size.height = LengthPercentageAuto::auto();
        style.overflow.x = Overflow::Scroll;
        assert!(floor(&style, known, false));
        style.overflow.y = Overflow::Hidden;
        assert!(!floor(&style, known, false));
        style.overflow.y = Overflow::Clip;
        for invalid in [0.0, -1.0, f32::NAN, f32::INFINITY] {
            style.aspect_ratio = Some(invalid);
            assert!(!floor(&style, known, false));
        }
    }

    #[test]
    fn class58_transfer_uses_the_sizing_box_and_the_stronger_minimum() {
        let adjustment = Size {
            width: 20.0,
            height: 6.0,
        };
        let r = Ratio(2.0);
        assert_eq!(transfer(AbsoluteAxis::Vertical, 80.0, r, adjustment), 36.0);
        assert_eq!(transfer(AbsoluteAxis::Horizontal, 36.0, r, adjustment), 80.0);
        let min = Size {
            width: None,
            height: Some(50.0),
        };
        let max = Size {
            width: None,
            height: Some(20.0),
        };
        let mut size = Size {
            width: Dimension::auto(),
            height: Dimension::auto(),
        };
        let (lo, hi) = transferred_min_max(min, max, Some(r), size);
        assert_eq!((lo.width, hi.width), (Some(100.0), Some(100.0)));
        size.width = Dimension::length(60.0);
        let (lo, hi) = transferred_min_max(min, max, Some(r), size);
        assert_eq!((lo.width, hi.width), (None, None));
        assert_eq!((lo.height, hi.height), (Some(50.0), Some(20.0)));
    }
}
