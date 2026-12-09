//! A/B switch example.

use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

use crate::audio::{AudioAbChoice, AudioAbSwitchProps, AudioAbTake, audio_ab_switch};
use crate::gallery::{example, page_frame};

fn preview() -> Element {
    audio_ab_switch(
        AudioAbSwitchProps::default()
            .a(AudioAbTake {
                label: "A".into(),
                note: "Dry mix".into(),
                duration: 12.0,
                peaks: vec![0.3, 0.8, 0.25],
                ..Default::default()
            })
            .b(AudioAbTake {
                label: "B".into(),
                note: "Room mix".into(),
                duration: 12.0,
                peaks: vec![0.6, 0.25, 0.7],
                ..Default::default()
            }),
    )
}

/// Build the page.
pub fn render() -> Element {
    page_frame(
        "A/B switch",
        "Compare two takes at the same playback position.",
        [
            example("A/B switch", preview()),
            example(
                "Take B kept",
                audio_ab_switch(
                    AudioAbSwitchProps::default()
                        .a(AudioAbTake {
                            label: "A".into(),
                            ..Default::default()
                        })
                        .b(AudioAbTake {
                            label: "B".into(),
                            ..Default::default()
                        })
                        .value(gui::Bind::default_value(AudioAbChoice::B))
                        .kept(Some(AudioAbChoice::B)),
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
