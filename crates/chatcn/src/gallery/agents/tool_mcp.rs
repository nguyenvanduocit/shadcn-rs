//! MCP tool: an issue created on Linear, and a pull request on GitHub waiting for approval.

use std::time::Duration;

use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};
use serde_json::json;

use crate::agents::{ToolMcpProps, tool_mcp};
use crate::contract::{Approval, ToolDisplayState};
use crate::gallery::agents::samples::stack;
use crate::gallery::{example, page_frame};

/// The page.
pub fn render() -> Element {
    let list = stack(560.0, 8.0)
        .child(
            tool_mcp(
                ToolMcpProps::new("Linear", "create_issue", ToolDisplayState::OutputAvailable)
                    .input(Some(json!({
                        "team": "WEB",
                        "title": "Runs page blocks on getProjects() in the layout",
                        "priority": 2,
                        "labels": ["performance"],
                    })))
                    .output(Some(json!({
                        "content": [{ "type": "text", "text": "Created WEB-1482: Runs page blocks on getProjects() in the layout" }],
                    })))
                    .duration(Some(Duration::from_millis(880))),
            )
            .default_open(true),
        )
        .child(tool_mcp(
            ToolMcpProps::new("GitHub", "create_pull_request", ToolDisplayState::ApprovalRequested)
                .input(Some(json!({
                    "repo": "quarry-labs/web",
                    "head": "fix/runs-layout-suspense",
                    "base": "main",
                })))
                .approval(Some(
                    Approval::new("pr").reason("Opens a pull request on quarry-labs/web from fix/runs-layout-suspense."),
                ))
                .on_approve(|_, _| ())
                .on_deny(|_, _| ()),
        ));
    page_frame(
        "MCP tool",
        "A call to a tool on an MCP server or connector: the server, the tool, input and output, with approval.",
        [example("MCP tool", list)],
    )
    .into_element()
}

/// The page as it is.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    Ok(())
}
