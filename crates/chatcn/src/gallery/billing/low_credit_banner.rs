//! Low credit banner gallery.

use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

use crate::billing::{LowCreditBannerProps, LowCreditVariant, low_credit_banner};
use crate::gallery::{example, page_frame};

/// Renders the example.
#[must_use]
pub fn render() -> Element {
    page_frame(
        "Low credit banner",
        "",
        [
            example(
                "Low credit banner",
                low_credit_banner(
                    LowCreditBannerProps::default()
                        .remaining(220.0)
                        .total(2000.0)
                        .days_left(Some(2.4))
                        .on_top_up(|| {}),
                ),
            ),
            example(
                "Inline warning",
                low_credit_banner(
                    LowCreditBannerProps::default()
                        .variant(LowCreditVariant::Inline)
                        .remaining(26.0)
                        .total(2000.0)
                        .days_left(Some(0.9))
                        .on_top_up(|| {}),
                ),
            ),
            example(
                "No balance",
                low_credit_banner(LowCreditBannerProps::default().on_top_up(|| {})),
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
