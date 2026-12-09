//! ASCII image examples.

use crate::effects::*;
use crate::gallery::{example, page_frame};
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

/// Build the page.
pub fn render() -> Element {
    page_frame(
        "ASCII image",
        "Render image tone and edges as one accessible character grid.",
        [
            example(
                "Preview",
                ascii_image(AsciiImageProps::default().columns(52).frame(EffectImageInput::decoded(
                    EffectRaster::grayscale(72, 48, |x, y| 0.5 + 0.44 * (x * 12.0 - y * 6.0).sin()),
                    "ASCII landscape",
                ))),
            ),
            example(
                "Alternate state",
                ascii_image(
                    AsciiImageProps::default()
                        .mode(AsciiRevealMode::Luminance)
                        .renderer(AsciiImageRenderer::Canvas)
                        .columns(92)
                        .frame(EffectImageInput::decoded(
                            EffectRaster::grayscale(60, 40, |x, y| x * y),
                            "Retained ASCII grid",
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
