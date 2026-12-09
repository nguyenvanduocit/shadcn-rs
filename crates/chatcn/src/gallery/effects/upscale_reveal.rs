//! Upscale reveal examples.

use crate::effects::*;
use crate::gallery::{example, page_frame};
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

/// Build the page.
pub fn render() -> Element {
    page_frame(
        "Upscale reveal",
        "Sweep a magnifying inspection band over an upscaled image.",
        [
            example(
                "Preview",
                upscale_reveal(
                    UpscaleRevealProps::default()
                        .job(ImageGeneration {
                            alt: "Landscape enlarged four times".into(),
                            progress: Some(0.42),
                            status: Some(ImageGenerationStatus::Generating),
                            image: EffectRaster::grayscale(60, 40, |x, y| 0.54 + 0.4 * (x * 18.0 - y * 7.0).sin()),
                            ..Default::default()
                        })
                        .source_width(Some(1024)),
                ),
            ),
            example(
                "Alternate state",
                upscale_reveal(
                    UpscaleRevealProps::default()
                        .rtl(true)
                        .factor(UpscaleFactor::Two)
                        .low_style(UpscaleLowStyle::Soft)
                        .job(ImageGeneration {
                            alt: "Finished enlargement".into(),
                            status: Some(ImageGenerationStatus::Done),
                            image: EffectRaster::grayscale(64, 42, |x, y| x * y),
                            ..Default::default()
                        }),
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
