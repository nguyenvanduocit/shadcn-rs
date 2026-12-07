//! Presence pill preview.
use crate::gallery::{click_named, example, page_frame};
use crate::voice::{PresenceForm, PresencePillProps, VoiceOrbState, presence_pill};
use gui::component::once::component;
use gui::{Element, IntoElement, Scenario, ScenarioError};

/// Mount the example.
pub fn render() -> Element {
    component(|| {
        page_frame(
            "Presence pill",
            "",
            [example(
                "Preview",
                presence_pill(
                    PresencePillProps::default()
                        .form(PresenceForm::Pill)
                        .state(VoiceOrbState::Listening)
                        .input_level(Some(0.62)),
                ),
            )],
        )
    })
    .into_element()
}

/// Capture the example and its interactive state.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    click_named(s, "presence-pill-mute")?;
    s.frame("changed")?;
    Ok(())
}
