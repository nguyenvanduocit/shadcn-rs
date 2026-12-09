//! Segmented progress examples.

use crate::effects::*;
use crate::gallery::{example, page_frame};
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

/// Build the page.
pub fn render() -> Element {
    page_frame(
        "Segmented progress",
        "Show discrete progress segments with named status and scale marks.",
        [
            example(
                "Preview",
                segmented_progress(
                    SegmentedProgressProps::default()
                        .value(43.0)
                        .label("Uploading".into())
                        .ticks(true),
                ),
            ),
            example(
                "Alternate state",
                segmented_progress(
                    SegmentedProgressProps::default()
                        .value(64.0)
                        .status(Some(ProgressDisplayStatus::Paused))
                        .size(SegmentedProgressSize::Lg)
                        .label("Paused render".into()),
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
