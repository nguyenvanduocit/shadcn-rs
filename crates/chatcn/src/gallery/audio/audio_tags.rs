//! Audio tags example.

use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

use crate::audio::{AudioTagsProps, audio_tags};
use crate::gallery::{example, page_frame};

fn preview() -> Element {
    audio_tags(AudioTagsProps::default().value(gui::Bind::default_value(
        "Come closer. [whispers] I have a secret.".into(),
    )))
}

/// Build the page.
pub fn render() -> Element {
    page_frame(
        "Audio tags",
        "Write expressive cues into a speech script.",
        [
            example("Audio tags", preview()),
            example(
                "Unknown cue in a disabled script",
                audio_tags(
                    AudioTagsProps::default()
                        .value(gui::Bind::default_value("A line with [unknown] cue.".into()))
                        .disabled(true),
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
