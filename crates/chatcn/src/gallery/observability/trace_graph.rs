//! Switch a trace between merged calls and individual spans.

use gui::{Element, IntoElement, Scenario, ScenarioError};

use crate::gallery::{click_named, example, page_frame};
use crate::observability::{TraceGraphProps, trace_graph};

/// Mount the sample support trace with its current span marked.
pub fn render() -> Element {
    page_frame(
        "Trace graph",
        "Inspect repeated calls and the paths that led to them.",
        [example(
            "Support trace",
            trace_graph(
                TraceGraphProps::default()
                    .spans(super::trace_waterfall::sample_spans())
                    .current_id(Some("answer".to_owned())),
            ),
        )],
    )
    .into_element()
}

/// Focus the mode control and capture the graph.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("aggregated")?;
    click_named(s, "segmented-option")?;
    s.press(gui::NamedKey::ArrowRight, gui::Modifiers::default());
    s.frame("expanded")?;
    Ok(())
}
