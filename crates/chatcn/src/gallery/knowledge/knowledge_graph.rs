//! Knowledge graph gallery.

use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

use crate::gallery::{click_named, example, page_frame};
use crate::knowledge::{GraphEntity, GraphRelation, KnowledgeGraphProps, knowledge_graph};

fn props() -> KnowledgeGraphProps {
    let e = GraphEntity::new;
    let r = GraphRelation::new;
    KnowledgeGraphProps::default()
        .entities(vec![
            e("north", "Northwind Freight", "Company"),
            e("relay", "Relay Robotics", "Company"),
            e("ana", "Ana Ruiz", "Person"),
            e("kofi", "Kofi Mensah", "Person"),
            e("dock", "Dock scheduler", "Product"),
            e("route", "Route planner", "Product"),
            e("cold", "Cold chain pilot", "Project"),
            e("round", "Seed round", "Event"),
        ])
        .relations(vec![
            r("ana", "north", "leads"),
            r("kofi", "north", "works at"),
            r("north", "dock", "builds"),
            r("north", "route", "builds"),
            r("north", "relay", "partners with"),
            r("north", "cold", "funds"),
            r("north", "round", "raised"),
            r("relay", "route", "integrates"),
            r("kofi", "cold", "runs"),
        ])
        .height(360.0)
}

/// Search the graph and focus an entity.
pub fn render() -> Element {
    page_frame(
        "Knowledge graph",
        "Entities and how they relate, laid out the same way every time.",
        [
            example("Graph", knowledge_graph(props())),
            example(
                "Focused on one entity",
                knowledge_graph(props()).default_focus(Some("north".into())),
            ),
        ],
    )
    .into_element()
}

/// Focus an entity, then follow a relation.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.settle()?;
    s.frame("ready")?;
    click_named(s, "knowledge-graph-entity")?;
    s.frame("focused")?;
    Ok(())
}
