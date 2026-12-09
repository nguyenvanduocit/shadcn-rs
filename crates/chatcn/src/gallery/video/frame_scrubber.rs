//! Gallery for frame scrubber.
use super::demo_frames;
use crate::gallery::{click_named, example, page_frame};
use crate::video::{FrameScrubberProps, VideoTimeFormat, frame_scrubber};
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

/// Render the page.
pub fn render() -> Element {
    page_frame(
        "Frame Scrubber",
        "Frame-snapped seeking with stills, cue markers and hover sampling.",
        [example(
            "Interactive preview",
            frame_scrubber(
                FrameScrubberProps::default()
                    .duration(8.0)
                    .default_value(2.0)
                    .format(VideoTimeFormat::Frames)
                    .thumbnails(demo_frames()),
            ),
        )],
    )
    .into_element()
}

/// Capture the initial state and exercise the main control.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    click_named(s, "frame-scrubber-seek")?;
    s.press(gui::NamedKey::End, gui::Modifiers::default());
    s.frame("end")?;
    Ok(())
}
