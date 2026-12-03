//! Handoff: one agent hands work to the next in a transcript, between their folded subagent rows; the second
//! handoff is still under way on a scripted stream and settles when the review agent picks it up.

use std::time::Duration;

use gui::component::once;
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError, div};
use serde_json::json;

use crate::gallery::{example, page_frame};
use crate::planning::{HandoffProps, HandoffStatus, SubagentProps, SubagentStatus, handoff, subagent};
use crate::stream::{ChatcnStream, Script, script as run};

/// The run: the coding agent hands off to review, which takes a moment to pick it up.
#[must_use]
pub fn handoff_run() -> Script {
    run()
        .assistant()
        .tool_call("handoff")
        .input(json!({ "to": "Review agent", "reason": "ready for review" }))
        .wait(Duration::from_millis(1_800))
        .output(json!("accepted"))
        .build()
}

/// The page.
pub fn render() -> Element {
    once::component(|| {
        let stream = ChatcnStream::play(handoff_run());
        let transcript = div()
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .width(560.0)
            .child(subagent(
                SubagentProps::new("Research agent", SubagentStatus::Done)
                    .summary(Some(
                        "The 4 s delay comes from the layout awaiting getProjects().".to_owned(),
                    ))
                    .tool_count(Some(7))
                    .duration(Some(Duration::from_secs(23))),
            ))
            .child(handoff(
                HandoffProps::new("Research agent", "Coding agent")
                    .reason(Some("needs a code change".to_owned()))
                    .context(Some("2 files, 1 finding".to_owned())),
            ))
            .child(subagent(
                SubagentProps::new("Coding agent", SubagentStatus::Done)
                    .summary(Some("3 files changed, +24 -9.".to_owned()))
                    .tool_count(Some(5))
                    .duration(Some(Duration::from_secs(31))),
            ))
            .child(handoff(move || {
                let accepted = stream.tool("call-1").is_some_and(|t| t.output.is_some());
                HandoffProps::new("Coding agent", "Review agent")
                    .reason(Some("ready for review".to_owned()))
                    .status(if accepted {
                        HandoffStatus::Done
                    } else {
                        HandoffStatus::Pending
                    })
            }));
        page_frame(
            "Handoff",
            "The marker between two agents in a transcript, with the reason in plain words.",
            [example("Handoff", transcript)],
        )
    })
    .into_element()
}

/// Pending, then accepted.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.wait(Duration::from_millis(300));
    s.frame("handing off")?;
    s.wait(Duration::from_millis(2_000));
    s.frame("handed off")?;
    Ok(())
}
