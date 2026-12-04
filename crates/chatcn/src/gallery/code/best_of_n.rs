//! Best of n: three models on one rounding bug side by side, with the best of each row marked and the same file's
//! diff in every column; the third finishes a few seconds in. Then every attempt running, one failed among four,
//! and applied.

use std::time::Duration;

use gui::component::once;
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError, Signal, div};

use crate::code::{AttemptStatus, BestOfNAttempt, BestOfNProps, best_of_n, diff_text};
use crate::gallery::code::tick;
use crate::gallery::{click_named, example, page_frame};

const BEFORE: &str = "  const total = splits.reduce((sum, s) => sum + s.weight, 0)\n  const result = new Map<string, number>()\n\n  for (const split of splits) {\n    const share = toCents((payout.amount * split.weight) / total)\n    result.set(split.ledgerId, share)\n  }\n  return result\n";

const FLOORED: &str = "  const total = splits.reduce((sum, s) => sum + s.weight, 0)\n  const result = new Map<string, number>()\n  const cents = toCents(payout.amount)\n  let given = 0\n  splits.forEach((split, i) => {\n    const last = i === splits.length - 1\n    const share = last ? cents - given : Math.floor((cents * split.weight) / total)\n    given += share\n    result.set(split.ledgerId, share)\n  })\n  return result\n";

const ROUNDED: &str = "  const total = splits.reduce((sum, s) => sum + s.weight, 0)\n  const result = new Map<string, number>()\n\n  for (const split of splits) {\n    const share = Math.round(toCents((payout.amount * split.weight) / total))\n    result.set(split.ledgerId, share)\n  }\n  return result\n";

const REMAINDERS: &str = "  const total = splits.reduce((sum, s) => sum + s.weight, 0)\n  const result = new Map<string, number>()\n  const cents = toCents(payout.amount)\n  const exact = splits.map((s) => (cents * s.weight) / total)\n  const floors = exact.map(Math.floor)\n  let left = cents - floors.reduce((a, b) => a + b, 0)\n  const order = exact\n    .map((x, i) => [x - Math.floor(x), i])\n    .sort((a, b) => b[0] - a[0] || a[1] - b[1])\n  for (const [, i] of order) result.set(splits[i].ledgerId, floors[i] + (left-- > 0 ? 1 : 0))\n  return result\n";

const PATH: &str = "src/payouts/allocate.ts";

fn attempts(third_done: bool) -> Vec<BestOfNAttempt> {
    let third = if third_done {
        BestOfNAttempt::new("c", "Llama 4 Maverick", AttemptStatus::Done)
            .tests(Some((32, 32)))
            .files(vec![
                diff_text(BEFORE, REMAINDERS, PATH, 3),
                diff_text("", "test(\"thirds add up\", () => {\n  expect(sum(allocate(p, thirds))).toBe(100)\n})\n", "src/payouts/allocate.test.ts", 3),
            ])
            .cost_cents(Some(18))
            .tokens(Some(52_000))
            .duration_ms(Some(318_000))
            .summary("All tests pass and the cents go to the largest remainders, with a stable tie break and a test for thirds.".to_owned())
            .recommended(true)
    } else {
        BestOfNAttempt::new("c", "Llama 4 Maverick", AttemptStatus::Running)
            .activity(Some("Running the payout tests".to_owned()))
            .files(vec![diff_text(BEFORE, REMAINDERS, PATH, 3)])
    };
    vec![
        BestOfNAttempt::new("a", "Claude Sonnet 5.5", AttemptStatus::Done)
            .tests(Some((31, 31)))
            .files(vec![diff_text(BEFORE, FLOORED, PATH, 3)])
            .cost_cents(Some(42))
            .tokens(Some(38_000))
            .duration_ms(Some(252_000))
            .summary("Floors every share and gives the remainder to the last ledger.".to_owned()),
        BestOfNAttempt::new("b", "Claude Haiku 5.5", AttemptStatus::Done)
            .tests(Some((30, 31)))
            .files(vec![diff_text(BEFORE, ROUNDED, PATH, 3)])
            .cost_cents(Some(6))
            .tokens(Some(12_000))
            .duration_ms(Some(71_000))
            .summary("Rounds each share. Thirds still lose a cent.".to_owned()),
        third,
    ]
}

const TASK: &str = "Payout splits lose a cent on thirds. Make the parts always add up to the payout.";

/// The page.
pub fn render() -> Element {
    once::component(|| {
        let done = Signal::new(false);
        let applying: Signal<Option<String>> = Signal::new(None);
        let applied: Signal<Option<String>> = Signal::new(None);
        tick(Duration::from_millis(2_500), move || {
            done.set(true);
            false
        });
        let demo = best_of_n(move || {
            BestOfNProps::new(TASK, attempts(done.get()))
                .applying(applying.get())
                .applied(applied.get())
                .applied_to(applied.get().map(|_| "agent/payout-rounding".to_owned()))
        })
        .on_apply(move |id| {
            applying.set(Some(id.clone()));
            applying.set(None);
            applied.set(Some(id));
        });
        let running: Vec<BestOfNAttempt> = ["Claude Sonnet 5.5", "Claude Haiku 5.5", "Llama 4 Maverick"]
            .iter()
            .enumerate()
            .map(|(i, m)| {
                BestOfNAttempt::new(format!("r{i}"), *m, AttemptStatus::Running)
                    .activity(
                        ["Reading allocate.ts", "Writing the fix", "Running the tests"]
                            .get(i.checked_rem(3).unwrap_or(0))
                            .map(|a| (*a).to_owned()),
                    )
            })
            .collect();
        let mut four = attempts(true);
        four.push(
            BestOfNAttempt::new("d", "GPT-5.2 mini", AttemptStatus::Failed).error(Some(
                "The sandbox ran out of memory installing dependencies. Raise the memory limit, then run it again."
                    .to_owned(),
            )),
        );
        let column = |items: Vec<Element>| {
            items.into_iter().fold(
                div()
                    .display(Display::Flex)
                    .flex_direction(FlexDirection::Column)
                    .gap(12.0)
                    .width(1_000.0),
                gui::Div::child,
            )
        };
        let states = column(vec![
            best_of_n(BestOfNProps::new(TASK, running).diff_height(120.0)).into_element(),
            best_of_n(BestOfNProps::new(TASK, four).diff_height(120.0)).on_apply(|_| {}).into_element(),
            best_of_n(
                BestOfNProps::new(TASK, attempts(true))
                    .applied(Some("c".to_owned()))
                    .applied_to(Some("agent/payout-rounding".to_owned()))
                    .diff_height(120.0),
            )
            .on_apply(|_| {})
            .into_element(),
        ]);
        page_frame(
            "Best of n",
            "Several attempts at one task side by side: tests, diff size, cost and time, the same file's diff, one Apply.",
            [
                example("Best of n", div().width(1_000.0).child(demo)),
                example("States", states),
            ],
        )
    })
    .into_element()
}

/// Wait for the third attempt, compare the test file, choose the first attempt, then apply the recommended one.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("running")?;
    s.wait(Duration::from_millis(2_800));
    s.settle()?;
    s.frame("finished")?;
    click_named(s, "best-of-n-attempt")?;
    s.frame("chosen")?;
    click_named(s, "best-of-n-apply")?;
    s.frame("applied")?;
    Ok(())
}
