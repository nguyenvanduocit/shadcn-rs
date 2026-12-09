//! Spectrogram example.

use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

use crate::audio::{SpectrogramProps, spectrogram};
use crate::gallery::{example, page_frame};

fn preview() -> Element {
    spectrogram(
        SpectrogramProps::default().duration(12.0).columns(
            (0..70)
                .map(|x| {
                    (0..40)
                        .map(|y| -95.0 + f32::from(u16::try_from((x * y + y * 7) % 65).unwrap_or(0)))
                        .collect()
                })
                .collect(),
        ),
    )
}

/// Build the page.
pub fn render() -> Element {
    page_frame(
        "Spectrogram",
        "Inspect the frequencies in a recording.",
        [
            example("Spectrogram", preview()),
            example(
                "Unreadable recording",
                spectrogram(SpectrogramProps::default().error(Some("Could not read the recording.".into()))),
            ),
        ],
    )
    .into_element()
}

/// Capture the example.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready").map(|_| ())
}
