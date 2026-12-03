//! Receipt chat: answers print out of a slot, are cut and settle into the thread; and its states.

use std::time::Duration;

use gui::component::once;
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError, div};

use crate::conversation::{ReceiptMeta, ReceiptStatus, receipt_chat};
use crate::gallery::{example, page_frame};
use crate::stream::{ChatcnStream, StreamStatus, script};
use crate::theme::use_chatcn;
use crate::{ChatcnMessage, ChatcnPart, Role};

const BILL: &str = "Here is the split.\n\n| Item | € |\n|---|---|\n| Coffee and cake | 64.00 |\n| **Each of 3** | **21.34** |\n\nOne of you pays 21.32 so it adds up.";

fn status_of(s: StreamStatus) -> ReceiptStatus {
    match s {
        StreamStatus::Ready => ReceiptStatus::Ready,
        StreamStatus::Submitted => ReceiptStatus::Submitted,
        StreamStatus::Streaming => ReceiptStatus::Streaming,
        StreamStatus::Error => ReceiptStatus::Error,
    }
}

fn frame(body: impl IntoElement) -> gui::Div {
    let c = use_chatcn();
    div()
        .width(360.0)
        .height(480.0)
        .radius(move || c.get().radius.xl)
        .border(1.0)
        .border_color(move || c.get().border)
        .overflow(Overflow::Hidden)
        .child(body)
}

fn done(id: &str, text: &str) -> Vec<ChatcnMessage> {
    vec![
        ChatcnMessage::new(format!("{id}-u"), Role::User)
            .part(ChatcnPart::text("Split €64 for coffee and cake between 3")),
        ChatcnMessage::new(id, Role::Assistant).part(ChatcnPart::text(text)),
    ]
}

/// The page.
pub fn render() -> Element {
    once::component(|| {
        let stream = ChatcnStream::play(
            script()
                .user("Split €64 for coffee and cake between 3")
                .assistant()
                .text(BILL)
                .build(),
        );
        let meta = |m: &ChatcnMessage| {
            ReceiptMeta::default()
                .tokens(Some(38))
                .duration_ms(Some(1_400))
                .time(Some("11:20 PM".to_owned()))
                .stopped(m.id.ends_with("stopped"))
        };
        let live = frame(
            receipt_chat(move || stream.messages())
                .status(move || status_of(stream.status()))
                .title("Pocket ledger")
                .meta(meta)
                .on_stop(move || stream.stop()),
        );
        let user_only =
            vec![ChatcnMessage::new("u", Role::User).part(ChatcnPart::text("Split €64 for coffee and cake between 3"))];
        let states = div()
            .display(Display::Flex)
            .flex_wrap(true)
            .gap(16.0)
            .child(frame(receipt_chat(Vec::new()).title("Pocket ledger")))
            .child(frame(receipt_chat(user_only.clone()).status(ReceiptStatus::Submitted)))
            .child(frame(
                receipt_chat(user_only)
                    .status(ReceiptStatus::Error)
                    .error("The printer lost the answer. Check your connection, then retry.".to_owned())
                    .on_retry(|| {}),
            ))
            .child(frame(
                receipt_chat(done(
                    "a-stopped",
                    "A week of lunches under €40.\n\n| Day | € |\n|---|---|\n| Monday | 4.20 |",
                ))
                .title("Pocket ledger")
                .meta(meta),
            ));
        page_frame(
            "Receipt chat",
            "Chat as a receipt printer: each answer prints out of a slot, is cut, and settles into the thread.",
            [example("Receipt chat", live), example("States", states)],
        )
    })
    .into_element()
}

/// Printing, then printed.
pub fn script_frames(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.wait(Duration::from_millis(600));
    s.frame("printing")?;
    s.wait(Duration::from_millis(6_000));
    s.frame("printed")?;
    Ok(())
}
