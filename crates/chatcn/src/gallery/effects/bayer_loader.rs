//! Bayer loader examples.

use crate::effects::*;
use crate::gallery::{example, page_frame};
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

/// Build the page.
pub fn render() -> Element {
    page_frame(
        "Bayer loader",
        "Fill and empty a square in ordered-dither steps.",
        [
            example(
                "Preview",
                bayer_loader(
                    BayerLoaderProps::default()
                        .matrix(BayerMatrix::Eight)
                        .shape(PixelDot::Round)
                        .size(LoaderSize::Xl)
                        .label("Ordered dots".into()),
                ),
            ),
            example(
                "Alternate state",
                bayer_loader(
                    BayerLoaderProps::default()
                        .matrix(BayerMatrix::Four)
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
