//! Upscale compare gallery.

use super::b38_samples::image;
use crate::gallery::{click_named, example, page_frame};
use crate::image_studio::{StudioImage, UpscaleCompareProps, upscale_compare};
use gui::{Element, IntoElement, Scenario, ScenarioError};

/// Render the upscale compare example.
pub fn render() -> Element {
    page_frame(
        "Upscale compare",
        "Inspect detail with the divider and magnifying lens.",
        [example(
            "Upscale compare",
            upscale_compare(
                UpscaleCompareProps::default()
                    .before(image("base", "Original dunes"))
                    .after(Some(StudioImage {
                        width: 128,
                        height: 96,
                        ..image("up", "Upscaled dunes")
                    })),
            ),
        )],
    )
    .into_element()
}

/// Exercise the example and capture the new state.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    click_named(s, "upscale-compare-lens")?;
    s.frame("interaction")?;
    Ok(())
}
