//! Gallery for clip timeline.
use crate::gallery::{click_named, example, page_frame};
use crate::video::{ClipTimelineProps, TimelineClip, TimelineTrack, VideoSpan, clip_timeline};
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

/// Render the page.
pub fn render() -> Element {
    page_frame(
        "Clip Timeline",
        "A track editor with frame-aligned trims, reversible drags and typed edit operations.",
        [example(
            "Interactive preview",
            clip_timeline(
                ClipTimelineProps::default()
                    .default_snap(false)
                    .tracks(vec![
                        TimelineTrack::default().id("video".into()).label("Video 1".into()),
                    ])
                    .default_clips(vec![
                        TimelineClip::default()
                            .id("opening".into())
                            .track_id("video".into())
                            .label("Opening shot".into())
                            .span(VideoSpan { start: 0.0, end: 4.0 }),
                    ]),
            ),
        )],
    )
    .into_element()
}

/// Capture the initial state and exercise the main control.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("edit")?;
    click_named(s, "clip-timeline-clip")?;
    s.press(gui::NamedKey::ArrowRight, gui::Modifiers::default());
    s.frame("moved")?;
    Ok(())
}
