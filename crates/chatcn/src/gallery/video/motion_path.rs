//! Gallery for motion path.
use super::demo_frames;
use crate::gallery::{click_named, example, page_frame};
use crate::video::{MotionPathPoint, MotionPathProps, VideoPoint, motion_path};
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

/// Render the page.
pub fn render() -> Element {
    page_frame(
        "Motion Path",
        "A spatial path and a CSS-style cubic timing curve with a shared preview.",
        [example(
            "Interactive preview",
            motion_path(
                MotionPathProps::default()
                    .alt("Estuary".into())
                    .default_points(vec![
                        MotionPathPoint::default()
                            .id("a".into())
                            .point(VideoPoint { x: 0.1, y: 0.8 }),
                        MotionPathPoint::default()
                            .id("b".into())
                            .point(VideoPoint { x: 0.8, y: 0.2 }),
                    ])
                    .src(demo_frames().first().map(|f| f.image.clone())),
            ),
        )],
    )
    .into_element()
}

/// Capture the initial state and exercise the main control.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("path")?;
    click_named(s, "motion-path-add")?;
    s.frame("point")?;
    Ok(())
}
