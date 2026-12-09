//! Halftone reveal examples.

use crate::effects::*;
use crate::gallery::{example, page_frame};
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

/// Build the page.
pub fn render() -> Element {
    page_frame(
        "Halftone reveal",
        "Grow a rotated field of ink dots from the center outward.",
        [
            example(
                "Preview",
                halftone_reveal(
                    HalftoneRevealProps::default().reveal(
                        ImageReveal::decoded(
                            EffectRaster::grayscale(72, 48, |x, y| 1.0 - (x - 0.6).hypot(y - 0.4).min(1.0)),
                            "Halftone still life",
                        )
                        .at(0.52),
                    ),
                ),
            ),
            example(
                "Alternate state",
                halftone_reveal(HalftoneRevealProps::default().angle(15.0).cell_size(11.0).reveal(
                    ImageReveal::decoded(EffectRaster::grayscale(60, 40, |x, y| x * y), "Coarse halftone").at(0.66),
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
