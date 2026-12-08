//! Shared prompts gallery.

use super::person;
use crate::collaboration::{SharedPrompt, SharedPromptUse, SharedPromptsProps, shared_prompts};
use crate::gallery::{example, page_frame};
use gui::{Element, Scenario, ScenarioError};

/// Render the examples.
pub fn render() -> Element {
    gui::prelude::IntoElement::into_element(gui::component::once::component(|| {
        let examples = {
            let prompts = vec![SharedPrompt {
                id: "refund".into(),
                title: "Duplicate charge reply".into(),
                body: "Write a short note to {{customer}} about the duplicate charge.".into(),
                owner: person(),
                uses: Some(214),
                shared_with: Some("Support".into()),
                ..SharedPrompt::default()
            }];
            [example(
                "Support library",
                shared_prompts(
                    SharedPromptsProps::default()
                        .prompts(prompts)
                        .default_value(Some("refund".into()))
                        .on_use(Some(gui::Callback::new(|_: SharedPromptUse| {}))),
                ),
            )]
        };
        page_frame("Shared prompts", "", examples)
    }))
}

/// Drive the gallery preview.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    crate::gallery::click_named(s, "shared-prompts-variable")?;
    s.type_text("Noor");
    s.frame("filled")?;
    Ok(())
}
