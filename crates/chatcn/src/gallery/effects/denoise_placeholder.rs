//! Denoise placeholder examples.

use crate::effects::*;
use crate::gallery::{example, page_frame};
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

/// Build the page.
pub fn render() -> Element {
    page_frame(
        "Denoise placeholder",
        "Resolve a noisy generation preview into the finished frame.",
        [
            example(
                "Preview",
                denoise_placeholder(
                    DenoisePlaceholderProps::default()
                        .job(ImageGeneration {
                            alt: "Developing landscape".into(),
                            step: Some(18),
                            total_steps: Some(30),
                            ..Default::default()
                        })
                        .preview(EffectRaster::grayscale(64, 42, |x, y| {
                            0.5 + 0.42 * (x * 15.0 - y * 4.0).sin()
                        })),
                ),
            ),
            example(
                "Alternate state",
                denoise_placeholder(DenoisePlaceholderProps::default().job(ImageGeneration {
                    alt: "Generation failed".into(),
                    status: Some(ImageGenerationStatus::Error),
                    ..Default::default()
                })),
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
