//! Model upsell gallery.

use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

use crate::billing::{ModelUpsellProps, UpsellModel, model_upsell};
use crate::gallery::{example, page_frame};

/// Renders the example.
#[must_use]
pub fn render() -> Element {
    page_frame(
        "Model upsell",
        "",
        [
            example(
                "Model upsell",
                model_upsell(
                    ModelUpsellProps::default()
                        .inline(true)
                        .models(vec![UpsellModel {
                            id: "reason".to_owned(),
                            name: "Reasoning".to_owned(),
                            plan: Some("Pro".to_owned()),
                            unlocks: "Larger context window".to_owned(),
                            ..UpsellModel::default()
                        }])
                        .on_upgrade(|_| {}),
                ),
            ),
            example(
                "Expanded model picker",
                model_upsell(
                    ModelUpsellProps::default()
                        .default_open(true)
                        .models(vec![
                            UpsellModel {
                                id: "fast".to_owned(),
                                name: "Fast model".to_owned(),
                                ..UpsellModel::default()
                            },
                            UpsellModel {
                                id: "quality".to_owned(),
                                name: "Quality model".to_owned(),
                                plan: Some("Pro".to_owned()),
                                unlocks: "More room for context".to_owned(),
                                ..UpsellModel::default()
                            },
                        ])
                        .on_upgrade(|_| {}),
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
