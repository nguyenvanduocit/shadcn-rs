//! Device preview gallery.
use crate::frames::*;
use crate::gallery::{example, page_frame};
use gui::prelude::*;

/// Render examples.
pub fn render() -> gui::Element {
    gui::once::component(|| {
        let examples = {
            [example(
                "Device selector",
                device_preview(
                    DevicePreviewProps::default()
                        .height(390.0)
                        .url("https://project.example/notes".into()),
                    super::sample_screen(),
                ),
            )]
        };
        page_frame("Device preview", "", examples)
    })
    .into_element()
}
/// Drive the gallery examples.
pub fn script(s: &mut gui::Scenario) -> Result<(), gui::ScenarioError> {
    s.frame("ready")?;
    crate::gallery::click_named(s, "device-preview-rotate")?;
    s.frame("landscape")?;
    Ok(())
}
