//! Dissolve transition examples.

use crate::effects::*;
use crate::gallery::{example, page_frame};
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

/// Build the page.
pub fn render() -> Element {
    page_frame(
        "Dissolve transition",
        "Replace a decoded image through a stable spatial pattern.",
        [
            example(
                "Preview",
                dissolve_transition(
                    DissolveTransitionProps::default()
                        .alt("A reflected tower".into())
                        .image(EffectRaster::grayscale(64, 64, |x, y| {
                            0.5 + 0.45 * (x * 9.0 - y * 16.0).cos()
                        }))
                        .appear(true),
                ),
            ),
            example(
                "Alternate state",
                dissolve_transition(
                    DissolveTransitionProps::default()
                        .alt("Unavailable variation".into())
                        .status(EffectImageStatus::Error),
                ),
            ),
        ],
    )
    .into_element()
}

/// Capture the preview and its settled state.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;

    s.wait(std::time::Duration::from_millis(300));
    s.frame("settled").map(|_| ())
}
