//! Error diffusion reveal examples.

use crate::effects::*;
use crate::gallery::{example, page_frame};
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

/// Build the page.
pub fn render() -> Element {
    page_frame(
        "Error diffusion reveal",
        "Step from a coarse error-diffused print to the finished photograph.",
        [
            example(
                "Preview",
                error_diffusion_reveal(
                    ErrorDiffusionRevealProps::default().reveal(
                        ImageReveal::decoded(
                            EffectRaster::grayscale(64, 42, |x, y| 0.48 + 0.45 * (x * 11.0 - y * 4.0).cos()),
                            "Diffused landscape",
                        )
                        .at(0.38),
                    ),
                ),
            ),
            example(
                "Alternate state",
                error_diffusion_reveal(
                    ErrorDiffusionRevealProps::default()
                        .kernel(DiffusionKernel::FloydSteinberg)
                        .steps(vec![9.0, 4.0, 2.0])
                        .reveal(
                            ImageReveal::decoded(
                                EffectRaster::grayscale(32, 32, |x, y| x * y),
                                "Floyd–Steinberg print",
                            )
                            .at(0.58),
                        ),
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
