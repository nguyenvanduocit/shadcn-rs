//! Sound effect generator example.

use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

use crate::audio::{AudioStatus, AudioTake, SfxGeneratorProps, SfxVariation, sfx_generator};
use crate::gallery::{example, page_frame};

fn preview() -> Element {
    sfx_generator(
        SfxGeneratorProps::default()
            .value(gui::Bind::default_value("Wind under a door".into()))
            .suggestions(vec!["Rain on a roof".into()])
            .variations(vec![SfxVariation {
                take: AudioTake {
                    id: "a".into(),
                    label: "Variation 1".into(),
                    duration: 5.0,
                    peaks: vec![0.2, 0.4, 0.1],
                    ..Default::default()
                },
                status: AudioStatus::Ready,
            }]),
    )
}

/// Build the page.
pub fn render() -> Element {
    page_frame(
        "Sound effect generator",
        "Generate and audition variations of a sound.",
        [
            example("Sound effect generator", preview()),
            example(
                "Generating variations",
                sfx_generator(
                    SfxGeneratorProps::default()
                        .status(AudioStatus::Generating)
                        .on_stop(|()| {}),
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
