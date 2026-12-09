//! Generation metadata gallery.

use crate::gallery::{click_named, example, page_frame};
use crate::image_studio::{GenerationMetadataProps, ImageParameters, generation_metadata};
use gui::{Element, IntoElement, Scenario, ScenarioError};

/// Render the generation metadata example.
pub fn render() -> Element {
    page_frame("Generation metadata", "Inspect the prompt and generation settings.", [example("Generation metadata", generation_metadata(GenerationMetadataProps::default().parameters(ImageParameters{prompt:"Blue hour over a wide valley with folded dunes and traces of gold where the last sunlight touches the edge of the eastern ridge.".into(),model:"Studio".into(),seed:Some(42),width:640,height:480,..Default::default()})))]).into_element()
}

/// Exercise the example and capture the new state.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    click_named(s, "generation-metadata-expand")?;
    s.frame("interaction")?;
    Ok(())
}
