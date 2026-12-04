//! Pull request card: an agent's pull request merges (checks green, approved, the five-cell bar), failing checks
//! that block the merge, the states (draft, merged, closed, a failed merge, loading) and compact rows.

use std::time::Duration;

use gui::component::once;
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError, Signal, div};

use crate::code::{
    ChangedFile, CheckStatus, FileStatus, Mergeable, PrAuthor, PrReview, PrReviewState, PrStats, PrStatus,
    PullRequestCardProps, PullRequestCardVariant, PullRequestCheck, pull_request_card,
};
use crate::gallery::{click_named, example, page_frame};

fn files() -> Vec<ChangedFile> {
    vec![
        ChangedFile::new("src/app/runs/page.tsx", FileStatus::Modified, 48, 12),
        ChangedFile::new("src/lib/runs.ts", FileStatus::Modified, 31, 6),
        ChangedFile::new("src/components/runs-table.tsx", FileStatus::Modified, 22, 9),
        ChangedFile::new("src/components/pager.tsx", FileStatus::Added, 64, 0),
        ChangedFile::new("src/lib/cursor.test.ts", FileStatus::Added, 40, 0),
        ChangedFile::new("src/lib/legacy-paging.ts", FileStatus::Deleted, 0, 27),
    ]
}

fn green() -> Vec<PullRequestCheck> {
    vec![
        PullRequestCheck::new("ci / lint", CheckStatus::Passed)
            .duration_ms(Some(41_000))
            .href(Some("#".to_owned())),
        PullRequestCheck::new("ci / test", CheckStatus::Passed)
            .duration_ms(Some(132_000))
            .href(Some("#".to_owned())),
        PullRequestCheck::new("ci / build", CheckStatus::Passed)
            .duration_ms(Some(96_000))
            .href(Some("#".to_owned())),
    ]
}

fn base() -> PullRequestCardProps {
    PullRequestCardProps::new("Paginate the runs list", 482, PrStatus::Open)
        .repo(Some("brightwell/console".to_owned()))
        .branch(Some("feat/runs-pagination".to_owned()))
        .author(Some(PrAuthor::agent("Fern")))
        .meta(Some("opened 6 min ago".to_owned()))
        .files(files())
        .checks(green())
        .mergeable(Mergeable::Ready)
        .review(Some(PrReview::new(
            PrReviewState::Approved,
            vec!["Ines Duarte".to_owned()],
        )))
        .href(Some("https://git.example.dev/brightwell/console/pull/482".to_owned()))
}

/// The page.
pub fn render() -> Element {
    once::component(|| {
        // 0 open, 1 merging, 2 merged.
        let phase = Signal::new(0_u8);
        let demo = pull_request_card(move || {
            let p = base().merging(phase.get() == 1);
            if phase.get() == 2 {
                p.status(PrStatus::Merged).merged_by(Some("Ines Duarte".to_owned()))
            } else {
                p
            }
        })
        .on_merge(move || {
            phase.set(1);
            let _ = gui::clock::after(Duration::from_millis(1_200), move || phase.set(2));
        })
        .on_open(|_| {});
        let failing = base()
            .review(Some(PrReview::new(
                PrReviewState::ChangesRequested,
                vec!["Ines Duarte".to_owned()],
            )))
            .checks(vec![
                PullRequestCheck::new("ci / lint", CheckStatus::Failed)
                    .description(Some("2 errors in src/lib/runs.ts".to_owned()))
                    .duration_ms(Some(38_000))
                    .href(Some("#".to_owned())),
                PullRequestCheck::new("ci / test", CheckStatus::Running).href(Some("#".to_owned())),
                PullRequestCheck::new("ci / build", CheckStatus::Passed).duration_ms(Some(96_000)),
                PullRequestCheck::new("preview", CheckStatus::Skipped).required(false),
            ]);
        let column = |items: Vec<Element>| {
            items.into_iter().fold(
                div()
                    .display(Display::Flex)
                    .flex_direction(FlexDirection::Column)
                    .gap(12.0)
                    .width(560.0),
                gui::Div::child,
            )
        };
        let states = column(vec![
            pull_request_card(base().status(PrStatus::Draft))
                .on_ready_for_review(|| {})
                .into_element(),
            pull_request_card(
                base()
                    .status(PrStatus::Merged)
                    .merged_by(Some("Ines Duarte".to_owned())),
            )
            .into_element(),
            pull_request_card(base().status(PrStatus::Closed).merged_by(Some("Fern".to_owned()))).into_element(),
            pull_request_card(base().merge_error(Some(
                "main moved while merging. Update the branch, then retry.".to_owned(),
            )))
            .on_merge(|| {})
            .into_element(),
            pull_request_card(PullRequestCardProps::default().loading(true)).into_element(),
        ]);
        let compact = column(vec![
            pull_request_card(base().variant(PullRequestCardVariant::Compact))
                .on_open(|_| {})
                .into_element(),
            pull_request_card(failing.clone().variant(PullRequestCardVariant::Compact)).into_element(),
            pull_request_card(
                PullRequestCardProps::new("Drop the legacy pager", 479, PrStatus::Merged)
                    .stats(Some(PrStats {
                        files: 3,
                        additions: 4,
                        deletions: 112,
                    }))
                    .variant(PullRequestCardVariant::Compact),
            )
            .into_element(),
        ]);
        page_frame(
            "Pull request card",
            "A pull request an agent opened, with its merge box gated the way the host gates it.",
            [
                example("Merge an agent's pull request", div().width(560.0).child(demo)),
                example(
                    "Failing checks and blocked merges",
                    column(vec![
                        pull_request_card(failing).on_merge(|| {}).into_element(),
                        pull_request_card(base().mergeable(Mergeable::Conflicts))
                            .on_merge(|| {})
                            .into_element(),
                    ]),
                ),
                example("States", states),
                example("Compact rows", compact),
            ],
        )
    })
    .into_element()
}

/// Open the files, then merge.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready to merge")?;
    click_named(s, "pull-request-files")?;
    s.frame("files open")?;
    click_named(s, "pull-request-merge-button")?;
    s.frame("merging")?;
    s.wait(Duration::from_millis(1_500));
    s.settle()?;
    s.frame("merged")?;
    Ok(())
}
