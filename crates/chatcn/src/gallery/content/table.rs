//! Table: a result table with numeric columns, copy formats and expand.

use gui::component::once;
use gui::prelude::*;
use gui::{Element, div};

use crate::content::{TableData, TableProps, table};
use crate::gallery::{example, page_frame};

/// The sample data.
#[must_use]
pub fn sample() -> TableData {
    TableData::new(
        ["Region", "Requests", "p95 (ms)", "Errors"],
        [
            ["us-east-1", "1,204,331", "182", "0.12%"],
            ["eu-west-1", "882,019", "201", "0.08%"],
            ["ap-south-1", "310,442", "264", "0.31%"],
            ["sa-east-1", "96,120", "298", "0.44%"],
        ],
    )
}

/// The page.
pub fn render() -> Element {
    once::component(|| {
        page_frame(
            "Table",
            "Rows from a tool, with numbers right-aligned, copy as Markdown, CSV or TSV, and expand.",
            [example(
                "Results",
                div().width(620.0).child(table(TableProps::default().data(sample()))),
            )],
        )
    })
    .into_element()
}
