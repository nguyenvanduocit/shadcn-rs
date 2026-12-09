//! Click segment gallery.

use super::{mask, sample};
use crate::gallery::{click_named, example, page_frame};
use crate::image_studio::{ClickSegmentProps, SegmentResult, click_segment};
use gui::{Element, IntoElement, Scenario, ScenarioError};

/// Render the click segment example.
pub fn render() -> Element {
    page_frame(
        "Click segment",
        "Add a point to a subject and undo it.",
        [example(
            "Click segment",
            click_segment(
                ClickSegmentProps::default()
                    .src(sample())
                    .alt("Desert study".to_owned())
                    .on_segment(|request| {
                        request.finish(Ok(mask().map(|mask| SegmentResult {
                            mask,
                            label: "Dunes".into(),
                        })))
                    }),
            ),
        )],
    )
    .into_element()
}

/// Exercise the example and capture the result.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    click_named(s, "click-segment-surface")?;
    s.frame("interaction")?;
    Ok(())
}
