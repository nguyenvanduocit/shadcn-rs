//! Node card set gallery.

use crate::gallery::{click_named, example, page_frame};
use crate::image_studio::{NodePaletteProps, node_palette};
use gui::{Element, IntoElement, Scenario, ScenarioError};

/// Render the node card set example.
pub fn render() -> Element {
    page_frame(
        "Node card set",
        "Add a type of node to a workflow.",
        [example(
            "Node card set",
            node_palette(NodePaletteProps::default().on_add(|_| {})),
        )],
    )
    .into_element()
}

/// Exercise the example and capture the result.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    click_named(s, "node-palette-entry")?;
    s.frame("interaction")?;
    Ok(())
}
