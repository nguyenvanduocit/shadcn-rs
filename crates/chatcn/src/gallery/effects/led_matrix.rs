//! LED matrix examples.

use crate::effects::*;
use crate::gallery::{example, page_frame};
use gui::component::once;
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};
use gui::{Signal, div};
use shadcn::{ButtonSize, ButtonVariant, button};

fn status_board() -> Element {
    once::component(|| {
        let passed = Signal::new(false);
        div()
            .child(led_matrix(move || {
                LedMatrixProps::default()
                    .value(MatrixValue::Text(
                        if passed.get() { "PASSED" } else { "CHECKING" }.into(),
                    ))
                    .length(Some(10))
                    .live(true)
            }))
            .child(
                button(ButtonVariant::Outline, ButtonSize::Sm)
                    .named("led-matrix-change")
                    .child("Finish check")
                    .on_click(move |_| passed.set(!passed.get_untracked())),
            )
    })
    .into_element()
}

/// Build the page.
pub fn render() -> Element {
    page_frame(
        "LED matrix",
        "Set a readable value behind a scrolling or changing dot display.",
        [
            example("Status change", status_board()),
            example(
                "Alternate state",
                led_matrix(
                    LedMatrixProps::default()
                        .value(MatrixValue::Number(84.25))
                        .length(Some(8))
                        .shape(PixelDot::Square)
                        .size(MatrixSize::Lg),
                ),
            ),
        ],
    )
    .into_element()
}

/// Capture the preview and its settled state.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    crate::gallery::click_named(s, "led-matrix-change")?;
    s.frame("changing")?;

    s.wait(std::time::Duration::from_millis(300));
    s.frame("settled").map(|_| ())
}
