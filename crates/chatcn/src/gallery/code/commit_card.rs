//! Commit card: the message streams in, the commit lands with its sha, then pushes. Then the states: drafting,
//! created and ready to push, an opened pull request, and a rejected push.

use std::time::Duration;

use gui::component::once;
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError, Signal, div};

use crate::code::{CommitCardProps, CommitCardState as S, CommitKind, commit_card};
use crate::gallery::code::samples::changed;
use crate::gallery::code::tick;
use crate::gallery::{click_named, example, page_frame};

const MESSAGE: &str = "Add cursor pagination to the runs list

getRuns now takes { cursor, limit } and returns a page with nextCursor,
so the runs page loads 20 at a time instead of every run in the project.

- Add GET /api/projects/[projectId]/runs for the next page
- Add LoadMore, a client component that appends pages in place
- Remove legacy-runs-cache, which never invalidated";

const SHA: &str = "8f3c2a91d4be07c5a2e6f13b9d0c7e44a1b5f290";

/// The page.
pub fn render() -> Element {
    once::component(|| {
        let typed = Signal::new(0_usize);
        let state = Signal::new(S::Drafting);
        tick(Duration::from_millis(30), move || {
            let n = typed.get_untracked();
            if n >= MESSAGE.len() {
                if state.get_untracked() == S::Drafting {
                    state.set(S::Created);
                }
                return false;
            }
            let mut next = n.saturating_add(12).min(MESSAGE.len());
            while !MESSAGE.is_char_boundary(next) {
                next = next.saturating_add(1);
            }
            typed.set(next);
            true
        });
        let demo = commit_card(move || {
            let s = state.get();
            CommitCardProps::new(s, MESSAGE.get(..typed.get()).unwrap_or_default())
                .sha((s != S::Drafting).then(|| SHA.to_owned()))
                .branch(Some("feat/runs-pagination".to_owned()))
                .files(changed())
                .href(Some("https://example.dev/commit/8f3c2a9".to_owned()))
        })
        .on_push(move || {
            state.set(S::Pushing);
            let _ = gui::clock::after(Duration::from_millis(900), move || state.set(S::Pushed));
        })
        .on_open_link(|_| {});
        let col = |a: Element, b: Element| {
            div()
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .gap(16.0)
                .flex_basis(0.0)
                .flex_grow(1.0)
                .min_width(0.0)
                .child(a)
                .child(b)
        };
        let states = div()
            .display(Display::Flex)
            .gap(16.0)
            .align_items(Align::Start)
            .child(col(
                commit_card(CommitCardProps::new(S::Drafting, "Add cursor pagination to the runs list")).into_element(),
                commit_card(
                    CommitCardProps::new(S::Pushed, "Paginate the runs list\n\nLoads 20 runs at a time with a cursor. Closes CON-471.")
                        .kind(CommitKind::PullRequest)
                        .number(Some(482))
                        .branch(Some("feat/runs-pagination".to_owned()))
                        .base_branch(Some("main".to_owned()))
                        .files(changed())
                        .max_files(3)
                        .href(Some("https://example.dev/pull/482".to_owned())),
                )
                .on_open_link(|_| {})
                .into_element(),
            ))
            .child(col(
                commit_card(
                    CommitCardProps::new(S::Created, MESSAGE)
                        .sha(Some(SHA.to_owned()))
                        .branch(Some("feat/runs-pagination".to_owned())),
                )
                .on_push(|| {})
                .into_element(),
                commit_card(
                    CommitCardProps::new(S::Failed, "Add cursor pagination to the runs list")
                        .sha(Some(SHA.to_owned()))
                        .branch(Some("feat/runs-pagination".to_owned()))
                        .error_text(Some(
                            "! [rejected] feat/runs-pagination -> feat/runs-pagination (fetch first)\nThe remote has commits you do not have. Pull with rebase, then push again.".to_owned(),
                        )),
                )
                .on_retry(|| {})
                .into_element(),
            ));
        page_frame(
            "Commit card",
            "A commit or pull request the agent made, from the streaming message to the push.",
            [
                example("Commit lifecycle", div().width(520.0).child(demo)),
                example("States", states),
            ],
        )
    })
    .into_element()
}

/// Let the message stream, then push.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("drafting")?;
    s.wait(Duration::from_secs(2));
    s.settle()?;
    s.frame("created")?;
    click_named(s, "commit-card-push")?;
    s.wait(Duration::from_secs(1));
    s.settle()?;
    s.frame("pushed")?;
    Ok(())
}
