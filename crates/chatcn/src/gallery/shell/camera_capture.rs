//! Camera capture gallery.

use crate::gallery::{click_named, example, page_frame};
use crate::shell::{CameraCaptureProps, CameraFrame, camera_capture};
use gui::{Element, IntoElement, Scenario, ScenarioError};

/// Render the camera capture example.
pub fn render() -> Element {
    page_frame(
        "Camera capture",
        "Freeze a frame, pick an area and add a question.",
        [example(
            "Camera capture",
            camera_capture(
                CameraCaptureProps::default()
                    .suggestions(vec!["Describe this image".into()])
                    .still(
                        gui::ImageSource::from_rgba(
                            2,
                            2,
                            &[
                                40, 80, 110, 255, 84, 124, 144, 255, 125, 160, 130, 255, 82, 124, 109, 255,
                            ],
                        )
                        .map(|image| CameraFrame {
                            image,
                            alt: "Camera sample".into(),
                        }),
                    ),
            ),
        )],
    )
    .into_element()
}

/// Exercise the example and capture both states.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    click_named(s, "camera-capture-shutter")?;
    click_named(s, "camera-capture-suggestion")?;
    s.frame("photo question")?;
    Ok(())
}
