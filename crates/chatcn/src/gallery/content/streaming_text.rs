//! Streaming text: a summary streaming in with the square caret, and the same stream with and without the cadence
//! buffer.

use std::time::Duration;

use gui::component::once;
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError, div};
use shadcn::{ButtonSize, ButtonVariant, button};

use crate::content::{Cadence, StreamingTextProps, streaming_text};
use crate::gallery::{example, page_frame};
use crate::stream::{ChatcnStream, script as run_of};

/// The summary every demo streams.
pub const SUMMARY: &str = "The deploy failed because the build ran out of memory while bundling the dashboard.\n\
Raising the Node heap to 4 GB fixed it locally; the next deploy picked up the change and passed in 3m 12s.";

/// The assistant's text so far, and whether it is still arriving.
pub fn text_of(stream: ChatcnStream) -> (impl Fn() -> String + Clone, impl Fn() -> bool + Clone) {
    (
        move || {
            stream.with_messages(|m| {
                m.iter()
                    .rev()
                    .find(|m| m.role == crate::contract::Role::Assistant)
                    .map(crate::ChatcnMessage::text)
                    .unwrap_or_default()
            })
        },
        move || stream.status().is_busy(),
    )
}

/// The page.
pub fn render() -> Element {
    once::component(|| {
        let run = || {
            run_of()
                .wait(Duration::from_millis(300))
                .assistant()
                .text(SUMMARY)
                .build()
        };
        let plain = ChatcnStream::play(run());
        let paced = ChatcnStream::play(run());
        let (text, streaming) = text_of(plain);
        let (paced_text, paced_streaming) = text_of(paced);
        let demo = div()
            .width(520.0)
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .gap(12.0)
            .child(streaming_text(
                StreamingTextProps::default()
                    .text(text)
                    .streaming(streaming)
                    .placeholder(Some("Summarizing".to_owned())),
            ))
            .child(
                div().child(
                    button(ButtonVariant::Outline, ButtonSize::Sm)
                        .named("streaming-text-replay")
                        .child("Replay")
                        .on_click(move |_| {
                            plain.start();
                            paced.start();
                        }),
                ),
            );
        let cadence = div()
            .width(520.0)
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .gap(16.0)
            .child(streaming_text(
                StreamingTextProps::default()
                    .text(paced_text)
                    .streaming(paced_streaming)
                    .cadence(Some(Cadence::default())),
            ));
        page_frame(
            "Streaming text",
            "Plain text that streams in with the square caret, an optional cadence and one announcement when done.",
            [example("Streaming", demo), example("Cadence", cadence)],
        )
    })
    .into_element()
}

/// Waiting for the first token, mid-stream, done.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("waiting")?;
    s.wait(Duration::from_millis(800));
    s.frame("streaming")?;
    s.wait(Duration::from_millis(2_000));
    s.frame("done")?;
    Ok(())
}
