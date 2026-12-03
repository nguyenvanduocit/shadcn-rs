//! Send button: the full cycle in one footprint (empty, ready, sending, streaming, stopped), and every shape and
//! size in every state.

use std::time::Duration;

use gui::component::once;
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError, TextField, div, text};

use crate::composer::{SendButtonProps, SendButtonShape, SendButtonSize, SendStatus, send_button};
use crate::gallery::{example, page_frame};
use crate::stream::{ChatcnStream, script as run};
use crate::theme::use_chatcn;

/// The page.
pub fn render() -> Element {
    once::component(|| {
        let field = TextField::new("Summarize this thread");
        let reply = run()
            .user("Summarize this thread")
            .wait(Duration::from_millis(500))
            .assistant()
            .text("The thread settles on shipping the beta on Friday, after the migration lands.")
            .build();
        let stream = ChatcnStream::new(reply);
        let cycle = div()
            .display(Display::Flex)
            .align_items(Align::Center)
            .gap(8.0)
            .child(
                shadcn::input()
                    .field(field)
                    .placeholder("Message")
                    .named("send-button-input")
                    .width(280.0),
            )
            .child(send_button(
                SendButtonProps::default()
                    .status(move || SendStatus::from(stream.status()))
                    .empty(move || field.with_value(|t| t.trim().is_empty()))
                    .on_send(move || stream.start())
                    .on_stop(move || stream.stop()),
            ));
        let c = use_chatcn();
        let grid = div()
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .gap(12.0)
            .children([SendButtonShape::Round, SendButtonShape::Square].map(|shape| {
                div()
                    .display(Display::Flex)
                    .align_items(Align::Center)
                    .gap(16.0)
                    .children(
                        [SendButtonSize::Sm, SendButtonSize::Md, SendButtonSize::Lg].map(|size| {
                            div().display(Display::Flex).gap(8.0).children(
                                [
                                    (SendStatus::Idle, true),
                                    (SendStatus::Idle, false),
                                    (SendStatus::Submitting, false),
                                    (SendStatus::Streaming, false),
                                ]
                                .map(|(status, empty)| {
                                    send_button(
                                        SendButtonProps::default()
                                            .shape(shape)
                                            .size(size)
                                            .status(status)
                                            .empty(empty),
                                    )
                                }),
                            )
                        }),
                    )
            }))
            .child(
                text("Empty, ready, sending, streaming; round and square at 28, 32 and 36 px.")
                    .text_size(12.0)
                    .text_color(move || c.get().fg_subtle),
            );
        page_frame(
            "Send button",
            "Send turns into Stop in the same footprint; empty is the only reason it is inactive.",
            [example("Send to stop", cycle), example("Shapes and sizes", grid)],
        )
    })
    .into_element()
}

/// Ready, sending, streaming, stopped, then empty.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    crate::gallery::click_named(s, "send-button")?;
    s.frame("sending")?;
    s.wait(Duration::from_millis(600));
    s.frame("streaming")?;
    crate::gallery::click_named(s, "send-button")?;
    s.frame("stopped")?;
    Ok(())
}
