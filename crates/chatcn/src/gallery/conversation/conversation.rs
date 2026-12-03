//! Conversation: the scrolling thread that opens at the latest turn, follows a reply as it grows, and counts what
//! lands below a reader who scrolled away; with scroll to bottom over it.

use gui::component::once;
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError, Signal, div};
use shadcn::{ButtonSize, ButtonVariant, button};

use super::stack;
use crate::conversation::{
    ConversationProps, MessageProps, ScrollToBottomProps, conversation, message, scroll_to_bottom,
};
use crate::gallery::{example, page_frame};
use crate::{ChatcnMessage, ChatcnPart, Role};

/// Turn `id` of the demo thread.
pub(crate) fn turn(id: usize) -> ChatcnMessage {
    let role = if id.is_multiple_of(2) {
        Role::User
    } else {
        Role::Assistant
    };
    let text = if role == Role::User {
        format!(
            "Question {}: which bus reaches Sagres before the 11:00 boat tour?",
            (id / 2).saturating_add(1)
        )
    } else {
        "The 08:15 coast bus from Lagos arrives at 09:05, which leaves time to walk to the harbour and buy tickets \
         before the boat leaves."
            .to_owned()
    };
    ChatcnMessage::new(format!("m{id}"), role).part(ChatcnPart::text(text))
}

/// A thread of `messages` in a box `height` tall, the pill over it.
pub(crate) fn thread(messages: Signal<Vec<ChatcnMessage>>, initial: bool, height: f32) -> gui::Div {
    div().height(height).width(pct(100.0)).child(
        conversation(
            ConversationProps::default().initial(initial),
            move || messages.get(),
            |m| {
                let from = gui::untrack(|| m.get().role);
                message(MessageProps::new(from)).text(move || m.get().text())
            },
        )
        .overlay(|| scroll_to_bottom(ScrollToBottomProps::default())),
    )
}

/// The page.
pub fn render() -> Element {
    once::component(|| {
        let messages = Signal::labeled("conversation demo", (0..10).map(turn).collect::<Vec<_>>());
        let next = Signal::labeled("conversation demo next", 11_usize);
        let add = button(ButtonVariant::Outline, ButtonSize::Sm)
            .named("conversation-add")
            .child("A reply lands")
            .on_click(move |_| {
                let id = next.get_untracked();
                next.set(id.saturating_add(2));
                messages.update(|m| m.push(turn(id)));
            });
        page_frame(
            "Conversation",
            "The thread: opens at the latest turn, keeps up with a reply as it grows, and counts what lands below.",
            [example(
                "A thread",
                stack(12.0).child(add).child(thread(messages, true, 420.0)),
            )],
        )
    })
    .into_element()
}

/// The thread at its latest turn, then a reply that lands.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("at the latest")?;
    crate::gallery::click_named(s, "conversation-add")?;
    s.wait(std::time::Duration::from_millis(400));
    s.frame("a reply landed")?;
    Ok(())
}
