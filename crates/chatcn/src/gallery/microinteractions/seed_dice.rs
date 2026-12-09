//! Gallery for seed dice.
use crate::gallery::{example, page_frame};
use crate::microinteractions::{SeedDiceProps, seed_dice};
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
                .tool_call("seed-dice")
                .output(crate::Json::Null)
                .build(),
        );
        page_frame(
            "Seed dice",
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
                                .child(seed_dice(SeedDiceProps::default().default_seed(1733)))
                        },
                    ),
                ),
                example(
                    "Locked seed",
                    seed_dice(SeedDiceProps::default().default_locked(true).default_seed(4092)),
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
    crate::gallery::click_named(s, "seed-dice-roll")?;
    s.wait(Duration::from_millis(140));
    s.frame("in motion")?;
    s.wait(Duration::from_millis(710));
    s.frame("settled")?;
    Ok(())
}
