//! Mask overlay gallery.

use super::{mask, sample};
use crate::gallery::{click_named, example, page_frame};
use crate::image_studio::{MaskOverlayProps, mask_overlay};
use gui::{Element, IntoElement, Scenario, ScenarioError};

/// Render the mask overlay example.
pub fn render() -> Element {
    page_frame(
        "Mask overlay",
        "Inspect a selection with different mask views.",
        [example(
            "Mask overlay",
            mask_overlay(
                MaskOverlayProps::default()
                    .src(sample())
                    .alt("Desert study".to_owned())
                    .width(64)
                    .height(48)
                    .mask(mask()),
            ),
        )],
    )
    .into_element()
}

/// Exercise the example and capture the result.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    click_named(s, "mask-overlay-mode")?;
    s.frame("interaction")?;
    Ok(())
}
