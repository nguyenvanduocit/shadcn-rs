//! Chat layouts pages. One `pub mod` and one `PAGES` line per element.

use gui::prelude::*;
use gui::{Div, div, text};

use super::Page;
use crate::stream::{ChatcnStream, Script, script};
use crate::theme::use_chatcn;

pub mod agent_timeline_layout;
pub mod ask_popover;
pub mod canvas_chat;
pub mod copilot_drawer;
pub mod docs_ask;
pub mod focus_chat;
pub mod launcher_widget;
pub mod mini_chat;
pub mod notch_chat;
pub mod split_threads;
pub mod spotlight_chat;
pub mod terminal_chat;
pub mod threaded_chat;
pub mod tree_chat;

fn branch_nodes(stream: ChatcnStream) -> Vec<crate::chat_layouts::BranchNode> {
    use crate::chat_layouts::{BranchNode, BranchStatus};
    let mut nodes = vec![
        BranchNode::new("root", crate::Role::User, "How should we reduce checkout latency?"),
        BranchNode::new(
            "plan",
            crate::Role::Assistant,
            "Measure where the request spends time. Batch tax lookups, then cache the price rules by region.",
        )
        .parent("root"),
        BranchNode::new("cache", crate::Role::User, "What belongs in the cache key?").parent("plan"),
        BranchNode::new(
            "cache-answer",
            crate::Role::Assistant,
            "Key on product, currency, and region. Keep the rules revision alongside the value.",
        )
        .parent("cache"),
    ];
    let messages = stream.messages();
    for message in messages {
        let parent = if message.role == crate::Role::User {
            "plan".to_owned()
        } else {
            nodes.last().map(|node| node.id.clone()).unwrap_or_default()
        };
        let content = message
            .parts
            .into_iter()
            .filter_map(|part| match part {
                crate::ChatcnPart::Text { text, .. } => Some(text),
                _ => None,
            })
            .collect::<String>();
        let mut node = BranchNode::new(format!("stream-{}", message.id), message.role, content).parent(parent);
        if message.role == crate::Role::Assistant {
            if stream.status() == crate::StreamStatus::Error {
                node.status = BranchStatus::Failed;
                node.error = stream.error();
            } else if stream.status().is_busy() {
                node.status = BranchStatus::Writing;
            }
        }
        nodes.push(node);
    }
    nodes
}

/// A column with `gap` between its children.
pub(crate) fn stack(gap: f32) -> Div {
    div()
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(gap)
}

/// A host app's page `height` px tall: a header and a few rows of a shipment, for a layout to sit over or beside.
pub(crate) fn host(height: f32) -> Div {
    let c = use_chatcn();
    let row = move |a: &'static str, b: &'static str, d: &'static str| {
        div()
            .display(Display::Flex)
            .gap(24.0)
            .padding_y(8.0)
            .border_bottom(1.0)
            .border_color(move || c.get().border)
            .text_size(12.0)
            .child(text(a).width(90.0).text_color(move || c.get().fg_muted))
            .child(text(b).width(80.0).font_weight(500))
            .child(text(d).text_color(move || c.get().fg_muted))
    };
    div()
        .position(Position::Relative)
        .width(pct(100.0))
        .height(height)
        .radius(move || c.get().radius.xl)
        .border(1.0)
        .border_color(move || c.get().border)
        .background(move || c.get().bg)
        .overflow(Overflow::Hidden)
        .text_color(move || c.get().fg)
        .child(
            div()
                .display(Display::Flex)
                .gap(12.0)
                .padding_x(16.0)
                .height(40.0)
                .align_items(Align::Center)
                .border_bottom(1.0)
                .border_color(move || c.get().border)
                .text_size(12.0)
                .child(text("Harbourline").font_weight(600))
                .child(text("Shipments / RTM-4471").text_color(move || c.get().fg_muted)),
        )
        .child(
            stack(4.0)
                .padding_x(48.0)
                .padding_y(24.0)
                .max_width(560.0)
                .child(text("RTM-4471").text_size(18.0).font_weight(600))
                .child(
                    text("Rotterdam to Gda\u{144}sk")
                        .text_size(12.0)
                        .text_color(move || c.get().fg_muted),
                )
                .child(div().height(12.0))
                .child(row("3 Nov, 09:12", "Picked up", "Waalhaven, Rotterdam"))
                .child(row("3 Nov, 18:40", "Departed", "Rotterdam, MV Hel Spit"))
                .child(row("5 Nov, 06:05", "Arrived", "DCT Gda\u{144}sk"))
                .child(row(
                    "5 Nov, 08:30",
                    "Held",
                    "Customs hold: commercial invoice incomplete",
                )),
        )
}

/// The question and its answer most pages play.
pub(crate) fn answer(question: &str, reply: &str) -> Script {
    script().user(question).assistant().text(reply).build()
}

/// A question whose answer fails.
pub(crate) fn failing(question: &str, error: &str) -> Script {
    script().user(question).assistant().fail(error).build()
}

/// A stream of `s`, played at once when `play`.
pub(crate) fn stream_of(s: Script, play: bool) -> ChatcnStream {
    if play {
        ChatcnStream::play(s)
    } else {
        ChatcnStream::new(s)
    }
}

/// The built pages.
pub const PAGES: &[Page] = &[
    Page::new("copilot-drawer", copilot_drawer::render, copilot_drawer::script),
    Page::new("launcher-widget", launcher_widget::render, launcher_widget::script),
    Page::new("ask-popover", ask_popover::render, ask_popover::script),
    Page::new("mini-chat", mini_chat::render, mini_chat::script),
    Page::new("threaded-chat", threaded_chat::render, threaded_chat::script),
    Page::new("split-threads", split_threads::render, split_threads::script),
    Page::new("focus-chat", focus_chat::render, focus_chat::script),
    Page::new(
        "agent-timeline-layout",
        agent_timeline_layout::render,
        agent_timeline_layout::script,
    ),
    Page::new("spotlight-chat", spotlight_chat::render, spotlight_chat::script),
    Page::new("canvas-chat", canvas_chat::render, canvas_chat::script),
    Page::new("tree-chat", tree_chat::render, tree_chat::script),
    Page::new("notch-chat", notch_chat::render, notch_chat::script),
    Page::new("terminal-chat", terminal_chat::render, terminal_chat::script),
    Page::new("docs-ask", docs_ask::render, docs_ask::script),
];
