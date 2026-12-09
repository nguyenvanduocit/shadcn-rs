//! Level meter example.

use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

use crate::audio::{LevelMeterOrientation, LevelMeterProps, level_meter};
use crate::gallery::{example, page_frame};

fn preview() -> Element {
    level_meter(LevelMeterProps::default().level(vec![1.0, 0.32]).scale(true))
}

/// Build the page.
pub fn render() -> Element {
    page_frame(
        "Level meter",
        "Monitor channel levels and clear latched clipping.",
        [
            example("Level meter", preview()),
            example(
                "Horizontal mono",
                level_meter(
                    LevelMeterProps::default()
                        .level(vec![0.18])
                        .orientation(LevelMeterOrientation::Horizontal)
                        .scale(true),
                ),
            ),
        ],
    )
    .into_element()
}

/// Capture the example.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    crate::gallery::click_named(s, "level-meter-clip")?;
    s.frame("interaction").map(|_| ())
}
