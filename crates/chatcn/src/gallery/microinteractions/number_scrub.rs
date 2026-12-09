//! Gallery for number scrub.
use crate::gallery::{example, page_frame};
use crate::microinteractions::{NumberScrubFormat, NumberScrubProps, number_scrub};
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
                .tool_call("number-scrub")
                .output(crate::Json::Null)
                .build(),
        );
        page_frame(
            "Number scrub",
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
                                .child(number_scrub(
                                    NumberScrubProps::default()
                                        .label("Temperature".into())
                                        .default_value(0.7)
                                        .max(2.0),
                                ))
                        },
                    ),
                ),
                example(
                    "Seconds",
                    number_scrub(
                        NumberScrubProps::default()
                            .label("Timeout".into())
                            .max(60.0)
                            .step(1.0)
                            .default_value(10.0)
                            .detents(vec![5.0, 10.0, 30.0])
                            .format(Some(NumberScrubFormat::new(|v| format!("{v:.0} s")))),
                    ),
                ),
                example(
                    "Percent",
                    number_scrub(
                        NumberScrubProps::default()
                            .label("Sample rate".into())
                            .default_value(0.9)
                            .format(Some(NumberScrubFormat::new(|v| format!("{:.0}%", 100.0 * v)))),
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
