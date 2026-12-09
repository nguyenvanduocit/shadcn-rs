//! Pixel image examples.

use crate::effects::*;
use crate::gallery::{example, page_frame};
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

/// Build the page.
pub fn render() -> Element {
    page_frame(
        "Pixel image",
        "Downsample and quantize an image into crisp cells.",
        [
            example(
                "Preview",
                pixel_image(
                    PixelImageProps::default()
                        .alt("A moon above layered hills".into())
                        .image(EffectRaster::grayscale(96, 60, |x, y| {
                            let moon = (x - 0.72).hypot(y - 0.26) < 0.13;
                            if moon {
                                1.0
                            } else if y > 0.61 + (x * 12.0).sin() * 0.12 {
                                0.18
                            } else {
                                0.52 + 0.3 * y
                            }
                        }))
                        .columns(Some(36))
                        .dither(true)
                        .reveal(true),
                ),
            ),
            example(
                "Alternate state",
                pixel_image(
                    PixelImageProps::default()
                        .alt("A missing landscape".into())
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
