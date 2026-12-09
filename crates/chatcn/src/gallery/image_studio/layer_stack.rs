//! Layer stack gallery.

use super::sample;
use crate::gallery::{click_named, example, page_frame};
use crate::image_studio::{LayerStackProps, StudioLayer, layer_stack};
use gui::{Element, IntoElement, Scenario, ScenarioError};

/// Render the layer stack example.
pub fn render() -> Element {
    page_frame(
        "Layer stack",
        "Toggle visibility and update the prompt of a layer.",
        [example(
            "Layer stack",
            layer_stack(
                LayerStackProps::default()
                    .layers(vec![StudioLayer {
                        id: "stone".into(),
                        name: "Stone".into(),
                        content: sample().and_then(|r| r.image()),
                        ..Default::default()
                    }])
                    .on_visibility_change(|_| {})
                    .on_regenerate(|_| {}),
            ),
        )],
    )
    .into_element()
}

/// Exercise the example and capture the result.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    click_named(s, "layer-stack-select")?;
    s.frame("interaction")?;
    Ok(())
}
