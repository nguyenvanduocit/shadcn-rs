//! Gallery for regenerate stack.

use crate::gallery::{example, page_frame};
use crate::microinteractions::{RegenerateStackProps, RegenerateStackVersion, regenerate_stack};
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
                .tool_call("regenerate-stack")
                .output(crate::Json::Null)
                .build(),
        );
        page_frame(
            "Regenerate stack",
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
                                .child(regenerate_stack(RegenerateStackProps::default().versions(vec![
                                    RegenerateStackVersion::new("v1", gui::text("First proposal")),
                                    RegenerateStackVersion::new("v2", gui::text("Second proposal")),
                                ])))
                        },
                    ),
                ),
                example(
                    "Waiting for the new answer",
                    regenerate_stack(RegenerateStackProps::default().versions(vec![
                        RegenerateStackVersion::new("1", gui::text("An earlier answer")),
                        RegenerateStackVersion::pending("2"),
                    ])),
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
    crate::gallery::click_named(s, "regenerate-stack-previous")?;
    s.wait(Duration::from_millis(160));
    s.frame("interaction")?;
    s.wait(Duration::from_millis(750));
    s.frame("settled")?;
    Ok(())
}
