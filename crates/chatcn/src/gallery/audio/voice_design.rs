//! Voice design example.

use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

use crate::audio::{AudioTake, VoiceDesignPreview, VoiceDesignProps, VoiceDesignStatus, voice_design};
use crate::gallery::{example, page_frame};

fn preview() -> Element {
    voice_design(
        VoiceDesignProps::default()
            .description(gui::Bind::default_value("Warm, patient and a little breathy".into()))
            .previews(vec![VoiceDesignPreview {
                take: AudioTake {
                    id: "a".into(),
                    label: "A".into(),
                    peaks: vec![0.2, 0.8, 0.3],
                    ..Default::default()
                },
                notes: "Soft delivery".into(),
            }]),
    )
}

/// Build the page.
pub fn render() -> Element {
    page_frame(
        "Voice design",
        "Describe a voice, refine a preview, and save it.",
        [
            example("Voice design", preview()),
            example(
                "Saved voice",
                voice_design(
                    VoiceDesignProps::default()
                        .status(VoiceDesignStatus::Saved)
                        .saved_name(Some("Harbor narrator".into()))
                        .on_use(|()| {}),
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
