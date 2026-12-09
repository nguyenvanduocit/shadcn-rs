//! Gallery for wave to text.

use crate::gallery::{example, page_frame};
use crate::microinteractions::{WaveToTextProps, WaveToTextStatus, wave_to_text};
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
                .tool_call("wave-to-text")
                .output(crate::Json::Null)
                .build(),
        );
        page_frame(
            "Wave to text",
            "",
            [example(
                "Try it",
                show(
                    move || !stream.parts().is_empty(),
                    || {
                        let status = gui::Signal::new(WaveToTextStatus::Listening);
                        gui::div()
                            .display(Display::Flex)
                            .flex_direction(FlexDirection::Column)
                            .align_items(Align::Start)
                            .gap(10.0)
                            .child(wave_to_text(move || {
                                WaveToTextProps::default()
                                    .status(status.get())
                                    .level(0.63)
                                    .text("Schedule the next review.".into())
                            }))
                            .child(
                                shadcn::button(shadcn::ButtonVariant::Outline, shadcn::ButtonSize::Sm)
                                    .named("wave-to-text-demo-0")
                                    .child("Transcribe")
                                    .on_click(move |_| (move || status.set(WaveToTextStatus::Transcribing))()),
                            )
                            .child(
                                shadcn::button(shadcn::ButtonVariant::Outline, shadcn::ButtonSize::Sm)
                                    .named("wave-to-text-demo-1")
                                    .child("Finish transcription")
                                    .on_click(move |_| (move || status.set(WaveToTextStatus::Done))()),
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
    crate::gallery::click_named(s, "wave-to-text-demo-0")?;

    s.wait(Duration::from_millis(180));
    s.frame("active")?;
    crate::gallery::click_named(s, "wave-to-text-demo-1")?;
    s.wait(Duration::from_millis(1120));
    s.frame("settled")?;
    Ok(())
}
