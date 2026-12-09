//! Gallery for audio lanes.
use crate::gallery::{example, page_frame};
use crate::video::{AudioLane, AudioLaneKind, AudioLanesProps, audio_lanes};
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

/// Render the page.
pub fn render() -> Element {
    page_frame(
        "Audio Lanes",
        "Mix level, mute, solo and voice ducking on a shared time axis.",
        [example(
            "Interactive preview",
            audio_lanes(AudioLanesProps::default().duration(12.0).lanes(vec![
    AudioLane::default().id("voice".into()).name("Voiceover".into()).kind(AudioLaneKind::Voice).solo(true),
    AudioLane::default().id("music".into()).name("Music bed".into()),
])),
        )],
    )
    .into_element()
}

/// Capture the initial state and exercise the main control.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("solo")?;
    Ok(())
}
