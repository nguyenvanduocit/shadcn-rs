//! Outpaint canvas gallery.

use super::sample;
use crate::gallery::{click_named, example, page_frame};
use crate::image_studio::{OutpaintCanvasProps, outpaint_canvas};
use gui::{Element, IntoElement, Scenario, ScenarioError};

/// Render the outpaint canvas example.
pub fn render() -> Element {
    page_frame(
        "Outpaint canvas",
        "Extend the frame around the original image.",
        [example(
            "Outpaint canvas",
            outpaint_canvas(
                OutpaintCanvasProps::default()
                    .src(sample().and_then(|r| r.image()))
                    .width(640.0)
                    .height(480.0)
                    .on_generate(|_| {}),
            ),
        )],
    )
    .into_element()
}

/// Exercise the example and capture the result.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    click_named(s, "outpaint-canvas-handle")?;
    s.frame("interaction")?;
    Ok(())
}
