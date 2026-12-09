//! Gallery for video player pro.
use super::{demo_clip, demo_frames};
use crate::gallery::{click_named, example, page_frame};
use crate::video::{VideoPlayerProProps, video_player_pro};
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

/// Render the page.
pub fn render() -> Element {
    page_frame(
        "Video Player Pro",
        "Frame review, shuttle playback and loop ranges over host-decoded video.",
        [example(
            "Interactive preview",
            video_player_pro(
                VideoPlayerProProps::default()
                    .source(demo_clip())
                    .thumbnails(demo_frames())
                    .default_time(2.0),
            ),
        )],
    )
    .into_element()
}

/// Capture the initial state and exercise the main control.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    click_named(s, "video-player-pro-format")?;
    s.frame("clock")?;
    Ok(())
}
