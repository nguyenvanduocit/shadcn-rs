//! A leaf's layout: Taffy 0.15.1's `compute_leaf_layout`, ported step for
//! step, with two differences.
//!
//! - **The measure gives baselines** ([`Measured`]): text has a first and a
//!   last baseline, which baseline alignment in flexbox, grid and block
//!   reads from the leaf's final layout. Taffy's leaf has none, so a
//!   paragraph aligned by its baseline was aligned by its bottom edge.
//! - **`aspect-ratio` as css-sizing-4 §5 has it.** Taffy ends with
//!   `height = max(height, width / ratio)` whatever the height was, so a
//!   leaf whose width and height are both definite (`width: 120px; height:
//!   40px; aspect-ratio: 1`, or one a flex or grid container sized both
//!   ways) still took its height from the ratio in its final layout, though
//!   its size probe, answered early, did not. Here a ratio sizes an axis
//!   only when that axis is not definite and the other is (or neither is:
//!   the height then follows the width the content gave), in the box
//!   `box-sizing` names; the result is the larger of that and the
//!   content's size in the axis (its automatic minimum, which a scroll
//!   container and a replaced element do not have), clamped by the axis's
//!   min and max.

#[cfg(any(test, feature = "testing"))]
use taffy::LayoutInput;
use taffy::{
    AvailableSpace, Baselines, BoxSizing, CollapsibleMarginSet, CoreStyle, LayoutOutput, MaybeMath, Overflow, Rect,
    RunMode, Size, SizingMode,
};

use super::ratio::{Transfer, leaf_limits, of};

/// What a leaf's measure found: its content size, and its baselines from
/// the top of its content box.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Measured {
    /// Measured content-box dimensions in logical pixels.
    pub size: Size<f32>,
    /// Distances from the content-box top to the measured baselines.
    pub baselines: Baselines,
}

impl Measured {
    /// A content size with no baselines (a box aligned by its baseline then
    /// uses its edge).
    #[must_use]
    pub const fn size(size: Size<f32>) -> Self {
        Self {
            size,
            baselines: Baselines::NONE,
        }
    }
}

impl From<Size<f32>> for Measured {
    fn from(size: Size<f32>) -> Self {
        Self::size(size)
    }
}

/// Lay a leaf out for `inputs`: `measure` gets the known content size and
/// the space available to the content box, as Taffy's measure function
/// does; `replaced` says it is a replaced element (an image), whose size in
/// an axis its aspect ratio decides has no content-based minimum.
#[cfg(any(test, feature = "testing"))]
pub fn compute(
    inputs: LayoutInput,
    style: &impl CoreStyle,
    calc: fn(*const (), f32) -> f32,
    replaced: bool,
    measure: impl FnMut(Size<Option<f32>>, Size<AvailableSpace>) -> Measured,
) -> LayoutOutput {
    let mut content = Rect::ZERO;
    compute_recording(
        super::In::new(super::domain::Asked::admit(inputs), &std::cell::Cell::default()),
        &super::ratio::StyleView::taffy(style),
        super::MeasureReads::ALL,
        calc,
        replaced,
        &mut content,
        measure,
    )
}

