//! Node canvas gallery.

use crate::gallery::{click_named, example, page_frame};
use crate::image_studio::{MEDIA_NODE_SPECS, NodeCanvasProps, node_canvas};
use gui::{Element, IntoElement, Scenario, ScenarioError};

/// Render the node canvas example.
pub fn render() -> Element {
    page_frame(
        "Node canvas",
        "Connect typed ports on a graph.",
        [example(
            "Node canvas",
            node_canvas(
                NodeCanvasProps::default().default_nodes(
                    MEDIA_NODE_SPECS
                        .iter()
                        .take(2)
                        .enumerate()
                        .map(|(i, s)| s.node(s.id, f32::from(u16::try_from(i).unwrap_or_default()) * 180.0, 20.0))
                        .collect(),
                ),
            ),
        )],
    )
    .into_element()
}

/// Exercise the example and capture the result.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    click_named(s, "node-canvas-node")?;
    s.frame("interaction")?;
    Ok(())
}
