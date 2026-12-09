//! Fold frame gallery.
use crate::frames::*;
use crate::gallery::{example, page_frame};
use gui::prelude::*;

use gui::text;

/// Render examples.
pub fn render() -> gui::Element {
    gui::once::component(|| {
        let examples = {
            [
                example(
                    "Open",
                    fold_frame(FoldFrameProps::default().inner(Some(FrameSlot::new(super::sample_screen())))),
                ),
                example(
                    "Cover",
                    fold_frame(
                        FoldFrameProps::default()
                            .posture(FoldPosture::Closed)
                            .hardware(HardwareFrameOptions::sized(275.0))
                            .cover(Some(FrameSlot::new(text("Recent activity")))),
                    ),
                ),
            ]
        };
        page_frame("Fold frame", "", examples)
    })
    .into_element()
}
/// Drive the gallery examples.
pub fn script(s: &mut gui::Scenario) -> Result<(), gui::ScenarioError> {
    s.frame("ready")?;
    s.frame("postures")?;
    Ok(())
}