/// A typed line can stretch a placed leaf without another measure. Keep its
/// content edges separate so the line can union them with the final padding box.
#[expect(clippy::arithmetic_side_effects, reason = "f32 layout arithmetic")]
pub(super) fn compute_recording(
    inputs: super::In<'_>,
    style: &super::ratio::StyleView<impl CoreStyle>,
    reads: super::MeasureReads,
    calc: fn(*const (), f32) -> f32,
    replaced: bool,
    content: &mut Rect<f32>,
    mut measure: impl FnMut(Size<Option<f32>>, Size<AvailableSpace>) -> Measured,
) -> LayoutOutput {
    let known_dimensions = inputs.known();

    let sizing_mode = inputs.sizing_mode();
    let run_mode = inputs.run_mode();

    // Percentage padding and border resolve against the inline size on both axes.
    let padding = inputs.edges(style.padding(), calc);
    let border = inputs.edges(style.border(), calc);
    let padding_border = padding + border;
    let pb_sum = padding_border.sum_axes();
    let box_sizing_adjustment = if style.box_sizing() == BoxSizing::ContentBox {
        pb_sum
    } else {
        Size::ZERO
    };

    // CSS Sizing 3 §5.2.2, a compressible replaced element: in its
    // min-content width a percentage width or maximum of a containing block
    // with no width yet is zero. The boxes that hug an image can then
    // shrink, and the image with them, whatever length its width has.
    let open =
        (replaced && known_dimensions.width.is_none() && inputs.width() == AvailableSpace::MinContent).then_some(0.0);

    // A content probe ignores the preferred size. Only an intrinsic
    // inline size accepts transferred limits. A known block size gives
    // a preferred width whose automatic minimum can exceed that transfer.
    let set = match sizing_mode {
        SizingMode::ContentSize => known_dimensions,
        SizingMode::InherentSize => known_dimensions.or(inputs
            .resolve_over(style.size(), open, calc)
            .maybe_add(box_sizing_adjustment)),
    };
    let preferred = of(style);
    let limits = if sizing_mode == SizingMode::InherentSize || preferred.is_some() {
        leaf_limits(
            style,
            preferred.filter(|_| set == Size::NONE),
            inputs.resolve_min(style.min_size(), calc),
            inputs.resolve_over(style.max_size().map(taffy::Dimension::from), open, calc),
            box_sizing_adjustment,
        )
    } else {
        (Size::NONE, Size::NONE)
    };
    let (node_min_size, node_max_size) = if sizing_mode == SizingMode::InherentSize || set == Size::NONE {
        limits
    } else {
        (Size::NONE, Size::NONE)
    };
    let resolve = |known| {
        Transfer::find(
            style,
            preferred?,
            (known, sizing_mode),
            box_sizing_adjustment,
            limits,
            pb_sum,
            replaced,
        )
    };
    let ratio = resolve(set);
    let node_size = ratio.map_or(set, |r| r.set(set, r.size));
    let is_scroll_container = style.overflow().x.is_scroll_container() || style.overflow().y.is_scroll_container();

    // A box that scrolls on one axis reserves its scrollbar on the other.
    let scrollbar_gutter = style.overflow().transpose().map(|overflow| match overflow {
        Overflow::Scroll => style.scrollbar_width(),
        _ => 0.0,
    });
    let mut content_box_inset = padding_border;
    content_box_inset.right += scrollbar_gutter.x;
    content_box_inset.bottom += scrollbar_gutter.y;

    let has_styles_preventing_being_collapsed_through = !style.is_block()
        || is_scroll_container
        || style.position().is_out_of_flow()
        || style.contain().establishes_independent_formatting_context()
        || padding.top > 0.0
        || padding.bottom > 0.0
        || border.top > 0.0
        || border.bottom > 0.0
        || matches!(node_size.height, Some(h) if h > 0.0)
        || matches!(node_min_size.height, Some(h) if h > 0.0);

    // Both sizes known, and the content cannot make either larger: a size
    // probe needs no measure.
    if run_mode == RunMode::ComputeSize
        && !inputs.wants_baselines()
        && has_styles_preventing_being_collapsed_through
        && !ratio.is_some_and(|r| r.content_minimum)
        && let Size {
            width: Some(width),
            height: Some(height),
        } = node_size
    {
        let size = Size { width, height }
            .maybe_clamp(node_min_size, node_max_size)
            .maybe_max(padding_border.sum_axes().map(Some));
        return LayoutOutput {
            size,
            scrollable_overflow_rect: Rect::ZERO,
            baselines: Baselines::NONE,
            top_margin: CollapsibleMarginSet::ZERO,
            bottom_margin: CollapsibleMarginSet::ZERO,
            margins_can_collapse_through: false,
            oof_candidates: taffy::OofCandidates::NONE,
            oof_positioning_area: None,
        };
    }

    // A width the ratio decides is at least the content's min-content width.
    let node_size = match node_size {
        Size {
            width: Some(width),
            height: Some(height),
        } if ratio.is_some_and(|r| r.axis == taffy::AbsoluteAxis::Horizontal && r.content_minimum) => {
            let height = height.maybe_clamp(node_min_size.height, node_max_size.height);
            let content_height = height - content_box_inset.vertical_axis_sum();
            let min_content = measure(
                Size {
                    width: None,
                    height: Some(content_height),
                },
                Size {
                    width: AvailableSpace::MinContent,
                    height: AvailableSpace::Definite(content_height),
                },
            );
            Size {
                width: Some(ratio.map_or(width, |r| {
                    r.settle(min_content.size.width + content_box_inset.horizontal_axis_sum())
                })),
                height: Some(height),
            }
        }
        other => other,
    };

    // The space the content box has.
    let available_space = Size {
        width: known_dimensions
            .width
            .map(AvailableSpace::from)
            .unwrap_or(inputs.width())
            .maybe_set(known_dimensions.width)
            .maybe_set(node_size.width)
            .map_definite_value(|size| {
                size.maybe_clamp(node_min_size.width, node_max_size.width) - content_box_inset.horizontal_axis_sum()
            }),
        height: known_dimensions
            .height
            .map(AvailableSpace::from)
            .unwrap_or_else(|| {
                if reads.available_height
                    || reads.width_reads_height
                    || (inputs.wants_baselines() && reads.baseline_reads_height)
                {
                    inputs.available_height()
                } else {
                    AvailableSpace::MaxContent
                }
            })
            .maybe_set(known_dimensions.height)
            .maybe_set(node_size.height)
            .map_definite_value(|size| {
                size.maybe_clamp(node_min_size.height, node_max_size.height) - content_box_inset.vertical_axis_sum()
            }),
    };

    // Both questions shape the same content. A known dimension outside
    // the leaf includes its insets. Inside it, the resolved space already
    // accounts for those insets and the box's min/max constraints.
    let known_content = known_dimensions.zip_map(available_space, |k, space| k.and(space.into_option()));
    let measured = measure(known_content, available_space);
    let measured_size = measured.size;
    let content_size = measured_size + content_box_inset.sum_axes();
    let clamped_size = node_size
        .unwrap_or(content_size)
        .maybe_clamp(node_min_size, node_max_size);
    // A height the ratio decides follows the width the box took; the
    // content may make it taller.
    let ratio = ratio.or_else(|| resolve(super::ratio::from_content(set, clamped_size.width)));
    let height = match ratio {
        Some(r) if r.axis == taffy::AbsoluteAxis::Vertical => {
            // In a flex text box the anonymous item's cross size stretches
            // to the line. Wrapped text still contributes to overflow.
            let stretched = !style.is_block()
                && style.size().width.is_auto()
                && (sizing_mode == SizingMode::ContentSize || set.width.is_none());
            r.settle(if stretched { 0.0 } else { content_size.height })
        }
        _ => clamped_size.height,
    };
    let size = Size {
        width: clamped_size.width,
        height,
    }
    .maybe_max(padding_border.sum_axes().map(Some));

    // Intrinsic space can size the box before its min/max constraints apply.
    let final_space = (size - content_box_inset.sum_axes()).map(|v| AvailableSpace::Definite(v.max(0.0)));
    // A known dimension can force the reported size even when content
    // extends past it. Both questions need the intrinsic content height
    // for a zero-height block, where a line prevents margin collapse.
    let can_collapse =
        !has_styles_preventing_being_collapsed_through && size.height == 0.0 && measured_size.height == 0.0;
    let overflow_size = if (run_mode == RunMode::PerformLayout || can_collapse)
        && (known_content != Size::NONE || available_space != final_space)
    {
        measure(Size::NONE, final_space).size
    } else {
        measured_size
    };

    // A scroll container's own end padding is part of its scrollable
    // overflow; another box's is not.
    let content_rect = {
        let is_rtl = style.direction().is_rtl();
        let start_padding = if is_rtl { padding.right } else { padding.left };
        let end_padding = if is_rtl { padding.left } else { padding.right };
        Rect {
            left: 0.0,
            right: start_padding + overflow_size.width + if is_scroll_container { end_padding } else { 0.0 },
            top: 0.0,
            bottom: padding.top + overflow_size.height + if is_scroll_container { padding.bottom } else { 0.0 },
        }
    };

    if run_mode == RunMode::PerformLayout {
        *content = content_rect;
    }
    let scrollable_overflow_rect = cover_padding_box(content_rect, size, border, scrollbar_gutter.into());

    // Baselines from the top of the border box.
    let mut top = padding_border.top;
    if reads.centred {
        top += (size.height - content_box_inset.vertical_axis_sum() - measured_size.height) / 2.0;
    }
    let baselines = Baselines {
        first: measured.baselines.first.map(|b| b + top),
        last: measured.baselines.last.map(|b| b + top),
    };

    LayoutOutput {
        size,
        scrollable_overflow_rect,
        baselines,
        top_margin: CollapsibleMarginSet::ZERO,
        bottom_margin: CollapsibleMarginSet::ZERO,
        margins_can_collapse_through: can_collapse && overflow_size.height == 0.0,
        oof_candidates: taffy::OofCandidates::NONE,
        oof_positioning_area: None,
    }
}

