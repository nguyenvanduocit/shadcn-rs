//! Ask popover: a handbook paragraph; a selection offers Ask, and the answer streams in a popover beside it.

use std::time::Duration;

use gui::component::once;
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError, TextField, text_input};

use super::{answer, failing, stack, stream_of};
use crate::chat_layouts::ask_popover;
use crate::gallery::{example, page_frame};
use crate::stream::ChatcnStream;
use crate::theme::use_chatcn;

const TEXT: &str = "Expenses over 500 EUR need a second approver from finance. Receipts are kept for seven years, \
                    and a missing receipt needs a signed note from your manager.";
const QUOTE: &str = "a missing receipt needs a signed note from your manager";

fn demo(stream: ChatcnStream, quote: Option<&str>) -> gui::Div {
    let c = use_chatcn();
    let field = TextField::new(TEXT);
    let page = text_input(&field)
        .multiline()
        .read_only(true)
        .named("ask-popover-text")
        .aria_label(Some("Handbook".to_owned()))
        .width(pct(100.0))
        .text_size(14.0)
        .text_color(move || c.get().fg);
    let mut pop = ask_popover(page)
        .target(field)
        .messages(move || stream.messages())
        .status(move || stream.status())
        .error(move || stream.error())
        .on_ask(move |_, _| stream.start())
        .on_stop(move || stream.stop())
        .on_retry(move || stream.start())
        .on_dismiss(|| {})
        .on_promote(|_| {});
    if let Some(q) = quote {
        pop = pop.default_quote(q);
    }
    stack(0.0)
        .height(if quote.is_some() { 520.0 } else { 120.0 })
        .max_width(560.0)
        .child(pop)
}

/// The page.
pub fn render() -> Element {
    once::component(|| {
        let idle = stream_of(answer("Who signs it?", "Your direct manager."), false);
        let answered = stream_of(
            answer(
                "Who signs the note?",
                "Your direct manager signs it, and finance files it with the claim.",
            ),
            true,
        );
        let failed = stream_of(
            failing("Who signs the note?", "The handbook service did not answer."),
            true,
        );
        page_frame(
            "Ask popover",
            "Ask about any selection: an Ask button at the selection, the answer streaming right there, and a way to \
             keep it as a thread.",
            [
                example("Select some text to ask about it", demo(idle, None)),
                example("Answered, with Continue in a thread", demo(answered, Some(QUOTE))),
                example("A failed answer", demo(failed, Some(QUOTE))),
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
