//! Tile flip loader examples.

use crate::effects::*;
use crate::gallery::{example, page_frame};
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

/// Build the page.
pub fn render() -> Element {
    page_frame(
        "Tile flip loader",
        "Turn tiles in a reading-order wave.",
        [
            example(
                "Preview",
                tile_flip_loader(
                    TileFlipLoaderProps::default()
                        .size(LoaderSize::Xl)
                        .grid(TileGrid::Three)
                        .delay_ms(0)
                        .label("Loading tiles".into()),
                ),
            ),
            example(
                "Alternate state",
                tile_flip_loader(
                    TileFlipLoaderProps::default()
                        .size(LoaderSize::Lg)
                        .grid(TileGrid::Four)
                        .delay_ms(0)
                        .still(true)
                        .rtl(true),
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
