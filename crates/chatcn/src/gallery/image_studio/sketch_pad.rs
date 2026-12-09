//! Sketch pad gallery.

use crate::gallery::{click_named, example, page_frame};
use crate::image_studio::{SketchItem, SketchPadProps, SketchTool, sketch_pad};
use gui::{Element, IntoElement, Scenario, ScenarioError};

/// Render the sketch pad example.
pub fn render() -> Element {
    page_frame(
        "Sketch pad",
        "Make a mark and recover it through history.",
        [example(
            "Sketch pad",
            sketch_pad(SketchPadProps::default().default_items(vec![SketchItem {
                tool: SketchTool::Ellipse,
                points: vec![(0.2, 0.2), (0.75, 0.75)],
                color: [51, 107, 189, 255],
                width: 0.02,
                filled: false,
            }])),
        )],
    )
    .into_element()
}

/// Exercise the example and capture the result.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    click_named(s, "sketch-pad-clear")?;
    s.frame("interaction")?;
    Ok(())
}
