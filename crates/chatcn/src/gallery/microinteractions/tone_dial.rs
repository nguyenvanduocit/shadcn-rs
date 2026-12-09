//! Gallery for tone dial.

use crate::gallery::{example, page_frame};
use crate::microinteractions::{ToneDialProps, ToneDialVariant, tone_dial};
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
                .tool_call("tone-dial")
                .output(crate::Json::Null)
                .build(),
        );
        page_frame(
            "Tone dial",
            "",
            [example(
                "Try it",
                show(
                    move || !stream.parts().is_empty(),
                    || {
                        gui::div()
                            .display(Display::Flex)
                            .flex_direction(FlexDirection::Column)
                            .align_items(Align::Start)
                            .gap(10.0)
                            .child(tone_dial(ToneDialProps::default().variants(vec![
                                ToneDialVariant::new("Formal", "The report is ready."),
                                ToneDialVariant::new("Casual", "The report is good to go."),
                            ])))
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

    s.press(gui::NamedKey::Tab, gui::Modifiers::default());
    s.press(gui::NamedKey::End, gui::Modifiers::default());
    s.wait(Duration::from_millis(180));
    s.frame("active")?;

    s.wait(Duration::from_millis(1120));
    s.frame("settled")?;
    Ok(())
}
