//! Camera voice view gallery.

use crate::gallery::{example, page_frame};
use crate::voice::{CameraMark, CameraVoiceStatus, CameraVoiceViewProps, camera_voice_view};
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

/// Shows representative states.
#[must_use]
pub fn render() -> Element {
    page_frame(
        "Camera voice view",
        "",
        [
            example(
                "Camera voice view",
                camera_voice_view(
                    CameraVoiceViewProps::default()
                        .status(CameraVoiceStatus::Live)
                        .media(Some(gui::text("Camera preview").into_element()))
                        .marks(vec![CameraMark {
                            id: "sample".to_owned(),
                            label: "Notebook".to_owned(),
                            x: 0.45,
                            y: 0.5,
                            ..CameraMark::default()
                        }])
                        .pointing(Some("sample".to_owned())),
                ),
            ),
            example(
                "Camera blocked",
                camera_voice_view(CameraVoiceViewProps::default().status(CameraVoiceStatus::Blocked)),
            ),
            example("Starting", camera_voice_view(CameraVoiceViewProps::default())),
        ],
    )
    .into_element()
}

/// Captures this page's interaction states.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    Ok(())
}
