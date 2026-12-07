//! Live captions gallery.

use crate::gallery::{example, page_frame};
use crate::voice::{
    CaptionStatus, CaptionVariant, LiveCaptionsProps, TranscriptRole, TranscriptSegment, live_captions,
};
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

/// Shows representative states.
#[must_use]
pub fn render() -> Element {
    page_frame(
        "Live captions",
        "",
        [
            example(
                "Live captions",
                live_captions(LiveCaptionsProps::default().segments(vec![TranscriptSegment {
                    id: "agent".to_owned(),
                    role: TranscriptRole::Assistant,
                    text: "I found the meeting notes.".to_owned(),
                    interim: "The next step is".to_owned(),
                    live: true,
                    ..TranscriptSegment::default()
                }])),
            ),
            example(
                "Paused",
                live_captions(LiveCaptionsProps::default().status(CaptionStatus::Paused)),
            ),
            example(
                "Video overlay",
                live_captions(
                    LiveCaptionsProps::default()
                        .variant(CaptionVariant::Overlay)
                        .status(CaptionStatus::Unavailable),
                ),
            ),
        ],
    )
    .into_element()
}

/// Captures this page's interaction states.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    Ok(())
}
