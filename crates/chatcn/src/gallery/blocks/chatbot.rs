//! Chatbot gallery example.
use gui::component::once::component;
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError, div};
use std::time::Duration;

use crate::blocks::{ChatbotProps, chatbot};
use crate::gallery::{click_named, example, page_frame};

/// Mount the block and its deterministic fixture.
pub fn render() -> Element {
    component(|| {
        let script = crate::script()
            .assistant()
            .reasoning("I’ll compare the proposed release checklist.")
            .tool_call("review_release")
            .input(serde_json::json!({"path":"release-checklist.md"}))
            .await_approval("review")
            .reason("Review the checklist before publishing the summary")
            .output(serde_json::json!({"summary":"Three items verified"}))
            .text("### Release checklist\n\n- Confirm the migration\n- Announce the release")
            .build();
        let runtime = crate::workspace::use_chatcn_chat(crate::workspace::mock_transport(script));
        page_frame(
            "Chatbot",
            "Send a starter, read Markdown, and review an approval.",
            [example(
                "Interactive example",
                div().height(540.0).child(chatbot(
                    ChatbotProps::default()
                        .chat(Some(runtime))
                        .suggestions(vec![
                            crate::conversation::Suggestion::new("Review the release checklist"),
                            crate::conversation::Suggestion::new("Draft release notes"),
                        ])
                        .attachments(false),
                )),
            )],
        )
    })
    .into_element()
}

/// Capture the significant states of the demo.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    click_named(s, "suggestion")?;
    s.wait(Duration::from_millis(2500));
    s.frame("approval")?;
    Ok(())
}
