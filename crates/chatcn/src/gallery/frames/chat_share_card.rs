//! Chat share card gallery.
use crate::frames::*;
use crate::gallery::{example, page_frame};
use gui::prelude::*;

/// Render examples.
pub fn render() -> gui::Element {
    gui::once::component(|| {
        let examples = {
            [
                example(
                    "Answer card",
                    chat_share_card(
                        ChatShareCardProps::default()
                            .title("What changed in the release?".into())
                            .excerpt("The overview now opens each run at its last completed step.".into())
                            .model("Juniper".into())
                            .date("29 October 2026".into())
                            .url("project.example/demo".into()),
                    ),
                ),
                example(
                    "Conversation",
                    chat_share_card(
                        ChatShareCardProps::default()
                            .size(ChatShareSize::Linkedin)
                            .theme(ChatShareTheme::Dark)
                            .variant(ChatShareVariant::Conversation)
                            .messages(vec![
                                ChatShareMessage {
                                    role: crate::Role::User,
                                    text: "When is the review?".into(),
                                },
                                ChatShareMessage {
                                    role: crate::Role::Assistant,
                                    text: "Thursday at 10:00.".into(),
                                },
                            ]),
                    ),
                ),
            ]
        };
        page_frame("Chat share card", "", examples)
    })
    .into_element()
}
/// Drive the gallery examples.
pub fn script(s: &mut gui::Scenario) -> Result<(), gui::ScenarioError> {
    s.frame("ready")?;
    s.frame("share")?;
    Ok(())
}
