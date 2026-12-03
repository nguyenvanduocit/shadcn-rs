//! Code execution tool: a run with its output and result, and a failed run with its errors and Run again.

use std::time::Duration;

use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

use crate::agents::{ToolCallVariant, ToolCodeExecProps, tool_code_exec};
use crate::contract::ToolDisplayState;
use crate::gallery::agents::samples::stack;
use crate::gallery::{example, page_frame};

const CODE: &str = "import pandas as pd

runs = pd.read_csv(\"runs.csv\", parse_dates=[\"started_at\"])
slow = runs[runs.duration_s > 3]
print(f\"{len(slow)} of {len(runs)} runs took longer than 3 s\")
slow.groupby(\"route\").duration_s.median().round(1)";

/// The page.
pub fn render() -> Element {
    let list = stack(560.0, 8.0)
        .child(
            tool_code_exec(
                ToolCodeExecProps::new("python", CODE, ToolDisplayState::OutputAvailable)
                    .stdout(Some("412 of 1,870 runs took longer than 3 s".to_owned()))
                    .result(Some(
                        "route\n/runs          3.4\n/runs/[id]     4.1\n/settings      3.1\nName: duration_s, dtype: float64"
                            .to_owned(),
                    ))
                    .duration(Some(Duration::from_millis(1_600))),
            )
            .default_open(true),
        )
        .child(
            tool_code_exec(
                ToolCodeExecProps::new(
                    "python",
                    "weekly = runs.resample(\"W\", on=\"started_at\").duration.mean()\nweekly.tail(4)",
                    ToolDisplayState::OutputAvailable,
                )
                .stderr(Some(
                    "Traceback (most recent call last):\n  File \"<cell 2>\", line 1, in <module>\nKeyError: 'duration'"
                        .to_owned(),
                ))
                .variant(ToolCallVariant::Inline)
                .on_retry(|| ()),
            )
            .default_open(true),
        );
    page_frame(
        "Code execution tool",
        "Code run in a sandbox: the code with line numbers, then output, errors and the result.",
        [example("Code execution", list)],
    )
    .into_element()
}

/// The page as it is.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ran")?;
    Ok(())
}
