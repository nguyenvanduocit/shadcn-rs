//! Tablet frame gallery.
use crate::frames::*;
use crate::gallery::{example, page_frame};
use gui::prelude::*;

/// Render examples.
pub fn render() -> gui::Element {
    gui::once::component(|| {
        let examples = {
            [
                example(
                    "Landscape with keyboard",
                    tablet_frame(
                        TabletFrameProps::default()
                            .orientation(DeviceOrientation::Landscape)
                            .keyboard(true),
                        super::sample_screen(),
                    ),
                ),
                example(
                    "Portrait",
                    tablet_frame(
                        TabletFrameProps::default().hardware(HardwareFrameOptions::sized(300.0)),
                        super::sample_screen(),
                    ),
                ),
            ]
        };
        page_frame("Tablet frame", "", examples)
    })
    .into_element()
}
/// Drive the gallery examples.
pub fn script(s: &mut gui::Scenario) -> Result<(), gui::ScenarioError> {
    s.frame("ready")?;
    s.frame("orientations")?;
    Ok(())
}
