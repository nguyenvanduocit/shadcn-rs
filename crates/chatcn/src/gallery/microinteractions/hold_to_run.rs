//! Gallery for hold to run.

use crate::gallery::{example, page_frame};
use crate::microinteractions::{HoldToRunProps, HoldToRunStatus, HoldToRunTone, hold_to_run};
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
                .tool_call("hold-to-run")
                .output(crate::Json::Null)
                .build(),
        );
        page_frame(
            "Hold to run",
            "",
            [
                example(
                    "Try it",
                    show(
                        move || !stream.parts().is_empty(),
                        || {
                            let status = gui::Signal::new(HoldToRunStatus::Idle);
                            gui::div()
                                .display(Display::Flex)
                                .flex_direction(FlexDirection::Column)
                                .align_items(Align::Start)
                                .gap(12.0)
                                .child(hold_to_run(move || {
                                    HoldToRunProps::default()
                                        .command("Publish the documentation".into())
                                        .status(status.get())
                                        .on_confirm(move || status.set(HoldToRunStatus::Running))
                                }))
                        },
                    ),
                ),
                example(
                    "Completed",
                    hold_to_run(
                        HoldToRunProps::default()
                            .command("Build documentation".into())
                            .status(HoldToRunStatus::Done),
                    ),
                ),
                example(
                    "Failed",
                    hold_to_run(
                        HoldToRunProps::default()
                            .command("Update staging index".into())
                            .tone(HoldToRunTone::Danger)
                            .status(HoldToRunStatus::Error),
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
    s.press(gui::NamedKey::Tab, gui::Modifiers::default());
    s.hold(gui::NamedKey::Space, 75);

    s.wait(Duration::from_millis(160));
    s.frame("interaction")?;
    s.wait(Duration::from_millis(750));
    s.frame("settled")?;
    Ok(())
}
