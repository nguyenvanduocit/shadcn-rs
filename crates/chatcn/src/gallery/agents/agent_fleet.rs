//! Agent fleet: six agents across four environments, the waiting one first with an amber edge, one gone quiet;
//! then no agents, and one environment (no filter).

use std::time::Duration;

use gui::component::once;
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

use crate::agents::{AgentFleetProps, FleetAgent, FleetEnvironment, FleetUsage, SessionState, agent_fleet};
use crate::gallery::agents::samples::stack;
use crate::gallery::{click_named, example, page_frame};

/// The page's clock: ten minutes in.
pub const NOW: Duration = Duration::from_secs(600);

fn ago(secs: u64) -> Option<Duration> {
    Some(NOW.saturating_sub(Duration::from_secs(secs)))
}

/// Six agents, in the order they were started.
pub fn agents() -> Vec<FleetAgent> {
    vec![
        FleetAgent::new(
            "icons",
            "Icon audit",
            "List icons used in the app that are missing from the design set",
            SessionState::Pending,
        )
        .last_action(Some("Queued behind Flaky tests".to_owned())),
        FleetAgent::new(
            "checkout",
            "Checkout fix",
            "Find why p95 on checkout jumped to 1.8 s after the 14:05 deploy and open a fix",
            SessionState::Active,
        )
        .environment(FleetEnvironment::Worktree)
        .branch(Some("fix/checkout-latency".to_owned()))
        .last_action(Some("Profiling createIntent, 3 slow queries found".to_owned()))
        .last_activity(ago(2))
        .usage(Some(FleetUsage::new(41_000, 38))),
        FleetAgent::new(
            "flaky",
            "Flaky tests",
            "Stabilize the onboarding tour browser test",
            SessionState::Active,
        )
        .branch(Some("test/onboarding-tour".to_owned()))
        .last_action(Some("Ran 214 tests, 2 failed".to_owned()))
        .last_activity(ago(18))
        .usage(Some(FleetUsage::new(66_000, 61))),
        FleetAgent::new(
            "migration",
            "Migration 0042",
            "Write and dry run the orders table migration on staging",
            SessionState::Error,
        )
        .environment(FleetEnvironment::Cloud)
        .place(Some("us-east".to_owned()))
        .last_action(Some("Dry run failed: lock timeout on orders".to_owned()))
        .usage(Some(FleetUsage::new(12_000, 9))),
        FleetAgent::new(
            "notes",
            "Release notes",
            "Draft the week 44 release notes from merged pull requests",
            SessionState::AwaitingInput,
        )
        .environment(FleetEnvironment::Cloud)
        .place(Some("eu-west".to_owned()))
        .last_action(Some("Asked: include the billing changes?".to_owned()))
        .last_activity(ago(240))
        .usage(Some(FleetUsage::new(18_000, 12))),
        FleetAgent::new(
            "docs",
            "Docs sweep",
            "Update every install snippet to the new CLI flag",
            SessionState::Complete,
        )
        .environment(FleetEnvironment::Remote)
        .place(Some("build-03".to_owned()))
        .branch(Some("docs/cli-flag".to_owned()))
        .last_action(Some("Opened #431, 38 files changed".to_owned()))
        .usage(Some(FleetUsage::new(92_000, 74))),
    ]
}

/// The page.
pub fn render() -> Element {
    once::component(|| {
        let live = stack(820.0, 0.0).child(agent_fleet(
            AgentFleetProps::new(agents()).now(Some(NOW)).on_open(|_| {}),
        ));
        let local: Vec<FleetAgent> = agents()
            .into_iter()
            .filter(|a| a.environment == FleetEnvironment::Local)
            .collect();
        let states = stack(820.0, 32.0)
            .child(agent_fleet(AgentFleetProps::new(Vec::new())))
            .child(agent_fleet(AgentFleetProps::new(local).now(Some(NOW))));
        page_frame(
            "Agent fleet",
            "Every agent at work: the ones waiting on you first, then errors, then work in flight.",
            [example("Agent fleet", live), example("States", states)],
        )
    })
    .into_element()
}

/// Filter to one environment.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    click_named(s, "agent-fleet-filter")?;
    s.frame("all")?;
    Ok(())
}
