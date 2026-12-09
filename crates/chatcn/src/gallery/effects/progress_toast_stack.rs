//! Progress toast stack examples.

use crate::effects::*;
use crate::gallery::{example, page_frame};
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

/// Build the page.
pub fn render() -> Element {
    page_frame(
        "Progress toast stack",
        "Keep running and completed jobs in a controllable toast stack.",
        [
            example(
                "Preview",
                progress_toast_stack(ProgressToastStackProps::default().items(vec![ProgressToastItem {
                    id: "write".into(),
                    title: "Writing report".into(),
                    detail: "Collecting sources".into(),
                    status: ProgressToastStatus::Running,
                    progress: Some(0.42),
                }])),
            ),
            example(
                "Alternate state",
                progress_toast_stack(
                    ProgressToastStackProps::default()
                        .items(vec![ProgressToastItem {
                            id: "render".into(),
                            title: "Render failed".into(),
                            detail: "Select another source and retry.".into(),
                            status: ProgressToastStatus::Failed,
                            ..Default::default()
                        }])
                        .expand(true),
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
