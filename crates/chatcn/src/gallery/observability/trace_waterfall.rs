//! A support trace with a failed lookup and a retry.

use gui::{Element, IntoElement, Scenario, ScenarioError};

use crate::gallery::{example, page_frame};
use crate::observability::{SpanKind, SpanStatus, SpanTokens, TraceSpan, TraceWaterfallProps, trace_waterfall};

pub(super) fn sample_spans() -> Vec<TraceSpan> {
    vec![
        TraceSpan::new("root", "Support run", SpanKind::Agent, 0.0, 1_800.0),
        TraceSpan::new("decide", "Classify request", SpanKind::Llm, 20.0, 280.0)
            .under("root")
            .tokens(Some(SpanTokens::new(780, 34)))
            .cost_usd(Some(0.003)),
        TraceSpan::new("lookup-1", "Lookup order", SpanKind::Tool, 350.0, 820.0)
            .under("root")
            .status(SpanStatus::Error),
        TraceSpan::new("lookup-2", "Lookup order", SpanKind::Tool, 1_180.0, 150.0)
            .under("root")
            .input(Some(serde_json::json!({"order": 104})))
            .output(Some(serde_json::json!({"status": "shipped"}))),
        TraceSpan::new("answer", "Write reply", SpanKind::Llm, 1_340.0, 414.0).under("root"),
    ]
}

/// Show a completed trace.
pub fn render() -> Element {
    page_frame(
        "Trace waterfall",
        "Read nested spans against a common time axis.",
        [example(
            "Support run",
            trace_waterfall(TraceWaterfallProps::default().spans(sample_spans()).max_height(220.0)),
        )],
    )
    .into_element()
}

/// Capture the timeline.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    Ok(())
}
