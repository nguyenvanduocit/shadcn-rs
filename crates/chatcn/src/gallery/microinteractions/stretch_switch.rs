//! Gallery for stretch switch.

use crate::gallery::{example, page_frame};
use crate::microinteractions::{StretchSwitchProps, stretch_switch};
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
                .tool_call("stretch-switch")
                .output(crate::Json::Null)
                .build(),
        );
        page_frame(
            "Stretch switch",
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
                                .align_items(Align::Start)
                                .gap(12.0)
                                .child(stretch_switch(
                                    StretchSwitchProps::default().label("Search the web".into()),
                                ))
                        },
                    ),
                ),
                example(
                    "Enabled",
                    stretch_switch(
                        StretchSwitchProps::default()
                            .label("Images".into())
                            .default_checked(true),
                    ),
                ),
                example(
                    "Unavailable",
                    stretch_switch(
                        StretchSwitchProps::default()
                            .label("Remote tools".into())
                            .disabled(true),
                    ),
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
    crate::gallery::click_named(s, "stretch-switch")?;
    s.wait(Duration::from_millis(160));
    s.frame("interaction")?;
    s.wait(Duration::from_millis(750));
    s.frame("settled")?;
    Ok(())
}
