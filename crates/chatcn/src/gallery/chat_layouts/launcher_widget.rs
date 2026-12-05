//! Launcher widget: closed with a greeting and an unread reply, open with common questions, answered, failed, and
//! on the start side.

use std::time::Duration;

use gui::component::once;
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

use super::{answer, failing, host, stream_of};
use crate::chat_layouts::{LauncherSide, LayoutPlacement, launcher_widget};
use crate::gallery::{example, page_frame};
use crate::stream::ChatcnStream;

const QUESTION: &str = "Can I change plans later?";
const REPLY: &str = "Any time, from Settings, Plan. Upgrades apply right away and the difference is prorated; \
                     downgrades apply from the next billing month.";

fn demo(stream: ChatcnStream, open: bool, side: LauncherSide, greeting: Option<&str>, unread: usize) -> gui::Div {
    let greeting = greeting.map(str::to_owned);
    host(460.0).child(
        launcher_widget()
            .title("Saltmarsh")
            .subtitle(Some("Answers right away, a person within a working day".to_owned()))
            .greeting(greeting)
            .unread(unread)
            .side(side)
            .placement(LayoutPlacement::Contained)
            .default_open(open)
            .suggestions(vec!["Which plan includes payroll?".to_owned(), QUESTION.to_owned()])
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
        let closed = stream_of(answer(QUESTION, REPLY), false);
        let empty = stream_of(answer(QUESTION, REPLY), false);
        let answered = stream_of(answer(QUESTION, REPLY), true);
        let failed = stream_of(
            failing(
                QUESTION,
                "The assistant is not reachable right now. Try again, or email support.",
            ),
            true,
        );
        let start = stream_of(answer(QUESTION, REPLY), false);
        page_frame(
            "Launcher widget",
            "The chat bubble for a website: an unread count, a greeting that steps aside, and a panel that grows out \
             of the launcher.",
            [
                example(
                    "Closed, with a greeting and one unread reply",
                    demo(
                        closed,
                        false,
                        LauncherSide::End,
                        Some("Choosing a plan? Ask me anything about them."),
                        1,
                    ),
                ),
                example(
                    "Open and empty, with common questions",
                    demo(empty, true, LauncherSide::End, None, 0),
                ),
                example("Answered", demo(answered, true, LauncherSide::End, None, 0)),
                example(
                    "The answer failed, with Try again",
                    demo(failed, true, LauncherSide::End, None, 0),
                ),
                example(
                    "On the start side, closed",
                    demo(start, false, LauncherSide::Start, None, 0),
                ),
            ],
        )
    })
    .into_element()
}

/// The states, then the launcher opens.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.settle()?;
    s.frame("ready")?;
    s.wait(Duration::from_secs(3));
    s.frame("answered")?;
    crate::gallery::click_named(s, "launcher-widget-launcher")?;
    s.wait(Duration::from_millis(400));
    s.frame("opened")?;
    Ok(())
}
