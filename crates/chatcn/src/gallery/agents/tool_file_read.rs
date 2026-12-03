//! File read tool: a whole file capped with Show more, and a line range.

use std::time::Duration;

use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

use crate::agents::{ToolCallVariant, ToolFileReadProps, tool_file_read};
use crate::contract::ToolDisplayState;
use crate::gallery::agents::samples::{self, stack};
use crate::gallery::{example, page_frame};

/// The page.
pub fn render() -> Element {
    let list = stack(560.0, 8.0)
        .child(
            tool_file_read(
                ToolFileReadProps::new("src/app/runs/layout.tsx", ToolDisplayState::OutputAvailable)
                    .content(Some(samples::LAYOUT_FILE.to_owned()))
                    .max_lines(12)
                    .duration(Some(Duration::from_millis(84))),
            )
            .default_open(true),
        )
        .child(tool_file_read(
            ToolFileReadProps::new("src/lib/runs.ts", ToolDisplayState::OutputAvailable)
                .content(Some(
                    "export function limit(n: number) {\n  return Math.min(n, 20)\n}".to_owned(),
                ))
                .start_line(Some(40))
                .end_line(Some(42))
                .duration(Some(Duration::from_millis(61)))
                .variant(ToolCallVariant::Inline),
        ));
    page_frame(
        "File read tool",
        "A file read: the path and line range in the header, a numbered preview of what the agent saw.",
        [example("File read", list)],
    )
    .into_element()
}

/// The page as it is.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("read")?;
    Ok(())
}
