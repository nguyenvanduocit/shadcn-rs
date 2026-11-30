//! A box whose height follows its width (reka's `AspectRatio`).
//!
//! The box is as wide as its container and as tall as that width over the
//! ratio, 1 unless the caller says otherwise (`AspectRatio/AspectRatio.vue:22-24`,
//! `:40-41`). Its content fills it and does not size it: content larger
//! than the box overflows it, neither pushing it taller nor clipped
//! (`:40-49`). reka gets there with a `padding-bottom` percentage and an
//! absolutely placed child; here a CSS ratio container owns its size and an inset layer holds its content (ADR-0027, Aspect ratio).
//! It has nothing to tell assistive technology.

use gui::prelude::*;
use gui::{Div, IntoElement, div};

/// The default ratio of width to height.
pub const RATIO: f32 = 1.0;

/// A full-width box whose content fills it without contributing to its height.
#[must_use]
pub fn frame(ratio: f32, content: impl IntoElement) -> Div {
    div()
        .position(Position::Relative)
        .width(pct(100.0))
        .aspect_ratio(ratio)
        .child(
            div()
                .named("aspect-ratio-content")
                .position(Position::Absolute)
                .top(0.0)
                .right(0.0)
                .bottom(0.0)
                .left(0.0)
                .child(content),
        )
}
