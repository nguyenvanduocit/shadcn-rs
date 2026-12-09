//! Threshold reveal examples.

use crate::effects::*;
use crate::gallery::{example, page_frame};
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

/// Build the page.
pub fn render() -> Element {
    page_frame(
        "Threshold reveal",
        "Develop a decoded picture from its ink or light tones.",
        [
            example(
                "Preview",
                threshold_reveal(
                    ThresholdRevealProps::default()
                        .image(EffectRaster::grayscale(96, 64, |x, y| {
                            0.5 + 0.45 * (x * 15.0 + y * 5.0).sin()
                        }))
                        .alt("Light through a screen".into())
                        .progress(RevealProgress::Fraction(0.64)),
                ),
            ),
            example(
                "Alternate state",
                threshold_reveal(
                    ThresholdRevealProps::default()
                        .alt("Missing photograph".into())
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
