//! Gallery for extend clip.
use super::demo_frames;
use crate::gallery::{click_named, example, page_frame};
use crate::video::{ExtendClipProps, ExtendClipStatus, extend_clip};
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

/// Render the page.
pub fn render() -> Element {
    page_frame(
        "Extend Clip",
        "Continue a clip from its last frame with a visible seam and a guarded request.",
        [example(
            "Interactive preview",
            extend_clip(
                ExtendClipProps::default()
                    .duration(8.0)
                    .frames(demo_frames().into_iter().map(|f| f.image).collect())
                    .status(ExtendClipStatus::Generating)
                    .progress(Some(0.55))
                    .default_value("The camera follows the boat".into())
                    .on_stop(|| {}),
            ),
        )],
    )
    .into_element()
}

/// Capture the initial state and exercise the main control.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("generating")?;
    click_named(s, "extend-clip-submit")?;
    s.frame("cancel-requested")?;
    Ok(())
}
