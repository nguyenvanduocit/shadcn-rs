//! Repo map: a payments service by lines, with the files the agent changed outlined and the ones it read marked;
//! a few seconds in it adds a test file. Then by churn, zoomed into a folder, loading, empty and an error.

use std::time::Duration;

use gui::component::once;
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError, Signal, div};

use crate::code::{FileStatus, RepoMapProps, RepoMetric, RepoNode, Touched, repo_map};
use crate::gallery::code::tick;
use crate::gallery::{click_named, example, page_frame};

fn changed(s: FileStatus) -> Touched {
    Touched::Changed(s)
}

/// The demo repository; `tested` adds the agent's new test.
fn repo(tested: bool) -> RepoNode {
    let mut ledger = vec![
        RepoNode::file("payout.ts", 1_840, 22).touched(changed(FileStatus::Modified)),
        RepoNode::file("rounding.ts", 420, 9).touched(changed(FileStatus::Added)),
        RepoNode::file("export.ts", 960, 4),
        RepoNode::file("routes.ts", 610, 13).touched(Touched::Read),
        RepoNode::file("legacy-split.ts", 380, 2).touched(changed(FileStatus::Deleted)),
    ];
    if tested {
        ledger.push(RepoNode::file("rounding.test.ts", 300, 1).touched(changed(FileStatus::Added)));
    }
    RepoNode::folder(
        "harbor-ledger",
        vec![
            RepoNode::folder(
                "src",
                vec![
                    RepoNode::folder("ledger", ledger),
                    RepoNode::folder(
                        "api",
                        vec![
                            RepoNode::file("server.ts", 1_220, 18),
                            RepoNode::file("auth.ts", 740, 11).touched(Touched::Read),
                            RepoNode::file("errors.ts", 310, 5),
                        ],
                    ),
                    RepoNode::folder(
                        "clock",
                        vec![
                            RepoNode::file("clock.ts", 280, 6).touched(changed(FileStatus::Renamed)),
                            RepoNode::file("retry.ts", 520, 8),
                        ],
                    ),
                    RepoNode::file("index.ts", 140, 3),
                ],
            ),
            RepoNode::folder(
                "docs",
                vec![RepoNode::file("payouts.md", 680, 3), RepoNode::file("api.md", 520, 2)],
            ),
            RepoNode::file("package.json", 90, 7),
            RepoNode::file("README.md", 210, 2),
        ],
    )
}

/// The page.
pub fn render() -> Element {
    once::component(|| {
        let tested = Signal::new(false);
        tick(Duration::from_millis(3_000), move || {
            tested.set(true);
            false
        });
        let demo = repo_map(move || RepoMapProps::new(repo(tested.get())).height(380.0));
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
            repo_map(RepoMapProps::new(repo(true)).height(260.0))
                .default_metric(RepoMetric::Churn)
                .into_element(),
            repo_map(RepoMapProps::new(repo(true)).height(220.0))
                .default_path(vec!["src".to_owned(), "ledger".to_owned()])
                .into_element(),
            repo_map(RepoMapProps::default().loading(true).height(160.0)).into_element(),
            repo_map(RepoMapProps::new(RepoNode::folder("empty-repo", Vec::new()))).into_element(),
            repo_map(RepoMapProps::default().error(Some(
                "The file index could not be built. Check that the clone finished, then try again.".to_owned(),
            )))
            .on_retry(|| {})
            .into_element(),
        ]);
        page_frame(
            "Repo map",
            "The repository as a treemap by lines or churn, with the files the agent changed and read marked.",
            [
                example("Repo map", div().width(640.0).child(demo)),
                example("States", states),
            ],
        )
    })
    .into_element()
}

/// Let the agent add its test, switch to churn, then zoom into a folder.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("lines")?;
    s.wait(Duration::from_millis(3_300));
    s.settle()?;
    s.frame("tested")?;
    click_named(s, "repo-map-churn")?;
    s.frame("churn")?;
    click_named(s, "repo-map-tile")?;
    s.frame("zoomed")?;
    Ok(())
}
