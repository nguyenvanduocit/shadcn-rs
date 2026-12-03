//! Run inbox: background runs with a Needs input filter and unread dots; opening a run marks it read and shows its
//! card beside the list. Then the empty state and the skeleton rows.

use std::time::Duration;

use gui::component::once;
use gui::prelude::*;
use gui::{Element, NamedKey, Scenario, ScenarioError, Signal, div};

use crate::gallery::{click_named, example, page_frame};
use crate::runs::{
    BackgroundRunData, BackgroundRunProps, BackgroundRunStatus as S, RunInboxProps, RunSteps, background_run, run_inbox,
};

/// The runs the demo lists.
#[must_use]
pub fn demo_runs() -> Vec<BackgroundRunData> {
    vec![
        BackgroundRunData::new("checkout", "Fix flaky checkout test", S::NeedsInput)
            .request(Some("Approve pnpm db:migrate --env preview".to_owned()))
            .context(Some("tallyline/web \u{b7} fix/checkout-flake".to_owned()))
            .steps(Some(RunSteps::new(3, 7)))
            .duration(Some(Duration::from_secs(196)))
            .unread(true),
        BackgroundRunData::new("next", "Upgrade to Next.js 16.4", S::NeedsInput)
            .request(Some("Delete src/middleware.ts?".to_owned()))
            .context(Some("tallyline/web \u{b7} chore/next-16-4".to_owned()))
            .unread(true),
        BackgroundRunData::new("vectors", "Research vector databases", S::Running)
            .step(Some("Reading pgvector benchmarks on a 10M row table".to_owned()))
            .context(Some("Deep research".to_owned()))
            .started_at(Some(Duration::ZERO)),
        BackgroundRunData::new("csv", "Add CSV export to the runs table", S::Done)
            .summary(Some("4 files changed, 18 tests pass. PR #482 is ready.".to_owned()))
            .context(Some("tallyline/web \u{b7} feat/csv-export".to_owned()))
            .duration(Some(Duration::from_secs(402)))
            .unread(true),
        BackgroundRunData::new("auth", "Migrate auth to the new session store", S::Failed)
            .error(Some(
                "Redis refused the connection. Check REDIS_URL, then retry.".to_owned(),
            ))
            .context(Some("tallyline/api \u{b7} chore/sessions".to_owned())),
        BackgroundRunData::new("report", "Write the Q3 usage report", S::Queued)
            .queue_position(Some(1))
            .context(Some("Analytics".to_owned())),
        BackgroundRunData::new("emails", "Translate onboarding emails to German", S::Done)
            .summary(Some("6 templates translated and checked for length.".to_owned()))
            .context(Some("tallyline/emails \u{b7} main".to_owned()))
            .duration(Some(Duration::from_secs(248))),
    ]
}

/// The page.
pub fn render() -> Element {
    once::component(|| {
        let runs = Signal::new(demo_runs());
        let open = Signal::new(Some("checkout".to_owned()));
        let inbox = run_inbox(move || RunInboxProps::new(runs.get()).selected_id(open.get()))
            .on_open(move |run: BackgroundRunData| {
                open.set(Some(run.id.clone()));
                runs.update(|all| {
                    if let Some(r) = all.iter_mut().find(|r| r.id == run.id) {
                        r.unread = false;
                    }
                });
            })
            .on_mark_all_read(move || runs.update(|all| all.iter_mut().for_each(|r| r.unread = false)));
        let card = background_run(move || {
            let id = open.get();
            let run = runs
                .get()
                .into_iter()
                .find(|r| Some(&r.id) == id.as_ref())
                .unwrap_or_default();
            BackgroundRunProps::new(run)
                .on_open(|| {})
                .on_cancel(|| {})
                .on_respond(|| {})
        });
        let demo = div()
            .display(Display::Flex)
            .gap(16.0)
            .align_items(Align::Start)
            .child(div().width(352.0).child(inbox))
            .child(div().width(528.0).padding_top(72.0).child(card));
        let states = div()
            .display(Display::Flex)
            .gap(32.0)
            .child(div().width(368.0).child(run_inbox(RunInboxProps::default())))
            .child(
                div()
                    .width(368.0)
                    .child(run_inbox(RunInboxProps::default().loading(true))),
            );
        page_frame(
            "Run inbox",
            "Background runs in one list, with a Needs input filter and static unread dots.",
            [example("Run inbox", demo), example("Empty and loading", states)],
        )
    })
    .into_element()
}

/// Filter, move by key, open.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("all")?;
    click_named(s, "run-inbox-row")?;
    s.press(NamedKey::ArrowDown, gui::Modifiers::default());
    s.press(NamedKey::Enter, gui::Modifiers::default());
    s.settle()?;
    s.frame("second opened")?;
    Ok(())
}
