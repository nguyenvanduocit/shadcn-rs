//! A small progress pie: a hairline circle and a disc filled by `fraction`, drawn as two half discs turned in two
//! clipped halves, so the fill is a rotation that advances linearly (200 ms per update: progress maps to bytes).

use gui::prelude::*;
use gui::{Color, Div, div};

use crate::theme::ChatcnHandle;

/// How long the fill takes to follow an update, in seconds.
const ADVANCE: f32 = 0.2;

/// A pie `side` px wide filled by `fraction` (0 to 1), in `color`.
pub(crate) fn pie(
    c: ChatcnHandle,
    side: f32,
    fraction: impl Fn() -> f32 + Clone + 'static,
    color: impl Fn() -> Color + Clone + 'static,
) -> Div {
    let inner = (side - 4.0).max(2.0);
    let half = inner / 2.0;
    let (f1, f2) = (fraction.clone(), fraction);
    let (c1, c2) = (color.clone(), color.clone());
    let turn = |d: Div| {
        if crate::motion::reduced() {
            d
        } else {
            d.transition(Properties::TRANSFORM)
                .duration_ms(ADVANCE * 1000.0)
                .ease(Easing::Linear)
        }
    };
    let right = div()
        .position(Position::Absolute)
        .left(half)
        .top(0.0)
        .width(half)
        .height(inner)
        .overflow(Overflow::Hidden)
        .child(turn(
            div()
                .position(Position::Absolute)
                .left(-half)
                .top(0.0)
                .size(inner)
                .rotate(move || f1().clamp(0.0, 1.0).min(0.5) * 360.0)
                .child(div().width(half).height(inner).radius_left(half).background(c1)),
        ));
    let left = div()
        .position(Position::Absolute)
        .left(0.0)
        .top(0.0)
        .width(half)
        .height(inner)
        .overflow(Overflow::Hidden)
        .child(turn(
            div()
                .position(Position::Absolute)
                .left(0.0)
                .top(0.0)
                .size(inner)
                .rotate(move || (f2().clamp(0.0, 1.0) - 0.5).max(0.0) * 360.0)
                .child(
                    div()
                        .margin_left(half)
                        .width(half)
                        .height(inner)
                        .radius_right(half)
                        .background(c2),
                ),
        ));
    div()
        .aria_hidden(true)
        .size(side)
        .flex_shrink(0.0)
        .position(Position::Relative)
        .radius(side / 2.0)
        .border(1.0)
        .border_color(move || color().opacity(0.5))
        .child(
            div()
                .position(Position::Absolute)
                .left(1.0)
                .top(1.0)
                .size(inner)
                .radius(half)
                .overflow(Overflow::Hidden)
                .background(move || c.get().fill)
                .child(right)
                .child(left),
        )
}
