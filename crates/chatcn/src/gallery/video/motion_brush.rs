//! Gallery for motion brush.
use super::demo_frames;
use crate::gallery::{click_named, example, page_frame};
use crate::video::{MotionBrushProps, motion_brush};
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

/// Render the page.
pub fn render() -> Element {
    page_frame(
        "Motion Brush",
        "Paint motion masks and edit per-region displacement in frame coordinates.",
        [example(
            "Interactive preview",
            motion_brush(
                MotionBrushProps::default()
                    .src(demo_frames().first().map(|f| f.image.clone()))
                    .alt("Start frame".into()),
            ),
        )],
    )
    .into_element()
}

/// Capture the initial state and exercise the main control.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("blank")?;
    click_named(s, "motion-brush-add")?;
    s.frame("region")?;
    click_named(s, "motion-brush-stage")?;
    s.press(gui::NamedKey::Space, gui::Modifiers::default());
    s.frame("painted")?;
    Ok(())
}
