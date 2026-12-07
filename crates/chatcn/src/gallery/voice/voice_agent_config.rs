//! Voice agent config preview.
use crate::gallery::{click_named, example, page_frame};
use crate::voice::{VoiceAgentConfigProps, VoiceAgentSettings, voice_agent_config};
use gui::component::once::component;
use gui::{Element, IntoElement, Scenario, ScenarioError};

/// Mount the example.
pub fn render() -> Element {
    component(|| {
        page_frame(
            "Voice agent config",
            "",
            [example(
                "Preview",
                voice_agent_config(
                    VoiceAgentConfigProps::default()
                        .value(VoiceAgentSettings {
                            prompt: "Help callers manage their bookings.".into(),
                            greeting: "How can I help with your booking?".into(),
                            ..Default::default()
                        })
                        .on_save(|(_, request)| request.finish(Ok(()))),
                ),
            )],
        )
    })
    .into_element()
}

/// Capture the example and its interactive state.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    click_named(s, "voice-agent-config-save")?;
    s.frame("changed")?;
    Ok(())
}
