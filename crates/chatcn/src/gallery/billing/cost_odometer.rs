//! Cost odometer gallery.

use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

use crate::billing::{CostCharge, CostOdometerProps, CostStatus, cost_odometer};
use crate::gallery::{example, page_frame};

/// Renders the example.
#[must_use]
pub fn render() -> Element {
    page_frame(
        "Cost odometer",
        "",
        [
            example(
                "Cost odometer",
                cost_odometer(CostOdometerProps::default().value(0.42).cap(Some(0.5))),
            ),
            example(
                "Cap reached",
                cost_odometer(
                    CostOdometerProps::default()
                        .value(0.56)
                        .cap(Some(0.50))
                        .status(CostStatus::Stopped),
                ),
            ),
            example(
                "Breakdown",
                cost_odometer(CostOdometerProps::default().value(0.32).charges(vec![
                    CostCharge {
                        id: "plan".to_owned(),
                        label: "Plan".to_owned(),
                        detail: "1.6k tokens".to_owned(),
                        amount: 0.12,
                    },
                    CostCharge {
                        id: "render".to_owned(),
                        label: "Render".to_owned(),
                        amount: 0.20,
                        ..CostCharge::default()
                    },
                ])),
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
