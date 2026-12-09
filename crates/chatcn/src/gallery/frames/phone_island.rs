//! Phone island gallery.
use crate::frames::*;
use crate::gallery::{example, page_frame};
use gui::prelude::*;

use gui::text;

/// Render examples.
pub fn render() -> gui::Element {
    gui::once::component(|| {
        let examples = {
            let working = phone_island(
                PhoneIslandProps::default()
                    .status(IslandStatus::Working)
                    .title("Checking invoices".into())
                    .step("3 of 8".into())
                    .progress(Some(0.38)),
            );
            [
                example(
                    "Working",
                    phone_frame(
                        PhoneFrameProps::default().cutout(PhoneCutout::Custom(FrameSlot::new(working))),
                        super::sample_screen(),
                    ),
                ),
                example(
                    "Assistant answer",
                    phone_island(
                        PhoneIslandProps::default()
                            .assistant(IslandAssistant::Answering)
                            .title("Assistant".into())
                            .children(Some(FrameSlot::new(text("The invoice is ready.")))),
                    ),
                ),
            ]
        };
        page_frame("Phone island", "", examples)
    })
    .into_element()
}
/// Drive the gallery examples.
pub fn script(s: &mut gui::Scenario) -> Result<(), gui::ScenarioError> {
    s.frame("ready")?;
    crate::gallery::click_named(s, "phone-island-open")?;
    s.frame("expanded")?;
    Ok(())
}
