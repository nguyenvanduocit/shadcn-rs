//! Column profile gallery.

use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

use crate::data::{ColumnProfileProps, ProfileColumn, column_profile};
use crate::gallery::{example, page_frame};

/// Show a numeric distribution beside a type conversion proposal.
pub fn render() -> Element {
    page_frame(
        "Column profile",
        "Inspect distributions, missing values, and suggested types.",
        [example(
            "Shipment export",
            column_profile(
                ColumnProfileProps::default()
                    .title("shipments.csv".into())
                    .columns(vec![
                        ProfileColumn::new("weight").values(
                            vec![1, 2, 2, 3, 4, 83]
                                .into_iter()
                                .map(serde_json::Value::from)
                                .collect(),
                        ),
                        ProfileColumn::new("shipped").values(vec![
                            "2026-08-12".into(),
                            "2026-08-13".into(),
                            "2026-08-13".into(),
                            serde_json::Value::Null,
                        ]),
                    ]),
            )
            .on_fix_type(|_, _| {}),
        )],
    )
    .into_element()
}

/// Capture both inferred columns.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.settle()?;
    s.frame("profiles")?;
    Ok(())
}
