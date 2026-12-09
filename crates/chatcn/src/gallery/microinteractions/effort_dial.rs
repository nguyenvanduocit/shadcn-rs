//! Gallery for effort dial.
use crate::gallery::{example, page_frame};
use crate::microinteractions::{EffortDialOption, EffortDialProps, effort_dial};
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
                .tool_call("effort-dial")
                .output(crate::Json::Null)
                .build(),
        );
        page_frame(
            "Effort dial",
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
                                .child(effort_dial(EffortDialProps::default()))
                        },
                    ),
                ),
                example(
                    "Unavailable while running",
                    effort_dial(EffortDialProps::default().disabled(true)),
                ),
                example(
                    "Three detents",
                    effort_dial(
                        EffortDialProps::default()
                            .options(vec![
                                EffortDialOption::new("fast", "Fast"),
                                EffortDialOption::new("deep", "Deep"),
                                EffortDialOption::new("max", "Max"),
                            ])
                            .default_value("deep".into()),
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
