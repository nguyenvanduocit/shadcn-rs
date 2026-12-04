//! Git graph: a service's history with an agent branch, a person's feature branch and two merges; a few seconds in
//! the agent pushes a review fix. Then agent commits only, long subjects, loading, no commits and an error.

use std::time::Duration;

use gui::component::once;
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError, Signal, div};

use crate::code::{ChangedFile, FileStatus, GitCommit, GitGraphProps, git_graph};
use crate::gallery::code::tick;
use crate::gallery::{click_named, example, page_frame};

fn commit(sha: &str, parents: &[&str], subject: &str, author: &str, agent: bool, date: &str) -> GitCommit {
    GitCommit::new(sha, parents.iter().map(|p| (*p).to_owned()).collect(), subject)
        .author(author.to_owned())
        .agent(agent)
        .date(date.to_owned())
}

/// The demo log, newest first.
fn log(pushed: bool) -> Vec<GitCommit> {
    let mut all = Vec::new();
    if pushed {
        all.push(
            commit(
                "e7a1c90",
                &["9b4e2d1"],
                "Round payouts half to even",
                "Fern",
                true,
                "now",
            )
            .refs(vec!["agent/payout-rounding".to_owned()]),
        );
    }
    all.extend([
        commit(
            "c41f7aa",
            &["5d2b8e0", "3e9a1f4"],
            "Merge feat/ledger-export",
            "Ines Duarte",
            false,
            "1 h ago",
        )
        .refs(vec!["HEAD -> main".to_owned(), "origin/main".to_owned()])
        .body(Some("Exports the ledger as CSV for finance.".to_owned()))
        .files(vec![
            ChangedFile::new("src/ledger/export.ts", FileStatus::Added, 84, 0),
            ChangedFile::new("src/ledger/routes.ts", FileStatus::Modified, 12, 2),
        ]),
        commit(
            "9b4e2d1",
            &["5d2b8e0"],
            "Fix rounding of split payouts",
            "Fern",
            true,
            "2 h ago",
        )
        .refs(if pushed {
            Vec::new()
        } else {
            vec!["agent/payout-rounding".to_owned()]
        }),
        commit(
            "3e9a1f4",
            &["7a0c3b2"],
            "Add ledger CSV export",
            "Ines Duarte",
            false,
            "3 h ago",
        ),
        commit(
            "5d2b8e0",
            &["1f6d4c8", "8c2e5a7"],
            "Merge agent/retry-clock",
            "Ines Duarte",
            false,
            "5 h ago",
        ),
        commit(
            "8c2e5a7",
            &["1f6d4c8"],
            "Use the injected clock in retries",
            "Fern",
            true,
            "6 h ago",
        ),
        commit(
            "7a0c3b2",
            &["1f6d4c8"],
            "Sketch the export format",
            "Ines Duarte",
            false,
            "7 h ago",
        ),
        commit(
            "1f6d4c8",
            &[],
            "Initial payouts service",
            "Ines Duarte",
            false,
            "2 d ago",
        )
        .refs(vec!["v0.1.0".to_owned()]),
    ]);
    all
}

/// The page.
pub fn render() -> Element {
    once::component(|| {
        let pushed = Signal::new(false);
        tick(Duration::from_millis(3_000), move || {
            pushed.set(true);
            false
        });
        let demo = git_graph(move || {
            GitGraphProps::new(log(pushed.get()))
                .title(Some("harbor-ledger".to_owned()))
                .fresh(vec!["e7a1c90".to_owned()])
        });
        let column = |items: Vec<Element>| {
            items.into_iter().fold(
                div()
                    .display(Display::Flex)
                    .flex_direction(FlexDirection::Column)
                    .gap(12.0)
                    .width(640.0),
                gui::Div::child,
            )
        };
        let states = column(vec![
            git_graph(GitGraphProps::new(log(true)))
                .default_agent_only(true)
                .into_element(),
            git_graph(GitGraphProps::default().loading(true)).into_element(),
            git_graph(GitGraphProps::default()).into_element(),
            git_graph(GitGraphProps::default().error(Some(
                "The repository could not be read. Check the deploy key, then try again.".to_owned(),
            )))
            .on_retry(|| {})
            .into_element(),
        ]);
        page_frame(
            "Git graph",
            "Commit history with its graph: a lane per branch, curved merges and agent commits as squares.",
            [
                example("Git graph", div().width(640.0).child(demo)),
                example("States", states),
            ],
        )
    })
    .into_element()
}

/// Let the agent push, then open the merge.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("history")?;
    s.wait(Duration::from_millis(3_300));
    s.settle()?;
    s.frame("pushed")?;
    click_named(s, "git-commit-row")?;
    s.frame("opened")?;
    Ok(())
}
