//! Gallery for subagent bud.

use crate::gallery::{example, page_frame};
use crate::microinteractions::{RunCheckStatus, SubagentBudAgent, SubagentBudProps, subagent_bud};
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
                .tool_call("subagent-bud")
                .output(crate::Json::Null)
                .build(),
        );
        page_frame(
            "Subagent bud",
            "",
            [example(
                "Try it",
                show(
                    move || !stream.parts().is_empty(),
                    || {
                        let spawned = gui::Signal::new(0_u64);
                        gui::div()
                            .display(Display::Flex)
                            .flex_direction(FlexDirection::Column)
                            .align_items(Align::Start)
                            .gap(10.0)
                            .child(subagent_bud(move || {
                                SubagentBudProps::default()
                                    .parent(SubagentBudAgent::new(
                                        "lead",
                                        "Coordinate the review",
                                        RunCheckStatus::Running,
                                    ))
                                    .agents(
                                        (0..spawned.get())
                                            .map(|i| {
                                                SubagentBudAgent::new(
                                                    format!("worker-{i}"),
                                                    format!("Review source {}", i + 1),
                                                    RunCheckStatus::Queued,
                                                )
                                            })
                                            .collect(),
                                    )
                            }))
                            .child(
                                shadcn::button(shadcn::ButtonVariant::Outline, shadcn::ButtonSize::Sm)
                                    .named("subagent-bud-demo-0")
                                    .child("Delegate a source")
                                    .on_click(move |_| {
                                        (move || spawned.update(|n| *n = n.saturating_add(1).min(12)))()
                                    }),
                            )
                    },
                ),
            )],
        )
        .into_element()
    })
    .into_element()
}

/// Capture the initial, active and settled states.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.play_motion();
    s.frame("initial")?;
    crate::gallery::click_named(s, "subagent-bud-demo-0")?;

    s.wait(Duration::from_millis(180));
    s.frame("active")?;

    s.wait(Duration::from_millis(1120));
    s.frame("settled")?;
    Ok(())
}
