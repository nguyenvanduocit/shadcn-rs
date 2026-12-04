//! Agents window: six agents across this laptop, cloud sandboxes and two SSH hosts, each on its own worktree. Two
//! keep working while you watch, one needs approval and one is ready to review. Then the grid, and the states: a
//! failure with its fix beside an offline host, no agents yet, and loading.

use std::time::Duration;

use gui::component::once;
use gui::prelude::*;
use gui::{Element, Modifiers, NamedKey, Scenario, ScenarioError, Signal, div};

use crate::code::{
    ActivityKind, AgentActivity, AgentLocation, AgentRequest, AgentRunState, AgentsView, AgentsWindowProps,
    LocationKind, WorkspaceAgent, agents_window,
};
use crate::gallery::code::tick;
use crate::gallery::{click_named, example, page_frame};

fn line(id: &str, kind: ActivityKind, text: &str) -> AgentActivity {
    AgentActivity::new(id, kind, text)
}

fn places(staging_offline: bool) -> Vec<AgentLocation> {
    vec![
        AgentLocation::new("laptop", "This laptop", LocationKind::Local),
        AgentLocation::new("cloud", "Cloud sandboxes", LocationKind::Cloud),
        AgentLocation::new("build-02", "build-02", LocationKind::Ssh),
        AgentLocation::new("staging-db", "staging-db", LocationKind::Ssh).offline(staging_offline),
    ]
}

/// The agents, `step` lines into the scripted progress, `answered` once the migration was approved or denied.
fn agents(step: usize, answer: Option<bool>) -> Vec<WorkspaceAgent> {
    let retry = vec![
        line("1", ActivityKind::Search, "retryWithBackoff"),
        line("2", ActivityKind::Read, "src/payouts/retry.ts"),
        line(
            "3",
            ActivityKind::Thought,
            "The test waits on real timers; jitter pushes the third attempt past the timeout.",
        ),
        line("4", ActivityKind::Edit, "src/payouts/retry.ts").result(Some("+6 -3".to_owned())),
        line("5", ActivityKind::Edit, "src/payouts/retry.test.ts").result(Some("+16 -6".to_owned())),
        line("6", ActivityKind::Run, "pnpm vitest run src/payouts --repeat 20").result(Some("600 passed".to_owned())),
        line(
            "7",
            ActivityKind::Message,
            "20 runs in a row passed. Production behaviour is unchanged.",
        ),
    ];
    let mut batch = vec![
        line("1", ActivityKind::Read, "app/dashboard/payouts/page.tsx"),
        line("2", ActivityKind::Create, "app/dashboard/payouts/batch-row.tsx").result(Some("+82".to_owned())),
        line("3", ActivityKind::Create, "db/migrations/0042_payout_batches.sql").result(Some("+28".to_owned())),
        line(
            "4",
            ActivityKind::Message,
            "The column needs the new payout_batches table. I want to run the migration on staging before wiring the query.",
        ),
    ];
    let batch_state = match answer {
        None => AgentRunState::Waiting,
        Some(_) => AgentRunState::Running,
    };
    match answer {
        Some(true) => batch.push(line("5", ActivityKind::Run, "pnpm db:migrate --env staging").running(true)),
        Some(false) => batch.push(
            line(
                "5",
                ActivityKind::Thought,
                "Migration denied. Wiring the query against a local table instead.",
            )
            .running(true),
        ),
        None => {}
    }
    let mut vitest = vec![line("1", ActivityKind::Run, "pnpm up vitest@3.2.4")];
    let more = [
        line("2", ActivityKind::Run, "pnpm vitest run").result(Some("3 failed".to_owned())),
        line("3", ActivityKind::Read, "src/payouts/schedule.test.ts"),
        line("4", ActivityKind::Edit, "src/payouts/schedule.test.ts").result(Some("+4 -4".to_owned())),
    ];
    vitest.extend(more.into_iter().take(step));
    vitest.push(line("9", ActivityKind::Run, "pnpm vitest run").running(true));
    vec![
        WorkspaceAgent::new(
            "retry",
            "Make the payouts retry test deterministic",
            AgentRunState::Done,
            "laptop",
            "agent/retry-clock",
        )
        .worktree("~/wt/retry-clock".to_owned())
        .elapsed(256)
        .activity(retry)
        .additions(22)
        .deletions(9)
        .tokens(22_000)
        .cost_cents(21),
        WorkspaceAgent::new(
            "batch",
            "Add a batch status column to the payouts dashboard",
            batch_state,
            "cloud",
            "agent/batch-status",
        )
        .worktree("/workspace/batch-status".to_owned())
        .elapsed(554)
        .started_at(Some(Duration::ZERO))
        .activity(batch)
        .request(answer.is_none().then(|| {
            AgentRequest::new("Run a migration on staging?").command(Some("pnpm db:migrate --env staging".to_owned()))
        }))
        .additions(96)
        .deletions(4)
        .tokens(41_000)
        .cost_cents(38),
        WorkspaceAgent::new(
            "rounding",
            "Fix rounding drift in allocate",
            AgentRunState::Done,
            "cloud",
            "agent/split-rounding",
        )
        .worktree("/workspace/split-rounding".to_owned())
        .elapsed(318)
        .activity(vec![
            line("1", ActivityKind::Read, "src/payouts/allocate.ts"),
            line("2", ActivityKind::Edit, "src/payouts/allocate.ts").result(Some("+32 -12".to_owned())),
            line("3", ActivityKind::Run, "pnpm vitest run src/payouts").result(Some("32 passed".to_owned())),
        ])
        .additions(48)
        .deletions(12)
        .tokens(52_000)
        .cost_cents(18),
        WorkspaceAgent::new(
            "vitest",
            "Upgrade vitest to 3.2 and fix what breaks",
            AgentRunState::Running,
            "build-02",
            "agent/vitest-3-2",
        )
        .worktree("/srv/wt/vitest-3-2".to_owned())
        .started_at(Some(Duration::ZERO))
        .activity(vitest)
        .tokens(6_300)
        .cost_cents(5),
        WorkspaceAgent::new(
            "profile",
            "Profile settlement for accounts with 10k entries",
            AgentRunState::Failed,
            "build-02",
            "agent/settle-profile",
        )
        .worktree("/srv/wt/settle-profile".to_owned())
        .elapsed(123)
        .activity(vec![
            line("1", ActivityKind::Read, "src/payouts/settle.ts"),
            line("2", ActivityKind::Run, "perf record -g node bench/settle.js")
                .result(Some("exit 1".to_owned()))
                .failed(true),
        ])
        .error(Some(
            "perf is not allowed on build-02. Set kernel.perf_event_paranoid to 1 on the host, then retry.".to_owned(),
        ))
        .tokens(9_800)
        .cost_cents(7),
        WorkspaceAgent::new(
            "backfill",
            "Backfill payout_batches from the ledger",
            AgentRunState::Queued,
            "staging-db",
            "agent/backfill-batches",
        )
        .elapsed(47),
    ]
}

