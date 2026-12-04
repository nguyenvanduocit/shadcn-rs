//! Error fix card: the payouts dashboard crashes on manual batches; Fix it runs its steps with a live clock and
//! the frame shows the replaced line with the proof it worked. Then diagnosing, fixing, fixed, a fix that did not
//! work, a build error with no code frame and read only.

use std::time::Duration;

use gui::component::once;
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError, Signal, div};

use crate::code::{ErrorFixCardProps, ErrorFixPhase, ErrorKind, ErrorLocation, error_fix_card};
use crate::gallery::code::tick;
use crate::gallery::{click_named, example, page_frame};

const FRAME: &str = "export function BatchRow({ batch }: { batch: PayoutBatch }) {
  const settled = batch.payouts.filter((p) => p.status === \"settled\")
  const share = settled.length / batch.payouts.length
  const eta = batch.schedule.nextRunAt.toLocaleTimeString()
  return <Row label={batch.name} progress={share} eta={eta} />";

const DIAGNOSIS: &str = "Batches created by the manual payout form have no schedule, so batch.schedule is undefined \
on the dashboard. The row assumes every batch is scheduled. Guard the read and show Not scheduled instead.";

fn base() -> ErrorFixCardProps {
    ErrorFixCardProps::new("TypeError", "Cannot read properties of undefined (reading 'nextRunAt')")
        .location(Some(ErrorLocation::new(
            "src/payouts/dashboard/batch-row.tsx",
            14,
            Some(30),
        )))
        .code(Some(FRAME.to_owned()))
        .code_start(11)
        .fix_code(Some(
            "  const eta = batch.schedule?.nextRunAt?.toLocaleTimeString() ?? \"Not scheduled\"".to_owned(),
        ))
        .diagnosis(DIAGNOSIS.to_owned())
        .fix_title("Guard the missing schedule and show Not scheduled".to_owned())
        .steps(
            [
                "Edit batch-row.tsx",
                "Rebuild",
                "Reload the dashboard",
                "Check the console",
            ]
            .map(str::to_owned)
            .to_vec(),
        )
        .occurrences(Some("12 times in 2 min".to_owned()))
        .result(Some(
            "Dashboard renders all 14 batches. No errors in the console for 30 s.".to_owned(),
        ))
}

/// The page.
pub fn render() -> Element {
    once::component(|| {
        let phase = Signal::new(ErrorFixPhase::Idle);
        let done = Signal::new(0_usize);
        let demo = error_fix_card(move || base().phase(phase.get()).steps_done(done.get()))
            .on_fix(move || {
                phase.set(ErrorFixPhase::Fixing);
                done.set(0);
                tick(Duration::from_millis(900), move || {
                    let n = done.get_untracked().saturating_add(1);
                    done.set(n);
                    if n >= 4 {
                        phase.set(ErrorFixPhase::Fixed);
                        return false;
                    }
                    true
                });
            })
            .on_undo(move || {
                phase.set(ErrorFixPhase::Idle);
                done.set(0);
            })
            .on_location_select(|_| {});
        let w = |e: crate::code::ErrorFixCard| div().width(608.0).child(e);
        page_frame(
            "Error fix card",
            "A build or runtime error with the agent's diagnosis and a one click fix that runs in place.",
            [
                example("Error fix card", w(demo)),
                example(
                    "Diagnosing",
                    w(error_fix_card(
                        base().diagnosis("Batches created by the manual payout form have no".to_owned()).diagnosing(true),
                    )
                    .on_fix(|| {})),
                ),
                example(
                    "Fixing",
                    w(error_fix_card(base().phase(ErrorFixPhase::Fixing).steps_done(2)).on_fix(|| {})),
                ),
                example(
                    "Fixed",
                    w(error_fix_card(base().phase(ErrorFixPhase::Fixed).steps_done(4))
                        .on_fix(|| {})
                        .on_undo(|| {})),
                ),
                example(
                    "Fix did not work",
                    w(error_fix_card(base().phase(ErrorFixPhase::Failed).steps_done(3).error(Some(
                        "The row renders, but the console now logs a hydration mismatch from the time format. The \
                         server and browser use different locales; pass a fixed locale to toLocaleTimeString."
                            .to_owned(),
                    )))
                    .on_fix(|| {})),
                ),
                example(
                    "Build error, no code frame",
                    w(error_fix_card(
                        ErrorFixCardProps::new(
                            "Error",
                            "Could not resolve '@/lib/ledger-format' from src/payouts/dashboard/batch-row.tsx. The \
                             file was renamed to ledger-formatting.ts in 4e9b0c2.",
                        )
                        .kind(ErrorKind::Build)
                        .diagnosis("The import still uses the old file name. Update the import path; nothing else references it.".to_owned())
                        .fix_title("Point the import at ledger-formatting.ts".to_owned()),
                    )
                    .on_fix(|| {})),
                ),
                example("Read only", w(error_fix_card(base().disabled(true)))),
            ],
        )
    })
    .into_element()
}

/// Fix the error and let the steps run.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("error")?;
    click_named(s, "error-fix-fix")?;
    s.settle()?;
    for _ in 0..2 {
        s.wait(Duration::from_millis(900));
        s.settle()?;
    }
    s.frame("fixing")?;
    for _ in 0..3 {
        s.wait(Duration::from_millis(900));
        s.settle()?;
    }
    s.frame("fixed")?;
    Ok(())
}
