//! Insight card gallery.

use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

use crate::data::{AnnotationPoint, InsightCardProps, InsightConfidence, InsightNumber, insight_card};
use crate::gallery::{click_named, example, page_frame};

/// Show a finding with an inspectable source query.
pub fn render() -> Element {
    page_frame(
        "Insight card",
        "Review a finding and the evidence behind it.",
        [example(
            "Response time after caching",
            insight_card(
                InsightCardProps::default()
                    .title("Cache rollout shortened median response time".into())
                    .summary("The new baseline held for the next three business days.".into())
                    .change_at(Some(3))
                    .series(
                        [156.0, 162.0, 164.0, 108.0, 105.0, 102.0]
                            .into_iter()
                            .enumerate()
                            .map(|(i, value)| AnnotationPoint::new(format!("Day {}", i.saturating_add(1)), value))
                            .collect(),
                    )
                    .numbers(vec![
                        InsightNumber::new("Median after change", "105 ms"),
                        InsightNumber::new("Change", "−35%").good(Some(true)),
                    ])
                    .confidence(InsightConfidence::High)
                    .confidence_reason("Repeated across three cohorts".into())
                    .query(Some("SELECT day, median(latency_ms) FROM requests GROUP BY day".into())),
            ),
        )],
    )
    .into_element()
}

/// Reveal the source query.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.settle()?;
    click_named(s, "insight-card-query")?;
    s.frame("query")?;
    Ok(())
}
