//! SQL result gallery.

use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

use crate::data::{DataTableColumn, DataTableKind, DataTableRow, SqlResultProps, sql_result};
use crate::gallery::{example, page_frame};

/// Display a query with nullable and numeric result columns.
pub fn render() -> Element {
    page_frame(
        "SQL result",
        "Inspect the query and the rows it returned.",
        [example(
            "Regional orders",
            sql_result(
                SqlResultProps::default()
                    .database("Warehouse".into())
                    .query("SELECT region, count(*) AS orders\nFROM sales\nGROUP BY region".into())
                    .duration_ms(Some(42))
                    .columns(vec![
                        DataTableColumn::new("region", "Region"),
                        DataTableColumn::new("orders", "Orders")
                            .kind(DataTableKind::Number)
                            .decimals(0),
                    ])
                    .rows(vec![
                        DataTableRow::new(1, serde_json::json!(["North", 870])),
                        DataTableRow::new(2, serde_json::json!(["West", 948])),
                        DataTableRow::new(3, serde_json::json!([null, 21])),
                    ]),
            ),
        )],
    )
    .into_element()
}

/// Capture the completed query.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.settle()?;
    s.frame("complete")?;
    Ok(())
}
