//! Generation settings examples.
use gui::component::once::component;
use gui::{Element, IntoElement, Scenario, ScenarioError};

use crate::gallery::{click_named, example, page_frame};
use crate::media::{
    GenerationModel, GenerationSettingsProps, GenerationSettingsValue, GenerationSettingsVariant, generation_settings,
};

/// Build the example and states.
pub fn render() -> Element {
    component(|| {
        let models = vec![
            GenerationModel {
                id: "ridge".into(),
                label: "Ridge".into(),
                description: Some("Illustration".into()),
                disabled: false,
            },
            GenerationModel {
                id: "grain".into(),
                label: "Grain".into(),
                description: None,
                disabled: false,
            },
        ];
        page_frame(
            "Generation settings",
            "Choose the model and image shape, then open Advanced for sampling controls.",
            [
                example(
                    "Editable settings",
                    generation_settings(GenerationSettingsProps::default().models(models.clone())),
                ),
                example(
                    "Locked during generation",
                    generation_settings(
                        GenerationSettingsProps::default()
                            .models(models)
                            .variant(GenerationSettingsVariant::Plain)
                            .generating(true)
                            .default_advanced_open(true)
                            .default_value(GenerationSettingsValue {
                                negative_prompt: "Fog, blurred details".into(),
                                ..Default::default()
                            }),
                    ),
                ),
            ],
        )
    })
    .into_element()
}

/// Exercise the preview.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    click_named(s, "generation-settings-advanced")?;
    s.frame("advanced")?;
    Ok(())
}
