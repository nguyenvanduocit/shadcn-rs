//! Limit paywall gallery.

use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

use crate::billing::{LimitPaywallProps, LimitPlan, limit_paywall};
use crate::gallery::{example, page_frame};

/// Renders the example.
#[must_use]
pub fn render() -> Element {
    page_frame(
        "Limit paywall",
        "",
        [
            example(
                "Limit paywall",
                limit_paywall(
                    LimitPaywallProps::default()
                        .description("Upgrade for more generations today.".to_owned())
                        .on_upgrade(|| {})
                        .on_dismiss(|| {}),
                ),
            ),
            example(
                "Dithered result",
                limit_paywall(
                    LimitPaywallProps::default()
                        .children(Some(gui::text("Generated concepts").into_element()))
                        .plan(Some(LimitPlan {
                            name: "Pro".to_owned(),
                            price: "$20".to_owned(),
                            period: "per month".to_owned(),
                            features: vec!["Higher generation limits".to_owned()],
                        }))
                        .on_upgrade(|| {}),
                ),
            ),
            example(
                "Unlocked result",
                limit_paywall(
                    LimitPaywallProps::default()
                        .locked(false)
                        .children(Some(gui::text("Generated concepts").into_element())),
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
