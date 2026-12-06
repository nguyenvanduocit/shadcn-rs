//! Eval run progress gallery: a run scoring as you press, the states, the bar and suite rings.

use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError, Signal, div};

use crate::evals::{
    EvalCase, EvalRunProgressProps, EvalRunVariant, EvalSuiteRingProps, eval_run_progress, eval_suite_ring,
};
use crate::gallery::{click_named, example, page_frame};

/// The result of case `i` in the demo: a failure every ninth, an error at the 23rd.
fn result(i: usize) -> EvalCase {
    if i == 22 {
        EvalCase::Error
    } else if i % 9 == 4 {
        EvalCase::Fail
    } else {
        EvalCase::Pass
    }
}

/// `n` cases of which `done` have a result and the next two run.
fn run(n: usize, done: usize) -> Vec<EvalCase> {
    (0..n)
        .map(|i| {
            if i < done {
                result(i)
            } else if i < done.saturating_add(2) {
                EvalCase::Running
            } else {
                EvalCase::Pending
            }
        })
        .collect()
}

/// A live run and the states.
pub fn render() -> Element {
    let done = Signal::new(30_usize);
    page_frame(
        "Eval run progress",
        "Pass and fail counts while a run scores, as squares, one bar, or a ring per suite.",
        [
            example(
                "120 cases scoring",
                div()
                    .display(Display::Flex)
                    .flex_direction(FlexDirection::Column)
                    .gap(16.0)
                    .child(
                        shadcn::button(shadcn::ButtonVariant::Outline, shadcn::ButtonSize::Sm)
                            .named("eval-run-progress-page-next")
                            .child("Score ten more")
                            .on_click(move |_| done.update(|d| *d = d.saturating_add(10).min(120))),
                    )
                    .child(eval_run_progress(move || {
                        EvalRunProgressProps::default()
                            .title("Refund answers, v13".into())
                            .cases(run(120, done.get()))
                    }))
                    .child(eval_run_progress(move || {
                        EvalRunProgressProps::default()
                            .title("Same run as a bar".into())
                            .variant(EvalRunVariant::Bar)
                            .cases(run(120, done.get()))
                    })),
            ),
            example(
                "Not started, all passed",
                div()
                    .display(Display::Flex)
                    .flex_direction(FlexDirection::Column)
                    .gap(20.0)
                    .child(eval_run_progress(
                        EvalRunProgressProps::default()
                            .title("Eval run".into())
                            .cases(vec![EvalCase::Pending; 40]),
                    ))
                    .child(eval_run_progress(
                        EvalRunProgressProps::default()
                            .title("Eval run".into())
                            .cases(vec![EvalCase::Pass; 40]),
                    )),
            ),
            example(
                "Suite rings: running, done with failures, not started",
                div()
                    .display(Display::Flex)
                    .flex_wrap(true)
                    .gap(40.0)
                    .child(eval_suite_ring(EvalSuiteRingProps::new("Refunds", run(40, 22))))
                    .child(eval_suite_ring(EvalSuiteRingProps::new(
                        "Account access",
                        (0..28)
                            .map(|i| if i % 7 == 3 { EvalCase::Fail } else { EvalCase::Pass })
                            .collect(),
                    )))
                    .child(eval_suite_ring(EvalSuiteRingProps::new(
                        "Tone",
                        vec![EvalCase::Pending; 24],
                    ))),
            ),
        ],
    )
    .into_element()
}

/// Score more cases and take frames.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.settle()?;
    s.frame("ready")?;
    click_named(s, "eval-run-progress-page-next")?;
    s.frame("forty scored")?;
    Ok(())
}
