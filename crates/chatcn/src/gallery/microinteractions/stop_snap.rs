//! Gallery for stop snap.

use crate::gallery::{example, page_frame};
use crate::microinteractions::{StopSnapProps, StopSnapStatus, stop_snap};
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
                .tool_call("stop-snap")
                .output(crate::Json::Null)
                .build(),
        );
        page_frame(
            "Stop snap",
            "",
            [
                example(
                    "Try it",
                    show(
                        move || !stream.parts().is_empty(),
                        || {
                            let status = gui::Signal::new(StopSnapStatus::Streaming);
                            gui::div()
                                .display(Display::Flex)
                                .flex_direction(FlexDirection::Column)
                                .align_items(Align::Start)
                                .gap(12.0)
                                .child(gui::text("The sample ends at the next checkpoint."))
                                .child(stop_snap(move || {
                                    StopSnapProps::default()
                                        .status(status.get())
                                        .from(Some(gui::Bounds {
                                            x: 20.0,
                                            y: 30.0,
                                            width: 16.0,
                                            height: 16.0,
                                        }))
                                        .detail(Some("214 tokens".into()))
                                }))
                                .child(
                                    shadcn::button(shadcn::ButtonVariant::Outline, shadcn::ButtonSize::Sm)
                                        .named("stop-snap-demo-action")
                                        .child("Stop")
                                        .on_click(move |_| (move || status.set(StopSnapStatus::Stopped))()),
                                )
                        },
                    ),
                ),
                example(
                    "Natural end",
                    stop_snap(StopSnapProps::default().status(StopSnapStatus::Done)),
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
    crate::gallery::click_named(s, "stop-snap-demo-action")?;
    s.wait(Duration::from_millis(160));
    s.frame("interaction")?;
    s.wait(Duration::from_millis(750));
    s.frame("settled")?;
    Ok(())
}
