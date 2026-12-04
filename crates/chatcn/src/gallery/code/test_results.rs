//! Test results: a run with progress, then a failure that opens to its error and stack and reruns; then all
//! passing, skipped tests and an empty run.

use std::time::Duration;

use gui::component::once;
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError, Signal, div};

use crate::code::{TestCase, TestError, TestResultsProps, TestStatus as S, test_results};
use crate::gallery::code::stack_trace::SERVER;
use crate::gallery::code::tick;
use crate::gallery::{click_named, example, page_frame};

/// The suite the demo runs.
#[must_use]
pub fn suite() -> Vec<TestCase> {
    vec![
        TestCase::new("1", "tests/cart.test.ts", "adds a line", S::Passed).duration_ms(Some(4)),
        TestCase::new("2", "tests/cart.test.ts", "removes a line", S::Passed).duration_ms(Some(3)),
        TestCase::new("3", "tests/webhooks.test.ts", "verifies the signature", S::Passed).duration_ms(Some(6)),
        TestCase::new("4", "tests/webhooks.test.ts", "retries with backoff", S::Failed)
            .suite(vec!["deliver".to_owned()])
            .duration_ms(Some(63))
            .error(Some(
                TestError::new("expected 3 calls, got 2")
                    .expected(Some("3".to_owned()))
                    .actual(Some("2".to_owned()))
                    .stack(Some(SERVER.to_owned())),
            )),
        TestCase::new("5", "tests/pricing.test.ts", "rounds half to even", S::Passed).duration_ms(Some(2)),
        TestCase::new("6", "tests/pricing.test.ts", "applies a coupon", S::Skipped),
    ]
}

/// The page.
pub fn render() -> Element {
    once::component(|| {
        let done = Signal::new(0_usize);
        tick(Duration::from_millis(300), move || {
            let n = done.get_untracked();
            if n >= suite().len() {
                return false;
            }
            done.set(n.saturating_add(1));
            true
        });
        let run = move || {
            let n = done.get();
            let all = suite();
            let total = all.len();
            let tests = all
                .into_iter()
                .enumerate()
                .map(|(i, mut t)| {
                    if i == n {
                        t.status = S::Running;
                    } else if i > n {
                        t.status = S::Queued;
                    }
                    t
                })
                .collect();
            TestResultsProps::new(tests)
                .running(n < total)
                .total(Some(total))
                .duration_ms((n >= total).then_some(2_310))
                .app_root(Some("/Users/mira/code/checkout".to_owned()))
        };
        let demo = test_results(run).on_rerun_failed(move || done.set(0)).on_rerun(|_| {});
        let passing: Vec<TestCase> = suite().into_iter().filter(|t| t.status == S::Passed).collect();
        let states = div()
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .gap(16.0)
            .child(test_results(TestResultsProps::new(passing).duration_ms(Some(812))))
            .child(test_results(
                TestResultsProps::new(suite().into_iter().filter(|t| t.status != S::Failed).collect())
                    .duration_ms(Some(640)),
            ))
            .child(test_results(TestResultsProps::default()));
        page_frame(
            "Test results",
            "A test run: counts that filter, progress while running, failures that open to their error.",
            [example("Test run", demo), example("Result states", states)],
        )
    })
    .into_element()
}

/// Let the run finish, then filter to failures.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("running")?;
    s.wait(Duration::from_secs(3));
    s.settle()?;
    s.frame("done")?;
    click_named(s, "test-results-failed")?;
    s.frame("failures")?;
    Ok(())
}
