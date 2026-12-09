//! Remix lineage gallery.

use super::sample;
use crate::gallery::{click_named, example, page_frame};
use crate::image_studio::{LineageNode, RemixLineageProps, remix_lineage};
use gui::{Element, IntoElement, Scenario, ScenarioError};

/// Render the remix lineage example.
pub fn render() -> Element {
    page_frame(
        "Remix lineage",
        "Open a variation or fold a branch.",
        [example(
            "Remix lineage",
            remix_lineage(RemixLineageProps::default().nodes(vec![
                LineageNode {
                    id: "root".into(),
                    label: "Original".into(),
                    src: sample().and_then(|r| r.image()),
                    ..Default::default()
                },
                LineageNode {
                    id: "edit".into(),
                    parent_id: Some("root".into()),
                    label: "Change light".into(),
                    created_at: 1,
                    ..Default::default()
                },
            ])),
        )],
    )
    .into_element()
}

/// Exercise the example and capture the result.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    click_named(s, "remix-lineage-image")?;
    s.frame("interaction")?;
    Ok(())
}
