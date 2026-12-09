//! Device stack gallery.
use super::*;
/// Render the examples for this frame.
pub fn render() -> gui::Element {
    gui::component::once::component(|| {
        let cases = {
            [
                example(
                    "Companion devices",
                    device_stack(
                        DeviceStackProps::default().inert(true),
                        sample_screen(),
                        sample_screen(),
                    ),
                ),
                example(
                    "Dark case",
                    device_stack(
                        DeviceStackProps::default()
                            .side(DeviceStackSide::Start)
                            .finish(DeviceStackFinish::Black)
                            .width(420.0),
                        sample_screen(),
                        sample_screen(),
                    ),
                ),
            ]
        };
        crate::gallery::page_frame("Device stack", "", cases)
    })
    .into_element()
}
/// Advance the frame preview.
pub fn script(s: &mut gui::Scenario) -> Result<(), gui::ScenarioError> {
    s.frame("ready")?;
    s.frame("stack")?;
    Ok(())
}
