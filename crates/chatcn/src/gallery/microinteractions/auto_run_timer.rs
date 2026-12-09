//! Gallery for auto run timer.

use crate::gallery::{example, page_frame};
use crate::microinteractions::{AutoRunTimerProps, AutoRunTimerStatus, auto_run_timer};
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
                .tool_call("auto-run-timer")
                .output(crate::Json::Null)
                .build(),
        );
        page_frame(
            "Auto run timer",
            "",
            [
                example(
                    "Try it",
                    show(
                        move || !stream.parts().is_empty(),
                        || {
                            let ran = gui::Signal::new(false);
                            gui::div()
                                .display(Display::Flex)
                                .flex_direction(FlexDirection::Column)
                                .align_items(Align::Start)
                                .gap(10.0)
                                .child(auto_run_timer(move || {
                                    AutoRunTimerProps::default()
                                        .seconds(3)
                                        .action("Refresh the local search index".into())
                                        .status(if ran.get() {
                                            AutoRunTimerStatus::Done
                                        } else {
                                            AutoRunTimerStatus::Counting
                                        })
                                        .on_run(move || ran.set(true))
                                        .on_run_now(move || ran.set(true))
                                }))
                        },
                    ),
                ),
                example(
                    "Cancelled",
                    auto_run_timer(
                        AutoRunTimerProps::default()
                            .status(AutoRunTimerStatus::Cancelled)
                            .on_run_now(|| {}),
                    ),
                ),
                example(
                    "Running",
                    auto_run_timer(AutoRunTimerProps::default().status(AutoRunTimerStatus::Running)),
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

    s.wait(Duration::from_millis(180));
    s.frame("active")?;

    s.wait(Duration::from_millis(3200));
    s.frame("settled")?;
    Ok(())
}
