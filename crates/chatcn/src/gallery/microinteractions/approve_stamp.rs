//! Gallery for approve stamp.

use crate::gallery::{example, page_frame};
use crate::microinteractions::{ApproveStampProps, ApproveStampStatus, MicrointeractionContent, approve_stamp};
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
                .tool_call("approve-stamp")
                .output(crate::Json::Null)
                .build(),
        );
        page_frame(
            "Approve stamp",
            "",
            [example(
                "Try it",
                show(
                    move || !stream.parts().is_empty(),
                    || {
                        let state = gui::Signal::new(ApproveStampStatus::Pending);
                        let content = MicrointeractionContent::new(gui::text("Travel reimbursement"));
                        gui::div()
                            .display(Display::Flex)
                            .flex_direction(FlexDirection::Column)
                            .align_items(Align::Start)
                            .gap(10.0)
                            .child(approve_stamp(move || {
                                ApproveStampProps::default()
                                    .status(state.get())
                                    .note("Reviewed today".into())
                                    .content(Some(content.clone()))
                            }))
                            .child(
                                shadcn::button(shadcn::ButtonVariant::Outline, shadcn::ButtonSize::Sm)
                                    .named("approve-stamp-demo-0")
                                    .child("Approve")
                                    .on_click(move |_| (move || state.set(ApproveStampStatus::Approved))()),
                            )
                            .child(
                                shadcn::button(shadcn::ButtonVariant::Outline, shadcn::ButtonSize::Sm)
                                    .named("approve-stamp-demo-1")
                                    .child("Decline")
                                    .on_click(move |_| (move || state.set(ApproveStampStatus::Declined))()),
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
    crate::gallery::click_named(s, "approve-stamp-demo-0")?;

    s.wait(Duration::from_millis(180));
    s.frame("active")?;

    s.wait(Duration::from_millis(1120));
    s.frame("settled")?;
    Ok(())
}
