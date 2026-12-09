//! Gallery for timecode.
use crate::gallery::{click_named, example, page_frame};
use crate::video::{FrameRate, TimecodeProps, timecode};
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

/// Render the page.
pub fn render() -> Element {
    page_frame(
        "Timecode",
        "SMPTE frame labels and frame-accurate time entry.",
        [example(
            "Interactive preview",
            timecode(
                TimecodeProps::default()
                    .fps(FrameRate::F2997)
                    .drop_frame(true)
                    .default_value(60.06)
                    .show_rate(true)
                    .max(Some(120.0)),
            ),
        )],
    )
    .into_element()
}

/// Capture the initial state and exercise the main control.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    click_named(s, "timecode-field")?;
    s.press(gui::NamedKey::ArrowRight, gui::Modifiers::default());
    s.frame("advanced")?;
    Ok(())
}
