//! Contour loader examples.

use crate::effects::*;
use crate::gallery::{example, page_frame};
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

/// Build the page.
pub fn render() -> Element {
    page_frame(
        "Contour loader",
        "Trace slow contour lines behind a delayed loading caption.",
        [
            example(
                "Preview",
                contour_loader(
                    ContourLoaderProps::default()
                        .delay_ms(0)
                        .label("Surveying the terrain".into())
                        .levels(10),
                ),
            ),
            example(
                "Alternate state",
                contour_loader(
                    ContourLoaderProps::default()
                        .delay_ms(0)
                        .paused(gui::Bind::default_value(true))
                        .index_every(0)
                        .label("Map paused".into()),
                ),
            ),
        ],
    )
    .into_element()
}

/// Capture the preview and its settled state.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    crate::gallery::click_named(s, "contour-loader-pause")?;
    s.wait(std::time::Duration::from_millis(300));
    s.frame("settled").map(|_| ())
}
