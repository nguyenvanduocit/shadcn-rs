//! Gallery for video compare.
use super::demo_clip;
use crate::gallery::{click_named, example, page_frame};
use crate::video::{CompareVariant, VideoCompareLayout, VideoCompareProps, video_compare};
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

/// Render the page.
pub fn render() -> Element {
    page_frame(
        "Video Compare",
        "Synchronised takes with independent availability, a wipe divider and keyboard picks.",
        [example(
            "Interactive preview",
            video_compare(
                VideoCompareProps::default()
                    .layout(VideoCompareLayout::Split)
                    .variants(vec![
                        CompareVariant::default()
                            .id("a".into())
                            .label("Take A".into())
                            .source(demo_clip()),
                        CompareVariant::default()
                            .id("b".into())
                            .label("Take B".into())
                            .source(demo_clip()),
                    ]),
            ),
        )],
    )
    .into_element()
}

/// Capture the initial state and exercise the main control.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("comparison")?;
    click_named(s, "video-compare-pick")?;
    s.frame("picked")?;
    Ok(())
}
