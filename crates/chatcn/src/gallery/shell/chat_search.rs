//! Chat search gallery.

use crate::gallery::{click_named, example, page_frame};
use crate::shell::{ChatSearchChat, ChatSearchMessage, ChatSearchProps, ChatSearchRole, chat_search};
use gui::{Element, IntoElement, Scenario, ScenarioError};

/// Render the chat search example.
pub fn render() -> Element {
    page_frame(
        "Chat search",
        "Find a conversation by its title or message text.",
        [example(
            "Chat search",
            chat_search(ChatSearchProps::default().chats(vec![ChatSearchChat {
                id: "shipping".into(),
                title: "Shipping notes".into(),
                messages: vec![ChatSearchMessage {
                    id: "eta".into(),
                    role: ChatSearchRole::Assistant,
                    text: "The shipment arrives Tuesday.".into(),
                }],
                ..Default::default()
            }])),
        )],
    )
    .into_element()
}

/// Exercise the example and capture both states.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    click_named(s, "chat-search-query")?;
    s.type_text("Tuesday");
    s.wait(std::time::Duration::from_millis(160));
    s.frame("search results")?;
    Ok(())
}
