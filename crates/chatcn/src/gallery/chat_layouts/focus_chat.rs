//! Focus chat: everything showing, quiet while writing, and a failed answer.

use std::time::Duration;

use gui::component::once;
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError, div, text};

use super::{answer, failing, stack, stream_of};
use crate::chat_layouts::focus_chat;
use crate::gallery::{example, page_frame};
use crate::stream::ChatcnStream;
use crate::theme::use_chatcn;

const QUESTION: &str = "Help me tighten the opening paragraph of the grant letter.";
const REPLY: &str = "Lead with the outcome: say what the program changed for the 40 families first, then how.";

fn demo(stream: ChatcnStream, quiet: bool) -> gui::Div {
    let c = use_chatcn();
    stack(0.0)
        .height(380.0)
        .border(1.0)
        .border_color(move || c.get().border)
        .radius(12.0)
        .overflow(Overflow::Hidden)
        .child(
            focus_chat()
                .default_quiet(quiet)
                .header(move || {
                    div()
                        .padding_x(16.0)
                        .height(40.0)
                        .display(Display::Flex)
                        .align_items(Align::Center)
                        .text_size(13.0)
                        .font_weight(600)
                        .child("Grant letter")
                })
                .sidebar(move || {
                    stack(6.0)
                        .width(160.0)
                        .padding(12.0)
                        .text_size(12.0)
                        .child(text("Grant letter"))
                        .child(text("Board summary").text_color(move || c.get().fg_muted))
                        .child(text("Volunteer note").text_color(move || c.get().fg_muted))
                })
                .footer(|| {
                    div()
                        .padding_x(16.0)
                        .padding_bottom(8.0)
                        .text_size(11.0)
                        .opacity(0.6)
                        .child("212 words")
                })
                .messages(move || stream.messages())
                .status(move || stream.status())
                .error(move || stream.error())
                .on_send(move |_| stream.start())
                .on_stop(move || stream.stop())
                .on_retry(move || stream.start()),
        )
}

/// The page.
pub fn render() -> Element {
    once::component(|| {
        page_frame(
            "Focus chat",
            "A centred chat for writing: while you type, the chrome fades and earlier turns step back.",
            [
                example(
                    "Everything showing",
                    demo(stream_of(answer(QUESTION, REPLY), true), false),
                ),
                example(
                    "Quiet while writing",
                    demo(stream_of(answer(QUESTION, REPLY), true), true),
                ),
                example(
                    "A failed answer",
                    demo(
                        stream_of(
                            failing(QUESTION, "The writing model is busy. Try again in a minute."),
                            true,
                        ),
                        false,
                    ),
                ),
            ],
        )
    })
    .into_element()
}

/// The states, then the answers arrive.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.settle()?;
    s.frame("ready")?;
    s.wait(Duration::from_secs(3));
    s.frame("answered")?;
    Ok(())
}
