//! Gallery for barge in.

use crate::gallery::{example, page_frame};
use crate::microinteractions::{BargeInProps, BargeInSpeaker, barge_in};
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
                .tool_call("barge-in")
                .output(crate::Json::Null)
                .build(),
        );
        page_frame(
            "Barge in",
            "",
            [example(
                "Try it",
                show(
                    move || !stream.parts().is_empty(),
                    || {
                        let speaker = gui::Signal::new(BargeInSpeaker::Agent);
                        gui::div()
                            .display(Display::Flex)
                            .flex_direction(FlexDirection::Column)
                            .align_items(Align::Start)
                            .gap(10.0)
                            .child(barge_in(move || {
                                BargeInProps::default()
                                    .speaker(speaker.get())
                                    .agent_level(0.75)
                                    .user_level(0.68)
                            }))
                            .child(
                                shadcn::button(shadcn::ButtonVariant::Outline, shadcn::ButtonSize::Sm)
                                    .named("barge-in-demo-0")
                                    .child("Start talking")
                                    .on_click(move |_| (move || speaker.set(BargeInSpeaker::User))()),
                            )
                            .child(
                                shadcn::button(shadcn::ButtonVariant::Outline, shadcn::ButtonSize::Sm)
                                    .named("barge-in-demo-1")
                                    .child("Yield the floor")
                                    .on_click(move |_| (move || speaker.set(BargeInSpeaker::Agent))()),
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
    crate::gallery::click_named(s, "barge-in-demo-0")?;

    s.wait(Duration::from_millis(180));
    s.frame("active")?;

    s.wait(Duration::from_millis(1120));
    s.frame("settled")?;
    Ok(())
}
