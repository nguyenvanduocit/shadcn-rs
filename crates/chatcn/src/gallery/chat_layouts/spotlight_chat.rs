//! Spotlight chat: closed with its shortcut, open, an answer, an answer kept behind the bar, an error, disabled.

use std::time::Duration;

use gui::component::once;
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

use super::stack;
use crate::chat_layouts::{SpotlightAction, spotlight_chat};
use crate::contract::{ChatcnMessage, ChatcnPart, Role};
use crate::gallery::{example, page_frame};
use crate::stream::StreamStatus;

fn say(id: &str, role: Role, text: &str) -> ChatcnMessage {
    ChatcnMessage::new(id, role).part(ChatcnPart::text(text))
}

fn answered() -> Vec<ChatcnMessage> {
    vec![
        say("u1", Role::User, "Summarize this week's feedback"),
        say(
            "a1",
            Role::Assistant,
            "Clients liked the new moodboards and asked for fewer review rounds. Two flagged the invoice dates.",
        ),
    ]
}

fn asked() -> Vec<ChatcnMessage> {
    answered().into_iter().take(1).collect()
}

fn demo(
    open: bool,
    expanded: bool,
    messages: Vec<ChatcnMessage>,
    status: StreamStatus,
    error: Option<&str>,
    disabled: bool,
) -> gui::Div {
    stack(0.0)
        .padding_y(8.0)
        .height(if expanded { 520.0 } else { 120.0 })
        .child(
            spotlight_chat()
                .default_open(open)
                .default_expanded(expanded)
                .messages(messages)
                .status(status)
                .error(error.map(str::to_owned))
                .disabled(disabled)
                .on_retry(|| {})
                .actions(vec![
                    SpotlightAction::new("brief", "Summarize this week's feedback").hint("Feedback"),
                    SpotlightAction::new("late", "Which invoices are overdue?").keywords(vec!["billing".to_owned()]),
                ])
                .follow_ups(vec!["Which of these change the budget?".to_owned()])
                .context(Some("Halden Studio workspace".to_owned()))
                .on_continue(|| {})
                .on_new_chat(|| {})
                // Many bars share this page: none takes the window's shortcut.
                .hotkey(None)
                .on_send(|_| {}),
        )
}

/// The page.
pub fn render() -> Element {
    once::component(|| {
        page_frame(
            "Spotlight chat",
            "A command bar that answers: closed it is one line with its shortcut; typing lists what to ask, and \
             asking grows it into the answer.",
            [
                example(
                    "Closed with its shortcut",
                    demo(false, false, Vec::new(), StreamStatus::Ready, None, false),
                ),
                example("Open", demo(true, false, Vec::new(), StreamStatus::Ready, None, false)),
                example(
                    "An answer",
                    demo(true, true, answered(), StreamStatus::Ready, None, false),
                ),
                example(
                    "Thinking",
                    demo(true, true, asked(), StreamStatus::Submitted, None, false),
                ),
                example(
                    "Kept behind the bar",
                    demo(true, false, answered(), StreamStatus::Ready, None, false),
                ),
                example(
                    "An error",
                    demo(
                        true,
                        true,
                        asked(),
                        StreamStatus::Error,
                        Some("The workspace index is rebuilding. Try again in a minute."),
                        false,
                    ),
                ),
                example(
                    "Disabled",
                    demo(true, false, Vec::new(), StreamStatus::Ready, None, true),
                ),
            ],
        )
    })
    .into_element()
}

/// The states.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.settle()?;
    s.frame("ready")?;
    s.wait(Duration::from_millis(400));
    s.frame("settled")?;
    Ok(())
}
