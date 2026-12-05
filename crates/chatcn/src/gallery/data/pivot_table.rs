//! Pivot table gallery.

use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

use crate::data::{PivotAggregate, PivotConfig, PivotField, PivotTableProps, PivotValue, pivot_table};
use crate::gallery::{example, page_frame};

/// Show shipments grouped by region and service.
pub fn render() -> Element {
    page_frame(
        "Pivot table",
        "Move fields between placements to change the aggregation.",
        [example(
            "Shipments by region",
            pivot_table(
                PivotTableProps::default()
                    .fields(vec![
                        PivotField::new("region"),
                        PivotField::new("service"),
                        PivotField::new("shipments").numeric(true),
                    ])
                    .data(vec![
                        serde_json::json!({"region":"North","service":"Standard","shipments":80}),
                        serde_json::json!({"region":"North","service":"Express","shipments":21}),
                        serde_json::json!({"region":"South","service":"Standard","shipments":36}),
                    ]),
            )
            .default_value(
                PivotConfig::default()
                    .rows(vec!["region".into()])
                    .columns(vec!["service".into()])
                    .values(vec![PivotValue::new("shipments", PivotAggregate::Sum)]),
            ),
        )],
    )
    .into_element()
}

/// Capture the aggregate table.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.settle()?;
    s.frame("pivot")?;
    Ok(())
}
