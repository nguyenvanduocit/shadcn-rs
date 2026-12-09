//! Dot matrix loader examples.

use crate::effects::*;
use crate::gallery::{example, page_frame};
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

/// Build the page.
pub fn render() -> Element {
    page_frame(
        "Dot matrix loader",
        "Show a scrolling label, a moving glyph, or both on an LED face.",
        [
            example(
                "Preview",
                dot_matrix_loader(
                    DotMatrixLoaderProps::default()
                        .label("Reading 12 sources".into())
                        .variant(DotMatrixVariant::Both)
                        .length(Some(10)),
                ),
            ),
            example(
                "Alternate state",
                dot_matrix_loader(
                    DotMatrixLoaderProps::default()
                        .label("Rendering".into())
                        .variant(DotMatrixVariant::Glyph)
                        .glyph(LoaderPattern::Pulse)
                        .still(true)
                        .shape(PixelDot::Square),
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
