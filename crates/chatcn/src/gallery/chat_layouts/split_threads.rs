//! Split threads: both answered with close and swap, one still answering, and one side failed.

use std::time::Duration;

use gui::component::once;
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError, Signal};

use super::stack;
use crate::chat_layouts::{SplitPane, split_threads};
use crate::contract::{ChatcnMessage, ChatcnPart, Role};
use crate::gallery::{example, page_frame};
use crate::stream::StreamStatus;

fn say(id: &str, role: Role, text: &str) -> ChatcnMessage {
    ChatcnMessage::new(id, role).part(ChatcnPart::text(text))
}

const Q: &str = "Summarise this incident for the status page.";

fn pane(id: &str, title: &str, sub: &str, reply: Option<&str>, status: StreamStatus, error: Option<&str>) -> SplitPane {
    let mut messages = vec![say(&format!("{id}-u"), Role::User, Q)];
    if let Some(r) = reply {
        messages.push(say(&format!("{id}-a"), Role::Assistant, r));
    }
    SplitPane::new(id, title)
        .subtitle(Some(sub.to_owned()))
        .messages(messages)
        .status(status)
        .error(error.map(str::to_owned))
}

fn demo(a: SplitPane, b: SplitPane) -> gui::Div {
    let panes = Signal::new(vec![a, b]);
    stack(0.0).height(380.0).child(
        split_threads(move || panes.get())
            .on_send(|_, _| {})
            .on_reorder(move |order| {
                panes.update(|p| p.sort_by_key(|x| order.iter().position(|o| *o == x.id)));
            })
            .on_close(|_| {}),
    )
}

/// The page.
pub fn render() -> Element {
    once::component(|| {
        let short = "Checkout was slow for 22 minutes; it is fixed.";
        let long = "Between 14:02 and 14:24 UTC, card payments took up to 30 seconds. A database failover caused \
                    it. Payments are normal again and no charges were lost.";
        page_frame(
            "Split threads",
            "Two threads side by side, for comparing models or prompts: one composer for either side or both, linked \
             scrolling, and swap.",
            [
                example(
                    "Both answered, with close and swap",
                    demo(
                        pane("a", "Prompt A", "concise", Some(short), StreamStatus::Ready, None),
                        pane("b", "Prompt B", "with examples", Some(long), StreamStatus::Ready, None),
                    ),
                ),
                example(
                    "One side still answering",
                    demo(
                        pane("a", "Prompt A", "concise", Some(short), StreamStatus::Ready, None),
                        pane("b", "Prompt B", "with examples", None, StreamStatus::Submitted, None),
                    ),
                ),
                example(
                    "One side failed",
                    demo(
                        pane("a", "Prompt A", "concise", Some(short), StreamStatus::Ready, None),
                        pane(
                            "b",
                            "Prompt B",
                            "with examples",
                            None,
                            StreamStatus::Error,
                            Some("The model timed out."),
                        ),
                    ),
                ),
            ],
        )
    })
    .into_element()
}

/// The states, then a swap.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.settle()?;
    s.frame("ready")?;
    crate::gallery::click_named(s, "split-threads-swap")?;
    s.wait(Duration::from_millis(300));
    s.frame("swapped")?;
    Ok(())
}
