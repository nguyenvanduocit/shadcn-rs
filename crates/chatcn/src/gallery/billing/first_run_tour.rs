//! First run tour gallery.

use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

use crate::billing::{FirstRunTourProps, TourStep, first_run_tour};
use crate::gallery::{example, page_frame};

/// Renders the example.
#[must_use]
pub fn render() -> Element {
    page_frame(
        "First run tour",
        "",
        [
            example(
                "First run tour",
                first_run_tour(FirstRunTourProps::default().steps(vec![
                    TourStep {
                        title: "Ask your first question".to_owned(),
                        body: "Start with a short prompt.".to_owned(),
                        ..TourStep::default()
                    },
                    TourStep {
                        title: "Choose a model".to_owned(),
                        ..TourStep::default()
                    },
                ])),
            ),
            example(
                "Closing step",
                first_run_tour(FirstRunTourProps::default().steps(vec![TourStep {
                    target: None,
                    title: "You’re ready".to_owned(),
                    body: "Open a new chat to get started.".to_owned(),
                }])),
            ),
        ],
    )
    .into_element()
}

/// Captures the mounted state.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    crate::gallery::click_named(s, "first-run-tour-next")?;
    s.frame("next-step")?;
    Ok(())
}
