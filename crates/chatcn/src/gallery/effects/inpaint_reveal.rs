//! Inpaint reveal examples.

use crate::effects::*;
use crate::gallery::{example, page_frame};
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

/// Build the page.
pub fn render() -> Element {
    page_frame(
        "Inpaint reveal",
        "Show an edit developing inside its selection without changing the surroundings.",
        [
            example(
                "Preview",
                inpaint_reveal(
                    InpaintRevealProps::default()
                        .original(EffectRaster::grayscale(60, 40, |x, y| {
                            0.54 + 0.4 * (x * 12.0 + y * 8.0).sin()
                        }))
                        .source_alt("The source landscape".into())
                        .mask(InpaintMask::Contours(vec![vec![
                            (0.3, 0.32),
                            (0.78, 0.36),
                            (0.66, 0.71),
                            (0.32, 0.63),
                        ]]))
                        .job(ImageGeneration {
                            alt: "Edited landscape".into(),
                            step: Some(5),
                            total_steps: Some(24),
                            ..Default::default()
                        }),
                ),
            ),
            example(
                "Alternate state",
                inpaint_reveal(
                    InpaintRevealProps::default()
                        .mask(InpaintMask::Contours(vec![vec![(0.2, 0.2), (0.8, 0.2), (0.5, 0.7)]]))
                        .job(ImageGeneration {
                            alt: "Selected region".into(),
                            status: Some(ImageGenerationStatus::Idle),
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
