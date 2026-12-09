//! Word sync captions examples.

use crate::effects::*;
use crate::gallery::{example, page_frame};
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

/// Build the page.
pub fn render() -> Element {
    page_frame(
        "Word sync captions",
        "Highlight speech timings without changing the text layout.",
        [
            example(
                "Preview",
                word_sync_captions(
                    WordSyncCaptionsProps::default()
                        .words(vec![
                            SyncWord {
                                text: "The".into(),
                                start: 0.0,
                                end: 0.4,
                            },
                            SyncWord {
                                text: "tide".into(),
                                start: 0.4,
                                end: 1.0,
                            },
                            SyncWord {
                                text: "returns".into(),
                                start: 1.0,
                                end: 1.8,
                            },
                        ])
                        .time(0.68),
                ),
            ),
            example(
                "Alternate state",
                word_sync_captions(
                    WordSyncCaptionsProps::default()
                        .words(vec![SyncWord {
                            text: "Karaoke".into(),
                            start: 0.0,
                            end: 2.0,
                        }])
                        .time(0.8)
                        .variant(WordSyncVariant::Karaoke),
                ),
            ),
        ],
    )
    .into_element()
}

/// Capture the preview and its settled state.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;

    s.wait(std::time::Duration::from_millis(300));
    s.frame("settled").map(|_| ())
}
