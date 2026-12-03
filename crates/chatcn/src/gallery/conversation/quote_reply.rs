//! Quote reply: select part of an answer, reply to it, and see the quote ride along with the message.

use gui::component::{once, show};
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError, Signal, TextField, div};

use super::stack;
use crate::contract::Role;
use crate::conversation::{
    ChatcnQuote, MessageProps, QuoteReplyBlockProps, QuoteReplyTriggerProps, message, quote_reply_block,
    quote_reply_chip, quote_reply_trigger,
};
use crate::gallery::{example, page_frame};
use crate::theme::use_chatcn;

const ANSWER: &str = "Move the webhook retries onto the queue. Each delivery gets three attempts with exponential \
backoff, and a failure after the last attempt lands in the dead letter table where the dashboard can replay it.";

const LONG: &str = "Each delivery gets three attempts with exponential backoff, starting at ten seconds and doubling, \
and a failure after the last attempt lands in the dead letter table, where the dashboard lists it with its payload, \
its last response and a button to replay it by hand once the receiving side is fixed.";

/// The page.
pub fn render() -> Element {
    once::component(|| {
        let c = use_chatcn();
        let quote: Signal<Option<ChatcnQuote>> = Signal::new(None);
        // gui has no selection on static text: the answer is a read-only field whose selection the trigger reads.
        let field = TextField::new(ANSWER);
        let selection = move || field.edit.with(|e| e.selected_text().to_owned());
        let answer = gui::text_input(&field)
            .named("quote-reply-answer")
            .multiline()
            .read_only(true)
            .width(pct(100.0))
            .text_size(15.0)
            .line_height(LineHeight::Px(24.0))
            .text_color(move || c.get().fg);
        let demo = stack(12.0)
            .width(560.0)
            .padding_top(44.0)
            .child(quote_reply_trigger(
                QuoteReplyTriggerProps::default()
                    .selection(selection)
                    .message_id(Some("m-2".to_owned()))
                    .on_reply(move |q| quote.set(Some(q))),
                answer,
            ))
            .child(
                div()
                    .named("quote-reply-composer")
                    .display(Display::Flex)
                    .flex_direction(FlexDirection::Column)
                    .gap(8.0)
                    .padding(8.0)
                    .radius(16.0)
                    .border(1.0)
                    .border_color(move || c.get().border)
                    .child(show(
                        move || quote.with(Option::is_some),
                        move || {
                            let q = quote.get_untracked().unwrap_or_default();
                            quote_reply_chip(q).on_remove(move || quote.set(None))
                        },
                    ))
                    .child(
                        gui::text("Ask a follow-up")
                            .padding(8.0)
                            .text_color(move || c.get().fg_subtle),
                    ),
            );
        let chips = stack(12.0)
            .width(520.0)
            .child(quote_reply_chip(ChatcnQuote::new("three attempts with exponential backoff")).on_remove(|| {}))
            .child(quote_reply_chip(ChatcnQuote::new(LONG)).on_remove(|| {}));
        let blocks = stack(16.0).width(560.0).child(
            message(MessageProps::new(Role::User)).content(
                stack(6.0)
                    .child(quote_reply_block(
                        QuoteReplyBlockProps::new(ChatcnQuote::new(LONG))
                            .end(true)
                            .on_select(|_| {}),
                    ))
                    .child(gui::text("Why ten seconds and not one?")),
            ),
        );
        page_frame(
            "Quote reply",
            "Reply to part of a message: select it, choose Reply, and the quote sits above the composer.",
            [
                example("Reply to a quote", demo),
                example("Quote chip", chips),
                example("Quote on a sent message", blocks),
            ],
        )
    })
    .into_element()
}

/// The chips and the block.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    Ok(())
}
