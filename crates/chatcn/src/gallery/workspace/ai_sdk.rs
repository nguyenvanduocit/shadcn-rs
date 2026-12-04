//! AI SDK: a chat over the mock transport, a tool call that waits for approval, and the run resuming after it.

use std::time::Duration;

use gui::component::{dynamic_view, once};
use gui::prelude::*;
use gui::{Div, Element, Role, Scenario, ScenarioError, TextField, clock, div, text, text_bound, text_input};
use serde_json::json;

use super::stack;
use crate::agents::{ToolCallProps, tool_call};
use crate::contract::{ChatcnPart, Role as Speaker};
use crate::gallery::{example, page_frame};
use crate::stream::{Script, script as play};
use crate::theme::{ChatcnHandle, use_chatcn};
use crate::workspace::{ChatcnChat, mock_transport, use_chatcn_chat};

/// The turn the agent plays: text, a command that asks first, its output, the answer.
#[must_use]
pub fn turn() -> Script {
    play()
        .assistant()
        .text("I'll run the web tests first.")
        .tool_call("run_command")
        .stream_input(json!({ "command": "pnpm test --filter web" }))
        .await_approval("run-tests")
        .reason("Runs the web test suite in the repo. It does not change any files.")
        .output(json!({ "exitCode": 0, "passed": 8, "failed": 0 }))
        .text("All 8 tests passed: nothing failed.")
        .build()
}

/// What one part shows: its kind, so the list is rebuilt only when parts come or go.
fn shape(chat: &ChatcnChat) -> Vec<(String, Vec<u8>)> {
    chat.with_messages(|all| {
        all.iter()
            .map(|m| {
                let kinds = m
                    .parts
                    .iter()
                    .map(|p| match p {
                        ChatcnPart::Text { .. } => 0,
                        ChatcnPart::Tool(_) => 1,
                        _ => 2,
                    })
                    .collect();
                (m.id.clone(), kinds)
            })
            .collect()
    })
}

/// Part `p` of message `m`, drawn; text and tool calls read the chat, so a token redraws only its part.
fn part(c: ChatcnHandle, chat: &ChatcnChat, m: usize, p: usize, kind: u8, user: bool) -> Option<Element> {
    let read = chat.clone();
    let at = move || read.with_messages(|all| all.get(m).and_then(|x| x.parts.get(p)).cloned());
    match kind {
        0 => {
            let words = text_bound(move || match at() {
                Some(ChatcnPart::Text { text, .. }) => text,
                _ => String::new(),
            })
            .text_size(14.0);
            Some(if user {
                div()
                    .display(Display::Flex)
                    .justify_content(Justify::End)
                    .child(
                        div()
                            .max_width(380.0)
                            .padding_x(14.0)
                            .padding_y(10.0)
                            .radius(move || c.get().radius.xl)
                            .background(move || c.get().fill)
                            .child(words),
                    )
                    .into_element()
            } else {
                words.into_element()
            })
        }
        1 => {
            let (yes, no) = (chat.actions.clone(), chat.actions.clone());
            Some(
                tool_call(move || {
                    let (yes, no) = (yes.clone(), no.clone());
                    match at() {
                        Some(ChatcnPart::Tool(t)) => ToolCallProps::from_part(&t),
                        _ => ToolCallProps::default(),
                    }
                    .on_approve(move |id: String, scope| {
                        let _ = yes.approve(&id, scope);
                    })
                    .on_deny(move |id: String, reason| {
                        let _ = no.deny(&id, reason);
                    })
                })
                .into_element(),
            )
        }
        _ => None,
    }
}

fn composer(c: ChatcnHandle, chat: &ChatcnChat) -> Div {
    let field = TextField::new("");
    let send = chat.actions.clone();
    let stop = chat.actions.clone();
    let state = chat.clone();
    let submit = move || {
        if send.send(field.text()) {
            field.set_text("");
        }
    };
    let on_enter = submit.clone();
    let on_enter_field = field;
    let busy = chat.clone();
    div()
        .display(Display::Flex)
        .align_items(Align::Center)
        .gap(8.0)
        .padding_left(14.0)
        .padding_right(6.0)
        .height(46.0)
        .radius(move || c.get().radius.xl)
        .border(1.0)
        .border_color(move || c.get().border)
        .background(move || c.get().card)
        .child(
            text_input(&field)
                .named("ai-sdk-input")
                .aria_label("Ask the agent")
                .flex_grow(1.0)
                .min_width(0.0)
                .text_size(14.0)
                .on_key_down(move |e: &gui::KeyEvent| {
                    if e.is(gui::NamedKey::Enter) && on_enter_field.edit.with_untracked(|x| x.preedit().is_none()) {
                        on_enter();
                        return true;
                    }
                    false
                }),
        )
        .child(
            div()
                .named("ai-sdk-send")
                .role(Role::Button)
                .focusable()
                .aria_label(move || Some(if state.is_streaming() { "Stop" } else { "Send" }.to_owned()))
                .size(32.0)
                .display(Display::Flex)
                .align_items(Align::Center)
                .justify_content(Justify::Center)
                .radius(move || c.get().radius.md)
                .background(move || c.get().primary)
                .text_color(move || c.get().primary_fg)
                .cursor(Cursor::Pointer)
                .on_click(move |_| {
                    if busy.is_streaming() {
                        stop.stop();
                    } else {
                        submit();
                    }
                })
                .child(text("\u{2191}")),
        )
}

/// The page.
pub fn render() -> Element {
    once::component(|| {
        let c = use_chatcn();
        let chat = use_chatcn_chat(mock_transport(turn()));
        let first = chat.actions.clone();
        let _t = clock::after(Duration::from_millis(300), move || {
            let _ = first.send("Run the web tests and tell me what failed");
        });
        let read = chat.clone();
        let draw = chat.clone();
        let list = dynamic_view(
            move || shape(&read),
            move |shape| {
                let mut col = stack(14.0).named("ai-sdk-messages").role(Role::Log);
                for (m, (_, kinds)) in shape.iter().enumerate() {
                    let user =
                        gui::untrack(|| draw.with_messages(|all| all.get(m).is_some_and(|x| x.role == Speaker::User)));
                    for (p, kind) in kinds.iter().enumerate() {
                        if let Some(el) = part(c, &draw, m, p, *kind, user) {
                            col = col.child(el);
                        }
                    }
                }
                col
            },
        );
        let demo = stack(16.0)
            .width(560.0)
            .height(460.0)
            .padding(18.0)
            .radius(move || c.get().radius.xl)
            .border(1.0)
            .border_color(move || c.get().border)
            .child(
                div()
                    .flex_grow(1.0)
                    .min_height(0.0)
                    .overflow(Overflow::Hidden)
                    .child(list),
            )
            .child(composer(c, &chat));
        page_frame(
            "AI SDK",
            "A chat over a transport, with the actions every element calls; the mock transport plays scripts, so \
             approvals resume the run with no server and no key.",
            [example("A command that asks first", demo)],
        )
    })
    .into_element()
}

/// The approval asked, then allowed, then the answer.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    // The page mounts at the first settle; the first message is sent 300 ms after.
    s.settle()?;
    s.wait(Duration::from_secs(2));
    s.settle()?;
    s.frame("approval")?;
    s.click_text("Allow")?;
    s.settle()?;
    s.wait(Duration::from_secs(2));
    s.frame("answered")?;
    Ok(())
}
