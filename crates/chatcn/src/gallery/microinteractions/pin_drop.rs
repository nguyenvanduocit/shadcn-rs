//! Gallery for pin drop.
use crate::gallery::{example, page_frame};
use crate::microinteractions::{PinDropProps, pin_drop};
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
                .tool_call("pin-drop")
                .output(crate::Json::Null)
                .build(),
        );
        page_frame(
            "Pin drop",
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
                                .child(pin_drop(
                                    PinDropProps::default().label("Architecture discussion".into()),
                                ))
                        },
                    ),
                ),
                example(
                    "Pinned",
                    pin_drop(
                        PinDropProps::default()
                            .label("Design notes".into())
                            .default_pinned(true),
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
    crate::gallery::click_named(s, "pin-drop")?;
    s.wait(Duration::from_millis(850));
    s.frame("settled")?;
    Ok(())
}
