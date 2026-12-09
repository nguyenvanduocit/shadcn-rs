//! Prompt builder gallery.

use crate::gallery::{click_named, example, page_frame};
use crate::image_studio::{PromptBuilderProps, PromptBuilderRow, prompt_builder};
use gui::{Element, IntoElement, Scenario, ScenarioError};

/// Render the prompt builder example.
pub fn render() -> Element {
    page_frame(
        "Prompt builder",
        "Combine lighting terms into a prompt.",
        [example(
            "Prompt builder",
            prompt_builder(PromptBuilderProps::default().rows(vec![PromptBuilderRow {
                id: "light".into(),
                label: "Lighting".into(),
                options: vec!["Blue hour".into(), "Soft daylight".into()],
                placeholder: "Add a lighting term".into(),
            }])),
        )],
    )
    .into_element()
}

/// Exercise the example and capture the new state.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    click_named(s, "prompt-builder-term")?;
    s.frame("interaction")?;
    Ok(())
}
