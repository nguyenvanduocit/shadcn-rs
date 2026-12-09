//! Device tilt gallery.
use crate::frames::*;
use crate::gallery::{example, page_frame};
use gui::prelude::*;

/// Render examples.
pub fn render() -> gui::Element {
    gui::once::component(|| {
        let examples = {
            [
                example(
                    "Projected tilt",
                    device_tilt(
                        DeviceTiltProps::default()
                            .mode(DeviceTiltMode::Static)
                            .from(TiltAngles {
                                x: 18.0,
                                y: -9.0,
                                z: -4.0,
                            }),
                        super::sample_screen(),
                    ),
                ),
                example(
                    "Settled",
                    device_tilt(DeviceTiltProps::default().progress(Some(1.0)), super::sample_screen()),
                ),
            ]
        };
        page_frame("Device tilt", "", examples)
    })
    .into_element()
}
/// Drive the gallery examples.
pub fn script(s: &mut gui::Scenario) -> Result<(), gui::ScenarioError> {
    s.frame("ready")?;
    s.frame("tilt")?;
    Ok(())
}
