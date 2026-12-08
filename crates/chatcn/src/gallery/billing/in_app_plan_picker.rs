//! In-app plan picker gallery.

use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

use crate::billing::{InAppPlanPickerProps, PickerPlan, in_app_plan_picker};
use crate::gallery::{example, page_frame};

/// Renders the example.
#[must_use]
pub fn render() -> Element {
    page_frame(
        "In-app plan picker",
        "",
        [
            example(
                "In-app plan picker",
                in_app_plan_picker(
                    InAppPlanPickerProps::default()
                        .plans(vec![PickerPlan {
                            id: "pro".to_owned(),
                            name: "Pro".to_owned(),
                            monthly: 20.0,
                            yearly: 192.0,
                            recommended: true,
                            ..PickerPlan::default()
                        }])
                        .on_confirm(|_, _| {}),
                ),
            ),
            example(
                "Downgrade preview",
                in_app_plan_picker(
                    InAppPlanPickerProps::default()
                        .plans(vec![
                            PickerPlan {
                                id: "light".to_owned(),
                                name: "Light".to_owned(),
                                monthly: 9.0,
                                yearly: 90.0,
                                models: vec!["Fast".to_owned()],
                                ..PickerPlan::default()
                            },
                            PickerPlan {
                                id: "pro".to_owned(),
                                name: "Pro".to_owned(),
                                monthly: 20.0,
                                yearly: 200.0,
                                models: vec!["Fast".to_owned(), "Reasoning".to_owned()],
                                ..PickerPlan::default()
                            },
                        ])
                        .current_plan_id("pro".to_owned())
                        .period_end("April 30".to_owned())
                        .default_value("light".to_owned())
                        .on_confirm(|_, _| {}),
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
