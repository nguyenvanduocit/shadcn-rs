//! Text morph examples.

use crate::effects::*;
use crate::gallery::{example, page_frame};
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

/// Build the page.
pub fn render() -> Element {
    page_frame(
        "Text morph",
        "Glide shared letters inside a reserved label slot.",
        [
            example(
                "Preview",
                text_morph(TextMorphProps::default().text("Drafting".into()).reserve(vec![
                    "Drafting".into(),
                    "Synthesizing".into(),
                    "Done".into(),
                ])),
            ),
            example(
                "Alternate state",
                text_morph(
                    TextMorphProps::default()
                        .text("جارٍ التحميل".into())
                        .align(TextMorphAlign::End),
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
