//! Adapter gallery pages and a shared native chat view.
use super::Page;
use crate::adapters::{AdapterActions, AdapterCommand, AdapterStatus};
use crate::composer::{PromptInputProps, SendStatus, prompt_input, prompt_input_submit};
use crate::conversation::{ConversationProps, MessagePartsProps, MessageProps, conversation, message, message_parts};
use crate::{ChatcnMessage, Role, use_chatcn};
use gui::prelude::*;
use gui::{Div, Element, div, text_bound};

/// Gallery example for ag ui.
pub mod ag_ui;
/// Gallery example for assistant ui.
pub mod assistant_ui;
/// Gallery example for langgraph.
pub mod langgraph;
/// Gallery example for overview.
#[path = "adapters.rs"]
pub mod overview;

/// Registered adapter pages.
pub const PAGES: &[Page] = &[
    Page::new("adapters", overview::render, overview::script),
    Page::new("ag-ui", ag_ui::render, ag_ui::script),
    Page::new("langgraph", langgraph::render, langgraph::script),
    Page::new("assistant-ui", assistant_ui::render, assistant_ui::script),
];

fn stack(gap: f32) -> Div {
    div()
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(gap)
        .min_width(0.0)
}

fn transcript(
    title: &str,
    messages: impl Fn() -> Vec<ChatcnMessage> + 'static,
    status: impl Fn() -> AdapterStatus + Clone + 'static,
    actions: AdapterActions,
) -> Element {
    let c = use_chatcn();
    let parts_actions = actions.clone();
    let thread_status = status.clone();
    let thread = conversation(
        ConversationProps::default().label(title.to_owned()).anchor(false),
        messages,
        move |row| {
            let author = row.with(|m| m.role);
            let actions = parts_actions.clone();
            let status = thread_status.clone();
            let props = MessagePartsProps::new(move || row.get())
                .streaming(move || {
                    status() == AdapterStatus::Running
                        && row.with(|m| m.parts.iter().any(crate::ChatcnPart::is_streaming))
                })
                .tool_props(move |_, props| crate::adapters::tool_actions(props, &actions));
            message(MessageProps::new(author)).content(message_parts(props))
        },
    );
    let status_label = status.clone();
    let mut view = stack(8.0)
        .border(1.0)
        .border_color(move || c.get().border)
        .radius(move || c.get().radius.xl)
        .background(move || c.get().bg)
        .padding(12.0)
        .child(gui::text(title).font_weight(600))
        .child(
            div().named("adapter-status").aria_live(gui::Live::Polite).child(
                text_bound(move || {
                    match status_label() {
                        AdapterStatus::Ready => "Ready",
                        AdapterStatus::Running => "Running",
                        AdapterStatus::Interrupted => "Awaiting review",
                        AdapterStatus::Stopped => "Stopped",
                        AdapterStatus::Error => "Run failed",
                    }
                    .to_owned()
                })
                .text_color(move || c.get().fg_muted),
            ),
        )
        .child(stack(0.0).height(300.0).child(thread));
    if actions.send.is_some() {
        let stop = actions.clone();
        view = view.child(
            prompt_input(
                PromptInputProps::default()
                    .placeholder("Send a test message".to_owned())
                    .status(move || {
                        if status() == AdapterStatus::Running {
                            SendStatus::Streaming
                        } else {
                            SendStatus::Idle
                        }
                    })
                    .on_submit(move |request| {
                        actions.dispatch(AdapterCommand::Send {
                            text: request.text,
                            files: Vec::new(),
                        });
                    })
                    .on_stop(move || {
                        stop.dispatch(AdapterCommand::Stop);
                    }),
            )
            .actions(prompt_input_submit),
        );
    }
    view.into_element()
}

fn visible_messages(messages: &[ChatcnMessage]) -> Vec<ChatcnMessage> {
    messages
        .iter()
        .filter(|message| message.role != Role::System)
        .cloned()
        .collect()
}
