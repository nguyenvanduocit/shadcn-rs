//! Dither image examples.

use crate::effects::*;
use crate::gallery::{example, page_frame};
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

/// Build the page.
pub fn render() -> Element {
    page_frame(
        "Dither image",
        "Render ordered or error-diffused ink from a decoded image.",
        [
            example(
                "Preview",
                dither_image(DitherImageProps::default().frame(EffectImageInput {
                    reveal: true,
                    ..EffectImageInput::decoded(
                        EffectRaster::grayscale(72, 48, |x, y| 0.48 + 0.45 * (x * 13.0 - y * 7.0).sin()),
                        "Dithered print",
                    )
                })),
            ),
            example(
                "Alternate state",
                dither_image(DitherImageProps::default().algorithm(ImageDither::SierraLite).frame(
                    EffectImageInput::decoded(EffectRaster::grayscale(60, 40, |x, y| x * y), "Sierra Lite print"),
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
