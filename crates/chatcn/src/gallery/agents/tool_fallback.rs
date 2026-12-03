//! Tool fallback: a tool nobody wrote a renderer for, summary first and JSON on demand, and the renderer map
//! sending known names to their renderers and the rest here.

use std::time::Duration;

use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};
use serde_json::json;

use crate::agents::{
    ToolCallProps, ToolCallVariant, ToolFallbackProps, ToolRenderers, render_tool_part, tool_fallback,
};
use crate::contract::ToolDisplayState;
use crate::gallery::agents::samples::stack;
use crate::gallery::{click_named, example, page_frame};

fn unknown() -> gui::Div {
    stack(560.0, 8.0)
        .child(
            tool_fallback(
                ToolFallbackProps::new("schedule_deploy", ToolDisplayState::OutputAvailable)
                    .input(Some(json!({
                        "project": "tallyline-web",
                        "environment": "production",
                        "at": "2026-10-22T09:00:00Z",
                        "notify": ["#deploys", "dana@tallyline.app"],
                        "checks": { "lighthouse": true, "e2e": true },
                    })))
                    .output(Some(json!({
                        "id": "dpl_8KQ2",
                        "status": "scheduled",
                        "url": "https://vercel.com/tallyline/web/dpl_8KQ2",
                    })))
                    .duration(Some(Duration::from_millis(312))),
            )
            .default_open(true),
        )
        .child(tool_fallback(
            ToolFallbackProps::new("query_database", ToolDisplayState::OutputError)
                .input(Some(json!({
                    "sql": "select * from runs where started_at > now() - interval '1 day' order by started_at",
                })))
                .error_text(Some(
                    "Connection refused at db.internal:5432. Check that the database is reachable from the \
                     sandbox, then retry."
                        .to_owned(),
                ))
                .variant(ToolCallVariant::Inline),
        ))
}

fn registry() -> gui::Div {
    let renderers = ToolRenderers::all();
    let done = |name: &str, input: serde_json::Value, output: serde_json::Value| {
        ToolCallProps::new(name, ToolDisplayState::OutputAvailable)
            .input(Some(input))
            .output(Some(output))
            .variant(ToolCallVariant::Inline)
    };
    let calls = [
        done(
            "readFile",
            json!({ "path": "vitest.config.ts" }),
            json!("export default defineConfig({})"),
        ),
        done(
            "run-command",
            json!({ "command": "pnpm vitest run --project browser" }),
            json!({ "stdout": "12 passed", "exit_code": 0 }),
        ),
        done(
            "mcp__sentry__get_issue",
            json!({ "issue": "TALLY-42" }),
            json!({ "content": [{ "type": "text", "text": "TypeError in RunsTable" }] }),
        ),
        done(
            "lighthouse_audit",
            json!({ "url": "https://tallyline.app/runs" }),
            json!({ "performance": 92 }),
        ),
    ];
    stack(560.0, 4.0).children(calls.into_iter().map(|p| render_tool_part(p, &renderers)))
}

/// The page.
pub fn render() -> Element {
    page_frame(
        "Tool fallback",
        "The renderer for tools nobody wrote a renderer for, and the map that ties tool names to renderers.",
        [example("Unknown tool", unknown()), example("Renderer map", registry())],
    )
    .into_element()
}

/// The summary, then the JSON.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("summary")?;
    click_named(s, "tool-fallback-json")?;
    s.frame("json")?;
    Ok(())
}
