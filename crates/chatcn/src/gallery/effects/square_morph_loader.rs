//! Square morph loader examples.

use crate::effects::*;
use crate::gallery::{example, page_frame};
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

/// Build the page.
pub fn render() -> Element {
    page_frame(
        "Square morph loader",
        "Morph the model indicator through three silhouettes.",
        [
            example(
                "Preview",
                square_morph_loader(
                    SquareMorphLoaderProps::default()
                        .size(LoaderSize::Xl)
                        .delay_ms(0)
                        .label("Producing a response".into()),
                ),
            ),
            example(
                "Alternate state",
                square_morph_loader(
                    SquareMorphLoaderProps::default()
                        .size(LoaderSize::Lg)
                        .still(true)
                        .delay_ms(0),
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
