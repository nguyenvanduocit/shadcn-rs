//! Checkout success gallery.

use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

use crate::billing::{CheckoutStatus, CheckoutSuccessProps, checkout_success};
use crate::gallery::{example, page_frame};

/// Renders the example.
#[must_use]
pub fn render() -> Element {
    page_frame(
        "Checkout success",
        "",
        [
            example(
                "Checkout success",
                checkout_success(
                    CheckoutSuccessProps::default()
                        .status(CheckoutStatus::Success)
                        .amount("$20.00".to_owned())
                        .card_label("Card ending 4242".to_owned())
                        .on_done(|| {}),
                ),
            ),
            example("Confirming payment", checkout_success(CheckoutSuccessProps::default())),
            example(
                "Confirmation failed",
                checkout_success(
                    CheckoutSuccessProps::default()
                        .status(CheckoutStatus::Failed)
                        .on_retry(|| {}),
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
