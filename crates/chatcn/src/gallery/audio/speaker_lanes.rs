//! Speaker lanes example.

use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

use crate::audio::{SpeakerLane, SpeakerLaneSegment, SpeakerLanesProps, speaker_lanes};
use crate::gallery::{example, page_frame};

fn preview() -> Element {
    speaker_lanes(
        SpeakerLanesProps::default()
            .speakers(vec![SpeakerLane {
                id: "ana".into(),
                name: "Ana".into(),
            }])
            .segments(vec![SpeakerLaneSegment {
                id: "opening".into(),
                speaker: "ana".into(),
                start: 0.0,
                end: 5.0,
                text: Some("Welcome aboard".into()),
            }])
            .duration(20.0),
    )
}

/// Build the page.
pub fn render() -> Element {
    page_frame(
        "Speaker lanes",
        "Review diarized segments by speaker.",
        [
            example("Speaker lanes", preview()),
            example("No transcript yet", speaker_lanes(SpeakerLanesProps::default())),
        ],
    )
    .into_element()
}

/// Capture the example.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready").map(|_| ())
}
