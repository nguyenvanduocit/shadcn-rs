//! Notebook cell gallery.

use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

use crate::data::{NotebookCellProps, NotebookOutput, NotebookStatus, notebook_cell};
use crate::gallery::{click_named, example, page_frame};

/// Display a completed cell whose output can be disclosed.
pub fn render() -> Element {
    page_frame(
        "Notebook cell",
        "Inspect a kernel cell and its output.",
        [example(
            "Count completed orders",
            notebook_cell(
                NotebookCellProps::default()
                    .code("print(len(completed_orders))".into())
                    .status(NotebookStatus::Done)
                    .execution_count(Some(4))
                    .duration_ms(Some(28))
                    .outputs(vec![NotebookOutput::Stream {
                        stderr: false,
                        text: "128\n".into(),
                    }]),
            ),
        )],
    )
    .into_element()
}

/// Collapse the output and capture the cell.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.settle()?;
    click_named(s, "notebook-cell-output-toggle")?;
    s.frame("collapsed")?;
    Ok(())
}
