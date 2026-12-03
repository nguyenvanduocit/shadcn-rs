//! Code search tool: grep matches grouped by file, and a glob's paths.

use std::time::Duration;

use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

use crate::agents::{CodeMatch, ToolCallVariant, ToolSearchCodeProps, tool_search_code};
use crate::contract::ToolDisplayState;
use crate::gallery::agents::samples::{self, stack};
use crate::gallery::{example, page_frame};

/// The page.
pub fn render() -> Element {
    let list = stack(560.0, 8.0)
        .child(
            tool_search_code(
                ToolSearchCodeProps::new("getProjects(", ToolDisplayState::OutputAvailable)
                    .matches(samples::matches())
                    .duration(Some(Duration::from_millis(180))),
            )
            .default_open(true),
        )
        .child(tool_search_code(
            ToolSearchCodeProps::new("src/app/**/loading.tsx", ToolDisplayState::OutputAvailable)
                .matches(vec![
                    CodeMatch::new("src/app/runs/loading.tsx", None, None),
                    CodeMatch::new("src/app/settings/loading.tsx", None, None),
                ])
                .duration(Some(Duration::from_millis(34)))
                .variant(ToolCallVariant::Inline),
        ));
    page_frame(
        "Code search tool",
        "A grep or glob: the pattern and match count in the header, matches grouped by file.",
        [example("Code search", list)],
    )
    .into_element()
}

/// The page as it is.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("matches")?;
    Ok(())
}
