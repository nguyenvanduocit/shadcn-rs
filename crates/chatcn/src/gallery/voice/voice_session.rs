//! Voice session preview.
use crate::gallery::{click_named, example, page_frame};
use crate::voice::{TranscriptRole, TranscriptSegment, VoiceSessionProps, VoiceSessionState, voice_session};
use crate::{ChatcnStream, script as chat_script};
use gui::component::once::component;
use gui::{Element, IntoElement, Scenario, ScenarioError};

/// Mount the example.
pub fn render() -> Element {
    component(|| {
        let stream = ChatcnStream::play(chat_script().assistant().text("I can help with that booking.").build());
        page_frame(
            "Voice session",
            "",
            [example(
                "Preview",
                voice_session(
                    VoiceSessionProps::default()
                        .state(VoiceSessionState::Speaking)
                        .output_level(0.68)
                        .segments(move || {
                            stream
                                .messages()
                                .into_iter()
                                .map(|m| TranscriptSegment {
                                    id: m.id.clone(),
                                    role: TranscriptRole::Assistant,
                                    text: m.text(),
                                    ..Default::default()
                                })
                                .collect::<Vec<_>>()
                        }),
                ),
            )],
        )
    })
    .into_element()
}

/// Capture the example and its interactive state.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    click_named(s, "voice-session-text")?;
    s.frame("changed")?;
    Ok(())
}
