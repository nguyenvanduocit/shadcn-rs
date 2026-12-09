//! Song card example.

use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

use crate::audio::{AudioStatus, AudioTake, SongCardLayout, SongCardProps, song_card};
use crate::gallery::{example, page_frame};

fn preview() -> Element {
    song_card(
        SongCardProps::default()
            .title("Harbor lights".into())
            .tags(vec!["Lo-fi".into(), "92 bpm".into()])
            .takes(vec![AudioTake {
                id: "a".into(),
                label: "Take A".into(),
                duration: 72.0,
                peaks: vec![0.1, 0.6, 0.2, 0.8],
                ..Default::default()
            }]),
    )
}

/// Build the page.
pub fn render() -> Element {
    page_frame(
        "Song card",
        "Play a song and choose the take to extend, remix or export.",
        [
            example("Song card", preview()),
            example(
                "Tile composing",
                song_card(
                    SongCardProps::default()
                        .title("Harbor lights".into())
                        .layout(SongCardLayout::Tile)
                        .status(AudioStatus::Generating)
                        .progress(0.55),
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
