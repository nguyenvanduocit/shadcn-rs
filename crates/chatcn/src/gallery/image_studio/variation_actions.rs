//! Variation actions gallery.

use crate::gallery::{click_named, example, page_frame};
use crate::image_studio::{VariationActionsProps, variation_actions};
use gui::{Element, IntoElement, Scenario, ScenarioError};

/// Render the variation actions example.
pub fn render() -> Element {
    page_frame(
        "Variation actions",
        "Run a generation action and inspect its acknowledgement.",
        [example(
            "Variation actions",
            variation_actions(VariationActionsProps::default().on_action(|request| request.answer.finish(Ok(())))),
        )],
    )
    .into_element()
}

/// Exercise the example and capture the new state.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    click_named(s, "variation-actions-action")?;
    s.frame("interaction")?;
    Ok(())
}
