//! Credit top up gallery.

use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

use crate::billing::{BillingStatus, CreditPack, CreditReceipt, CreditTopUpProps, credit_top_up};
use crate::gallery::{example, page_frame};

/// Renders the example.
#[must_use]
pub fn render() -> Element {
    page_frame(
        "Credit top up",
        "",
        [
            example(
                "Credit top up",
                credit_top_up(
                    CreditTopUpProps::default()
                        .packs(vec![CreditPack {
                            id: "standard".to_owned(),
                            credits: 1000,
                            price: 9.0,
                            label: "Standard".to_owned(),
                        }])
                        .on_purchase(|_| {}),
                ),
            ),
            example(
                "In progress",
                credit_top_up(CreditTopUpProps::default().status(BillingStatus::Processing)),
            ),
            example(
                "Payment error",
                credit_top_up(
                    CreditTopUpProps::default()
                        .status(BillingStatus::Failed)
                        .error("The card was declined.".to_owned()),
                ),
            ),
            example(
                "Receipt",
                credit_top_up(
                    CreditTopUpProps::default()
                        .status(BillingStatus::Success)
                        .receipt(Some(CreditReceipt {
                            receipt_id: "demo-receipt".to_owned(),
                            balance: 1150.0,
                            paid_at: "Today".to_owned(),
                        }))
                        .on_done(|| {}),
                ),
            ),
        ],
    )
    .into_element()
}

/// Captures the mounted state.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    Ok(())
}
