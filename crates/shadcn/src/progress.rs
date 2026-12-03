//! Progress (`ui/progress`): a bar filled to a percentage. Its semantics
//! (a `progressbar` with its value and percentage, an invalid value read as
//! indeterminate) are `primitives::progress`'s; this module draws it.

use gui::prelude::*;
use gui::style::Calc;
use gui::{Div, div};
use primitives::progress::{DEFAULT_MAX, Progress, ProgressText};

use crate::design::use_design;
use crate::theme::{ColorRole, Tone, use_theme};

/// A bar filled to `value` percent (0–100; reka's `modelValue`); a value
/// outside that is read as indeterminate, and reported.
#[must_use]
#[track_caller]
pub fn progress<M>(value: impl gui::value::IntoValue<f32, M>) -> Div {
    let t = use_theme();
    let design = use_design();
    let value = value.into_value();
    let bar = move || {
        let raw = match &value {
            gui::value::Value::Fixed(value) => *value,
            gui::value::Value::Bound(read) => read(),
        };
        Progress::new(Some(f64::from(raw)), DEFAULT_MAX)
    };
    let range = bar.clone();
    // Full width, slid left by `100 - value` percent inside the clipping root,
    // so a new value slides it there (`transition-all`).
    gui::stack(|lay| {
        lay.matching(
            div()
                .named("progress-indicator")
                .background(t.bind_ink(Tone::role(ColorRole::Primary)))
                .height(pct(100.0))
                .width(pct(100.0))
                .transition(Properties::ALL)
                .translate_x(move || Calc::fraction(fraction(bar().fraction()) - 1.0)),
        );
    })
    .role(gui::Role::ProgressIndicator)
    .aria_value_range(move || range().range(ProgressText::default()))
    .named("progress")
    .background(t.bind_ink(Tone::role(ColorRole::Muted)))
    .height(move || design.progress().height)
    .width(pct(100.0))
    .overflow(Overflow::Hidden)
    .radius(move || t.corner(design.corners().indicator))
}

/// A fraction of the bar as layout takes it.
#[expect(clippy::as_conversions, reason = "a fraction in 0..=1; `as` rounds to nearest")]
fn fraction(v: f64) -> f32 {
    v as f32
}
