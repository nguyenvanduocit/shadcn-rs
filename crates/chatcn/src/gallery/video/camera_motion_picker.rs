//! Gallery for camera motion picker.
use crate::gallery::{click_named, example, page_frame};
use crate::video::{CameraMotionPickerProps, CameraMoveId, camera_motion_picker};
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

/// Render the page.
pub fn render() -> Element {
    page_frame(
        "Camera Motion Picker",
        "Ordered camera moves with editable direction, intensity and readable prompt text.",
        [example(
            "Interactive preview",
            camera_motion_picker(
                CameraMotionPickerProps::default()
                    .moves(vec![CameraMoveId::Dolly, CameraMoveId::Orbit])
                    .max(1)
                    .default_intensity(0.35),
            ),
        )],
    )
    .into_element()
}

/// Capture the initial state and exercise the main control.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("static")?;
    click_named(s, "camera-motion-picker-tile")?;
    s.frame("picked")?;
    Ok(())
}
