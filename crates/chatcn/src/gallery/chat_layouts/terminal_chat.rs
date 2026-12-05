//! Terminal chat: an ops session with a tool's folded output, a tool running, a stopped run, an error and read only.

use std::time::Duration;

use gui::component::once;
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

use super::stack;
use crate::chat_layouts::{TerminalCommand, terminal_chat};
use crate::contract::{ChatcnMessage, ChatcnPart, Role, ToolPart, ToolState};
use crate::gallery::{example, page_frame};
use crate::stream::StreamStatus;
use crate::theme::use_chatcn;

fn say(id: &str, role: Role, text: &str) -> ChatcnMessage {
    ChatcnMessage::new(id, role).part(ChatcnPart::text(text))
}

fn tool(state: ToolState, cancelled: bool, output: Option<&str>) -> ChatcnPart {
    let mut t = ToolPart::new("t1", "grep");
    t.state = state;
    t.cancelled = cancelled;
    t.input = Some(serde_json::json!({ "pattern": "export failed", "path": "/var/log/nightly" }));
    t.output = output.map(|o| crate::Json::String(o.to_owned()));
    ChatcnPart::Tool(Box::new(t))
}

const LOG: &str = "02:00:01 export start\n02:00:04 \u{1b}[32mconnected\u{1b}[0m replica-2\n02:03:11 batch 1/9 ok\n\
                   02:06:40 batch 2/9 ok\n02:10:02 batch 3/9 ok\n02:13:55 batch 4/9 ok\n02:17:20 batch 5/9 ok\n\
                   02:20:59 batch 6/9 ok\n02:30:00 \u{1b}[31mexport failed: statement timeout (1800 s)\u{1b}[0m\n\
                   02:30:00 export aborted";

fn session(state: ToolState, cancelled: bool, output: Option<&str>, after: Option<&str>) -> Vec<ChatcnMessage> {
    let mut answer = ChatcnMessage::new("a1", Role::Assistant).part(tool(state, cancelled, output));
    if let Some(a) = after {
        answer = answer.part(ChatcnPart::text(a));
    }
    vec![say("u1", Role::User, "why did last night's export fail?"), answer]
}

fn demo(messages: Vec<ChatcnMessage>, status: StreamStatus, error: Option<&str>, disabled: bool) -> gui::Div {
    let c = use_chatcn();
    let error = error.map(str::to_owned);
    stack(0.0)
        .height(360.0)
        .border(1.0)
        .border_color(move || c.get().border)
        .radius(12.0)
        .overflow(Overflow::Hidden)
        .child(
            terminal_chat()
                .title("~/work/ferry-api")
                .meta("main")
                .banner(Some("ferry ops agent \u{b7} type /help".to_owned()))
                .messages(messages)
                .status(status)
                .error(error)
                .disabled(disabled)
                .on_retry(|| {})
                .on_clear(|| {})
                .commands(vec![
                    TerminalCommand::new("model", "Switch the model").args("<name>"),
                    TerminalCommand::new("whoami", "Who the agent runs as")
                        .run(|_| Some("ops-bot (read and rerun)".to_owned())),
                ])
                .on_send(|_| {}),
        )
}

/// The page.
pub fn render() -> Element {
    once::component(|| {
        page_frame(
            "Terminal chat",
            "A chat that reads like a terminal session: monospaced lines, slash commands with history, and tool \
             calls printed as blocks with folded output.",
            [
                example(
                    "Long output folded",
                    demo(
                        session(
                            ToolState::OutputAvailable,
                            false,
                            Some(LOG),
                            Some("The export hit the 30 minute statement timeout on batch 7. Rerun it with /rerun --timeout 3600."),
                        ),
                        StreamStatus::Ready,
                        None,
                        false,
                    ),
                ),
                example(
                    "A tool running",
                    demo(session(ToolState::InputAvailable, false, None, None), StreamStatus::Streaming, None, false),
                ),
                example(
                    "Stopped",
                    demo(session(ToolState::InputAvailable, true, None, None), StreamStatus::Ready, None, false),
                ),
                example(
                    "An error",
                    demo(
                        vec![say("u1", Role::User, "why did last night's export fail?")],
                        StreamStatus::Error,
                        Some("The agent lost its connection. Check the VPN, then /retry."),
                        false,
                    ),
                ),
                example(
                    "Read only",
                    demo(session(ToolState::OutputAvailable, false, Some(LOG), None), StreamStatus::Ready, None, true),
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
