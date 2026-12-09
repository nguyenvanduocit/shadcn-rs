//! Pixel grid loader examples.

use crate::effects::*;
use crate::gallery::{example, page_frame};
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

/// Build the page.
pub fn render() -> Element {
    page_frame(
        "Pixel grid loader",
        "Light a grid in a named pattern with a crisp trailing edge.",
        [
            example(
                "Preview",
                pixel_grid_loader(
                    PixelGridLoaderProps::default()
                        .pattern(LoaderPattern::Spiral)
                        .grid(6)
                        .size(LoaderSize::Xl)
                        .label("Loading matrix".into()),
                ),
            ),
            example(
                "Alternate state",
                pixel_grid_loader(
                    PixelGridLoaderProps::default()
                        .pattern(LoaderPattern::Rain)
                        .grid(7)
                        .rtl(true)
                        .still(true)
                        .size(LoaderSize::Lg),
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
