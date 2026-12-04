//! Review comment: a critical finding on a payout split, bracketed on its lines with the fix in place. Ask why and
//! the reviewer answers; Apply lands it, Undo takes it back. Then the states: still writing, a nit from a person,
//! applied, dismissed, outdated, a failed apply and loading.

use std::time::Duration;

use gui::component::once;
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError, Signal, div};

use crate::code::{
    DismissReason, ReviewAuthor, ReviewAuthorKind as K, ReviewCommentProps, ReviewCommentState as S, ReviewReply,
    ReviewSeverity as V, review_comment,
};
use crate::gallery::{click_named, example, page_frame};

const ALLOCATE: &str = "export function allocate(amount: number, splits: Split[]): number[] {
  const total = splits.reduce((sum, s) => sum + s.weight, 0)
  const shares = splits.map((s) => Math.floor((amount * s.weight) / total))
  let leftover = amount - shares.reduce((a, b) => a + b, 0)
  for (const i of byRemainder(amount, splits, total)) {
    if (leftover-- <= 0) break";

const FIX: &str = "  const total = splits.reduce((sum, s) => sum + s.weight, 0)
  if (total <= 0) throw new RangeError(\"split weights must add up to more than 0\")";

const RETRY: &str = "export async function retryWithBackoff<T>(run: () => Promise<T>, opts: RetryOptions) {
  for (let attempt = 0; attempt < opts.attempts; attempt++) {
    try {
      return await run()
    } catch (error) {
      const delay = opts.base * 2 ** attempt + Math.random() * opts.base
      await sleep(delay)
    }
  }";

fn agent() -> Option<ReviewAuthor> {
    Some(ReviewAuthor::new("Claude Sonnet 5.5", K::Agent))
}

fn payout() -> ReviewCommentProps {
    ReviewCommentProps::new(
        V::Critical,
        "A ledger with every weight at 0 loses the payout",
        "src/payouts/allocate.ts",
        18,
    )
    .code(ALLOCATE.to_owned())
    .code_start(17)
    .suggestion(Some(FIX.to_owned()))
    .author(agent())
    .rationale(
        "If every split has weight 0, total is 0 and each share divides by zero, so the amount becomes NaN and the \
         payout row saves empty. Reject zero totals before dividing."
            .to_owned(),
    )
}

fn jitter() -> ReviewCommentProps {
    ReviewCommentProps::new(
        V::Warning,
        "Jitter can push the wait past the documented 1.6 s ceiling",
        "src/retry.ts",
        23,
    )
    .code(RETRY.to_owned())
    .code_start(18)
    .author(agent())
}

/// The page.
pub fn render() -> Element {
    once::component(|| {
        let state = Signal::new(S::Open);
        let replies = Signal::new(Vec::<ReviewReply>::new());
        let applied_in = Signal::new(None::<String>);
        let demo = review_comment(move || {
            payout()
                .state(state.get())
                .replies(replies.get())
                .applied_in(applied_in.get())
        })
        .on_apply(move || {
            state.set(S::Applying);
            let _ = gui::clock::after(Duration::from_millis(700), move || {
                applied_in.set(Some("c41e9a2f07".to_owned()));
                state.set(S::Applied);
            });
        })
        .on_dismiss(move |_| state.set(S::Dismissed))
        .on_undo(move || {
            applied_in.set(None);
            state.set(S::Open);
        })
        .on_reply(move |text| {
            let mut r = replies.get_untracked();
            let n = r.len();
            r.push(ReviewReply::new(format!("you-{n}"), ReviewAuthor::new("You", K::Person), text));
            replies.set(r);
            let _ = gui::clock::after(Duration::from_millis(600), move || {
                let mut r = replies.get_untracked();
                let n = r.len();
                r.push(ReviewReply::new(
                    format!("agent-{n}"),
                    ReviewAuthor::new("Claude Sonnet 5.5", K::Agent),
                    "Weights come from the payout form, which accepts 0 for every row; a ledger saved that way hits this \
                     on the next run.",
                ));
                replies.set(r);
            });
        })
        .on_line_select(|_| {});
        let writing = review_comment(
            jitter()
                .streaming(true)
                .rationale("With base 250 and 5 attempts the last wait reaches".to_owned()),
        );
        let nit = review_comment(
            ReviewCommentProps::new(V::Nit, "Name the loop variable for what it counts", "src/retry.ts", 19)
                .code(RETRY.to_owned())
                .code_start(18)
                .author(Some(ReviewAuthor::new("Ines Duarte", K::Person)))
                .rationale(
                    "attempt reads as an attempt object elsewhere in this file; attemptIndex says it is a number."
                        .to_owned(),
                ),
        )
        .on_dismiss(|_| {})
        .on_reply(|_| {});
        let applied = review_comment(payout().state(S::Applied).applied_in(Some("c41e9a2f07".to_owned())))
            .on_undo(|| {});
        let dismissed = review_comment(jitter().state(S::Dismissed).dismiss_reason(Some(DismissReason::FixLater)))
            .on_undo(|| {});
        let outdated = review_comment(
            jitter()
                .state(S::Outdated)
                .suggestion(Some(
                    "      const delay = Math.min(opts.max, opts.base * 2 ** attempt + random() * opts.base)".to_owned(),
                ))
                .rationale(
                    "With base 250 and 5 attempts the last wait reaches 4.25 s. Cap the delay so the runbook stays \
                     true, and take random as a parameter so the test can pin it."
                        .to_owned(),
                ),
        )
        .on_apply(|| {})
        .on_dismiss(|_| {})
        .on_reply(|_| {});
        let failed = review_comment(payout().error(Some(
            "allocate.ts changed on agent/retry-clock since the review. Pull the branch, then try again.".to_owned(),
        )))
        .on_apply(|| {})
        .on_dismiss(|_| {})
        .on_reply(|_| {});
        let loading = review_comment(ReviewCommentProps::default().loading(true));
        let column = |items: Vec<(&'static str, Element)>| {
            items.into_iter().fold(
                div().display(Display::Flex).flex_direction(FlexDirection::Column).gap(24.0),
                |col, (caption, el)| col.child(example(caption, div().width(590.0).child(el))),
            )
        };
        page_frame(
            "Review comment",
            "One review comment from an agent, anchored to its lines, with the fix in place.",
            [
                example("Review comment", div().width(590.0).child(demo)),
                column(vec![
                    ("Still writing", writing.into_element()),
                    ("No suggestion, a nit from a person", nit.into_element()),
                    ("Applied", applied.into_element()),
                    ("Dismissed", dismissed.into_element()),
                    ("Outdated", outdated.into_element()),
                    ("Apply failed", failed.into_element()),
                    ("Loading", loading.into_element()),
                ]),
            ],
        )
    })
    .into_element()
}

/// Open the discussion, ask why, hear the answer, then apply the fix.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    click_named(s, "review-comment-discuss")?;
    s.type_text("Why can every weight be 0?");
    s.press(gui::NamedKey::Enter, gui::Modifiers::default());
    s.settle()?;
    s.wait(Duration::from_secs(1));
    s.settle()?;
    s.frame("answered")?;
    click_named(s, "review-comment-apply")?;
    s.wait(Duration::from_secs(1));
    s.settle()?;
    s.frame("applied")?;
    Ok(())
}
