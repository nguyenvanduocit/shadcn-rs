//! Voice picker preview.
use crate::gallery::{example, page_frame};
use crate::voice::{VoiceOption, VoicePickerProps, voice_picker};
use gui::component::once::component;
use gui::{Element, IntoElement, Scenario, ScenarioError};

/// Mount the example.
pub fn render() -> Element {
    component(|| {
        page_frame(
            "Voice picker",
            "",
            [example(
                "Preview",
                voice_picker(
                    VoicePickerProps::default()
                        .voices(vec![
                            VoiceOption {
                                id: "river".into(),
                                name: "River".into(),
                                description: "Calm and clear".into(),
                                preview_url: Some("sample:river".into()),
                                ..Default::default()
                            },
                            VoiceOption {
                                id: "sage".into(),
                                name: "Sage".into(),
                                description: "Warm and steady".into(),
                                ..Default::default()
                            },
                        ])
                        .default_value("river"),
                ),
            )],
        )
    })
    .into_element()
}

/// Capture the example.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;

    Ok(())
}
