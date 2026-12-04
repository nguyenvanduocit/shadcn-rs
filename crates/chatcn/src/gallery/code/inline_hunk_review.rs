//! Inline hunk review: an agent's rounding fix inside the payout allocator, decided change by change. Then the
//! agent still writing, changes already decided, a failed save, read only, no changes and loading.

use std::time::Duration;

use gui::component::once;
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError, Signal, div};

use crate::code::{HunkDecision, HunkDecisions, InlineHunkReviewProps, diff_text, inline_hunk_review};
use crate::gallery::code::tick;
use crate::gallery::{click_named, example, page_frame};

const BEFORE: &str = r#"import { toCents } from "@/lib/money"
import type { Payout, Split } from "./types"

/** Splits a payout across ledgers by weight. */
export function allocate(payout: Payout, splits: Split[]): Map<string, number> {
  const total = splits.reduce((sum, s) => sum + s.weight, 0)
  const result = new Map<string, number>()

  for (const split of splits) {
    const share = toCents((payout.amount * split.weight) / total)
    result.set(split.ledgerId, share)
  }
  return result
}
"#;

const AFTER: &str = r#"import { toCents } from "@/lib/money"
import type { Payout, Split } from "./types"

/**
 * Splits a payout across ledgers by weight. Shares are floored to the cent and
 * the leftover cents go to the largest remainders, so the parts add up.
 */
export function allocate(payout: Payout, splits: Split[]): Map<string, number> {
  if (splits.length === 0) throw new RangeError("allocate needs at least one split")
  const total = splits.reduce((sum, s) => sum + s.weight, 0)
  const cents = toCents(payout.amount)
  const result = new Map<string, number>()

  const exact = splits.map((s) => (cents * s.weight) / total)
  const floors = exact.map(Math.floor)
  let left = cents - floors.reduce((a, b) => a + b, 0)
  splits.forEach((split, i) => result.set(split.ledgerId, floors[i]))
  for (const i of byRemainder(exact)) {
    if (left-- <= 0) break
    result.set(splits[i].ledgerId, floors[i] + 1)
  }
  return result
}
"#;

const PATH: &str = "src/payouts/allocate.ts";

/// The page.
pub fn render() -> Element {
    once::component(|| {
        let saved = Signal::new(false);
        let demo = inline_hunk_review(move || InlineHunkReviewProps::new(PATH, BEFORE, AFTER).saved(saved.get()))
            .on_save(move |_| saved.set(true));
        // The agent writes the file a line at a time.
        let lines: Vec<&'static str> = AFTER.lines().collect();
        let total = lines.len();
        let written = Signal::new(total.saturating_sub(6));
        tick(Duration::from_millis(700), move || {
            written.update(|n| *n = n.saturating_add(1).min(total));
            written.get_untracked() < total
        });
        let streaming = inline_hunk_review(move || {
            let n = written.get();
            let text: String = AFTER.lines().take(n).map(|l| format!("{l}\n")).collect();
            InlineHunkReviewProps::new(PATH, BEFORE, text)
                .streaming(n < total)
                .height(220.0)
        });
        let first_two = || -> HunkDecisions {
            diff_text(BEFORE, AFTER, PATH, 0)
                .hunks
                .iter()
                .take(2)
                .enumerate()
                .map(|(i, h)| {
                    let d = if i == 0 {
                        HunkDecision::Accepted
                    } else {
                        HunkDecision::Rejected
                    };
                    (h.id.clone(), d)
                })
                .collect()
        };
        let column = |items: Vec<Element>| {
            items.into_iter().fold(
                div()
                    .display(Display::Flex)
                    .flex_direction(FlexDirection::Column)
                    .gap(12.0)
                    .width(720.0),
                gui::Div::child,
            )
        };
        let states = column(vec![
            streaming.into_element(),
            inline_hunk_review(InlineHunkReviewProps::new(PATH, BEFORE, AFTER).height(220.0))
                .default_decisions(first_two())
                .on_save(|_| {})
                .into_element(),
            inline_hunk_review(
                InlineHunkReviewProps::new(PATH, BEFORE, AFTER)
                    .height(160.0)
                    .error(Some(
                        "The file changed on disk since the agent read it. Reload it, then review again.".to_owned(),
                    )),
            )
            .on_save(|_| {})
            .into_element(),
            inline_hunk_review(
                InlineHunkReviewProps::new(PATH, BEFORE, AFTER)
                    .height(160.0)
                    .disabled(true),
            )
            .into_element(),
            inline_hunk_review(InlineHunkReviewProps::new(PATH, BEFORE, BEFORE)).into_element(),
            inline_hunk_review(InlineHunkReviewProps::new(PATH, "", "").loading(true)).into_element(),
        ]);
        page_frame(
            "Inline hunk review",
            "Accept or reject an agent's edit change by change inside the file it changed.",
            [
                example("Inline hunk review", div().width(720.0).child(demo)),
                example("States", states),
            ],
        )
    })
    .into_element()
}

/// Accept the first change, reject the next, then accept the rest and save.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("pending")?;
    click_named(s, "inline-hunk-review-accept")?;
    s.frame("accepted")?;
    click_named(s, "inline-hunk-review-reject")?;
    s.frame("rejected")?;
    click_named(s, "inline-hunk-review-accept-all")?;
    click_named(s, "inline-hunk-review-save")?;
    s.frame("saved")?;
    s.wait(Duration::from_millis(5_000));
    s.settle()?;
    s.frame("written")?;
    Ok(())
}
