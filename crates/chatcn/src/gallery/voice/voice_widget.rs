//! Voice widget gallery.

use crate::gallery::{example, page_frame};
use crate::voice::{
    TranscriptRole, TranscriptSegment, VoicePosition, VoiceSessionState, VoiceWidgetProps, voice_widget,
};
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

fn hosted_widget() -> Element {
    gui::once::component(|| {
        let requested = gui::Signal::new(false);
        let ended = gui::Signal::new(false);
        let run = crate::stream::ChatcnStream::new(
            crate::stream::script()
                .assistant()
                .wait(std::time::Duration::from_millis(300))
                .text("Hi, tell me what you would like help with today.")
                .build(),
        );
        voice_widget(
            VoiceWidgetProps::default()
                .position(VoicePosition::Contained)
                .on_start(move |()| {
                    requested.set(true);
                    run.start();
                })
                .on_end(move |()| {
                    ended.set(true);
                    run.stop();
                })
                .state(move || {
                    if ended.get() {
                        VoiceSessionState::Ended
                    } else if !requested.get() {
                        VoiceSessionState::Idle
                    } else if run.status().is_busy() {
                        VoiceSessionState::Speaking
                    } else {
                        VoiceSessionState::Listening
                    }
                })
                .segments(move || {
                    run.messages()
                        .into_iter()
                        .map(|message| {
                            let text = message
                                .parts
                                .into_iter()
                                .filter_map(|part| match part {
                                    crate::contract::ChatcnPart::Text { text, .. } => Some(text),
                                    _ => None,
                                })
                                .collect::<Vec<_>>()
                                .join(" ");
                            TranscriptSegment {
                                id: message.id,
                                role: TranscriptRole::Assistant,
                                text,
                                live: run.status().is_busy(),
                                ..TranscriptSegment::default()
                            }
                        })
                        .collect::<Vec<_>>()
                }),
        )
    })
    .into_element()
}

/// Shows representative states.
#[must_use]
pub fn render() -> Element {
    page_frame(
        "Voice widget",
        "",
        [
            example("Voice widget", hosted_widget()),
            example(
                "Speaking",
                voice_widget(
                    VoiceWidgetProps::default()
                        .position(VoicePosition::Contained)
                        .open(gui::Bind::default_value(true))
                        .consent(None::<String>)
                        .state(VoiceSessionState::Speaking)
                        .output_level(0.6),
                ),
            ),
        ],
    )
    .into_element()
}

/// Captures this page's interaction states.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    crate::gallery::click_named(s, "voice-widget-launcher")?;
    s.frame("consent")?;
    crate::gallery::click_named(s, "voice-widget-consent")?;
    s.frame("ready-to-call")?;
    crate::gallery::click_named(s, "voice-widget-start")?;
    s.wait(std::time::Duration::from_secs(1));
    s.settle()?;
    s.frame("connected")?;
    Ok(())
}
