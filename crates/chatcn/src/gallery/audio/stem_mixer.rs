//! Stem mixer example.

use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

use crate::audio::{AudioStatus, Stem, StemMixerProps, stem_mixer};
use crate::gallery::{example, page_frame};

fn preview() -> Element {
    stem_mixer(StemMixerProps::default().stems(vec![Stem {
        id: "bass".into(),
        name: "Bass".into(),
        detail: "Electric".into(),
        level: 0.42,
        ..Default::default()
    }]))
}

/// Build the page.
pub fn render() -> Element {
    page_frame(
        "Stem mixer",
        "Balance stems and export the mix.",
        [
            example("Stem mixer", preview()),
            example(
                "Separation failure",
                stem_mixer(
                    StemMixerProps::default()
                        .status(AudioStatus::Error)
                        .error(Some("The source could not be separated.".into()))
                        .on_retry(|()| {}),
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
