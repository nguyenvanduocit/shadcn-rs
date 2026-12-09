//! Dither field examples.

use crate::effects::*;
use crate::gallery::{example, page_frame};
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

/// Build the page.
pub fn render() -> Element {
    page_frame(
        "Dither field",
        "Draw a pausable field of thresholded waves or pointer-centered ripples.",
        [
            example(
                "Preview",
                dither_field(
                    DitherFieldProps::default()
                        .mode(DitherFieldMode::Ripple)
                        .label("Pointer ripple field".into())
                        .paper(Some(gui::Color::TRANSPARENT)),
                ),
            ),
            example(
                "Alternate state",
                dither_field(
                    DitherFieldProps::default()
                        .mode(DitherFieldMode::Simplex)
                        .paused(gui::Bind::default_value(true))
                        .density(0.64),
                ),
            ),
        ],
    )
    .into_element()
}

/// Capture the preview and its settled state.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    crate::gallery::click_named(s, "dither-field-pause")?;
    s.wait(std::time::Duration::from_millis(300));
    s.frame("settled").map(|_| ())
}
