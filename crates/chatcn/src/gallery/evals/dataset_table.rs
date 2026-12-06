//! Dataset table gallery: five examples edited in place, and an empty dataset.

use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

use crate::evals::{DatasetRow, DatasetTableProps, dataset_table, parse_dataset};
use crate::gallery::{click_named, example, page_frame};

/// The sample rows, read from JSONL as an import would.
fn rows() -> Vec<DatasetRow> {
    parse_dataset(concat!(
        r#"{"id":"d1","input":"How long is the return window for worn items?","expected":"Twenty one days with proof of purchase.","tags":["returns"],"split":"test"}"#,
        "\n",
        r#"{"id":"d2","input":"Can I change the address after dispatch?","expected":"No; share the courier's redirect page.","tags":["shipping","edge case"],"split":"test"}"#,
        "\n",
        r#"{"id":"d3","input":"Why do I see two charges?","expected":"One is a pending hold that clears within a week.","tags":["billing"],"split":"train"}"#,
        "\n",
        r#"{"id":"d4","input":"Do you deliver to Svalbard?","expected":"Yes, in six to ten working days.","tags":["shipping"],"split":"train"}"#,
        "\n",
        r#"{"id":"d5","input":"How do I end my plan before it renews?","expected":"Account, Plan, End plan; access runs to the period's end.","tags":["billing"],"split":"holdout"}"#,
    ))
    .unwrap_or_default()
}

/// The two tables.
pub fn render() -> Element {
    page_frame(
        "Dataset table",
        "An eval dataset edited where it sits, with tags, splits and import.",
        [
            example(
                "Inputs, expected answers, tags and splits",
                dataset_table(DatasetTableProps::default().default_rows(rows()).on_import(|| {})),
            ),
            example(
                "No examples yet",
                dataset_table(DatasetTableProps::default().on_import(|| {})),
            ),
        ],
    )
    .into_element()
}

/// Filter to one split and add a row there.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.settle()?;
    s.frame("ready")?;
    click_named(s, "dataset-table-add")?;
    s.frame("row added")?;
    Ok(())
}
