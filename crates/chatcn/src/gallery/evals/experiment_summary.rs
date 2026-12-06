//! Experiment summary gallery: a run against its baseline, a first run, and one that regressed.

use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

use crate::evals::{ExperimentSummaryProps, ScoreFormat, SummaryMetric, experiment_summary};
use crate::gallery::{example, page_frame};

/// Three summaries.
pub fn render() -> Element {
    page_frame(
        "Experiment summary",
        "Averages with their change, the split of cases that moved, and what the run cost.",
        [
            example(
                "Prompt v13 against v12",
                experiment_summary(
                    ExperimentSummaryProps::default()
                        .name("Refund prompt v13 against v12".into())
                        .detail("Sonnet, 120 cases, scored a few minutes ago".into())
                        .metrics(vec![
                            SummaryMetric::new("Correct", 0.86, Some(0.81)),
                            SummaryMetric::new("Grounded", 0.91, Some(0.88)),
                            SummaryMetric::new("Tone", 0.84, Some(0.86)),
                        ])
                        .improved(23)
                        .unchanged(89)
                        .regressed(8)
                        .cost(Some("$4.12".into()))
                        .cost_delta(Some("+$0.38".into())),
                ),
            ),
            example(
                "No baseline yet",
                experiment_summary(
                    ExperimentSummaryProps::default()
                        .name("First run".into())
                        .detail("Haiku, 40 cases".into())
                        .metrics(vec![
                            SummaryMetric::new("Correct", 0.78, None),
                            SummaryMetric::new("Grounded", 0.83, None),
                        ])
                        .unchanged(40)
                        .cost(Some("$0.31".into())),
                ),
            ),
            example(
                "A run that regressed",
                experiment_summary(
                    ExperimentSummaryProps::default()
                        .name("Shorter prompt".into())
                        .detail("Sonnet, 120 cases".into())
                        .metrics(vec![
                            SummaryMetric::new("Correct", 0.71, Some(0.86)),
                            SummaryMetric::new("Latency", 1.1, Some(1.6))
                                .format(ScoreFormat::number().unit(" s".into()).higher_is_better(false)),
                        ])
                        .improved(4)
                        .unchanged(77)
                        .regressed(39)
                        .cost(Some("$3.02".into()))
                        .cost_delta(Some("-$1.10".into())),
                ),
            ),
        ],
    )
    .into_element()
}

/// Take the settled frame.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.settle()?;
    s.frame("ready")?;
    Ok(())
}
