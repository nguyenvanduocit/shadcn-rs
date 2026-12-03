//! Message parts: a reply drawn from its parts, reasoning folded, tool calls grouped, sources as chips.

use gui::component::once;
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

use super::stack;
use crate::contract::ToolPart;
use crate::conversation::{MessagePartsProps, message_parts};
use crate::gallery::{example, page_frame};
use crate::{ChatcnMessage, ChatcnPart, Role, ToolState};

fn tool(id: &str, name: &str, state: ToolState) -> ChatcnPart {
    let mut t = ToolPart::new(id, name);
    t.state = state;
    ChatcnPart::Tool(Box::new(t))
}

/// The page.
pub fn render() -> Element {
    once::component(|| {
        let reply = ChatcnMessage::new("a1", Role::Assistant)
            .part(ChatcnPart::reasoning(
                "The timetable changes in March; check both pages.",
            ))
            .part(tool("t1", "search_web", ToolState::OutputAvailable))
            .part(tool("t2", "read_page", ToolState::OutputAvailable))
            .part(ChatcnPart::text(
                "The 08:15 coast bus runs every day from 1 March, Sundays included.",
            ))
            .part(ChatcnPart::SourceUrl {
                source_id: "s1".to_owned(),
                url: "https://www.example-transit.pt/coast".to_owned(),
                title: Some("Coast line timetable".to_owned()),
            })
            .part(ChatcnPart::SourceUrl {
                source_id: "s2".to_owned(),
                url: "https://ferries.example.com/winter".to_owned(),
                title: Some("Winter ferry notice".to_owned()),
            });
        let stopped = ChatcnMessage::new("a2", Role::Assistant)
            .part(tool("t3", "search_web", ToolState::InputAvailable))
            .part(ChatcnPart::text("Searching for the Sunday"));
        page_frame(
            "Message parts",
            "A reply drawn from its parts in order: reasoning, tool calls, text, sources, files and app data.",
            [
                example("Parts", stack(12.0).child(message_parts(MessagePartsProps::new(reply)))),
                example(
                    "Stopped",
                    stack(12.0).child(message_parts(MessagePartsProps::new(stopped).stopped(true))),
                ),
            ],
        )
    })
    .into_element()
}

/// The reply, then its reasoning opened.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("parts")?;
    crate::gallery::click_named(s, "message-reasoning-toggle")?;
    s.frame("reasoning open")?;
    Ok(())
}
