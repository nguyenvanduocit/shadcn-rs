//! Timeline widget: an incident's events, an itinerary grouped by day, and a plan's steps.

use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError, div};

use crate::gallery::{example, page_frame};
use crate::generative_ui::{TimelineItem, TimelineStatus, TimelineVariant, TimelineWidgetProps, timeline_widget};

fn at(id: &str, time: &str, title: &str) -> TimelineItem {
    TimelineItem::new(id, title).time(Some(time.to_owned()))
}

/// The incident.
#[must_use]
pub fn incident() -> TimelineWidgetProps {
    TimelineWidgetProps::new(vec![
        at("1", "09:12", "Error rate on /checkout passes 2%").meta(Some("PagerDuty".to_owned())),
        at("2", "09:15", "On-call acknowledges"),
        at("3", "09:31", "Rollback of payments-api 4.18 starts")
            .description(Some("The deploy at 09:04 changed the card tokeniser.".to_owned())),
        at("4", "09:38", "Error rate back under 0.1%").status(Some(TimelineStatus::Done)),
    ])
    .title(Some("Incident 2291: checkout errors".to_owned()))
}

/// The plan.
#[must_use]
pub fn plan() -> TimelineWidgetProps {
    let step = |id: &str, title: &str, s: TimelineStatus| TimelineItem::new(id, title).status(Some(s));
    TimelineWidgetProps::new(vec![
        step("a", "Back up the database", TimelineStatus::Done),
        step("b", "Run migrations", TimelineStatus::Current),
        step("c", "Warm the cache", TimelineStatus::Skipped),
        step("d", "Switch traffic", TimelineStatus::Upcoming),
    ])
    .title(Some("Release 4.19".to_owned()))
    .variant(TimelineVariant::Steps)
}

/// The page.
#[must_use]
pub fn render() -> Element {
    let day = |d: &str| Some(d.to_owned());
    page_frame(
        "Timeline widget",
        "Events in order, an itinerary by day, or the steps of a plan.",
        [
            example("Incident", timeline_widget(incident())),
            example(
                "Itinerary and steps",
                div()
                    .display(Display::Flex)
                    .flex_direction(FlexDirection::Column)
                    .gap(16.0)
                    .child(timeline_widget(
                        TimelineWidgetProps::new(vec![
                            at("1", "08:40", "Fly SFO to LIS").group(day("Friday, May 8")),
                            at("2", "17:30", "Check in, Alfama").group(day("Friday, May 8")),
                            at("3", "10:00", "Tram 28 to Gra\u{e7}a").group(day("Saturday, May 9")),
                        ])
                        .title(Some("Lisbon weekend".to_owned())),
                    ))
                    .child(timeline_widget(plan())),
            ),
        ],
    )
    .into_element()
}

/// The page as it loads.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    Ok(())
}
