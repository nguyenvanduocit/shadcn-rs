//! Interlace reveal examples.

use crate::effects::*;
use crate::gallery::{example, page_frame};
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

/// Build the page.
pub fn render() -> Element {
    page_frame(
        "Interlace reveal",
        "Bring in successive Adam7 or line-interlace passes.",
        [
            example(
                "Preview",
                interlace_reveal(
                    InterlaceRevealProps::default().reveal(
                        ImageReveal::decoded(
                            EffectRaster::grayscale(66, 44, |x, y| 0.5 + 0.45 * (x * 7.0 + y * 14.0).sin()),
                            "Interlaced portrait",
                        )
                        .at(0.55),
                    ),
                ),
            ),
            example(
                "Alternate state",
                interlace_reveal(InterlaceRevealProps::default().pattern(InterlacePattern::Lines).reveal(
                    ImageReveal::decoded(EffectRaster::grayscale(60, 40, |x, y| x * y), "Line passes").at(0.48),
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
