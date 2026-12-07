//! Voice controls preview.
use crate::gallery::{example, page_frame};
use crate::voice::{VoiceControlsProps, VoiceControlsStatus, voice_controls};
use gui::component::once::component;
use gui::{Element, IntoElement, Scenario, ScenarioError};

/// Mount the example.
pub fn render() -> Element {
    component(|| {
        page_frame(
            "Voice controls",
            "",
            [example(
                "Preview",
                voice_controls(
                    VoiceControlsProps::default()
                        .status(VoiceControlsStatus::Connecting)
                        .input_level(0.7)
                        .on_captions_change(|_| {}),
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
