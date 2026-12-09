//! Prompt history gallery.

use super::sample;
use crate::gallery::{click_named, example, page_frame};
use crate::image_studio::{PromptHistoryEntry, PromptHistoryProps, prompt_history};
use gui::{Element, IntoElement, Scenario, ScenarioError};

/// Render the prompt history example.
pub fn render() -> Element {
    page_frame(
        "Prompt history",
        "Find a previous prompt and reuse it.",
        [example(
            "Prompt history",
            prompt_history(
                PromptHistoryProps::default()
                    .entries(vec![PromptHistoryEntry {
                        id: "study".into(),
                        prompt: "Desert clay in the late afternoon".into(),
                        model: "Studio".into(),
                        starred: true,
                        images: sample().and_then(|r| r.image()).into_iter().collect(),
                        ..Default::default()
                    }])
                    .on_reuse(|_| {}),
            ),
        )],
    )
    .into_element()
}

/// Exercise the example and capture the result.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    click_named(s, "prompt-history-entry")?;
    s.frame("interaction")?;
    Ok(())
}
