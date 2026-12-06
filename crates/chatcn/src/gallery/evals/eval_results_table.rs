//! Eval results table gallery: eight cases against a baseline, regressions first; one without a baseline.

use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

use crate::evals::{EvalResultsTableProps, EvalRow, EvalScorer, ScoreFormat, eval_results_table};
use crate::gallery::{click_named, example, page_frame};

fn scorers() -> Vec<EvalScorer> {
    vec![
        EvalScorer::new("correct", "Correct"),
        EvalScorer::new("grounded", "Grounded"),
        EvalScorer::new("tone", "Tone"),
        EvalScorer::new("latency", "Latency, s").format(ScoreFormat::number().digits(Some(1)).higher_is_better(false)),
    ]
}

fn case(id: &str, input: &str, now: [f64; 4], before: [f64; 4]) -> EvalRow {
    let ids = ["correct", "grounded", "tone", "latency"];
    EvalRow::new(id, input)
        .output(Some("A short answer citing the help centre article.".into()))
        .expected(Some("Point to the policy and offer the next step.".into()))
        .scores(ids.iter().zip(now).map(|(k, v)| ((*k).to_owned(), v)).collect())
        .baseline(ids.iter().zip(before).map(|(k, v)| ((*k).to_owned(), v)).collect())
}

fn rows() -> Vec<EvalRow> {
    vec![
        case(
            "c1",
            "How long do I have to return a worn jacket?",
            [1.0, 1.0, 0.9, 1.1],
            [0.9, 1.0, 0.9, 1.4],
        ),
        case(
            "c2",
            "Can I move my delivery after it has shipped?",
            [0.6, 0.9, 0.9, 1.6],
            [0.8, 0.9, 0.9, 1.9],
        ),
        case(
            "c3",
            "Why was my card charged twice?",
            [0.9, 0.9, 0.8, 1.9],
            [0.7, 0.6, 0.8, 2.2],
        ),
        case(
            "c4",
            "My promo code stopped working before it should have.",
            [0.7, 0.8, 0.7, 3.0],
            [0.8, 0.8, 0.7, 2.4],
        ),
        case(
            "c5",
            "Do you deliver to the Faroe Islands?",
            [1.0, 0.9, 0.9, 0.9],
            [1.0, 0.9, 0.9, 1.2],
        ),
        case(
            "c6",
            "How do I stop my plan from renewing?",
            [1.0, 1.0, 0.8, 1.3],
            [0.9, 1.0, 0.8, 1.6],
        ),
        case(
            "c7",
            "Is the canvas bag safe to machine wash?",
            [0.9, 0.7, 0.9, 0.8],
            [0.6, 0.7, 0.9, 1.1],
        ),
        case(
            "c8",
            "Can I collect an order from your warehouse?",
            [1.0, 0.9, 0.9, 1.0],
            [1.0, 0.9, 0.9, 1.3],
        ),
    ]
}

/// The two tables.
pub fn render() -> Element {
    page_frame(
        "Eval results table",
        "Every case of an experiment with a column per scorer and its change against the baseline.",
        [
            example(
                "Eight cases against v12, regressions first",
                eval_results_table(
                    EvalResultsTableProps::default()
                        .scorers(scorers())
                        .rows(rows())
                        .baseline_label(Some("v12".into())),
                ),
            ),
            example(
                "No baseline",
                eval_results_table(
                    EvalResultsTableProps::default()
                        .scorers(vec![
                            EvalScorer::new("correct", "Correct"),
                            EvalScorer::new("grounded", "Grounded"),
                        ])
                        .rows(rows().into_iter().take(3).map(|r| r.baseline(Vec::new())).collect()),
                ),
            ),
        ],
    )
    .into_element()
}

/// Sort by a scorer and open a row.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.settle()?;
    s.frame("ready")?;
    click_named(s, "eval-results-table-toggle")?;
    s.frame("opened")?;
    click_named(s, "eval-results-table-sort")?;
    s.frame("sorted")?;
    Ok(())
}
