//! Generation feed gallery.

use super::b38_samples::image;
use crate::gallery::{click_named, example, page_frame};
use crate::image_studio::{GenerationFeedProps, GenerationGroup, generation_feed};
use gui::{Element, IntoElement, Scenario, ScenarioError};

/// Render the generation feed example.
pub fn render() -> Element {
    page_frame(
        "Generation feed",
        "Browse several outputs from one prompt.",
        [example(
            "Generation feed",
            generation_feed(
                GenerationFeedProps::default()
                    .groups(vec![GenerationGroup {
                        id: "first".into(),
                        prompt: "An abstract desert at dusk".into(),
                        images: vec![image("first", "Desert at dusk"), image("second", "Dunes in violet")],
                        ..Default::default()
                    }])
                    .on_open(|_| {}),
            ),
        )],
    )
    .into_element()
}

/// Exercise the example and capture the new state.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    click_named(s, "generation-feed-image")?;
    s.frame("interaction")?;
    Ok(())
}
