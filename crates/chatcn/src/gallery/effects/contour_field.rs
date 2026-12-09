//! Contour field examples.

use crate::effects::*;
use crate::gallery::{example, page_frame};
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

/// Build the page.
pub fn render() -> Element {
    page_frame(
        "Contour field",
        "Trace elevation contours through a still image or drifting terrain.",
        [
            example(
                "Preview",
                contour_field(ContourFieldProps::default().seed(47).levels(16).animate(true)),
            ),
            example(
                "Alternate state",
                contour_field(
                    ContourFieldProps::default()
                        .image(EffectRaster::grayscale(32, 20, |x, y| {
                            1.0 - ((x - 0.5).hypot(y - 0.5) * 1.8).min(1.0)
                        }))
                        .levels(11),
                ),
            ),
        ],
    )
    .into_element()
}

/// Capture the preview and its settled state.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    crate::gallery::click_named(s, "contour-field-pause")?;
    s.wait(std::time::Duration::from_millis(300));
    s.frame("settled").map(|_| ())
}