/// The page.
pub fn render() -> Element {
    once::component(|| {
        let step = Signal::new(0_usize);
        let answer: Signal<Option<bool>> = Signal::new(None);
        let offline = Signal::new(true);
        tick(Duration::from_millis(1_500), move || {
            step.update(|s| *s = s.saturating_add(1));
            step.get_untracked() < 3
        });
        let demo = agents_window(move || {
            AgentsWindowProps::new(agents(step.get(), answer.get()), places(offline.get())).height(560.0)
        })
        .on_approve(move |_| answer.set(Some(true)))
        .on_deny(move |_| answer.set(Some(false)))
        .on_stop(|_| {})
        .on_review(|_| {})
        .on_reconnect(move |_| offline.set(false))
        .on_new_agent(|| {});
        let grid_agents: Vec<WorkspaceAgent> =
            agents(0, None).into_iter().filter(|a| ["retry", "batch", "rounding", "vitest"].contains(&a.id.as_str())).collect();
        let grid = agents_window(AgentsWindowProps::new(grid_agents, places(true)).height(560.0))
            .default_view(AgentsView::Grid)
            .default_value("retry")
            .on_approve(|_| {})
            .on_deny(|_| {});
        let states = div()
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .gap(16.0)
            .child(
                agents_window(AgentsWindowProps::new(agents(0, None), places(true)).height(400.0))
                    .default_value("profile")
                    .on_retry(|_| {})
                    .on_reconnect(|_| {}),
            )
            .child(
                agents_window(AgentsWindowProps::new(Vec::new(), places(false).into_iter().take(2).collect()).height(300.0))
                    .on_new_agent(|| {}),
            )
            .child(agents_window(AgentsWindowProps::default().loading(true).height(260.0)));
        page_frame(
            "Agents window",
            "Every coding agent you run, wherever it runs: grouped by place, each on its own worktree, as tabs or a grid.",
            [
                example("Agents window", div().width(1_100.0).child(demo)),
                example("Grid", div().width(1_100.0).child(grid)),
                example("States", div().width(1_000.0).child(states)),
            ],
        )
    })
    .into_element()
}

/// Watch two agents work, approve the migration, open the waiting agent's tab, switch to the grid and reconnect.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("tabs")?;
    for _ in 0..4 {
        s.wait(Duration::from_millis(1_000));
        s.settle()?;
    }
    s.frame("working")?;
    click_named(s, "agents-window-agent")?;
    s.press(NamedKey::ArrowDown, Modifiers::default());
    s.settle()?;
    s.frame("needs you")?;
    click_named(s, "agents-window-approve")?;
    s.frame("approved")?;
    click_named(s, "agents-window-view-grid")?;
    s.frame("grid")?;
    click_named(s, "agents-window-reconnect")?;
    s.frame("reconnected")?;
    Ok(())
}
