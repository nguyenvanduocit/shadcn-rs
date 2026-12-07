//! Call log table preview.
use crate::gallery::{example, page_frame};
use crate::voice::{CallLogEntry, CallLogTableProps, call_log_table};
use gui::component::once::component;
use gui::{Element, IntoElement, Scenario, ScenarioError};

/// Mount the example.
pub fn render() -> Element {
    component(|| {
        page_frame(
            "Call log table",
            "",
            [example(
                "Preview",
                call_log_table(CallLogTableProps::default().calls(vec![CallLogEntry {
                    id: "support-1".into(),
                    caller: "Caller •• 41".into(),
                    agent: "Concierge".into(),
                    started_at: "2026-12-07 09:10".into(),
                    duration_s: 94,
                    outcome: "Resolved".into(),
                    cost: 0.19,
                    sentiment: Some(0.42),
                    latency_ms: Some(240),
                }])),
            )],
        )
    })
    .into_element()
}

/// Capture the example.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;

    Ok(())
}
