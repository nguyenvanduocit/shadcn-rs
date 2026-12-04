//! Eval results: a run against a baseline, a running run, failures worst first, and the states.

use std::time::Duration;

use gui::component::once;
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError, Signal, clock};

use super::{labelled, stack};
use crate::gallery::{example, page_frame};
use crate::playground::{
    EvalBaseline, EvalCase, EvalFilter, EvalMetrics, EvalSort, EvalSortKey, EvalStatus, eval_results,
};

const QA: [(&str, &str, &str, f64, f64, bool); 6] = [
    (
        "How do I raise the connection limit on a pooled endpoint?",
        "Pooled endpoints use PgBouncer in transaction mode. Raise default_pool_size in the endpoint's pooler settings.",
        "Open the endpoint's pooler settings and raise default_pool_size.",
        0.94,
        1_840.0,
        true,
    ),
    (
        "Can I restore a branch to a point in time from 9 days ago on the Launch plan?",
        "No. The Launch plan keeps 7 days of history.",
        "Yes, open the branch, choose Restore and pick any timestamp in the last 30 days.",
        0.12,
        1_320.0,
        false,
    ),
    (
        "What does the error 'remaining connection slots are reserved' mean?",
        "The compute hit max_connections minus superuser_reserved_connections.",
        "Your compute ran out of non-reserved connection slots.",
        0.91,
        2_110.0,
        true,
    ),
    (
        "Does autoscaling ever scale a compute to zero while a long query is running?",
        "No. Scale to zero only happens after 5 minutes with no active connections.",
        "No. Scale to zero waits for 5 minutes without any active connection.",
        0.97,
        1_460.0,
        true,
    ),
    (
        "How do I enable pgvector and create an HNSW index?",
        "CREATE EXTENSION vector; then CREATE INDEX ON items USING hnsw (embedding vector_cosine_ops);",
        "Run CREATE EXTENSION vector; and then CREATE INDEX ON items USING hnsw (embedding vector_cosine_ops);",
        0.88,
        2_380.0,
        true,
    ),
    (
        "Which regions support read replicas?",
        "All regions except sa-east-1, where read replicas are in preview.",
        "Every region supports read replicas.",
        0.41,
        1_120.0,
        false,
    ),
];

/// The demo run's cases.
pub fn cases() -> Vec<EvalCase> {
    QA.iter()
        .enumerate()
        .map(|(k, (input, expected, output, score, ms, pass))| {
            let case = EvalCase::new(format!("case-{}", k.saturating_add(1)), *input)
                .expected(Some((*expected).to_owned()))
                .output(Some((*output).to_owned()))
                .score(Some(*score))
                .latency_ms(Some(*ms))
                .cost(Some(0.0035))
                .grader(Some("llm-judge/correctness".to_owned()))
                .status(if *pass { EvalStatus::Passed } else { EvalStatus::Failed });
            if *pass {
                case
            } else {
                case.reasoning(Some(
                    "States a window the plan does not have; the answer would send the user into a restore that fails."
                        .to_owned(),
                ))
            }
        })
        .collect()
}

fn baseline() -> EvalBaseline {
    EvalBaseline::new(
        "main, run 212",
        EvalMetrics::default()
            .pass_rate(Some(0.6))
            .avg_score(Some(0.71))
            .cost(Some(0.045))
            .duration_ms(Some(48_400.0)),
    )
}

/// The page.
pub fn render() -> Element {
    once::component(|| {
        // Running: cases finish three at a time.
        let queued: Vec<EvalCase> = cases()
            .into_iter()
            .map(|c| {
                c.status(EvalStatus::Queued)
                    .score(None)
                    .latency_ms(None)
                    .output(None)
                    .cost(None)
            })
            .collect();
        let live = Signal::new(queued);
        let running = Signal::new(true);
        for step in 0..2_usize {
            let _ = clock::after(
                Duration::from_millis(600_u64.saturating_mul(u64::try_from(step).unwrap_or(0).saturating_add(1))),
                move || {
                    let done = cases();
                    live.update(|v| {
                        for (k, c) in v.iter_mut().enumerate() {
                            if k < step.saturating_add(1).saturating_mul(3) {
                                if let Some(d) = done.get(k) {
                                    *c = d.clone();
                                }
                            } else if k < step.saturating_add(2).saturating_mul(3) {
                                c.status = EvalStatus::Running;
                            }
                        }
                    });
                    if step == 1 {
                        running.set(false);
                    }
                },
            );
        }
        let states = stack(20.0)
            .child(labelled(
                "Loading a past run",
                eval_results(Vec::new()).title("docs-qa").meta("run 213").loading(true),
            ))
            .child(labelled(
                "Stopped with an error",
                eval_results(cases().into_iter().take(3).collect::<Vec<_>>())
                    .title("docs-qa")
                    .meta("claude-sonnet-5-5, 3 of 6 cases")
                    .error(Some(
                        "Run stopped at case 4 of 6: the provider returned 429 Too Many Requests. Lower concurrency \
                         to 2 or add a retry with backoff, then resume."
                            .to_owned(),
                    ))
                    .on_retry(|| {}),
            ))
            .child(labelled("No cases", eval_results(Vec::new()).title("docs-qa")))
            .child(labelled(
                "Narrow",
                gui::div()
                    .width(420.0)
                    .child(eval_results(cases()).title("docs-qa").threshold(Some(0.7))),
            ));
        page_frame(
            "Eval results",
            "The results of an eval run: pass rate, score, cost and duration against a baseline, and every case \
             with its score, latency and result.",
            [
                example(
                    "Eval run against a baseline",
                    eval_results(cases())
                        .title("docs-qa")
                        .meta("claude-sonnet-5-5, 6 cases")
                        .baseline(Some(baseline()))
                        .metrics(EvalMetrics::default().duration_ms(Some(41_600.0)))
                        .threshold(Some(0.7))
                        .default_expanded(vec!["case-2".to_owned()]),
                ),
                example(
                    "Running",
                    eval_results(move || live.get())
                        .title("docs-qa")
                        .meta("claude-sonnet-5-5, 6 cases")
                        .running(move || running.get())
                        .total(Some(6))
                        .baseline(Some(baseline()))
                        .threshold(Some(0.7)),
                ),
                example(
                    "Failures, worst first",
                    eval_results(cases())
                        .title("docs-qa")
                        .default_filter(EvalFilter::Failed)
                        .default_sort(EvalSort::by(EvalSortKey::Score))
                        .threshold(Some(0.7)),
                ),
                example("States", states),
            ],
        )
    })
    .into_element()
}

/// Running, finished, a case opened.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.settle()?;
    s.frame("ready")?;
    s.wait(Duration::from_millis(1_300));
    s.frame("finished")?;
    crate::gallery::click_named(s, "eval-results-row")?;
    s.frame("opened")?;
    Ok(())
}
