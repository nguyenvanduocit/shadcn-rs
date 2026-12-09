//! Gallery for task dock.

use crate::gallery::{example, page_frame};
use crate::microinteractions::{RunCheckStatus, TaskDockProps, TaskDockTask, task_dock};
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
                .tool_call("task-dock")
                .output(crate::Json::Null)
                .build(),
        );
        page_frame(
            "Task dock",
            "",
            [
                example(
                    "Try it",
                    show(
                        move || !stream.parts().is_empty(),
                        || {
                            gui::div()
                                .display(Display::Flex)
                                .flex_direction(FlexDirection::Column)
                                .align_items(Align::Start)
                                .gap(10.0)
                                .child(task_dock(
                                    TaskDockProps::default().task(
                                        TaskDockTask::default()
                                            .title("Render the report".into())
                                            .short(Some("Rendering".into()))
                                            .progress(0.52),
                                    ),
                                ))
                        },
                    ),
                ),
                example(
                    "Completed in dock",
                    task_dock(
                        TaskDockProps::default()
                            .task(
                                TaskDockTask::default()
                                    .title("Export the report".into())
                                    .status(RunCheckStatus::Done)
                                    .progress(1.0),
                            )
                            .default_docked(true),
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
    crate::gallery::click_named(s, "task-dock-minimise")?;

    s.wait(Duration::from_millis(180));
    s.frame("active")?;

    s.wait(Duration::from_millis(1120));
    s.frame("settled")?;
    Ok(())
}
