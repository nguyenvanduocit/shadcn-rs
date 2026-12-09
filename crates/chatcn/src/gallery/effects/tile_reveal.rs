//! Tile reveal examples.

use crate::effects::*;
use crate::gallery::{example, page_frame};
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

/// Build the page.
pub fn render() -> Element {
    page_frame(
        "Tile reveal",
        "Uncover decoded image tiles in a seeded order.",
        [
            example(
                "Preview",
                tile_reveal(
                    TileRevealProps::default().reveal(
                        ImageReveal::decoded(
                            EffectRaster::grayscale(64, 44, |x, y| 0.5 + 0.41 * (x * 15.0 + y * 5.0).sin()),
                            "Tiles of a coastal photo",
                        )
                        .at(0.52),
                    ),
                ),
            ),
            example(
                "Alternate state",
                tile_reveal(
                    TileRevealProps::default()
                        .columns(5)
                        .order(DissolveOrder::Center)
                        .reveal(
                            ImageReveal::decoded(EffectRaster::grayscale(60, 40, |x, y| x * y), "Center opening tiles")
                                .at(0.4),
                        ),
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
