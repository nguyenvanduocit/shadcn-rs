//! Voice memo preview.
use crate::gallery::{click_named, example, page_frame};
use crate::voice::{VoiceMemoInput, VoiceMemoProps, voice_memo};
use gui::component::once::component;
use gui::{Element, IntoElement, Scenario, ScenarioError};

/// Mount the example.
pub fn render() -> Element {
    component(|| {
        page_frame(
            "Voice memo",
            "",
            [example(
                "Preview",
                voice_memo(VoiceMemoProps::default().input(VoiceMemoInput::Simulated)),
            )],
        )
    })
    .into_element()
}

/// Capture the example and its interactive state.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    click_named(s, "voice-memo-record")?;
    s.frame("changed")?;
    Ok(())
}
