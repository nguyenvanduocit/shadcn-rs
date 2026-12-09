//! Edit history strip gallery.

use super::b38_samples::sample;
use crate::gallery::{click_named, example, page_frame};
use crate::image_studio::{EditHistoryStep, EditHistoryStripProps, edit_history_strip};
use gui::{Element, IntoElement, Scenario, ScenarioError};

/// Render the edit history strip example.
pub fn render() -> Element {
    page_frame(
        "Edit history strip",
        "Select an earlier version before restoring it.",
        [example(
            "Edit history strip",
            edit_history_strip(
                EditHistoryStripProps::default()
                    .steps(vec![
                        EditHistoryStep {
                            id: "original".into(),
                            label: "Original".into(),
                            src: sample(),
                            ..Default::default()
                        },
                        EditHistoryStep {
                            id: "edit".into(),
                            parent_id: Some("original".into()),
                            label: "Relit".into(),
                            src: sample(),
                            ..Default::default()
                        },
                    ])
                    .on_restore(|_| {}),
            ),
        )],
    )
    .into_element()
}

/// Exercise the example and capture the new state.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    click_named(s, "edit-history-strip-step")?;
    s.frame("interaction")?;
    Ok(())
}
