//! Aspect ratio (`ui/aspect-ratio`): a full-width box whose height follows a ratio.
//!
//! The behaviour is `primitives::aspect_ratio` (reka's `AspectRatio`): the
//! box is as wide as its container and its width over the ratio tall; what
//! goes in fills it and never sizes it.

use gui::{Div, IntoElement};

/// A full-width frame whose content fills its box without sizing it.
#[must_use]
pub fn aspect_ratio(ratio: f32, content: impl IntoElement) -> Div {
    primitives::aspect_ratio::frame(ratio, content).named("aspect-ratio")
}
