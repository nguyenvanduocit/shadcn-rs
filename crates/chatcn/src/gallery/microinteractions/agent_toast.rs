//! Gallery for agent toast.

use crate::gallery::{example, page_frame};
use crate::microinteractions::{AgentToastProps, AgentToastStatus, agent_toast};
use gui::component::{once, show};
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};
use std::time::Duration;

/// Show the response in its native states.
pub fn render() -> Element {
    once::component(|| {
        let stream = crate::ChatcnStream::play(
            crate::script()
                .assistant()
                .tool_call("agent-toast")
                .output(crate::Json::Null)
                .build(),
        );
        page_frame(
            "Agent toast",
            "",
            [
                example(
                    "Try it",
                    show(
                        move || !stream.parts().is_empty(),
                        || {
                            let status = gui::Signal::new(AgentToastStatus::NeedsInput);
                            gui::div()
                                .display(Display::Flex)
                                .flex_direction(FlexDirection::Column)
                                .align_items(Align::Start)
                                .gap(10.0)
                                .child(agent_toast(move || {
                                    AgentToastProps::default()
                                        .title("Check delivery dates".into())
                                        .status(status.get())
                                        .question("Use the revised dates?".into())
                                        .detail(if status.get() == AgentToastStatus::Done {
                                            "Dates approved".into()
                                        } else {
                                            "Awaiting a decision".into()
                                        })
                                        .on_approve(move || status.set(AgentToastStatus::Done))
                                        .on_deny(move || status.set(AgentToastStatus::Failed))
                                }))
                        },
                    ),
                ),
                example(
                    "Working",
                    agent_toast(
                        AgentToastProps::default()
                            .status(AgentToastStatus::Working)
                            .detail("Reading the release notes".into())
                            .progress(Some(0.42)),
                    ),
                ),
                example(
                    "Failed",
                    agent_toast(
                        AgentToastProps::default()
                            .status(AgentToastStatus::Failed)
                            .detail("The source became unavailable".into())
                            .on_action(|| {}),
                    ),
                ),
            ],
        )
        .into_element()
    })
    .into_element()
}

/// Capture the initial, active and settled states.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.play_motion();
    s.frame("initial")?;
    crate::gallery::click_named(s, "agent-toast-approve")?;

    s.wait(Duration::from_millis(180));
    s.frame("active")?;

    s.wait(Duration::from_millis(1120));
    s.frame("settled")?;
    Ok(())
}
