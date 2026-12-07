//! Chat sidebar gallery.

use crate::gallery::{click_named, example, page_frame};
use crate::shell::{ChatSidebarProps, ChatThread, chat_sidebar};
use gui::{Element, IntoElement, Scenario, ScenarioError};

/// Render the chat sidebar example.
pub fn render() -> Element {
    page_frame(
        "Chat sidebar",
        "Filter recent conversation history or collapse it into a rail.",
        [example(
            "Chat sidebar",
            chat_sidebar(ChatSidebarProps::default().threads(vec![ChatThread {
                id: "shipping".into(),
                title: "Shipping notes".into(),
                ..Default::default()
            }])),
        )],
    )
    .into_element()
}

/// Exercise the example and capture both states.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    click_named(s, "chat-sidebar-toggle")?;
    s.frame("interaction")?;
    Ok(())
}
