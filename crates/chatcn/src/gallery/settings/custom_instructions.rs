//! Gallery for custom-instructions.
use crate::gallery::{click_named, example, page_frame};
use crate::settings::{CustomInstructionsProps, custom_instructions};
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};
pub(super) fn preview() -> Element {
    custom_instructions(
        CustomInstructionsProps::default()
            .suggestions(vec!["Lead with the answer.".into()])
            .on_save(|_| {}),
    )
}
/// Show this setting in the gallery.
pub fn render() -> Element {
    page_frame("Custom-instructions", "", [example("", preview())]).into_element()
}
/// Drive the example.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    click_named(s, "custom-instructions-suggestion")?;
    s.frame("changed")?;
    Ok(())
}
