//! Agent in channel gallery.

use super::{agent, conversation, person};
use crate::collaboration::{
    AgentInChannelProps, ChannelHandoff, ChannelItem, ChannelPost, ChannelPostStatus, CollabMember, agent_in_channel,
};
use crate::gallery::{example, page_frame};
use gui::{Element, Scenario, ScenarioError};

/// Render the examples.
pub fn render() -> Element {
    gui::prelude::IntoElement::into_element(gui::component::once::component(|| {
        let examples = {
            let stream = conversation();
            let log = agent_in_channel(move || {
                AgentInChannelProps::default().items(
                    stream
                        .messages()
                        .into_iter()
                        .map(|m| {
                            let assistant = m.role == crate::Role::Assistant;
                            ChannelItem::Post(ChannelPost {
                                body: m.text(),
                                id: m.id,
                                author: if assistant { agent() } else { person() },
                                status: if assistant && stream.status() == crate::StreamStatus::Streaming {
                                    ChannelPostStatus::Streaming
                                } else {
                                    ChannelPostStatus::Done
                                },
                                ..ChannelPost::default()
                            })
                        })
                        .chain([ChannelItem::Handoff(ChannelHandoff {
                            id: "handoff".into(),
                            from: agent(),
                            to: CollabMember::new("quill", "Quill").agent(true),
                            reason: Some("Draft a customer reply".into()),
                            ..ChannelHandoff::default()
                        })])
                        .collect(),
                )
            });
            [
                example("Refund channel", log),
                example("Empty", agent_in_channel(AgentInChannelProps::default())),
                example(
                    "Delivery failure",
                    agent_in_channel(
                        AgentInChannelProps::default().items(vec![ChannelItem::Post(ChannelPost {
                            id: "failed".into(),
                            author: agent(),
                            body: "I found the duplicate charge.".into(),
                            status: ChannelPostStatus::Error,
                            error: Some("Connection interrupted".into()),
                            on_retry: Some(gui::Callback::new(|()| {})),
                            ..ChannelPost::default()
                        })]),
                    ),
                ),
            ]
        };
        page_frame("Agent in channel", "", examples)
    }))
}

/// Drive the gallery preview.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    s.wait(std::time::Duration::from_secs(2));
    s.frame("reply-and-handoff")?;
    Ok(())
}
