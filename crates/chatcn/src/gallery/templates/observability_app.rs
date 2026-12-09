//! Observability App gallery.

use crate::gallery::{click_named, example, page_frame};
use crate::templates::{ObsAlert, ObsAlertState, ObsTrace, ObservabilityAppProps, TemplateLayout, observability_app};
use gui::{Element, IntoElement, Scenario, ScenarioError};

/// Build the interactive gallery example.
pub fn render() -> Element {
    page_frame(
        "Observability App",
        "Inspect traces, understand spend, and follow firing rules back to their evidence.",
        [example(
            "Observability App",
            observability_app(
                ObservabilityAppProps::default()
                    .project("Payments".into())
                    .traces(vec![
                        ObsTrace::default()
                            .id("retry".into())
                            .name("Payment retry".into())
                            .input("Look up a delayed payment".into())
                            .status(crate::observability::SpanStatus::Error)
                            .duration_ms(1520.0)
                            .spans(vec![
                                crate::observability::TraceSpan::new(
                                    "search",
                                    "Search worker log",
                                    crate::observability::SpanKind::Tool,
                                    0.0,
                                    1500.0,
                                )
                                .status(crate::observability::SpanStatus::Error),
                            ]),
                    ])
                    .alerts(vec![
                        ObsAlert::default()
                            .id("p95".into())
                            .name("p95 latency".into())
                            .state(ObsAlertState::Firing)
                            .trace_ids(vec!["retry".into()]),
                    ])
                    .layout(TemplateLayout::Desktop),
            ),
        )],
    )
    .into_element()
}

/// Exercise the gallery example in a scenario.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("traces")?;
    click_named(s, "observability-open-alerts")?;
    s.frame("rules")?;
    click_named(s, "observability-alert-trace")?;
    s.frame("trace")?;
    Ok(())
}
