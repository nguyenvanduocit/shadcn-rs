//! Context meter: a run on a scripted stream reports its usage as `data-usage` parts, so the ring fills, crosses the
//! warning line and compacts; beside it the four levels side by side, a status line with the bar, and the divider
//! that marks a compaction in a transcript.

use std::time::Duration;

use gui::component::once;
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError, div, text};
use serde_json::{Value as Json, json};

use crate::contract::ChatcnPart;
use crate::gallery::{example, page_frame};
use crate::planning::{
    Compacted, ContextCompactionDividerProps, ContextMeterProps, ContextMeterVariant, ContextSegment,
    context_compaction_divider, context_meter,
};
use crate::stream::{ChatcnStream, Script, script as run};
use crate::use_chatcn;

fn usage(system: u64, tools: u64, messages: u64, files: u64) -> ChatcnPart {
    ChatcnPart::Data {
        name: "usage".to_owned(),
        id: Some("usage".to_owned()),
        data: json!({ "system": system, "tools": tools, "messages": messages, "files": files }),
    }
}

/// The run: usage grows past the warning line, then a compaction frees most of the messages.
#[must_use]
pub fn usage_run() -> Script {
    run()
        .assistant()
        .part(usage(3_100, 12_400, 31_000, 21_900))
        .wait(Duration::from_millis(900))
        .part(usage(3_100, 12_400, 72_000, 31_900))
        .wait(Duration::from_millis(900))
        .part(usage(3_100, 12_400, 118_000, 33_900))
        .wait(Duration::from_millis(900))
        .part(ChatcnPart::Data {
            name: "compaction".to_owned(),
            id: Some("compaction".to_owned()),
            data: json!({ "freed": 104_000, "note": "34 messages summarized" }),
        })
        .part(usage(3_100, 12_400, 14_000, 33_900))
        .build()
}

fn latest(stream: ChatcnStream, name: &str) -> Option<Json> {
    stream.with_messages(|messages| {
        messages
            .iter()
            .flat_map(|m| m.parts.iter())
            .rev()
            .find_map(|p| match p {
                ChatcnPart::Data { name: n, data, .. } if n == name => Some(data.clone()),
                _ => None,
            })
    })
}

fn tokens(data: &Json, key: &str) -> u64 {
    data.get(key).and_then(Json::as_u64).unwrap_or(0)
}

/// What the run reports now, as the meter's props.
#[must_use]
pub fn live(stream: ChatcnStream) -> ContextMeterProps {
    let used = latest(stream, "usage").unwrap_or(Json::Null);
    let compacted = latest(stream, "compaction").map(|d| {
        Compacted::default()
            .freed_tokens(d.get("freed").and_then(Json::as_u64))
            .note(d.get("note").and_then(Json::as_str).map(str::to_owned))
    });
    ContextMeterProps::new(
        200_000,
        ContextSegment::breakdown(
            tokens(&used, "system"),
            tokens(&used, "tools"),
            tokens(&used, "messages"),
            tokens(&used, "files"),
        ),
    )
    .model(Some("claude-sonnet-5-5".to_owned()))
    .compacted(compacted)
    .on_compact(|| {})
}

fn level(used: u64, compacted: bool) -> Element {
    let props = ContextMeterProps::new(200_000, ContextSegment::breakdown(3_100, 12_400, 0, 21_900))
        .used(Some(used))
        .model(Some("claude-sonnet-5-5".to_owned()))
        .compacted(compacted.then(|| Compacted::default().freed_tokens(Some(96_000))));
    context_meter(props)
}

/// The page.
pub fn render() -> Element {
    once::component(|| {
        let c = use_chatcn();
        let stream = ChatcnStream::play(usage_run());
        let live_row = div()
            .display(Display::Flex)
            .align_items(Align::Center)
            .gap(12.0)
            .child(context_meter(move || live(stream)))
            .child(text("Live run").text_size(12.0).text_color(move || c.get().fg_subtle));
        let levels = div()
            .display(Display::Flex)
            .align_items(Align::Center)
            .gap(28.0)
            .child(level(68_000, false))
            .child(level(166_000, false))
            .child(level(194_000, false))
            .child(level(46_000, true));
        let status_line = div()
            .display(Display::Flex)
            .align_items(Align::Center)
            .justify_content(Justify::Between)
            .width(576.0)
            .height(40.0)
            .padding_x(12.0)
            .radius(move || c.get().radius.lg)
            .border(1.0)
            .border_color(move || c.get().border)
            .background(move || c.get().card)
            .child(
                text("feature/runs-streaming")
                    .font_family(move || c.mono())
                    .text_size(12.0)
                    .text_color(move || c.get().fg_muted),
            )
            .child(context_meter(
                ContextMeterProps::new(200_000, ContextSegment::breakdown(3_100, 12_400, 70_600, 21_900))
                    .variant(ContextMeterVariant::Bar),
            ));
        let divider = div().width(560.0).child(context_compaction_divider(
            ContextCompactionDividerProps::default()
                .freed_tokens(Some(104_000))
                .note(Some("34 messages summarized".to_owned())),
        ));
        page_frame(
            "Context meter",
            "How full the context window is, with a breakdown on click and a warning before compaction.",
            [
                example("Live", live_row),
                example("Levels", levels),
                example("Status line", status_line),
                example("Compaction divider", divider),
            ],
        )
    })
    .into_element()
}

/// Filling, past the line, compacted; then the breakdown.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.wait(Duration::from_millis(400));
    s.frame("filling")?;
    s.wait(Duration::from_millis(1_800));
    s.frame("warning")?;
    s.wait(Duration::from_millis(1_400));
    s.frame("compacted")?;
    crate::gallery::click_named(s, "context-meter")?;
    s.wait(Duration::from_millis(400));
    s.frame("breakdown")?;
    Ok(())
}
