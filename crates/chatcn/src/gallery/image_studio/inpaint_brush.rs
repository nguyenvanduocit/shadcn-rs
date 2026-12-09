//! Inpaint brush gallery.

use super::b38_samples::raster;
use crate::gallery::{click_named, example, page_frame};
use crate::image_studio::{InpaintBrushProps, inpaint_brush};
use gui::{Element, IntoElement, Scenario, ScenarioError};

/// Render the inpaint brush example.
pub fn render() -> Element {
    page_frame(
        "Inpaint brush",
        "Invert or paint the selected part of the image.",
        [example(
            "Inpaint brush",
            inpaint_brush(InpaintBrushProps::default().src(raster()).width(64).height(48)),
        )],
    )
    .into_element()
}

/// Exercise the example and capture the new state.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    click_named(s, "inpaint-brush-invert")?;
    s.frame("interaction")?;
    Ok(())
}
