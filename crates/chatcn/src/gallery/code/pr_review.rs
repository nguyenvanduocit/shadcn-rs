//! PR review: a review streams in file by file with a summary, the risk and comments by severity; apply one,
//! resolve or dismiss, then Fix all in one commit. Then filtered to warnings with a failed Fix all, no issues found,
//! a review that stopped and loading.

use std::time::Duration;

use gui::component::once;
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError, Signal, div};

use crate::code::{
    FixPhase, PrAuthor, PrComment, PrCommentStatus, PrFix, PrRisk, PrStats, PullRequestReviewProps, ReviewPhase,
    ReviewSeverity, RiskLevel, SeverityFilter, pr_review,
};
use crate::gallery::code::tick;
use crate::gallery::{click_named, example, page_frame};

fn comments() -> Vec<PrComment> {
    vec![
        PrComment::new(
            "zero",
            ReviewSeverity::Critical,
            "src/payouts/allocate.ts",
            18,
            "Leftover cents can go negative when weights sum to zero",
        )
        .body("If every split has weight 0, total is 0 and every share is NaN, so the payout silently disappears. Reject zero totals before dividing.".to_owned())
        .code("  const total = splits.reduce((sum, s) => sum + s.weight, 0)\n".to_owned())
        .suggestion(Some(
            "  const total = splits.reduce((sum, s) => sum + s.weight, 0)\n  if (total <= 0) throw new RangeError(\"split weights must add up to more than 0\")\n".to_owned(),
        )),
        PrComment::new("ties", ReviewSeverity::Suggestion, "src/payouts/allocate.ts", 24, "Sort is unstable for equal remainders")
            .body("Two ledgers with the same remainder can swap between runs. Break ties by index so payouts are reproducible.".to_owned())
            .code("  const order = exact.map((x, i) => [x - Math.floor(x), i]).sort((a, b) => b[0] - a[0])\n".to_owned())
            .suggestion(Some(
                "  const order = exact\n    .map((x, i) => [x - Math.floor(x), i])\n    .sort((a, b) => b[0] - a[0] || a[1] - b[1])\n".to_owned(),
            )),
        PrComment::new("jitter", ReviewSeverity::Warning, "src/payouts/retry.ts", 21, "Jitter can exceed the documented 1.6 s ceiling")
            .body("With base 250 and 5 attempts the last wait reaches 4 s. Cap the delay so the runbook stays true.".to_owned())
            .code("    await sleep(base * 2 ** i * random())\n".to_owned())
            .suggestion(Some("    await sleep(Math.min(1_600, base * 2 ** i * random()))\n".to_owned())),
        PrComment::new("field", ReviewSeverity::Warning, "app/dashboard/payouts/batch-row.tsx", 34, "Retry count is read from the wrong field")
            .body("The API returns attempts, not retries. The column always shows 0.".to_owned())
            .code("      <td>{batch.retries}</td>\n".to_owned())
            .suggestion(Some("      <td className=\"tabular-nums\">{batch.attempts}</td>\n".to_owned())),
        PrComment::new("case", ReviewSeverity::Nit, "app/dashboard/payouts/batch-row.tsx", 12, "Status label is title case")
            .body("Other labels on this page use sentence case.".to_owned())
            .code("  failed: \"Failed Batch\",\n".to_owned())
            .suggestion(Some("  failed: \"Failed batch\",\n".to_owned())),
    ]
}

fn base() -> PullRequestReviewProps {
    PullRequestReviewProps::new("Make payout retries deterministic and add batch status", 418)
        .repo("tidewater/harbor-ledger".to_owned())
        .branch("agent/retry-clock".to_owned())
        .base_branch("main".to_owned())
        .author(Some(PrAuthor::agent("Agent run 212")))
        .stats(Some(PrStats {
            files: 7,
            additions: 186,
            deletions: 41,
        }))
        .summary("Makes the payout retry test deterministic by injecting the clock and the random source, rounds split payouts once after allocation so parts always add up, and adds a batch status column to the payouts dashboard.".to_owned())
        .highlights(vec![
            "retryWithBackoff takes sleep and random, defaulting to the real ones".to_owned(),
            "allocate floors each share and hands leftover cents to the largest remainders".to_owned(),
            "New batch-row component on the payouts dashboard".to_owned(),
        ])
        .risk(Some(PrRisk::new(
            RiskLevel::Medium,
            "Touches how payouts are split across ledgers; one critical finding below.",
        )))
}

