//! Halftone image examples.

use crate::effects::*;
use crate::gallery::{example, page_frame};
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

/// Build the page.
pub fn render() -> Element {
    page_frame(
        "Halftone image",
        "Sample a rotated print screen in round, square, or line marks.",
        [
            example(
                "Preview",
                halftone_image(HalftoneImageProps::default().frame(EffectImageInput {
                    reveal: true,
                    ..EffectImageInput::decoded(
                        EffectRaster::grayscale(72, 50, |x, y| 1.0 - (x - 0.60).hypot(y - 0.35).min(1.0)),
                        "Halftone profile",
                    )
                })),
            ),
            example(
                "Alternate state",
                halftone_image(
                    HalftoneImageProps::default()
                        .shape(HalftoneImageShape::Line)
                        .cell_size(10.0)
                        .frame(EffectImageInput::decoded(
                            EffectRaster::grayscale(60, 40, |x, y| x * y),
                            "Screen lines",
                        )),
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
