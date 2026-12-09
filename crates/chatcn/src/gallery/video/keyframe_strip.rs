//! Gallery for keyframe strip.
use crate::gallery::{click_named, example, page_frame};
use crate::video::{KeyframeStripProps, keyframe_strip};
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

/// Render the page.
pub fn render() -> Element {
    page_frame(
        "Keyframe Strip",
        "Start, end and interior image slots with stable identity and bounded placement.",
        [example(
            "Interactive preview",
            keyframe_strip(KeyframeStripProps::default().duration(6.0).on_request_image(|_| {})),
        )],
    )
    .into_element()
}

/// Capture the initial state and exercise the main control.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("endpoints")?;
    click_named(s, "keyframe-strip-insert")?;
    s.frame("interior")?;
    Ok(())
}
