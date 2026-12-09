//! Gallery for slide to approve.

use crate::gallery::{example, page_frame};
use crate::microinteractions::{SlideToApproveProps, SlideToApproveStatus, slide_to_approve};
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
                .tool_call("slide-to-approve")
                .output(crate::Json::Null)
                .build(),
        );
        page_frame(
            "Slide to approve",
            "",
            [
                example(
                    "Try it",
                    show(
                        move || !stream.parts().is_empty(),
                        || {
                            let status = gui::Signal::new(SlideToApproveStatus::Idle);
                            gui::div()
                                .display(Display::Flex)
                                .flex_direction(FlexDirection::Column)
                                .align_items(Align::Start)
                                .gap(12.0)
                                .child(slide_to_approve(move || {
                                    SlideToApproveProps::default()
                                        .label("Slide to submit the report".into())
                                        .status(status.get())
                                        .on_confirm(move || status.set(SlideToApproveStatus::Working))
                                }))
                        },
                    ),
                ),
                example(
                    "Confirmed",
                    slide_to_approve(SlideToApproveProps::default().status(SlideToApproveStatus::Done)),
                ),
                example(
                    "Declined",
                    slide_to_approve(SlideToApproveProps::default().status(SlideToApproveStatus::Error)),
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
    s.press(gui::NamedKey::End, gui::Modifiers::default());

    s.wait(Duration::from_millis(160));
    s.frame("interaction")?;
    s.wait(Duration::from_millis(750));
    s.frame("settled")?;
    Ok(())
}
