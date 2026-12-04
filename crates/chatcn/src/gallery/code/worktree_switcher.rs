//! Worktree switcher: open on the retry worktree in an agent toolbar; the arrows move the apply preview, Apply to
//! main merges and reports the commit, and the currency split shows its conflicts. Then the trigger clean, with
//! uncommitted changes and drift, a long branch, loading, and disabled while the agent runs.

use gui::component::once;
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError, Signal, div, text};

use crate::code::{PrStats, Worktree, WorktreeAgent, WorktreeSwitcherProps, worktree_switcher};
use crate::gallery::{click_named, example, page_frame};

fn stats(files: usize, additions: usize, deletions: usize) -> Option<PrStats> {
    Some(PrStats {
        files,
        additions,
        deletions,
    })
}

fn worktrees() -> Vec<Worktree> {
    vec![
        Worktree::new("main", "main", "~/code/harbor-ledger").is_main(true),
        Worktree::new("retry", "agent/retry-clock", "../harbor-ledger-wt-2")
            .ahead(4)
            .behind(1)
            .stats(stats(7, 186, 41))
            .agent(Some(WorktreeAgent::new("Claude Sonnet 5.5", false))),
        Worktree::new("eta", "agent/batch-eta", "../harbor-ledger-wt-3")
            .dirty(3)
            .ahead(2)
            .behind(3)
            .stats(stats(3, 58, 12))
            .agent(Some(WorktreeAgent::new("Claude Haiku 5.5", true))),
        Worktree::new("currency", "feat/split-ledger-by-currency", "../harbor-ledger-wt-4")
            .ahead(9)
            .behind(6)
            .stats(stats(14, 402, 97))
            .conflicts(vec![
                "src/payouts/allocate.ts".to_owned(),
                "src/ledger/schema.ts".to_owned(),
            ]),
    ]
}

/// The page.
pub fn render() -> Element {
    once::component(|| {
        let applied: Signal<Option<String>> = Signal::new(None);
        let toolbar = div()
            .display(Display::Flex)
            .align_items(Align::Center)
            .gap(8.0)
            .padding(6.0)
            .width(600.0)
            .child(
                worktree_switcher(move || WorktreeSwitcherProps::new(worktrees()).applied(applied.get()))
                    .default_value("retry")
                    .default_open(true)
                    .on_apply(move |_| applied.set(Some("4be19a07c2".to_owned())))
                    .on_create(|| {}),
            )
            .child(text("Make the payout retry test deterministic").text_size(13.0));
        let row = |items: Vec<Element>| {
            items.into_iter().fold(
                div().display(Display::Flex).flex_wrap(true).gap(12.0).width(720.0),
                gui::Div::child,
            )
        };
        let long = vec![
            Worktree::new(
                "long",
                "agent/rewrite-the-payout-ledger-export-to-stream-csv-rows",
                "../wt-9",
            )
            .ahead(12),
        ];
        let states = row(vec![
            worktree_switcher(WorktreeSwitcherProps::new(worktrees()))
                .default_value("main")
                .into_element(),
            worktree_switcher(WorktreeSwitcherProps::new(worktrees()))
                .default_value("eta")
                .into_element(),
            worktree_switcher(WorktreeSwitcherProps::new(long))
                .default_value("long")
                .into_element(),
            worktree_switcher(WorktreeSwitcherProps::default().loading(true)).into_element(),
            worktree_switcher(WorktreeSwitcherProps::new(worktrees()).disabled(true))
                .default_value("eta")
                .into_element(),
        ]);
        page_frame(
            "Worktree switcher",
            "The worktree and branch the agent works in, with its changes, its drift and a preview of applying it.",
            [
                example("Worktree switcher", div().height(460.0).child(toolbar)),
                example("States", states),
            ],
        )
    })
    .into_element()
}

/// Apply the retry worktree to main.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("open")?;
    click_named(s, "worktree-switcher-apply")?;
    s.frame("applied")?;
    Ok(())
}
