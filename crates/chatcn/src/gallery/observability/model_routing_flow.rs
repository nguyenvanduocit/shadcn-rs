//! Request paths from two features through two models.

use gui::{Element, IntoElement, Scenario, ScenarioError};

use crate::gallery::{example, page_frame};
use crate::observability::{ModelRoutingFlowProps, RoutingFlow, model_routing_flow};

/// Mount a chart with a successful route, a retry, and a failure.
pub fn render() -> Element {
    let flows = [
        ("Search", "Swift", "Completed", 900),
        ("Triage", "Swift", "Retried", 85),
        ("Triage", "Atlas", "Completed", 260),
        ("Search", "Atlas", "Failed", 20),
    ]
    .into_iter()
    .map(|(feature, model, outcome, requests)| RoutingFlow {
        feature: feature.to_owned(),
        model: model.to_owned(),
        outcome: outcome.to_owned(),
        requests,
    })
    .collect();
    page_frame(
        "Model routing flow",
        "Inspect which models handled requests and how they ended.",
        [example(
            "Requests by route",
            model_routing_flow(ModelRoutingFlowProps::default().flows(flows)),
        )],
    )
    .into_element()
}

/// Capture the chart.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    Ok(())
}
