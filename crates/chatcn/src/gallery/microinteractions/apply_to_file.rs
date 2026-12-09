//! Gallery for apply to file.

use crate::gallery::{example, page_frame};
use crate::microinteractions::{ApplyToFileProps, ApplyToFileStatus, ApplyToFileTabProps, apply_to_file};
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
                .tool_call("apply-to-file")
                .output(crate::Json::Null)
                .build(),
        );
        page_frame(
            "Apply to file",
            "",
            [
                example(
                    "Try it",
                    show(
                        move || !stream.parts().is_empty(),
                        || {
                            let state = gui::Signal::new(ApplyToFileStatus::Idle);
                            gui::div()
                                .display(Display::Flex)
                                .flex_direction(FlexDirection::Column)
                                .align_items(Align::Start)
                                .gap(10.0)
                                .child(apply_to_file(move || {
                                    ApplyToFileProps::default()
                                        .status(state.get())
                                        .preview("update(schedule)".into())
                                        .from(Some(gui::Bounds {
                                            x: 5.0,
                                            y: 90.0,
                                            width: 145.0,
                                            height: 35.0,
                                        }))
                                        .target(Some(gui::Bounds {
                                            x: 0.0,
                                            y: 0.0,
                                            width: 100.0,
                                            height: 24.0,
                                        }))
                                        .tab(Some(
                                            ApplyToFileTabProps::default()
                                                .name("schedule.rs".into())
                                                .active(true)
                                                .added(if state.get() == ApplyToFileStatus::Applied {
                                                    9
                                                } else {
                                                    0
                                                })
                                                .removed(if state.get() == ApplyToFileStatus::Applied {
                                                    4
                                                } else {
                                                    0
                                                }),
                                        ))
                                        .on_apply(move || state.set(ApplyToFileStatus::Applied))
                                        .on_undo(move || state.set(ApplyToFileStatus::Idle))
                                }))
                        },
                    ),
                ),
                example(
                    "Unavailable target",
                    apply_to_file(ApplyToFileProps::default().status(ApplyToFileStatus::Error)),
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
    crate::gallery::click_named(s, "apply-to-file-action")?;

    s.wait(Duration::from_millis(180));
    s.frame("active")?;

    s.wait(Duration::from_millis(1120));
    s.frame("settled")?;
    Ok(())
}
