//! Gallery for trace outline.

use crate::gallery::{example, page_frame};
use crate::microinteractions::{RunCheckStatus, TraceOutlineProps, trace_outline};
use gui::component::{once, show};
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};
use std::time::Duration;

/// Samples from a scripted response.
pub fn render() -> Element {
    once::component(|| {
        let stream = crate::ChatcnStream::play(
            crate::script()
                .assistant()
                .tool_call("trace-outline")
                .output(crate::Json::Null)
                .build(),
        );
        page_frame(
            "Trace outline",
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
                                .gap(12.0)
                                .child(trace_outline(
                                    TraceOutlineProps::default()
                                        .label("Index documents".into())
                                        .status(RunCheckStatus::Running)
                                        .progress(Some(0.62)),
                                ))
                        },
                    ),
                ),
                example(
                    "Unknown progress",
                    trace_outline(
                        TraceOutlineProps::default()
                            .label("Read files".into())
                            .status(RunCheckStatus::Running),
                    ),
                ),
                example(
                    "Completed",
                    trace_outline(
                        TraceOutlineProps::default()
                            .label("Build the catalogue".into())
                            .status(RunCheckStatus::Done),
                    ),
                ),
                example(
                    "Stopped at the last report",
                    trace_outline(
                        TraceOutlineProps::default()
                            .label("Synchronize".into())
                            .status(RunCheckStatus::Error)
                            .progress(Some(0.48)),
                    ),
                ),
            ],
        )
        .into_element()
    })
    .into_element()
}

/// Record the start and final state.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.play_motion();
    s.frame("initial")?;

    s.wait(Duration::from_millis(160));
    s.frame("interaction")?;
    s.wait(Duration::from_millis(750));
    s.frame("settled")?;
    Ok(())
}
