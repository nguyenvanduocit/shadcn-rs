//! Voice orb preview.
use crate::gallery::{example, page_frame};
use crate::voice::{VoiceOrbProps, VoiceOrbState, voice_orb};
use gui::component::once::component;
use gui::{Element, IntoElement, Scenario, ScenarioError};

/// Mount the example.
pub fn render() -> Element {
    component(|| {
        page_frame(
            "Voice orb",
            "",
            [example(
                "Preview",
                voice_orb(
                    VoiceOrbProps::default()
                        .state(VoiceOrbState::Listening)
                        .input_level(Some(0.68)),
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
