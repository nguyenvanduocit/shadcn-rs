//! Gallery for thumbs pour.
use crate::gallery::{example, page_frame};
use crate::microinteractions::{ThumbsPourProps, ThumbsPourValue, thumbs_pour};
use gui::component::{once, show};
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};
use std::time::Duration;

/// Build the live example and alternate states.
pub fn render() -> Element {
    once::component(|| {
        let stream = crate::ChatcnStream::play(
            crate::script()
                .assistant()
                .tool_call("thumbs-pour")
                .output(crate::Json::Null)
                .build(),
        );
        page_frame(
            "Thumbs pour",
            "",
            [
                example(
                    "Try it",
                    show(
                        move || !stream.parts().is_empty(),
                        || {
                            gui::div()
                                .display(Display::Flex)
                                .flex_direction(FlexDirection::Column)
                                .gap(12.0)
                                .child(thumbs_pour(ThumbsPourProps::default()))
                        },
                    ),
                ),
                example(
                    "Selected positive",
                    thumbs_pour(ThumbsPourProps::default().default_value(Some(ThumbsPourValue::Up))),
                ),
                example(
                    "Feedback without reasons",
                    thumbs_pour(
                        ThumbsPourProps::default()
                            .default_value(Some(ThumbsPourValue::Down))
                            .reasons(vec![]),
                    ),
                ),
            ],
        )
        .into_element()
    })
    .into_element()
}

/// Record the initial and settled interaction.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.play_motion();
    s.frame("initial")?;
    crate::gallery::click_named(s, "thumbs-pour-down")?;
    s.wait(Duration::from_millis(850));
    s.frame("settled")?;
    Ok(())
}
