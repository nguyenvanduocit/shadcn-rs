//! Mosaic shuffle examples.

use crate::effects::*;
use crate::gallery::{example, page_frame};
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

/// Build the page.
pub fn render() -> Element {
    page_frame(
        "Mosaic shuffle",
        "Slide a seeded permutation of image pieces back into place.",
        [
            example(
                "Preview",
                mosaic_shuffle(MosaicShuffleProps::default().reveal(ImageReveal::decoded(
                    EffectRaster::grayscale(72, 48, |x, y| 0.4 + 0.38 * (x * 7.0 + 3.0 * y).cos()),
                    "Shuffled window mosaic",
                ))),
            ),
            example(
                "Alternate state",
                mosaic_shuffle(MosaicShuffleProps::default().seed(41).columns(6).reveal(
                    ImageReveal::decoded(EffectRaster::grayscale(60, 40, |x, y| x * y), "A rerolled mosaic").at(0.63),
                )),
            ),
        ],
    )
    .into_element()
}

/// Capture the preview and its settled state.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;

    s.wait(std::time::Duration::from_millis(680));
    s.frame("shuffling")?;
    s.wait(std::time::Duration::from_millis(1_000));
    s.frame("settled").map(|_| ())
}
