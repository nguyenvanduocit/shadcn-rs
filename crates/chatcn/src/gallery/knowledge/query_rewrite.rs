//! Query rewrite gallery.

use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

use crate::gallery::{click_named, example, page_frame};
use crate::knowledge::{QueryRewriteProps, SubQuery, SubQueryStatus, query_rewrite};

fn searches() -> Vec<SubQuery> {
    vec![
        SubQuery::new("a", "Q3 revenue year over year")
            .source(Some("Finance drive".into()))
            .results(Some(6)),
        SubQuery::new("b", "usage based plan launch results")
            .source(Some("Wiki".into()))
            .results(Some(3)),
        SubQuery::new("c", "churn rate Q3 2026")
            .source(Some("Metrics DB".into()))
            .results(Some(1)),
        SubQuery::new("d", "sales headcount Q3")
            .source(Some("HR system".into()))
            .status(SubQueryStatus::Failed),
    ]
}

/// The searches behind one answer, collapsed, and a single query still running.
pub fn render() -> Element {
    let asked = "How did Q3 go compared to last year, and did the sales team grow?";
    page_frame(
        "Query rewrite",
        "The question as asked and the narrower searches the agent ran.",
        [
            example(
                "Four searches",
                query_rewrite(QueryRewriteProps::new(asked, searches())),
            ),
            example(
                "Collapsed",
                query_rewrite(QueryRewriteProps::new(asked, searches())).default_open(false),
            ),
            example(
                "One query, running",
                query_rewrite(QueryRewriteProps::new(
                    "What changed in the refund policy?",
                    vec![
                        SubQuery::new("a", "refund policy changes 2026")
                            .source(Some("Policies".into()))
                            .status(SubQueryStatus::Running),
                    ],
                )),
            ),
        ],
    )
    .into_element()
}

/// Collapse the first.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.settle()?;
    s.frame("ready")?;
    click_named(s, "query-rewrite-header")?;
    s.frame("collapsed")?;
    Ok(())
}
