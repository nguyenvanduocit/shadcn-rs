//! Separator (`ui/separator`): a 1px rule, decorative as shadcn-vue's is
//! by default (`primitives::separator`: nothing to a screen reader).

use gui::prelude::*;
use gui::{Axis, Div, div};
use primitives::separator::Separator;

use crate::theme::{ColorRole, Tone, use_theme};

/// Chooses which axis the dividing line spans.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Orientation {
    /// Uses the horizontal axis for layout.
    #[default]
    Horizontal,
    /// Uses the vertical axis for layout.
    Vertical,
}

impl Orientation {
    /// The axis it runs along.
    #[must_use]
    pub const fn axis(self) -> Axis {
        match self {
            Self::Horizontal => Axis::Horizontal,
            Self::Vertical => Axis::Vertical,
        }
    }
}

/// Draws a horizontal or vertical rule using the theme’s border colour.
#[must_use]
pub fn separator(orientation: Orientation) -> Div {
    let t = use_theme();
    let d = Separator::new(orientation.axis(), true).apply(div().named("separator"));
    let d = d.background(t.bind_ink(Tone::role(ColorRole::Border))).flex_shrink(0.0);
    match orientation {
        Orientation::Horizontal => d.height(1.0).width(pct(100.0)),
        Orientation::Vertical => d.height(pct(100.0)).width(1.0),
    }
}
