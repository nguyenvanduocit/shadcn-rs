//! Push to talk gallery.

use crate::gallery::{example, page_frame};
use crate::voice::{PushToTalkProps, TalkPhase, TalkStatus, push_to_talk};
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

/// Shows representative states.
#[must_use]
pub fn render() -> Element {
    page_frame(
        "Push to talk",
        "",
        [
            example("Push to talk", push_to_talk(PushToTalkProps::default())),
            example(
                "Recording",
                push_to_talk(
                    PushToTalkProps::default()
                        .preview_phase(Some(TalkPhase::Recording))
                        .preview_elapsed(1900)
                        .level(0.7),
                ),
            ),
            example(
                "Slide away",
                push_to_talk(PushToTalkProps::default().preview_phase(Some(TalkPhase::SlideToCancel))),
            ),
            example(
                "Sending",
                push_to_talk(PushToTalkProps::default().status(TalkStatus::Sending)),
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
