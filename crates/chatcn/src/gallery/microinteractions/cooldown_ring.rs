//! Gallery for cooldown ring.
use crate::gallery::{example, page_frame};
use crate::microinteractions::{CooldownRingProps, cooldown_ring};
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
                .tool_call("cooldown-ring")
                .output(crate::Json::Null)
                .build(),
        );
        page_frame(
            "Cooldown ring",
            "",
            [example(
                "Try it",
                show(
                    move || !stream.parts().is_empty(),
                    || {
                        let until = gui::clock::wall_time() + std::time::Duration::from_secs(3);
                        gui::div()
                            .display(Display::Flex)
                            .flex_direction(FlexDirection::Column)
                            .gap(12.0)
                            .child(cooldown_ring(
                                CooldownRingProps::default()
                                    .until(until)
                                    .total(std::time::Duration::from_secs(3))
                                    .on_retry(|| {}),
                            ))
                    },
                ),
            )],
        )
        .into_element()
    })
    .into_element()
}

/// Record the initial and settled interaction.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.play_motion();
    s.frame("initial")?;
    s.wait(Duration::from_millis(3200));
    s.frame("settled")?;
    Ok(())
}
