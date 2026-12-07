//! Chat header gallery.

use crate::gallery::{click_named, example, page_frame};
use crate::shell::{ChatHeaderProps, chat_header};
use gui::{Element, IntoElement, Scenario, ScenarioError};

/// Render the chat header example.
pub fn render() -> Element {
    page_frame(
        "Chat header",
        "Rename a conversation in place.",
        [example(
            "Chat header",
            chat_header(
                ChatHeaderProps::default()
                    .title("Shipping notes".to_owned())
                    .on_title_change(|_| {})
                    .temporary(true),
            ),
        )],
    )
    .into_element()
}

/// Exercise the example and capture both states.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    click_named(s, "chat-header-title")?;
    s.frame("interaction")?;
    Ok(())
}
