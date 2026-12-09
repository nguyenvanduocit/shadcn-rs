//! Gallery for duration picker.
use crate::gallery::{click_named, example, page_frame};
use crate::video::{DurationPickerProps, VideoModelLimits, duration_picker};
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

/// Render the page.
pub fn render() -> Element {
    page_frame(
        "Duration Picker",
        "Model-bounded clip length and pricing shared by the video composers.",
        [example(
            "Interactive preview",
            duration_picker(
                DurationPickerProps::default()
                    .limits(VideoModelLimits::default().max_seconds(8.0).credits_per_second(4.0))
                    .balance(Some(13.0)),
            ),
        )],
    )
    .into_element()
}

/// Capture the initial state and exercise the main control.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    click_named(s, "duration-picker-custom")?;
    s.frame("custom")?;
    Ok(())
}
