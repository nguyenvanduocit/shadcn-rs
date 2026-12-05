//! Compare two variants of a recorded workflow.

use gui::{Element, IntoElement, Scenario, ScenarioError};

use crate::gallery::{click_named, example, page_frame};
use crate::observability::{RunDiffProps, RunDiffRun, run_diff};

/// Mount a comparison with a changed result.
pub fn render() -> Element {
    let baseline = super::run_scrubber::steps();
    let mut candidate = baseline.clone();
    if let Some(lookup) = candidate.iter_mut().find(|step| step.id == "search") {
        lookup.duration_ms = 510.0;
        lookup.output = Some("Found one matching order and its tracking number".to_owned());
    }
    page_frame(
        "Run diff",
        "Compare the steps, output, and totals of two recordings.",
        [example(
            "Search prompt comparison",
            run_diff(
                RunDiffProps::default()
                    .a(RunDiffRun {
                        id: "base".to_owned(),
                        label: "Baseline".to_owned(),
                        steps: baseline,
                        ..RunDiffRun::default()
                    })
                    .b(RunDiffRun {
                        id: "new".to_owned(),
                        label: "Candidate".to_owned(),
                        steps: candidate,
                        ..RunDiffRun::default()
                    }),
            ),
        )],
    )
    .into_element()
}

/// Fold the unchanged steps.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("all steps")?;
    click_named(s, "run-diff-only")?;
    s.frame("changes")?;
    Ok(())
}
