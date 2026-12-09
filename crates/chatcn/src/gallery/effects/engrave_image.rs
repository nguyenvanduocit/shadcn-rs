//! Engrave image examples.

use crate::effects::*;
use crate::gallery::{example, page_frame};
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

/// Build the page.
pub fn render() -> Element {
    page_frame(
        "Engrave image",
        "Draw an image as shaped ink strokes and cross-hatching.",
        [
            example(
                "Preview",
                engrave_image(
                    EngraveImageProps::default()
                        .alt("Engraved eclipse".into())
                        .image(EffectRaster::grayscale(88, 60, |x, y| {
                            0.8 - 0.7 * (1.0 - ((x - 0.5).hypot(y - 0.5) * 2.3)).max(0.0)
                        }))
                        .lines(Some(55))
                        .reveal(true),
                ),
            ),
            example(
                "Alternate state",
                engrave_image(
                    EngraveImageProps::default()
                        .alt("Missing engraving".into())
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
