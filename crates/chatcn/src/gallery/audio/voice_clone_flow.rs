//! Voice clone flow example.

use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

use crate::audio::{CloneSample, CloneSampleAnalysis, VoiceCloneFlowProps, VoiceCloneStep, voice_clone_flow};
use crate::gallery::{example, page_frame};

fn preview() -> Element {
    voice_clone_flow(
        VoiceCloneFlowProps::default().samples(gui::Bind::default_value(vec![CloneSample {
            id: "one".into(),
            name: "Kitchen.wav".into(),
            analysis: Some(CloneSampleAnalysis {
                speech_seconds: 22.0,
                noise_floor_db: Some(-28.0),
                ..Default::default()
            }),
            ..Default::default()
        }])),
    )
}

/// Build the page.
pub fn render() -> Element {
    page_frame(
        "Voice clone flow",
        "Review sample quality and confirm consent before creating a voice.",
        [
            example("Voice clone flow", preview()),
            example(
                "Creation failure",
                voice_clone_flow(
                    VoiceCloneFlowProps::default()
                        .step(gui::Bind::default_value(VoiceCloneStep::Error))
                        .error(Some(
                            "The voice could not be created. Review the samples and retry.".into(),
                        )),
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
