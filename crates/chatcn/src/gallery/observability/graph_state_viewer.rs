//! A run that returns to its planner after a lookup.

use gui::{Element, IntoElement, Scenario, ScenarioError};

use crate::gallery::{example, page_frame};
use crate::observability::{GraphStateEdge, GraphStateNode, GraphStateViewerProps, graph_state_viewer};

/// Mount the graph with a visited cycle.
pub fn render() -> Element {
    let nodes = [
        ("start", "Start"),
        ("plan", "Plan"),
        ("lookup", "Lookup"),
        ("answer", "Answer"),
    ]
    .into_iter()
    .map(|(id, label)| GraphStateNode {
        id: id.to_owned(),
        label: label.to_owned(),
    })
    .collect();
    let edges = [
        ("start", "plan"),
        ("plan", "lookup"),
        ("lookup", "plan"),
        ("plan", "answer"),
    ]
    .into_iter()
    .map(|(source, target)| GraphStateEdge {
        source: source.to_owned(),
        target: target.to_owned(),
    })
    .collect();
    page_frame(
        "Graph state viewer",
        "Follow a run's transitions and inspect the state they produced.",
        [example(
            "Lookup repeated",
            graph_state_viewer(
                GraphStateViewerProps::default()
                    .nodes(nodes)
                    .edges(edges)
                    .running(true)
                    .path(["start", "plan", "lookup", "plan"].map(str::to_owned).to_vec())
                    .state(serde_json::json!({"results": 4, "query": "shipment"}))
                    .changed_keys(vec!["results".to_owned()]),
            ),
        )],
    )
    .into_element()
}

/// Capture the running graph.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("running")?;
    Ok(())
}
