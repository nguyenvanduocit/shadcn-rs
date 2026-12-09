//! Voice library example.

use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

use crate::audio::{SpeechVoice, VoiceLibraryProps, voice_library};
use crate::gallery::{example, page_frame};

fn preview() -> Element {
    voice_library(VoiceLibraryProps::default().voices(vec![SpeechVoice {
        id: "orla".into(),
        name: "Orla".into(),
        accent: "Irish".into(),
        description: "Warm narration".into(),
        peaks: vec![0.6, 0.2, 0.8],
        ..Default::default()
    }]))
}

/// Build the page.
pub fn render() -> Element {
    page_frame(
        "Voice library",
        "Search and audition voices before choosing one.",
        [
            example("Voice library", preview()),
            example(
                "Loading voices",
                voice_library(VoiceLibraryProps::default().loading(true)),
            ),
        ],
    )
    .into_element()
}

/// Capture the example.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready").map(|_| ())
}