#[expect(clippy::arithmetic_side_effects, reason = "f32 layout arithmetic")]
pub(super) fn cover_padding_box(
    mut content: Rect<f32>,
    size: Size<f32>,
    border: Rect<f32>,
    gutter: Size<f32>,
) -> Rect<f32> {
    let port = size - border.sum_axes() - gutter;
    content.right = content.right.max(port.width);
    content.bottom = content.bottom.max(port.height);
    content
}

#[cfg(test)]
mod tests {
    use taffy::prelude::{length, percent};
    use taffy::{Line, RequestedAxis};

    use super::*;

    type Style = taffy::Style<String>;

    fn input(run_mode: RunMode, known: Size<Option<f32>>) -> LayoutInput {
        LayoutInput {
            run_mode,
            sizing_mode: SizingMode::InherentSize,
            axis: RequestedAxis::Both,
            known_dimensions: known,
            known_dimensions_are_definite: Size {
                width: true,
                height: true,
            },
            parent_size: Size {
                width: Some(400.0),
                height: Some(600.0),
            },
            available_space: Size {
                width: AvailableSpace::Definite(400.0),
                height: AvailableSpace::Definite(600.0),
            },
            vertical_margins_are_collapsible: Line::FALSE,
        }
    }

    /// Text-like content: `height` tall at any width, baseline 18 px down.
    fn content(height: f32) -> impl FnMut(Size<Option<f32>>, Size<AvailableSpace>) -> Measured {
        move |_, _| Measured {
            size: Size { width: 30.0, height },
            baselines: Baselines {
                first: Some(18.0),
                last: Some(height - 6.0),
            },
        }
    }

