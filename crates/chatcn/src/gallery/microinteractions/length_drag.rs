//! Gallery for length drag.

use crate::gallery::{example, page_frame};
use crate::microinteractions::{LengthDragProps, LengthDragSentence, length_drag};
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
                .tool_call("length-drag")
                .output(crate::Json::Null)
                .build(),
        );
        page_frame(
            "Length drag",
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
                            .child(length_drag(LengthDragProps::default().sentences(vec![
                                LengthDragSentence::new("The meeting is on Thursday.", 1),
                                LengthDragSentence::new("Bring the draft.", 2),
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
