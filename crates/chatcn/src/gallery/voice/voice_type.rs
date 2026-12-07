//! Voice type preview.
use crate::gallery::{example, page_frame};
use crate::voice::{VoiceTypeProps, VoiceTypeWord, voice_type};
use gui::component::once::component;
use gui::{Element, IntoElement, Scenario, ScenarioError};

/// Mount the example.
pub fn render() -> Element {
    component(|| {
        page_frame(
            "Voice type",
            "",
            [example(
                "Preview",
                voice_type(
                    VoiceTypeProps::default()
                        .words(vec![VoiceTypeWord {
                            text: "I found your".into(),
                            loudness: Some(0.25),
                            confidence: Some(0.9),
                        }])
                        .current("reservation".to_owned())
                        .level(Some(0.8)),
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