    fn lay_out(style: &Style, run_mode: RunMode, known: Size<Option<f32>>, height: f32) -> LayoutOutput {
        compute(input(run_mode, known), style, |_, _| 0.0, false, content(height))
    }

    // A measure can accept the assigned height even though its text
    // extends below it. The content edges must include the excess.
    #[test]
    fn a_known_content_height_does_not_cap_scrollable_overflow() {
        let style = Style {
            display: taffy::Display::Block,
            ..Style::default()
        };
        let ask = |mode, height| {
            compute(
                input(
                    mode,
                    Size {
                        width: Some(50.0),
                        height: Some(height),
                    },
                ),
                &style,
                |_, _| 0.0,
                false,
                |given, _| {
                    Measured::size(Size {
                        width: given.width.unwrap_or(50.0),
                        height: given.height.unwrap_or(90.0),
                    })
                },
            )
        };
        let out = ask(RunMode::PerformLayout, 20.0);
        assert_eq!(out.size.height, 20.0);
        assert_eq!(out.scrollable_overflow_rect.bottom, 90.0);
        for mode in [RunMode::ComputeSize, RunMode::PerformLayout] {
            assert!(!ask(mode, 0.0).margins_can_collapse_through);
        }
    }

    #[test]
    fn a_box_sized_both_ways_ignores_its_aspect_ratio() {
        // `width: 120px; height: 40px; aspect-ratio: 1`: 120x40 in Chrome.
        let style = Style {
            size: Size {
                width: length(120.0),
                height: length(40.0),
            },
            ..super::super::ratio::test_style(Style::default(), 1.0)
        };
        for mode in [RunMode::ComputeSize, RunMode::PerformLayout] {
            let out = lay_out(&style, mode, Size::NONE, 24.0);
            assert_eq!(
                out.size,
                Size {
                    width: 120.0,
                    height: 40.0
                },
                "{mode:?}"
            );
        }
        // Sized both ways by its container (a flex item, a stretched grid cell).
        let out = lay_out(
            &Style {
                ..super::super::ratio::test_style(Style::default(), 1.0)
            },
            RunMode::PerformLayout,
            Size {
                width: Some(120.0),
                height: Some(40.0),
            },
            24.0,
        );
        assert_eq!(
            out.size,
            Size {
                width: 120.0,
                height: 40.0
            }
        );
    }

