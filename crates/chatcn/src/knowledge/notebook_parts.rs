//! What the notebook, graph and document elements of Knowledge share: rows and columns, counts as lengths.

use gui::prelude::*;
use gui::{Div, div};

/// A row with `gap` between its children, centred across.
pub(crate) fn row(gap: f32) -> Div {
    div()
        .display(Display::Flex)
        .flex_direction(FlexDirection::Row)
        .align_items(Align::Center)
        .gap(gap)
}

/// A column with `gap` between its children.
pub(crate) fn col(gap: f32) -> Div {
    div()
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(gap)
}

/// A count as a drawn length.
pub(crate) fn fl(n: usize) -> f32 {
    f32::from(u16::try_from(n).unwrap_or(u16::MAX))
}

/// A count as a figure.
pub(crate) fn fd(n: usize) -> f64 {
    f64::from(u32::try_from(n).unwrap_or(u32::MAX))
}

/// A figure as a drawn length.
#[expect(
    clippy::as_conversions,
    clippy::cast_possible_truncation,
    reason = "a figure narrowed to a drawn length"
)]
pub(crate) fn narrow(x: f64) -> f32 {
    x as f32
}
