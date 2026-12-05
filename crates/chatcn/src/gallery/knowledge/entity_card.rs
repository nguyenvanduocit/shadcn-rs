//! Entity card gallery.

use std::time::Duration;

use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

use crate::gallery::{example, page_frame};
use crate::knowledge::{
    EntityCardData, EntityCardProps, EntityCardStatus, EntityDocument, EntityPeriod, EntityRelated, entity_card,
};

const NOW: Duration = Duration::from_secs(40 * 86_400);

fn line() -> EntityCardProps {
    let months = [
        ("Jan", 6),
        ("Feb", 4),
        ("Mar", 10),
        ("Apr", 13),
        ("May", 46),
        ("Jun", 61),
        ("Jul", 37),
        ("Aug", 29),
        ("Sep", 32),
        ("Oct", 13),
    ];
    let ago = |s: u64| Some(NOW.saturating_sub(Duration::from_secs(s)));
    EntityCardProps::default()
        .now(Some(NOW))
        .entity(
            EntityCardData::new("Night bus line N7", "Product")
                .summary(Some(
                    "Overnight route from the river quay to the west depot. Its May timetable change is the most \
                     cited cause of the drop in riders."
                        .into(),
                ))
                .aliases(vec!["N7".into(), "Night 7".into(), "the 7 night".into()])
                .mentions(months.into_iter().map(|(m, n)| EntityPeriod::new(m, n)).collect()),
        )
        .documents(vec![
            EntityDocument::new("d1", "Why fewer people travel after midnight", 41)
                .source(Some("Research readout".into()))
                .last_at(ago(2 * 86_400)),
            EntityDocument::new("d2", "Interviews at the west depot, week 3", 23)
                .source(Some("Field notes".into()))
                .last_at(ago(9 * 86_400)),
            EntityDocument::new("d3", "Night bus riders, January to September", 18)
                .source(Some("Riders 2026".into()))
                .last_at(ago(3 * 3_600)),
            EntityDocument::new("d4", "Timetable change notice, May", 9).source(Some("Operations".into())),
            EntityDocument::new("d5", "Depot staffing plan", 5),
            EntityDocument::new("d6", "Fare review", 2),
        ])
        .related(vec![
            EntityRelated::new("e1", "West depot", "runs from").kind(Some("place".into())),
            EntityRelated::new("e2", "Line N4", "connects with").kind(Some("product".into())),
            EntityRelated::new("e3", "Night Operations", "run by").kind(Some("team".into())),
            EntityRelated::new("e4", "A. Researcher", "researched by").kind(Some("person".into())),
        ])
}

/// A line with its mentions, an entity with none, loading and a failure.
pub fn render() -> Element {
    page_frame(
        "Entity card",
        "Mentions by month, the documents that cite it and related entities.",
        [
            example(
                "A night bus line",
                entity_card(line()).on_open_document(|_| {}).on_select_entity(|_| {}),
            ),
            example(
                "No mentions yet",
                entity_card(
                    EntityCardProps::default().entity(
                        EntityCardData::new("Line N9", "Product")
                            .mentions(vec![EntityPeriod::new("Sep", 0), EntityPeriod::new("Oct", 0)]),
                    ),
                ),
            ),
            example(
                "Loading",
                entity_card(EntityCardProps::default().status(EntityCardStatus::Loading)),
            ),
            example(
                "Failed",
                entity_card(
                    EntityCardProps::default()
                        .status(EntityCardStatus::Error)
                        .error(Some("The graph service did not answer.".into())),
                )
                .on_retry(|| {}),
            ),
        ],
    )
    .into_element()
}

/// Show every document.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.settle()?;
    s.frame("ready")?;
    crate::gallery::click_named(s, "entity-card-more")?;
    s.frame("all documents")?;
    Ok(())
}
