//! Dither progress placeholder examples.

use crate::effects::*;
use crate::gallery::{example, page_frame};
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

/// Build the page.
pub fn render() -> Element {
    page_frame(
        "Dither progress placeholder",
        "Quantize previews in discrete tone stages as a job advances.",
        [
            example(
                "Preview",
                dither_progress_placeholder(DitherProgressPlaceholderProps::default().job(ImageGeneration {
                    alt: "A poster in development".into(),
                    progress: Some(0.62),
                    ..Default::default()
                })),
            ),
            example(
                "Alternate state",
                dither_progress_placeholder(
                    DitherProgressPlaceholderProps::default()
                        .algorithm(DitherAlgorithm::Bayer4)
                        .job(ImageGeneration {
                            alt: "Coarse poster".into(),
                            progress: Some(0.12),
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