/// The page.
pub fn render() -> Element {
    once::component(|| {
        let arrived = Signal::new(2_usize);
        let settled: Signal<Vec<(String, PrCommentStatus)>> = Signal::new(Vec::new());
        let fix: Signal<Option<PrFix>> = Signal::new(None);
        let total = comments().len();
        tick(Duration::from_millis(900), move || {
            arrived.update(|n| *n = n.saturating_add(1).min(total));
            arrived.get_untracked() < total
        });
        let set = move |id: String, s: PrCommentStatus| settled.update(|v| v.push((id, s)));
        let demo = pr_review(move || {
            let n = arrived.get();
            let done = settled.get();
            let list: Vec<PrComment> = comments()
                .into_iter()
                .take(n)
                .map(|c| {
                    let status = done.iter().rev().find(|(id, _)| id == &c.id).map_or(PrCommentStatus::Open, |s| s.1);
                    c.status(status)
                })
                .collect();
            let reviewing = n < total;
            base()
                .comments(list.clone())
                .phase(if reviewing { ReviewPhase::Reviewing } else { ReviewPhase::Done })
                .progress(list.last().filter(|_| reviewing).map(|c| c.path.clone()))
                .fix(fix.get())
        })
        .on_apply(move |id| set(id, PrCommentStatus::Applied))
        .on_resolve(move |id| set(id, PrCommentStatus::Resolved))
        .on_dismiss(move |id| set(id, PrCommentStatus::Dismissed))
        .on_fix_all(move |ids| {
            let n = ids.len();
            fix.set(Some(PrFix::new(FixPhase::Fixing, 0, n)));
            for id in ids {
                set(id, PrCommentStatus::Applied);
            }
            fix.set(Some(PrFix::new(FixPhase::Pushed, n, n).commit(Some("9c41e7ab02".to_owned()))));
        })
        .on_file_select(|_, _| {});
        let column = |items: Vec<Element>| {
            items.into_iter().fold(
                div()
                    .display(Display::Flex)
                    .flex_direction(FlexDirection::Column)
                    .gap(12.0)
                    .width(760.0),
                gui::Div::child,
            )
        };
        let states = column(vec![
            pr_review(base().comments(comments()).fix(Some(
                PrFix::new(FixPhase::Failed, 2, 5)
                    .error(Some("batch-row.tsx changed on the branch since the review. Rerun the review, then fix again.".to_owned())),
            )))
            .default_filter(SeverityFilter::Only(ReviewSeverity::Warning))
            .on_fix_all(|_| {})
            .into_element(),
            pr_review(base().highlights(Vec::new()).risk(Some(PrRisk::new(RiskLevel::Low, "Docs and tests only."))))
                .into_element(),
            pr_review(
                base()
                    .comments(comments().into_iter().take(2).collect())
                    .phase(ReviewPhase::Failed)
                    .error(Some("The review ran out of context on retry.ts. Split the pull request or raise the limit, then try again.".to_owned())),
            )
            .on_retry(|| {})
            .into_element(),
            pr_review(PullRequestReviewProps::default().loading(true)).into_element(),
        ]);
        page_frame(
            "PR review",
            "The surface a pull request is reviewed on: summary, risk and comments by severity with suggested fixes.",
            [
                example("PR review", div().width(760.0).child(demo)),
                example("States", states),
            ],
        )
    })
    .into_element()
}

/// Let the review finish, apply the first suggestion, then fix the rest in one commit.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("reviewing")?;
    s.wait(Duration::from_millis(3_000));
    s.settle()?;
    s.frame("done")?;
    click_named(s, "pr-review-apply")?;
    s.frame("applied")?;
    click_named(s, "pr-review-fix-all")?;
    s.frame("fixed")?;
    Ok(())
}
