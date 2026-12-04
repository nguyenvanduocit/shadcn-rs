//! Agent commits: six commits from one session, one open on its files; reverting one that others build on lights
//! them first and offers all or only that one. Then the states: still committing, a revert that conflicts, one
//! already reverted, loading and empty.

use std::time::Duration;

use gui::component::once;
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError, Signal, div};

use crate::code::{
    AgentCommit, AgentCommitsProps, AgentCommitsStatus as S, ChangedFile, FileStatus as F, agent_commits,
};
use crate::gallery::{click_named, example, page_frame};

fn file(path: &str, status: F, add: usize, del: usize) -> ChangedFile {
    ChangedFile::new(path, status, add, del)
}

/// The session, oldest first.
pub(crate) fn session() -> Vec<AgentCommit> {
    let at = |t: &str| Some(t.to_owned());
    vec![
        AgentCommit::new(
            "4f1c9a2b7d3e5f60718293a4b5c6d7e8f9012345",
            "Add money helpers that work in integer cents",
        )
        .time(at("14:02"))
        .files(vec![
            file("src/lib/money.ts", F::Added, 98, 0),
            file("src/lib/money.test.ts", F::Added, 54, 0),
        ]),
        AgentCommit::new(
            "a83d2e1f5c6b7a8d9e0f1a2b3c4d5e6f7a8b9c0d",
            "Store invoice line amounts in cents",
        )
        .time(at("14:09"))
        .files(vec![
            file("src/billing/invoice.ts", F::Modified, 23, 19),
            file("src/lib/money.ts", F::Modified, 6, 2),
            file("db/migrations/0042_amount_cents.sql", F::Added, 14, 0),
        ]),
        AgentCommit::new(
            "c27b0d4e6f8a0b2c4d6e8f0a2b4c6d8e0f2a4b6c",
            "Fix tax rounding on mixed rate invoices",
        )
        .time(at("14:15"))
        .files(vec![
            file("src/billing/tax.ts", F::Modified, 18, 11),
            file("src/billing/tax.test.ts", F::Modified, 4, 3),
        ]),
        AgentCommit::new(
            "e9d4f1a3b5c7d9e1f3a5b7c9d1e3f5a7b9c1d3e5",
            "Rename PriceFormatter to formatMoney in the dashboard",
        )
        .time(at("14:21"))
        .files(vec![
            file("src/dashboard/totals.tsx", F::Modified, 4, 17),
            file("src/dashboard/price-formatter.ts", F::Deleted, 0, 31),
            file("src/dashboard/line-items.tsx", F::Modified, 6, 3),
        ]),
        AgentCommit::new(
            "1b3d5f7a9c1e3a5c7e9a1c3e5a7c9e1a3c5e7a9c",
            "Update invoice snapshots for cents",
        )
        .time(at("14:24"))
        .files(vec![file(
            "src/billing/__snapshots__/invoice.test.ts.snap",
            F::Modified,
            52,
            48,
        )]),
        AgentCommit::new(
            "7e5c3a1f9d7b5e3c1a9f7d5b3e1c9a7f5d3b1e9c",
            "Show the rounding note on PDF invoices",
        )
        .time(at("14:31"))
        .files(vec![
            file("src/billing/invoice.ts", F::Modified, 9, 1),
            file("src/pdf/invoice-footer.tsx", F::Modified, 5, 0),
        ]),
    ]
}

/// The page.
pub fn render() -> Element {
    once::component(|| {
        let reverts = Signal::new(0_u32);
        let demo = agent_commits(
            AgentCommitsProps::new(session())
                .branch(Some("agent/invoice-cents".to_owned()))
                .base(Some("main".to_owned()))
                .default_expanded(vec!["a83d2e1f5c6b7a8d9e0f1a2b3c4d5e6f7a8b9c0d".to_owned()]),
        )
        .on_revert(move |job| {
            let n = reverts.get_untracked().saturating_add(1);
            reverts.set(n);
            let _ = gui::clock::after(Duration::from_millis(700), move || {
                job.resolve(format!("b41e09d{n:02}c7a3"));
            });
        });
        let some = |n: usize| session().into_iter().skip(n).collect::<Vec<_>>();
        let committing = agent_commits(
            AgentCommitsProps::new(session().into_iter().take(2).collect())
                .branch(Some("agent/invoice-cents".to_owned()))
                .base(Some("main".to_owned()))
                .status(S::Committing),
        )
        .on_revert(|_| {});
        let conflict = agent_commits(
            AgentCommitsProps::new(some(1).into_iter().take(3).collect())
                .branch(Some("agent/invoice-cents".to_owned())),
        )
        .on_revert(|job| {
            let _ = gui::clock::after(Duration::from_millis(500), move || {
                job.fail(
                    "Reverting would conflict in src/billing/invoice.ts, which a later commit changed. Revert the later \
                     commit first, or resolve the conflict on the branch.",
                );
            });
        });
        let mut done = some(2).into_iter().take(3).collect::<Vec<_>>();
        if let Some(k) = done.get_mut(1) {
            k.reverted_by = Some("b41e09d5a7c3e1f9".to_owned());
        }
        let reverted =
            agent_commits(AgentCommitsProps::new(done).branch(Some("agent/invoice-cents".to_owned()))).on_revert(|_| {});
        let loading = agent_commits(
            AgentCommitsProps::default()
                .branch(Some("agent/invoice-cents".to_owned()))
                .status(S::Loading),
        );
        let empty = agent_commits(
            AgentCommitsProps::default()
                .branch(Some("agent/onboarding-copy".to_owned()))
                .base(Some("main".to_owned())),
        );
        let pair = |a: Element, b: Element| {
            div()
                .display(Display::Flex)
                .gap(16.0)
                .align_items(Align::Start)
                .child(div().flex_basis(0.0).flex_grow(1.0).min_width(0.0).child(a))
                .child(div().flex_basis(0.0).flex_grow(1.0).min_width(0.0).child(b))
        };
        page_frame(
            "Agent commits",
            "Commits an agent made in a session, with files, line counts and a revert per commit.",
            [
                example("Agent commits", div().width(672.0).child(demo)),
                example(
                    "States",
                    div()
                        .display(Display::Flex)
                        .flex_direction(FlexDirection::Column)
                        .gap(16.0)
                        .child(pair(committing.into_element(), conflict.into_element()))
                        .child(pair(reverted.into_element(), loading.into_element()))
                        .child(empty),
                ),
            ],
        )
    })
    .into_element()
}

/// Open the confirm on the newest commit that others build on, revert all, then try a revert that conflicts.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    // The fifth from the top, "Store invoice line amounts in cents": two later commits build on it.
    let (x, y) = s
        .last()
        .nodes
        .iter()
        .filter(|n| n.name == Some("agent-commit-revert"))
        .nth(4)
        .map(|n| {
            let b = n.bounds(gui::inspect::OUTSIDE);
            (b.x + b.width / 2.0, b.y + b.height / 2.0)
        })
        .ok_or_else(|| ScenarioError::TextNotFound("the fifth Revert".to_owned()))?;
    s.hover(x, y);
    s.settle()?;
    s.frame("lit")?;
    s.click(x, y);
    s.settle()?;
    s.frame("confirm")?;
    click_named(s, "agent-commit-confirm-all")?;
    s.wait(Duration::from_secs(1));
    s.settle()?;
    s.frame("reverted")?;
    Ok(())
}
