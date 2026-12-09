//! Text scramble examples.

use crate::effects::*;
use crate::gallery::{example, page_frame};
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

/// Build the page.
pub fn render() -> Element {
    page_frame(
        "Text scramble",
        "Decode a heading into its final letters.",
        [
            example(
                "Preview",
                text_scramble(
                    TextScrambleProps::default()
                        .text("Release notes · Week 44".into())
                        .element(ScrambleElement::H2),
                ),
            ),
            example(
                "Alternate state",
                text_scramble(
                    TextScrambleProps::default()
                        .text("LINK ESTABLISHED".into())
                        .glyphs(ScrambleGlyphs::Code)
                        .trigger(ScrambleTrigger::Hover),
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
