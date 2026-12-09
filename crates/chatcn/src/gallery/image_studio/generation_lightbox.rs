//! Generation lightbox gallery.

use super::b38_samples::image;
use crate::gallery::{click_named, example, page_frame};
use crate::image_studio::{GenerationLightboxProps, generation_lightbox};
use gui::{Element, IntoElement, Scenario, ScenarioError};

/// Render the generation lightbox example.
pub fn render() -> Element {
    page_frame(
        "Generation lightbox",
        "Move between two results and inspect their settings.",
        [example(
            "Generation lightbox",
            generation_lightbox(
                GenerationLightboxProps::default()
                    .images(vec![image("a", "Dunes"), image("b", "Evening dunes")])
                    .prompt("Desert study".to_owned())
                    .default_open(true),
            ),
        )],
    )
    .into_element()
}

/// Exercise the example and capture the new state.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    click_named(s, "generation-lightbox-next")?;
    s.frame("interaction")?;
    Ok(())
}
