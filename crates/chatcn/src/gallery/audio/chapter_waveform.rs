//! Chapter waveform example.

use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

use crate::audio::{ChapterWaveformChapter, ChapterWaveformProps, chapter_waveform};
use crate::gallery::{example, page_frame};

fn preview() -> Element {
    chapter_waveform(
        ChapterWaveformProps::default()
            .duration(60.0)
            .current_time(20.0)
            .peaks(vec![0.1, 0.4, 0.6, 0.2, 0.9, 0.3, 0.7, 0.5])
            .chapters(vec![
                ChapterWaveformChapter {
                    start: 0.0,
                    title: "Opening".into(),
                },
                ChapterWaveformChapter {
                    start: 15.0,
                    title: "The harbor".into(),
                },
            ]),
    )
}

/// Build the page.
pub fn render() -> Element {
    page_frame(
        "Chapter waveform",
        "Seek through a recording by chapter.",
        [
            example("Chapter waveform", preview()),
            example(
                "Waveform only",
                chapter_waveform(
                    ChapterWaveformProps::default()
                        .duration(12.0)
                        .peaks(vec![0.3, 0.8, 0.4])
                        .list(false),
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
