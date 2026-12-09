//! Phone frame gallery.
use crate::frames::*;
use crate::gallery::{example, page_frame};
use gui::prelude::*;

/// Render examples.
pub fn render() -> gui::Element {
    gui::once::component(|| {
        let examples = {
            [
                example("Phone", phone_frame(PhoneFrameProps::default(), super::sample_screen())),
                example(
                    "Rear case",
                    phone_flip(
                        PhoneFlipProps::default()
                            .side(PhoneView::Back)
                            .frame(PhoneFrameProps::default().hardware(HardwareFrameOptions::sized(200.0))),
                        super::sample_screen(),
                    ),
                ),
            ]
        };
        page_frame("Phone frame", "", examples)
    })
    .into_element()
}
/// Drive the gallery examples.
pub fn script(s: &mut gui::Scenario) -> Result<(), gui::ScenarioError> {
    s.frame("ready")?;
    s.frame("front-and-back")?;
    Ok(())
}
