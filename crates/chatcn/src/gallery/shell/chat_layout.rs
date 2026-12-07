//! Chat layout gallery.

use crate::gallery::{click_named, example, page_frame};
use crate::shell::{ChatLayoutMode, ChatLayoutProps, chat_layout};
use gui::{Element, IntoElement, Scenario, ScenarioError, text};

/// Render the chat layout example.
pub fn render() -> Element {
    page_frame(
        "Chat layout",
        "Place a conversation beside its history or open history from the mobile drawer.",
        [example(
            "Chat layout",
            chat_layout(
                ChatLayoutProps::default()
                    .children(Some(text("Conversation").into_element()))
                    .sidebar(Some(text("Recent chats").into_element()))
                    .layout(ChatLayoutMode::Mobile),
            ),
        )],
    )
    .into_element()
}

/// Exercise the example and capture both states.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    click_named(s, "chat-layout-sidebar-toggle")?;
    s.frame("interaction")?;
    Ok(())
}
