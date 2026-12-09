//! Spatial window gallery.
use super::*;
/// Render the examples for this frame.
pub fn render() -> gui::Element {
    gui::component::once::component(|| {
        let cases = {
            [
                example(
                    "Floating panel",
                    spatial_window(
                        SpatialWindowProps::default()
                            .tabs(Some(FrameSlot::new(text("Apps"))))
                            .toolbar(Some(FrameSlot::new(text("Tools")))),
                        sample_screen(),
                    ),
                ),
                example(
                    "Fixed window",
                    spatial_window(
                        SpatialWindowProps::default().movable(false).tilt(false).active(false),
                        sample_screen(),
                    ),
                ),
            ]
        };
        crate::gallery::page_frame("Spatial window", "", cases)
    })
    .into_element()
}
/// Advance the frame preview.
pub fn script(s: &mut gui::Scenario) -> Result<(), gui::ScenarioError> {
    s.frame("ready")?;
    s.frame("stage")?;
    Ok(())
}
