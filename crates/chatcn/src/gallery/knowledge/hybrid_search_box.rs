//! Hybrid search box gallery.

use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

use crate::gallery::{click_named, example, page_frame};
use crate::knowledge::{HybridFilter, HybridMode, HybridResult, HybridSearchBoxProps, HybridStatus, hybrid_search_box};

/// Six results about a drop in night bus riders, with both scores each.
pub(crate) fn sample() -> Vec<HybridResult> {
    let r = |id: &str, title: &str, snippet: &str, source: &str, kind: &str, k: f64, s: f64| {
        HybridResult::new(id, title, k, s)
            .snippet(snippet.into())
            .source(Some(source.into()))
            .kind(Some(kind.into()))
    };
    vec![
        r(
            "r1",
            "Night bus riders, January to September",
            "Weekday riders on the two night lines fell by a third after the May timetable change; the drop is \
             steepest after half past midnight.",
            "Sheets / Riders 2026",
            "sheets",
            0.95,
            0.72,
        ),
        r(
            "r2",
            "Why fewer people travel after midnight",
            "Interviews found the wait between the last metro and the first night bus grew from six to nineteen \
             minutes.",
            "Decks / Research readout",
            "decks",
            0.35,
            0.93,
        ),
        r(
            "r3",
            "Interviews at the river depot, week 3",
            "Late shift workers now share a ride home because the last connection leaves before their shift ends.",
            "Field notes / Pilot",
            "notes",
            0.08,
            0.88,
        ),
        r(
            "r4",
            "Bus stop lighting audit",
            "Stops on the night network were checked for lighting; one in four had a broken light for over a week.",
            "Tickets / Facilities",
            "tickets",
            0.4,
            0.52,
        ),
        r(
            "r5",
            "Ride hail pickups near late stations",
            "Pickups near the busiest late stations doubled in the months the connection got worse.",
            "Sheets / Mobility share",
            "sheets",
            0.0,
            0.77,
        ),
        r(
            "r6",
            "Bus fleet maintenance drop off schedule",
            "Night shift drop off at the depot moves to 23:00; buses due for checks leave the night rotation first.",
            "Tickets / Fleet",
            "tickets",
            0.62,
            0.18,
        ),
    ]
}

fn filters() -> Vec<HybridFilter> {
    vec![
        HybridFilter::new("notes", "Field notes"),
        HybridFilter::new("decks", "Decks"),
        HybridFilter::new("sheets", "Sheets"),
        HybridFilter::new("tickets", "Tickets"),
    ]
}

/// The live box, keyword mode with no match, searching, a failure and a building index.
pub fn render() -> Element {
    let base = || HybridSearchBoxProps::default().results(sample()).filters(filters());
    page_frame(
        "Hybrid search box",
        "Move the weight: the list reranks and each row shows the shares behind its score.",
        [
            example(
                "Hybrid search",
                hybrid_search_box(base())
                    .default_query("night bus riders drop")
                    .on_select(|_| {}),
            ),
            example(
                "Keyword mode with no match",
                hybrid_search_box(HybridSearchBoxProps::default().results(vec![sample().remove(2)]))
                    .default_query("timetable")
                    .default_mode(HybridMode::Keyword),
            ),
            example(
                "Searching",
                hybrid_search_box(base().status(HybridStatus::Loading)).default_query("night bus"),
            ),
            example(
                "Failed",
                hybrid_search_box(
                    HybridSearchBoxProps::default()
                        .status(HybridStatus::Error)
                        .error(Some("The search service did not answer.".into())),
                )
                .default_query("night bus")
                .on_retry(|| {}),
            ),
            example(
                "Index building",
                hybrid_search_box(HybridSearchBoxProps::default().disabled(true)),
            ),
        ],
    )
    .into_element()
}

/// Turn on a filter and offer another mode.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.settle()?;
    s.frame("ready")?;
    click_named(s, "hybrid-search-filter")?;
    s.frame("filtered")?;
    click_named(s, "hybrid-search-try")?;
    s.frame("semantic")?;
    Ok(())
}
