//! Lyrics sync example.

use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

use crate::audio::{LyricsSyncLine, LyricsSyncProps, lyrics_sync};
use crate::gallery::{example, page_frame};

fn preview() -> Element {
    lyrics_sync(LyricsSyncProps::default().current_time(2.0).lines(vec![LyricsSyncLine {
        start: 1.0,
        end: 4.0,
        text: "Home before the rain".into(),
        ..Default::default()
    }]))
}

/// Build the page.
pub fn render() -> Element {
    page_frame(
        "Lyrics sync",
        "Read the lyrics in time with playback.",
        [
            example("Lyrics sync", preview()),
            example("No synced lyrics", lyrics_sync(LyricsSyncProps::default())),
        ],
    )
    .into_element()
}

/// Capture the example.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready").map(|_| ())
}
