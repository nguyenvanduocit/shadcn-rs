//! Threaded chat: a reply count with the last reply, the thread open beside the conversation, and a failed reply.

use std::time::Duration;

use gui::component::once;
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

use super::stack;
use crate::chat_layouts::{Threads, threaded_chat};
use crate::contract::{ChatcnMessage, ChatcnPart, Role};
use crate::gallery::{example, page_frame};
use crate::stream::StreamStatus;
use crate::theme::use_chatcn;

fn say(id: &str, role: Role, text: &str) -> ChatcnMessage {
    ChatcnMessage::new(id, role).part(ChatcnPart::text(text))
}

fn main() -> Vec<ChatcnMessage> {
    vec![
        say("u1", Role::User, "Plan the Lisbon offsite for 14 people in March."),
        say(
            "a1",
            Role::Assistant,
            "Three days in Alfama: a workshop venue near the river, two team dinners and a day trip to Sintra.",
        ),
    ]
}

fn threads(replies: bool) -> Threads {
    let mut t = Threads::new();
    if replies {
        t.insert(
            "a1".to_owned(),
            vec![
                say("t1", Role::User, "Is the Sintra trip doable by train?"),
                say(
                    "t2",
                    Role::Assistant,
                    "Yes: 40 minutes from Rossio, trains every 20 minutes.",
                ),
            ],
        );
    }
    t
}

fn demo(replies: bool, open: bool, status: StreamStatus, error: Option<&str>) -> gui::Div {
    let c = use_chatcn();
    let error = error.map(str::to_owned);
    stack(0.0)
        .height(360.0)
        .border(1.0)
        .border_color(move || c.get().border)
        .radius(12.0)
        .overflow(Overflow::Hidden)
        .child(
            threaded_chat()
                .messages(main())
                .threads(threads(replies))
                .default_open_thread(open.then(|| "a1".to_owned()))
                .thread_status(status)
                .thread_error(error)
                .on_thread_retry(|| {})
                .on_reply(|_, _| {})
                .on_send(|_| {}),
        )
}

/// The page.
pub fn render() -> Element {
    once::component(|| {
        page_frame(
            "Threaded chat",
            "Threads off any message, with the agent answering inside the thread, so side questions stop burying \
             the main conversation.",
            [
                example(
                    "A reply count with the last reply",
                    demo(true, false, StreamStatus::Ready, None),
                ),
                example(
                    "The thread open beside the conversation",
                    demo(true, true, StreamStatus::Ready, None),
                ),
                example(
                    "Answering in the thread",
                    demo(true, true, StreamStatus::Submitted, None),
                ),
                example(
                    "A failed reply",
                    demo(
                        true,
                        true,
                        StreamStatus::Error,
                        Some("The reply could not be generated."),
                    ),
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
