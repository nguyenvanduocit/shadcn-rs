//! Pixelate reveal examples.

use crate::effects::*;
use crate::gallery::{example, page_frame};
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

/// Build the page.
pub fn render() -> Element {
    page_frame(
        "Pixelate reveal",
        "Refine a photograph through discrete block sizes.",
        [
            example(
                "Preview",
                pixelate_reveal(
                    PixelateRevealProps::default().reveal(
                        ImageReveal::decoded(
                            EffectRaster::grayscale(
                                70,
                                48,
                                |x, y| if y > 0.55 + 0.2 * (x * 5.0).sin() { 0.22 } else { 0.82 },
                            ),
                            "Mountains in coarse pixels",
                        )
                        .at(0.33),
                    ),
                ),
            ),
            example(
                "Alternate state",
                pixelate_reveal(PixelateRevealProps::default().steps(vec![24.0, 8.0, 1.0]).reveal(
                    ImageReveal::decoded(EffectRaster::grayscale(80, 54, |x, y| x * y), "Fine pixels").at(0.86),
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
