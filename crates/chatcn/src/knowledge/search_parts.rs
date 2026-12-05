//! Helpers the Knowledge search and grounding elements share: a drawn dotted rule under text and hatching over a
//! segment, since a gui text decoration is solid and in the text's own colour.

use gui::prelude::*;
use gui::{Bounds, Color, Div, div};

/// A dotted rule along the bottom edge of the node's box: a claim to check.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct DottedRule {
    pub(crate) color: Color,
}

impl gui::chunk::Picture for DottedRule {
    fn draw(&self, area: Bounds, _scale: f32, _key: u64, out: &mut Vec<gui::scene::Item>) {
        if area.width <= 0.0 {
            return;
        }
        let y = area.height - 1.0;
        let mut b = gui::Path::builder();
        let mut x = 1.0;
        while x < area.width {
            b = b.move_to(x, y).line_to(x + 0.01, y);
            x += 3.0;
        }
        out.push(gui::scene::Item::Path {
            origin: (area.x, area.y),
            path: b.build(),
            style: gui::PathStyle::stroke(gui::scene::Gradient::Solid(self.color), gui::Stroke::round(1.5)),
        });
    }
}

/// Diagonal hatching across the node's box: a segment with no source, readable in grayscale.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Hatch {
    pub(crate) color: Color,
}

impl gui::chunk::Picture for Hatch {
    fn draw(&self, area: Bounds, _scale: f32, _key: u64, out: &mut Vec<gui::scene::Item>) {
        let (w, h) = (area.width, area.height);
        if w <= 0.0 || h <= 0.0 {
            return;
        }
        let mut b = gui::Path::builder();
        let mut x = -h;
        while x < w {
            // Each stripe clipped to the box by hand: from (x, h) up to (x + h, 0).
            let (x0, y0) = if x < 0.0 { (0.0, h + x) } else { (x, h) };
            let (x1, y1) = if x + h > w { (w, h - (w - x)) } else { (x + h, 0.0) };
            b = b.move_to(x0, y0).line_to(x1, y1);
            x += 4.0;
        }
        out.push(gui::scene::Item::Path {
            origin: (area.x, area.y),
            path: b.build(),
            style: gui::PathStyle::stroke(gui::scene::Gradient::Solid(self.color), gui::Stroke::new(1.0)),
        });
    }
}

/// A node drawing `picture` over its parent's box (which must be positioned), hidden from readers and the pointer.
pub(crate) fn overlay<P: gui::chunk::Picture>(picture: impl Fn() -> P + 'static) -> Div {
    div()
        .position(Position::Absolute)
        .inset(0.0)
        .aria_hidden(true)
        .pass_through()
        .child(
            gui::drawing(move || gui::chunk::Drawing::new(picture()))
                .position(Position::Absolute)
                .inset(0.0),
        )
}

/// A whole percentage of `part` over `whole`, `None` when there is no whole.
pub(crate) fn percent(part: f64, whole: f64) -> Option<i64> {
    if whole <= 0.0 || !part.is_finite() || !whole.is_finite() {
        return None;
    }
    Some(round(part / whole * 100.0))
}

/// `v` rounded to the nearest whole number, saturating.
#[expect(
    clippy::cast_possible_truncation,
    clippy::as_conversions,
    reason = "a rounded, saturated count for display"
)]
pub(crate) fn round(v: f64) -> i64 {
    if v.is_nan() { 0 } else { v.round() as i64 }
}
