//! Notch chat: idle, listening, thinking, answering while collapsed, finished with a summary, failed, and open.

use std::time::Duration;

use gui::component::once;
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

use super::{host, stack};
use crate::chat_layouts::notch_chat;
use crate::contract::{ChatcnMessage, ChatcnPart, Role};
use crate::gallery::{example, page_frame};
use crate::stream::StreamStatus;

fn say(id: &str, role: Role, text: &str) -> ChatcnMessage {
    ChatcnMessage::new(id, role).part(ChatcnPart::text(text))
}

fn moved() -> Vec<ChatcnMessage> {
    vec![
        say("u1", Role::User, "Move my 3 pm with Dana to tomorrow morning."),
        say(
            "a1",
            Role::Assistant,
            "Moved \u{201c}Roadmap sync\u{201d} with Dana to tomorrow at 9:30. Dana is free then and the room is \
             still booked.",
        ),
    ]
}

struct Shown {
    status: StreamStatus,
    open: bool,
    finished: bool,
    listening: bool,
    error: Option<&'static str>,
}

const IDLE: Shown = Shown {
    status: StreamStatus::Ready,
    open: false,
    finished: false,
    listening: false,
    error: None,
};

fn demo(s: Shown) -> gui::Div {
    let messages = if s.finished || s.open { moved() } else { Vec::new() };
    stack(0.0).child(
        host(if s.open { 500.0 } else { 160.0 }).child(
            notch_chat()
                .messages(messages)
                .status(s.status)
                .error(s.error.map(str::to_owned))
                .default_open(s.open)
                .default_finished(s.finished)
                .listening(s.listening)
                .transcript("move my three pm with Dana to tomorrow".to_owned())
                .level(0.6)
                .on_listen_change(|_| {})
                .on_retry(|| {})
                .finished_for(None)
                // Many islands share this page: none takes the window's shortcut.
                .hotkey(None)
                .on_send(|_| {}),
        ),
    )
}

/// The page.
pub fn render() -> Element {
    once::component(|| {
        page_frame(
            "Notch chat",
            "A dark island under the camera notch that changes shape with what the assistant is doing, opens into \
             the thread while it answers, and shrinks back to a one line summary.",
            [
                example("Idle", demo(IDLE)),
                example(
                    "Listening",
                    demo(Shown {
                        listening: true,
                        ..IDLE
                    }),
                ),
                example(
                    "Thinking",
                    demo(Shown {
                        status: StreamStatus::Submitted,
                        ..IDLE
                    }),
                ),
                example(
                    "Answering while collapsed",
                    demo(Shown {
                        status: StreamStatus::Streaming,
                        ..IDLE
                    }),
                ),
                example("Finished with a summary", demo(Shown { finished: true, ..IDLE })),
                example(
                    "Failed",
                    demo(Shown {
                        status: StreamStatus::Error,
                        error: Some("The calendar did not answer."),
                        ..IDLE
                    }),
                ),
                example("Open", demo(Shown { open: true, ..IDLE })),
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
