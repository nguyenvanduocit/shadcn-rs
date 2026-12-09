//! Denoise reveal examples.

use crate::effects::*;
use crate::gallery::{example, page_frame};
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

/// Build the page.
pub fn render() -> Element {
    page_frame(
        "Denoise reveal",
        "Clear seeded grain in sampler steps and resolve into color.",
        [
            example(
                "Preview",
                denoise_reveal(
                    DenoiseRevealProps::default().reveal(
                        ImageReveal::decoded(
                            EffectRaster::grayscale(66, 44, |x, y| 0.5 + 0.45 * (x * 6.0 + y * 14.0).sin()),
                            "Denoising a studio print",
                        )
                        .at(0.35),
                    ),
                ),
            ),
            example(
                "Alternate state",
                denoise_reveal(DenoiseRevealProps::default().steps(16).reveal(
                    ImageReveal::decoded(EffectRaster::grayscale(60, 40, |x, y| x * y), "Late sampler steps").at(0.79),
                )),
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
