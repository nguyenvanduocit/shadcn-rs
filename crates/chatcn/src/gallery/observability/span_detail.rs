//! Inspect recorded span payloads and scores.

use gui::{Element, IntoElement, Scenario, ScenarioError};

use crate::gallery::{example, page_frame};
use crate::observability::{SpanDetailProps, SpanDetailTab, SpanScore, span_detail};

/// Mount a recorded request and an empty panel.
pub fn render() -> Element {
    let span = super::trace_waterfall::sample_spans()
        .into_iter()
        .find(|span| span.id == "lookup-2")
        .map(|span| span.scores(vec![SpanScore::new("Grounded", 0.92)]));
    page_frame(
        "Span detail",
        "Inspect recorded inputs, outputs, and evaluation scores.",
        [
            example(
                "Lookup span",
                span_detail(SpanDetailProps::default().span(span)).default_tab(SpanDetailTab::Input),
            ),
            example("No selection", span_detail(SpanDetailProps::default())),
        ],
    )
    .into_element()
}

/// Capture the displayed input.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("input")?;
    Ok(())
}
