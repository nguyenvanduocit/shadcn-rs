//! Gallery for copy flight.
use crate::gallery::{example, page_frame};
use crate::microinteractions::{CopyFlightProps, CopyFlightSize, CopyFlightVariant, copy_flight};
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
                .tool_call("copy-flight")
                .output(crate::Json::Null)
                .build(),
        );
        page_frame(
            "Copy flight",
            "",
            [
                example(
                    "Try it",
                    show(
                        move || !stream.parts().is_empty(),
                        || {
                            let words = "const region = \"west\";\nconst retries = 2;";
                            gui::div()
                                .display(Display::Flex)
                                .flex_direction(FlexDirection::Column)
                                .gap(12.0)
                                .child(gui::text(words))
                                .child(copy_flight(CopyFlightProps::default().value(words.into()).from(Some(
                                    gui::Bounds {
                                        x: 24.0,
                                        y: 92.0,
                                        width: 235.0,
                                        height: 36.0,
                                    },
                                ))))
                        },
                    ),
                ),
                example(
                    "Icon only",
                    copy_flight(CopyFlightProps::default().value("A short excerpt".into()).label(None)),
                ),
                example(
                    "Share link",
                    copy_flight(
                        CopyFlightProps::default()
                            .value("https://example.org/report".into())
                            .variant(CopyFlightVariant::Outline)
                            .show_lines(false)
                            .size(CopyFlightSize::Medium),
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
    s.wait(Duration::from_millis(850));
    s.frame("settled")?;
    Ok(())
}
