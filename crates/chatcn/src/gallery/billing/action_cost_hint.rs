//! Action cost hint gallery.

use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

use crate::billing::{ActionCostHintProps, ActionCostLine, action_cost_hint};
use crate::gallery::{example, page_frame};

/// Renders the example.
#[must_use]
pub fn render() -> Element {
    page_frame(
        "Action cost hint",
        "",
        [
            example(
                "Action cost hint",
                action_cost_hint(
                    ActionCostHintProps::default()
                        .cost(8.0)
                        .balance(Some(5.0))
                        .on_action(|| {})
                        .on_top_up(|| {}),
                ),
            ),
            example(
                "Estimated cost",
                action_cost_hint(
                    ActionCostHintProps::default()
                        .cost(8.0)
                        .estimate(true)
                        .balance(Some(30.0))
                        .breakdown(vec![ActionCostLine {
                            label: "Four images".to_owned(),
                            credits: 8.0,
                        }])
                        .on_action(|| {}),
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
