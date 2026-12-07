//! Call detail gallery.

use crate::gallery::{example, page_frame};
use crate::voice::{CallDetailProps, CallRecording, CallTurn, TranscriptRole, call_detail};
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

/// Shows representative states.
#[must_use]
pub fn render() -> Element {
    page_frame(
        "Call detail",
        "",
        [
            example(
                "Call detail",
                call_detail(
                    CallDetailProps::default()
                        .title("Support call".to_owned())
                        .duration(15000)
                        .turns(vec![CallTurn {
                            id: "hello".to_owned(),
                            speaker: TranscriptRole::Assistant,
                            start: 600,
                            end: Some(3200),
                            text: "How can I help today?".to_owned(),
                            ..CallTurn::default()
                        }]),
                ),
            ),
            example("Loading", call_detail(CallDetailProps::default().loading(true))),
            example(
                "Recording unavailable",
                call_detail(CallDetailProps::default().recording(CallRecording::Unavailable)),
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
