//! File write tool: a created file with its card and first lines.

use std::time::Duration;

use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

use crate::agents::{ToolFileWriteProps, tool_file_write};
use crate::contract::ToolDisplayState;
use crate::gallery::agents::samples::stack;
use crate::gallery::{example, page_frame};

const SKELETON: &str = "export function RunsHeaderSkeleton() {
  return (
    <header className=\"flex h-14 items-center gap-3 border-b px-6\">
      <div className=\"h-5 w-32 rounded-md bg-muted\" />
      <div className=\"ml-auto h-8 w-24 rounded-md bg-muted\" />
    </header>
  )
}";

/// The page.
pub fn render() -> Element {
    let list = stack(560.0, 8.0).child(
        tool_file_write(
            ToolFileWriteProps::new(
                "src/components/runs-header-skeleton.tsx",
                ToolDisplayState::OutputAvailable,
            )
            .content(Some(SKELETON.to_owned()))
            .duration(Some(Duration::from_millis(42))),
        )
        .default_open(true),
    );
    page_frame(
        "File write tool",
        "A new file: the path in the header, then a file card with its size and first lines.",
        [example("File write", list)],
    )
    .into_element()
}

/// The page as it is.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("created")?;
    Ok(())
}