    #[test]
    fn a_ratio_height_is_at_least_the_content_unless_it_scrolls() {
        let mut style = Style {
            ..super::super::ratio::test_style(Style::default(), 4.0)
        };
        let known = Size {
            width: Some(100.0),
            height: None,
        };
        // The content is shorter: the ratio's 25 px.
        assert_eq!(lay_out(&style, RunMode::PerformLayout, known, 20.0).size.height, 25.0);
        // Taller: the content's, in a probe and a final layout alike.
        assert_eq!(lay_out(&style, RunMode::ComputeSize, known, 72.0).size.height, 72.0);
        assert_eq!(lay_out(&style, RunMode::PerformLayout, known, 72.0).size.height, 72.0);
        // A scroll container has no content-based minimum.
        style.overflow = taffy::Point {
            x: Overflow::Hidden,
            y: Overflow::Hidden,
        };
        assert_eq!(lay_out(&style, RunMode::PerformLayout, known, 72.0).size.height, 25.0);
        // Nor a replaced element.
        let plain = Style {
            ..super::super::ratio::test_style(Style::default(), 4.0)
        };
        let image = compute(
            input(RunMode::PerformLayout, known),
            &plain,
            |_, _| 0.0,
            true,
            content(72.0),
        );
        assert_eq!(image.size.height, 25.0);
    }

    #[test]
    fn class58_leaf_explicit_minimum_disables_the_content_floor_on_either_axis() {
        let style = Style {
            min_size: Size {
                width: length(0.0),
                height: length(0.0),
            },
            ..super::super::ratio::test_style(Style::default(), 1.0)
        };
        for known in [
            Size {
                width: Some(20.0),
                height: None,
            },
            Size {
                width: None,
                height: Some(20.0),
            },
        ] {
            let size = lay_out(&style, RunMode::PerformLayout, known, 72.0).size;
            assert_eq!((size.width, size.height), (20.0, 20.0));
        }
    }

    #[test]
    fn the_ratio_starts_from_the_clamped_size_and_clamps_its_result() {
        // `width: 200px; max-width: 100px; aspect-ratio: 1`: 100x100 in Chrome.
        let style = Style {
            size: Size {
                width: length(200.0),
                height: taffy::Dimension::auto(),
            },
            max_size: Size {
                width: length(100.0),
                height: taffy::LengthPercentageAuto::auto(),
            },
            ..super::super::ratio::test_style(Style::default(), 1.0)
        };
        let out = lay_out(&style, RunMode::PerformLayout, Size::NONE, 0.0);
        assert_eq!(
            out.size,
            Size {
                width: 100.0,
                height: 100.0
            }
        );
        // `width: 50%; aspect-ratio: 2; max-height: 30px`: the height is clamped.
        let style = Style {
            size: Size {
                width: percent(0.5),
                height: taffy::Dimension::auto(),
            },
            max_size: Size {
                width: taffy::LengthPercentageAuto::auto(),
                height: length(30.0),
            },
            ..super::super::ratio::test_style(Style::default(), 2.0)
        };
        let out = lay_out(&style, RunMode::PerformLayout, Size::NONE, 0.0);
        assert_eq!(
            out.size,
            Size {
                width: 200.0,
                height: 30.0
            }
        );
    }

    #[test]
    fn class58_transferred_max_cannot_cap_a_words_minimum() {
        let mut style = super::super::ratio::test_style(Style::default(), 1.0);
        style.size.height = length(24.0);
        style.max_size.height = length(24.0);
        let width = |s: &Style| lay_out(s, RunMode::PerformLayout, Size::NONE, 24.0).size.width;
        assert_eq!(width(&style), 30.0);
        style.max_size.width = length(26.0);
        assert_eq!(width(&style), 26.0);
    }

    #[test]
    fn a_ratio_width_is_at_least_the_min_content_width() {
        // `height: 24px; aspect-ratio: 1` around a 30 px word: 30 wide.
        let style = Style {
            size: Size {
                width: taffy::Dimension::auto(),
                height: length(24.0),
            },
            ..super::super::ratio::test_style(Style::default(), 1.0)
        };
        let out = lay_out(&style, RunMode::PerformLayout, Size::NONE, 24.0);
        assert_eq!(
            out.size,
            Size {
                width: 30.0,
                height: 24.0
            }
        );
        let wide = Style {
            ..super::super::ratio::test_style(style, 2.0)
        };
        assert_eq!(
            lay_out(&wide, RunMode::PerformLayout, Size::NONE, 24.0).size.width,
            48.0
        );
    }

    #[test]
    fn baselines_are_from_the_top_of_the_border_box() {
        let style = Style {
            padding: taffy::Rect {
                top: length(10.0),
                ..taffy::Rect::zero()
            },
            border: taffy::Rect {
                top: length(2.0),
                ..taffy::Rect::zero()
            },
            ..Style::default()
        };
        let out = lay_out(&style, RunMode::PerformLayout, Size::NONE, 48.0);
        assert_eq!(out.baselines.first, Some(30.0));
        assert_eq!(out.baselines.last, Some(54.0));
    }
}
