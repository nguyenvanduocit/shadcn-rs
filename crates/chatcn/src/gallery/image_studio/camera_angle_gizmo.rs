//! Camera angle gizmo gallery.

use super::sample;
use crate::gallery::{click_named, example, page_frame};
use crate::image_studio::{CameraAngleGizmoProps, camera_angle_gizmo};
use gui::{Element, IntoElement, Scenario, ScenarioError};

/// Render the camera angle gizmo example.
pub fn render() -> Element {
    page_frame(
        "Camera angle gizmo",
        "Orbit the subject and copy the framing request.",
        [example(
            "Camera angle gizmo",
            camera_angle_gizmo(
                CameraAngleGizmoProps::default()
                    .src(sample().and_then(|r| r.image()))
                    .alt("Desert study".to_owned()),
            ),
        )],
    )
    .into_element()
}

/// Exercise the example and capture the result.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    click_named(s, "camera-angle-gizmo-distance")?;
    s.frame("interaction")?;
    Ok(())
}
