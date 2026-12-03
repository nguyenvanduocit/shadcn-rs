//! Tool registry: five tools with calls, error rates and latency, a switch each and the schema on open; then no
//! tools yet, and read only.

use gui::component::once;
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError, Signal};
use serde_json::json;

use crate::agents::{RegistryTool, ToolRegistryProps, ToolRisk, tool_registry};
use crate::gallery::agents::samples::stack;
use crate::gallery::{click_named, example, page_frame};

/// The five sample tools.
#[must_use]
pub fn sample_tools() -> Vec<RegistryTool> {
    vec![
        RegistryTool::new("search_docs", "Full text search over the product docs and changelog")
            .schema(Some(json!({
                "type": "object",
                "properties": { "query": { "type": "string" }, "limit": { "type": "integer", "default": 5 } },
                "required": ["query"],
            })))
            .calls(18_420)
            .error_rate(0.002)
            .p50_ms(Some(140))
            .enabled(true),
        RegistryTool::new("query_postgres", "Read only SQL against the analytics replica")
            .calls(6_310)
            .error_rate(0.031)
            .p50_ms(Some(820))
            .enabled(true),
        RegistryTool::new("create_ticket", "Opens a support ticket for the current user")
            .calls(412)
            .p50_ms(Some(310))
            .enabled(true)
            .risk(ToolRisk::Writes),
        RegistryTool::new(
            "refund_order",
            "Refunds an order in full or in part through the payments API",
        )
        .calls(37)
        .error_rate(0.081)
        .p50_ms(Some(1_200))
        .risk(ToolRisk::Destructive),
        RegistryTool::new("send_email", "Sends a transactional email from the support address").risk(ToolRisk::Writes),
    ]
}

/// The page.
pub fn render() -> Element {
    once::component(|| {
        let tools = Signal::new(sample_tools());
        let live = stack(768.0, 0.0).child(tool_registry(move || {
            ToolRegistryProps::new(tools.get()).on_enabled_change(move |name, on| {
                tools.update(|ts| {
                    if let Some(t) = ts.iter_mut().find(|t| t.name == name) {
                        t.enabled = on;
                    }
                });
            })
        }));
        let states = stack(768.0, 32.0)
            .child(tool_registry(ToolRegistryProps::new(Vec::new())))
            .child(tool_registry(ToolRegistryProps::new(
                sample_tools().into_iter().take(3).collect(),
            )));
        page_frame(
            "Tool registry",
            "Every tool an agent can call, with its schema, call count, error rate and latency, and a switch per \
             tool.",
            [example("Tool registry", live), example("States", states)],
        )
    })
    .into_element()
}

/// A row opens to its schema.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    click_named(s, "tool-registry-disclosure")?;
    s.frame("schema")?;
    Ok(())
}
