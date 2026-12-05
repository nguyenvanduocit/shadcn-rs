//! Mind map gallery.

use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

use crate::gallery::{click_named, example, page_frame};
use crate::knowledge::{MindMapNode, MindMapProps, mind_map};

fn topic(id: &str, label: &str, children: Vec<MindMapNode>) -> MindMapNode {
    MindMapNode::new(id, label).children(children)
}

fn map() -> MindMapNode {
    let leaf = |id: &str, label: &str| MindMapNode::new(id, label);
    topic(
        "root",
        "Spring launch review",
        vec![
            topic(
                "growth",
                "Growth",
                vec![leaf("trial", "Trial sign ups"), leaf("referral", "Referral program")],
            ),
            topic(
                "support",
                "Support",
                vec![
                    leaf("wait", "Wait times"),
                    topic(
                        "docs",
                        "Help articles",
                        vec![leaf("search", "Search misses"), leaf("stale", "Stale pages")],
                    ),
                ],
            ),
            topic("team", "Team", vec![leaf("hires", "Open roles")]),
        ],
    )
}

/// Branch a topic out and ask about a path.
pub fn render() -> Element {
    page_frame(
        "Mind map",
        "Topics branch left to right; choosing one asks about its full path.",
        [
            example("Map", mind_map(MindMapProps::default().root(map())).on_ask(|_| {})),
            example(
                "Only the root, with a long name",
                mind_map(MindMapProps::default().root(MindMapNode::new(
                    "only",
                    "Interviews with support leads, second round of notes",
                ))),
            ),
        ],
    )
    .into_element()
}

/// Open a closed branch.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.settle()?;
    s.frame("ready")?;
    click_named(s, "mind-map-toggle")?;
    s.frame("toggled")?;
    Ok(())
}
