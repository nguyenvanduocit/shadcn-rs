//! Credit balance gallery.

use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

use crate::billing::{CreditBalanceProps, CreditSpend, credit_balance};
use crate::gallery::{example, page_frame};

/// Renders the example.
#[must_use]
pub fn render() -> Element {
    page_frame(
        "Credit balance",
        "",
        [
            example(
                "Credit balance",
                credit_balance(
                    CreditBalanceProps::default()
                        .balance(175.0)
                        .default_open(true)
                        .spend(vec![CreditSpend {
                            id: "run".to_owned(),
                            action: "Generate images".to_owned(),
                            credits: 24.0,
                            at: "Today".to_owned(),
                            ..CreditSpend::default()
                        }])
                        .on_top_up(|| {}),
                ),
            ),
            example(
                "Low",
                credit_balance(CreditBalanceProps::default().balance(42.0).on_top_up(|| {})),
            ),
            example(
                "Loading",
                credit_balance(CreditBalanceProps::default().balance(780.0).loading(true)),
            ),
            example("Empty", credit_balance(CreditBalanceProps::default())),
        ],
    )
    .into_element()
}

/// Captures the mounted state.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    crate::gallery::click_named(s, "credit-balance-trigger")?;
    s.frame("details")?;
    Ok(())
}
