//! Image model picker gallery.

use crate::gallery::{click_named, example, page_frame};
use crate::image_studio::{ImageModelPickerProps, StudioImageModel, image_model_picker};
use gui::{Element, IntoElement, Scenario, ScenarioError};

/// Render the image model picker example.
pub fn render() -> Element {
    page_frame(
        "Image model picker",
        "Compare models by speed, quality and credit cost.",
        [example(
            "Image model picker",
            image_model_picker(ImageModelPickerProps::default().models(vec![
                StudioImageModel {
                    id: "studio".into(),
                    name: "Studio".into(),
                    credits: 2,
                    speed_seconds: 8,
                    quality: 4,
                    ..Default::default()
                },
                StudioImageModel {
                    id: "detail".into(),
                    name: "Detail".into(),
                    credits: 4,
                    speed_seconds: 16,
                    quality: 5,
                    ..Default::default()
                },
            ])),
        )],
    )
    .into_element()
}

/// Exercise the example and capture the new state.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    click_named(s, "image-model-picker-model")?;
    s.frame("interaction")?;
    Ok(())
}
