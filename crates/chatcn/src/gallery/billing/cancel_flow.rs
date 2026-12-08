//! Cancel flow gallery.

use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

use crate::billing::{BillingStatus, CancelFlowProps, CancelOffer, CancelReason, cancel_flow};
use crate::gallery::{example, page_frame};

/// Renders the example.
#[must_use]
pub fn render() -> Element {
    page_frame(
        "Cancel flow",
        "",
        [
            example(
                "Cancel flow",
                cancel_flow(
                    CancelFlowProps::default()
                        .ends_at("March 31".to_owned())
                        .reasons(vec![CancelReason {
                            id: "price".to_owned(),
                            label: "Too expensive".to_owned(),
                            ..CancelReason::default()
                        }])
                        .on_cancel(|_| {}),
                ),
            ),
            example(
                "A relevant offer",
                cancel_flow(
                    CancelFlowProps::default()
                        .reasons(vec![CancelReason {
                            id: "break".to_owned(),
                            label: "Taking a break".to_owned(),
                            offer: CancelOffer::Pause,
                            ask: None,
                        }])
                        .pause_months(vec![1, 2, 3])
                        .on_pause(|_, _| {})
                        .on_cancel(|_| {}),
                ),
            ),
            example(
                "Complete",
                cancel_flow(
                    CancelFlowProps::default()
                        .status(BillingStatus::Success)
                        .on_resume(|| {}),
                ),
            ),
        ],
    )
    .into_element()
}

/// Captures the mounted state.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    crate::gallery::click_named(s, "cancel-flow-next")?;
    s.frame("confirmation")?;
    Ok(())
}
