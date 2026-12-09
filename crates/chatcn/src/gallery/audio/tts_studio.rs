//! TTS studio example.

use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

use crate::audio::{AudioTake, SpeechVoice, StudioParagraph, StudioTake, TtsStudioProps, tts_studio};
use crate::gallery::{example, page_frame};

fn preview() -> Element {
    tts_studio(
        TtsStudioProps::default()
            .voices(vec![SpeechVoice {
                id: "narrator".into(),
                name: "Narrator".into(),
                ..Default::default()
            }])
            .paragraphs(gui::Bind::default_value(vec![StudioParagraph {
                id: "opening".into(),
                voice_id: "narrator".into(),
                text: "The sun rose over the harbor.".into(),
                ..Default::default()
            }])),
    )
}

/// Build the page.
pub fn render() -> Element {
    page_frame(
        "TTS studio",
        "Write a multivoice script and audition its generated takes.",
        [
            example("TTS studio", preview()),
            example(
                "Out-of-date take",
                tts_studio(
                    TtsStudioProps::default().paragraphs(gui::Bind::default_value(vec![StudioParagraph {
                        id: "edited".into(),
                        text: "The revised opening.".into(),
                        generated_text: Some("The old opening.".into()),
                        takes: vec![StudioTake {
                            audio: AudioTake {
                                id: "first".into(),
                                label: "Take A".into(),
                                duration: 2.0,
                                ..Default::default()
                            },
                            sentence: None,
                        }],
                        ..Default::default()
                    }])),
                ),
            ),
        ],
    )
    .into_element()
}

/// Capture the example.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready").map(|_| ())
}
