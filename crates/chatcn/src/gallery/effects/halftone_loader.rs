//! Halftone loader examples.

use crate::effects::*;
use crate::gallery::{example, page_frame};
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

/// Build the page.
pub fn render() -> Element {
    page_frame(
        "Halftone loader",
        "Animate an ordered screen of halftone dots.",
        [
            example(
                "Preview",
                halftone_loader(
                    HalftoneLoaderProps::default()
                        .delay_ms(0)
                        .mode(HalftoneMode::Pulse)
                        .label("Developing a print".into()),
                ),
            ),
            example(
                "Alternate state",
                halftone_loader(
                    HalftoneLoaderProps::default()
                        .delay_ms(0)
                        .mode(HalftoneMode::Drift)
                        .angle(18.0)
                        .paused(gui::Bind::default_value(true)),
                ),
            ),
        ],
    )
    .into_element()
}

/// Capture the preview and its settled state.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    crate::gallery::click_named(s, "halftone-loader-pause")?;
    s.wait(std::time::Duration::from_millis(300));
    s.frame("settled").map(|_| ())
}
