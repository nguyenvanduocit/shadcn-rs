//! Gallery for remember flight.

use crate::gallery::{example, page_frame};
use crate::microinteractions::{RememberFlightMemory, RememberFlightProps, remember_flight};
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
                .tool_call("remember-flight")
                .output(crate::Json::Null)
                .build(),
        );
        page_frame(
            "Remember flight",
            "",
            [example(
                "Try it",
                show(
                    move || !stream.parts().is_empty(),
                    || {
                        let next = gui::Signal::new(0_u64);
                        let receipt = gui::Signal::new(None);
                        gui::div()
                            .display(Display::Flex)
                            .flex_direction(FlexDirection::Column)
                            .align_items(Align::Start)
                            .gap(12.0)
                            .child(remember_flight(move || {
                                RememberFlightProps::default()
                                    .count(u64::from(u8::from(receipt.get().is_some())))
                                    .saved(receipt.get())
                                    .revision(next.get())
                                    .text("Prefer morning meetings".into())
                                    .from(Some(gui::Bounds {
                                        x: 10.0,
                                        y: 46.0,
                                        width: 115.0,
                                        height: 24.0,
                                    }))
                                    .to(Some(gui::Bounds {
                                        x: 0.0,
                                        y: 0.0,
                                        width: 84.0,
                                        height: 24.0,
                                    }))
                                    .on_land(move |text| {
                                        receipt.set(Some(
                                            RememberFlightMemory::default()
                                                .id(next.get_untracked().to_string())
                                                .text(text),
                                        ))
                                    })
                            }))
                            .child(
                                shadcn::button(shadcn::ButtonVariant::Outline, shadcn::ButtonSize::Sm)
                                    .named("remember-flight-demo-action")
                                    .child("Remember the meeting preference")
                                    .on_click(move |_| (move || next.update(|n| *n = n.wrapping_add(1)))()),
                            )
                    },
                ),
            )],
        )
        .into_element()
    })
    .into_element()
}

/// Record the start and final state.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.play_motion();
    s.frame("initial")?;
    crate::gallery::click_named(s, "remember-flight-demo-action")?;
    s.wait(Duration::from_millis(160));
    s.frame("interaction")?;
    s.wait(Duration::from_millis(750));
    s.frame("settled")?;
    Ok(())
}
