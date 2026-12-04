//! CI checks: five checks on a pagination commit, the unit tests failing and open; then the agent fixing it, a
//! fix that failed, all passed read only, no checks, an error and loading.

use gui::component::once;
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError, div};

use crate::code::{CheckFix, CheckStatus, CiCheck, CiChecksProps, FixPhase, ci_checks};
use crate::gallery::{click_named, example, page_frame};

fn checks() -> Vec<CiCheck> {
    vec![
        CiCheck::new("lint", CheckStatus::Passed).workflow(Some("ci".to_owned())).elapsed_ms(Some(38_000)).expected_ms(Some(45_000)),
        CiCheck::new("typecheck", CheckStatus::Passed).workflow(Some("ci".to_owned())).elapsed_ms(Some(52_000)).expected_ms(Some(50_000)),
        CiCheck::new("unit", CheckStatus::Failed)
            .workflow(Some("ci".to_owned()))
            .required(true)
            .elapsed_ms(Some(71_000))
            .expected_ms(Some(90_000))
            .summary(Some("1 test failed in tests/runs.test.ts".to_owned()))
            .annotations(vec![("tests/runs.test.ts".to_owned(), 48, "expected cursor to be null".to_owned())])
            .logs(" \u{1b}[32m✓\u{1b}[0m tests/cart.test.ts (12)\n \u{1b}[31m✗\u{1b}[0m tests/runs.test.ts > load more > stops at the end\n   \u{1b}[31mAssertionError: expected 'c_40' to be null\u{1b}[0m\n".to_owned()),
        CiCheck::new("e2e", CheckStatus::Running).workflow(Some("e2e".to_owned())).elapsed_ms(Some(64_000)).expected_ms(Some(180_000)),
        CiCheck::new("deploy-preview", CheckStatus::Queued).workflow(Some("vercel".to_owned())),
    ]
}

/// The page.
pub fn render() -> Element {
    once::component(|| {
        let demo = ci_checks(
            CiChecksProps::new(checks())
                .sha(Some("4e1a9c27b3".to_owned()))
                .branch(Some("feat/load-more".to_owned())),
        )
        .default_expanded(vec!["unit".to_owned()])
        .on_ask_fix(|_| {})
        .on_rerun(|_| {})
        .on_rerun_failed(|| {})
        .on_annotation_select(|_, _| {});
        let with_fix = |fix: CheckFix| {
            let mut list = checks();
            if let Some(unit) = list.get_mut(2) {
                unit.fix = Some(fix);
            }
            CiChecksProps::new(list)
        };
        let col = |e: Element| div().width(440.0).child(e);
        let states = div()
            .display(Display::Flex)
            .flex_wrap(true)
            .gap(16.0)
            .align_items(Align::Start)
            .child(col(ci_checks(with_fix(
                CheckFix::default()
                    .steps(vec![
                        "Read the failing test".to_owned(),
                        "Return null cursor on the last page".to_owned(),
                    ])
                    .next(Some("Push and re-run unit".to_owned())),
            ))
            .on_ask_fix(|_| {})
            .into_element()))
            .child(col(ci_checks(with_fix(
                CheckFix::default()
                    .phase(FixPhase::Failed)
                    .steps(vec!["Read the failing test".to_owned()])
                    .error(Some(
                        "The test needs Postgres. Add a postgres service to the unit job, then try again.".to_owned(),
                    )),
            ))
            .on_ask_fix(|_| {})
            .into_element()))
            .child(col(ci_checks(
                CiChecksProps::new(vec![
                    CiCheck::new("lint", CheckStatus::Passed).elapsed_ms(Some(38_000)),
                    CiCheck::new(
                        "integration / postgres-15 / node-22 / shard 3 of 4",
                        CheckStatus::Passed,
                    )
                    .elapsed_ms(Some(212_000)),
                ])
                .disabled(true),
            )
            .on_rerun(|_| {})
            .into_element()))
            .child(col(ci_checks(CiChecksProps::default()).into_element()))
            .child(col(ci_checks(CiChecksProps::default().error(Some(
                "GitHub returned 403. Reconnect the GitHub app, then try again.".to_owned(),
            )))
            .on_retry(|| {})
            .into_element()))
            .child(col(ci_checks(CiChecksProps::default().loading(true)).into_element()));
        page_frame(
            "CI checks",
            "The checks on a commit, failures first, with logs and the agent's fix in place.",
            [
                example("CI checks", div().width(620.0).child(demo)),
                example("States", states),
            ],
        )
    })
    .into_element()
}

/// Fold the failure, then open it again.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    click_named(s, "ci-check-row")?;
    s.frame("folded")?;
    Ok(())
}
