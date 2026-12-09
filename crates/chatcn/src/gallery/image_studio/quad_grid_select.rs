//! Quad grid select gallery.

use super::b38_samples::image;
use crate::gallery::{click_named, example, page_frame};
use crate::image_studio::{QuadGridSelectProps, quad_grid_select};
use gui::{Element, IntoElement, Scenario, ScenarioError};

/// Render the quad grid select example.
pub fn render() -> Element {
    page_frame(
        "Quad grid select",
        "Pick one of four images and apply a variation.",
        [example(
            "Quad grid select",
            quad_grid_select(
                QuadGridSelectProps::default()
                    .images(vec![
                        image("a", "First dune"),
                        image("b", "Second dune"),
                        image("c", "Third dune"),
                        image("d", "Fourth dune"),
                    ])
                    .on_action(|r| r.answer.finish(Ok(()))),
            ),
        )],
    )
    .into_element()
}

/// Exercise the example and capture the new state.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    click_named(s, "quad-grid-select-tile")?;
    s.frame("interaction")?;
    Ok(())
}
