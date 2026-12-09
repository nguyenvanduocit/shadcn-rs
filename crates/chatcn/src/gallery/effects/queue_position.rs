//! Queue position examples.

use crate::effects::*;
use crate::gallery::{example, page_frame};
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

/// Build the page.
pub fn render() -> Element {
    page_frame(
        "Queue position",
        "Show a changing place in line and the available queue actions.",
        [
            example(
                "Preview",
                queue_position(
                    QueuePositionProps::default()
                        .position(12)
                        .label("Render a landscape".into())
                        .wait(Some(WaitEstimate::Range(20_000, 40_000)))
                        .on_leave(|()| {}),
                ),
            ),
            example(
                "Alternate state",
                queue_position(
                    QueuePositionProps::default()
                        .status(QueuePositionStatus::Left)
                        .on_rejoin(|()| {}),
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
