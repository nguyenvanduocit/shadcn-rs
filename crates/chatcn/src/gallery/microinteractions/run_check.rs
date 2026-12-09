//! Gallery for run check.
use crate::gallery::{example, page_frame};
use crate::microinteractions::{RunCheckProps, RunCheckStatus, run_check};
use gui::component::{once, show};
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};
use std::time::Duration;

/// Build the live example and alternate states.
pub fn render() -> Element {
    once::component(|| {
        let stream = crate::ChatcnStream::play(
            crate::script()
                .assistant()
                .tool_call("run-check")
                .output(crate::Json::Null)
                .build(),
        );
        page_frame(
            "Run check",
            "",
            [
                example(
                    "Try it",
                    show(
                        move || !stream.parts().is_empty(),
                        || {
                            let status = gui::Signal::new(RunCheckStatus::Queued);
                            gui::div()
                                .display(Display::Flex)
                                .flex_direction(FlexDirection::Column)
                                .gap(12.0)
                                .child(run_check(move || {
                                    RunCheckProps::default().size(42.0).status(status.get())
                                }))
                                .child(
                                    shadcn::button(shadcn::ButtonVariant::Outline, shadcn::ButtonSize::Sm)
                                        .named("run-check-demo-action")
                                        .child("Start run")
                                        .on_click(move |_| (move || status.set(RunCheckStatus::Running))()),
                                )
                                .child(
                                    shadcn::button(shadcn::ButtonVariant::Outline, shadcn::ButtonSize::Sm)
                                        .named("run-check-demo-finish")
                                        .child("Finish run")
                                        .on_click(move |_| (move || status.set(RunCheckStatus::Done))()),
                                )
                        },
                    ),
                ),
                example(
                    "Waiting",
                    run_check(RunCheckProps::default().status(RunCheckStatus::Queued).size(24.0)),
                ),
                example(
                    "Failure",
                    run_check(RunCheckProps::default().status(RunCheckStatus::Error).size(40.0)),
                ),
            ],
        )
        .into_element()
    })
    .into_element()
}

/// Record the initial and settled interaction.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("initial")?;
    crate::gallery::click_named(s, "run-check-demo-action")?;
    s.wait(Duration::from_millis(200));
    s.frame("running")?;
    crate::gallery::click_named(s, "run-check-demo-finish")?;
    s.wait(Duration::from_millis(150));
    s.frame("closing arc")?;
    s.wait(Duration::from_millis(700));
    s.frame("settled")?;
    Ok(())
}
