//! Multitrack timeline example.

use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

use crate::audio::{MultitrackTimelineProps, TimelineClip, TimelineTrack, multitrack_timeline};
use crate::gallery::{example, page_frame};

fn preview() -> Element {
    multitrack_timeline(
        MultitrackTimelineProps::default()
            .tracks(vec![TimelineTrack {
                id: "bass".into(),
                name: "Bass".into(),
            }])
            .clips(gui::Bind::default_value(vec![TimelineClip {
                id: "riff".into(),
                track: "bass".into(),
                name: "Bassline".into(),
                start: 2.0,
                duration: 8.0,
                ..Default::default()
            }])),
    )
}

/// Build the page.
pub fn render() -> Element {
    page_frame(
        "Multitrack timeline",
        "Arrange, trim and audition clips across tracks.",
        [
            example("Multitrack timeline", preview()),
            example(
                "Disabled timeline",
                multitrack_timeline(
                    MultitrackTimelineProps::default()
                        .tracks(vec![TimelineTrack {
                            id: "empty".into(),
                            name: "Empty lane".into(),
                        }])
                        .disabled(true),
                ),
            ),
        ],
    )
    .into_element()
}

/// Capture the example.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    crate::gallery::click_named(s, "multitrack-timeline-zoom-in")?;
    s.frame("interaction").map(|_| ())
}
