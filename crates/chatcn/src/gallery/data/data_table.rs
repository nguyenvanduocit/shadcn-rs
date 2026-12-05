//! Data table gallery.

use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

use crate::data::{DataTableColumn, DataTableKind, DataTableProps, DataTableRow, data_table};
use crate::gallery::{click_named, example, page_frame};

/// Compare accounts in an indexed, scrollable result set.
pub fn render() -> Element {
    let rows = (0..5_000_u64)
        .map(|i| {
            DataTableRow::new(
                i,
                serde_json::json!({
                    "account": format!("Account {i:04}"),
                    "revenue": 500_u64.saturating_add(i.saturating_mul(13)),
                }),
            )
        })
        .collect::<Vec<_>>();
    page_frame(
        "Data table",
        "Sort a typed result set by clicking a column heading.",
        [example(
            "Account revenue",
            data_table(
                DataTableProps::default()
                    .columns(vec![
                        DataTableColumn::new("account", "Account").width(220),
                        DataTableColumn::new("revenue", "Revenue").kind(DataTableKind::Currency("USD".into())),
                    ])
                    .rows(rows),
            ),
        )],
    )
    .into_element()
}

/// Capture the table after switching densities.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.settle()?;
    click_named(s, "data-table-density")?;
    s.settle()?;
    s.frame("comfortable")?;
    Ok(())
}
