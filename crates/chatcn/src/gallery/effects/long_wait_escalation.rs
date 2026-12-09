//! Long wait escalation examples.

use crate::effects::*;
use crate::gallery::{example, page_frame};
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

/// Build the page.
pub fn render() -> Element {
    page_frame(
        "Long wait escalation",
        "Offer help when a request takes longer than usual.",
        [
            example(
                "Preview",
                long_wait_escalation(
                    LongWaitEscalationProps::default()
                        .elapsed_ms(Some(22_000))
                        .on_notify(|()| {})
                        .on_cancel(|()| {}),
                ),
            ),
            example(
                "Alternate state",
                long_wait_escalation(
                    LongWaitEscalationProps::default()
                        .elapsed_ms(Some(8_400))
                        .still_label("Still preparing the report".into()),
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
