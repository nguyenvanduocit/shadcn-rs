//! Streaming caret: solid while tokens arrive, blinking after 600 ms without one, gone when the reply is done.

use std::time::Duration;

use gui::component::once;
use gui::prelude::*;
use gui::{Div, Element, Scenario, ScenarioError, Signal, div, text, text_bound};
use shadcn::{ButtonSize, ButtonVariant, button};

use super::stack;
use crate::conversation::{CaretStatus, StreamingCaretProps, streaming_caret};
use crate::gallery::{example, page_frame};

/// A line of text with the caret after it.
fn line(
    words: impl Fn() -> String + 'static,
    status: impl Fn() -> CaretStatus + 'static,
    activity: Signal<String>,
) -> Div {
    div()
        .display(Display::Flex)
        .align_items(Align::End)
        .text_size(15.0)
        .line_height(LineHeight::Px(24.0))
        .child(text_bound(words))
        .child(streaming_caret(
            StreamingCaretProps::default()
                .status(status)
                .activity(move || activity.get()),
        ))
}

/// The page.
pub fn render() -> Element {
    once::component(|| {
        let still = Signal::new("Waiting for the first token".to_owned());
        let states = stack(12.0)
            .child(line(
                || "Waiting for the first token".to_owned(),
                || CaretStatus::Waiting,
                still,
            ))
            .child(line(
                || "The ferry stops for the winter".to_owned(),
                || CaretStatus::Streaming,
                still,
            ))
            .child(
                div()
                    .display(Display::Flex)
                    .child(text("Done: no caret"))
                    .child(streaming_caret(
                        StreamingCaretProps::default().status(CaretStatus::Done),
                    )),
            );
        let words = Signal::labeled("caret demo words", "The coast bus".to_owned());
        let streaming = Signal::labeled("caret demo streaming", true);
        let live = stack(12.0)
            .child(
                button(ButtonVariant::Outline, ButtonSize::Sm)
                    .named("caret-token")
                    .child("Send a token")
                    .on_click(move |_| words.update(|w| w.push_str(" at 08:15"))),
            )
            .child(line(
                move || words.get(),
                move || {
                    if streaming.get() {
                        CaretStatus::Streaming
                    } else {
                        CaretStatus::Done
                    }
                },
                words,
            ));
        page_frame(
            "Streaming caret",
            "A block at the end of a streaming reply: solid while tokens arrive, blinking once they stop for 600 ms.",
            [example("States", states), example("Tokens", live)],
        )
    })
    .into_element()
}

/// A token, then the pause that starts the blink.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("states")?;
    crate::gallery::click_named(s, "caret-token")?;
    s.frame("a token: solid")?;
    s.wait(Duration::from_millis(700));
    s.frame("a pause: blinking")?;
    Ok(())
}
