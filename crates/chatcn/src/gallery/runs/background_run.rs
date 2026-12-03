//! Background run: a live card goes from queued to running (a 2 px line filling step by step), stops for input,
//! then finishes; a second card runs with an indeterminate line. Then every state, with long content.

use std::time::Duration;

use gui::clock;
use gui::component::once;
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError, Signal, div};

use crate::gallery::{example, page_frame};
use crate::runs::{BackgroundRunData, BackgroundRunProps, BackgroundRunStatus as S, RunSteps, background_run};

/// The live card's run at phase `n` of the script, started at `t0`.
fn live(n: u16, t0: Duration) -> BackgroundRunData {
    let run = BackgroundRunData::new("checkout", "Fix flaky checkout test", S::Queued)
        .context(Some("tallyline/web \u{b7} fix/checkout-flake".to_owned()))
        .queue_position(Some(1))
        .started_at(Some(t0));
    match n {
        0 => run,
        1..=3 => run.status(S::Running).steps(Some(RunSteps::new(n, 7))).step(Some(
            [
                "Reading tests/e2e/checkout.spec.ts",
                "Running pnpm test:e2e --grep checkout",
                "Patching the wait",
            ]
            .get(usize::from(n.saturating_sub(1)))
            .copied()
            .unwrap_or_default()
            .to_owned(),
        )),
        4 => run
            .status(S::NeedsInput)
            .steps(Some(RunSteps::new(3, 7)))
            .request(Some("Approve pnpm db:migrate --env preview".to_owned()))
            .unread(true),
        _ => run
            .status(S::Done)
            .summary(Some(
                "4 files changed, 18 tests pass. Pull request #482 is ready.".to_owned(),
            ))
            .duration(Some(Duration::from_secs(197)))
            .unread(true),
    }
}

/// Every state, with long content.
fn states() -> Vec<BackgroundRunData> {
    vec![
        BackgroundRunData::new("q", "Upgrade to Next.js 16.4", S::Queued)
            .context(Some("tallyline/web \u{b7} main".to_owned()))
            .queue_position(Some(2)),
        BackgroundRunData::new("r", "Write the Q3 usage report", S::Running)
            .context(Some("Analytics".to_owned()))
            .steps(Some(RunSteps::new(2, 5)))
            .step(Some("Querying runs grouped by model".to_owned())),
        BackgroundRunData::new("n", "Fix flaky checkout test", S::NeedsInput)
            .context(Some("tallyline/web \u{b7} fix/checkout-flake".to_owned()))
            .steps(Some(RunSteps::new(3, 7)))
            .request(Some("Approve pnpm db:migrate --env preview".to_owned()))
            .unread(true),
        BackgroundRunData::new("d", "Add CSV export to the runs table", S::Done)
            .context(Some("tallyline/web \u{b7} feat/csv-export".to_owned()))
            .summary(Some("4 files changed, 18 tests pass. Pull request #482 is ready.".to_owned()))
            .duration(Some(Duration::from_secs(402)))
            .unread(true),
        BackgroundRunData::new("f", "Migrate auth to the new session store", S::Failed)
            .context(Some("tallyline/api \u{b7} chore/sessions".to_owned()))
            .error(Some(
                "Redis refused the connection at 10.0.4.12:6379. Check REDIS_URL in the preview environment, then retry."
                    .to_owned(),
            ))
            .duration(Some(Duration::from_secs(71))),
        BackgroundRunData::new("c", "Rename every getRuns call site across the monorepo", S::Cancelled)
            .context(Some("tallyline/web \u{b7} refactor/get-runs-everywhere".to_owned()))
            .summary(Some("Cancelled after 12 of 31 files. Nothing was committed.".to_owned()))
            .duration(Some(Duration::from_secs(95))),
    ]
}

/// The page.
pub fn render() -> Element {
    once::component(|| {
        let phase = Signal::new(0u16);
        let t0 = clock::current_time();
        for (k, at) in [900u64, 2_200, 3_400, 4_600, 7_000].into_iter().enumerate() {
            let k = u16::try_from(k).unwrap_or(0).saturating_add(1);
            let _ = clock::after(Duration::from_millis(at), move || phase.set(k));
        }
        let card = background_run(move || {
            BackgroundRunProps::new(live(phase.get(), t0))
                .on_open(|| {})
                .on_cancel(|| {})
                .on_respond(move || phase.set(5))
        });
        let second = background_run(
            BackgroundRunProps::new(
                BackgroundRunData::new("research", "Research vector databases", S::Running)
                    .context(Some("Deep research".to_owned()))
                    .step(Some("Reading pgvector benchmarks on a 10M row table".to_owned()))
                    .started_at(Some(t0)),
            )
            .on_open(|| {})
            .on_cancel(|| {}),
        );
        let demo = div()
            .width(380.0)
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .gap(10.0)
            .child(card)
            .child(second);
        let grid = states().into_iter().fold(
            div()
                .display(Display::Grid)
                .grid_columns(vec![gui::Track::Fr(1.0), gui::Track::Fr(1.0)])
                .gap(10.0)
                .width(780.0),
            |g, run| {
                g.child(background_run(
                    BackgroundRunProps::new(run)
                        .on_open(|| {})
                        .on_cancel(|| {})
                        .on_retry(|| {})
                        .on_respond(|| {}),
                ))
            },
        );
        page_frame(
            "Background run",
            "A card for a detached agent task: what it is, where it runs, the latest step and the time it has taken.",
            [example("Live run card", demo), example("Every state", grid)],
        )
    })
    .into_element()
}

/// Queued, running, needs input, done.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("queued")?;
    s.wait(Duration::from_millis(2_400));
    s.frame("running")?;
    s.wait(Duration::from_millis(2_400));
    s.frame("needs input")?;
    s.wait(Duration::from_millis(2_600));
    s.frame("done")?;
    Ok(())
}
