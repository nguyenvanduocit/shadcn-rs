//! Analysis notebook gallery.

use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

use crate::data::{AnalysisCell, AnalysisCellKind, AnalysisNotebookProps, AnalysisSource, analysis_notebook};
use crate::gallery::{click_named, example, page_frame};

/// Demonstrate a stale cell after refreshing the source.
pub fn render() -> Element {
    page_frame(
        "Analysis notebook",
        "Trace each result back to the source version it used.",
        [example(
            "Shipment delays",
            analysis_notebook(
                AnalysisNotebookProps::default()
                    .sources(vec![
                        AnalysisSource::new("shipments", 2).change(Some("August shipment data arrived".into())),
                    ])
                    .cells(vec![
                        AnalysisCell::new("question", AnalysisCellKind::Question)
                            .text("Which route takes the longest?".into()),
                        AnalysisCell::new("compute", AnalysisCellKind::Code)
                            .code("shipments.groupby('route').duration.mean()".into())
                            .reads(vec!["shipments".into()])
                            .ran_with([("shipments".into(), 1)].into()),
                    ]),
            ),
        )],
    )
    .into_element()
}

/// Capture the notebook with its code hidden.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.settle()?;
    click_named(s, "analysis-notebook-code")?;
    s.frame("hidden-code")?;
    Ok(())
}
