//! Agent hierarchy: an orchestrator, its subagents and the reason for each handoff; then collapsed, a single
//! agent and a failed branch.

use std::time::Duration;

use gui::component::once;
use gui::prelude::*;
use gui::{Element, NamedKey, Scenario, ScenarioError};

use crate::agents::{AgentHierarchyProps, HierarchyNode, SessionState, agent_hierarchy};
use crate::gallery::agents::samples::stack;
use crate::gallery::{click_named, example, page_frame};

fn node(id: &str, name: &str, role: &str, state: SessionState, activity: &str, secs: u64) -> HierarchyNode {
    HierarchyNode::new(id, name, state)
        .role(Some(role.to_owned()))
        .activity(Some(activity.to_owned()))
        .elapsed((secs > 0).then(|| Duration::from_secs(secs)))
}

/// The orchestrator and its three subagents, the coder with a tester under it.
pub fn team() -> HierarchyNode {
    node(
        "orch",
        "Orchestrator",
        "Plans and delegates",
        SessionState::Active,
        "Waiting on 2 of 3 subagents",
        240,
    )
    .child(
        node(
            "research",
            "Researcher",
            "Reads the codebase",
            SessionState::Complete,
            "Mapped the checkout flow, 14 files",
            60,
        )
        .handoff(Some("Find every caller of createIntent".to_owned())),
    )
    .child(
        node(
            "coder",
            "Coder",
            "Writes the fix",
            SessionState::Active,
            "Editing routes/checkout.ts",
            120,
        )
        .handoff(Some("Reuse the customer from the session".to_owned()))
        .child(
            node(
                "tester",
                "Tester",
                "Runs the suite",
                SessionState::AwaitingInput,
                "Needs approval to run the e2e suite on staging",
                22,
            )
            .handoff(Some("Verify p95 under 700 ms".to_owned())),
        ),
    )
    .child(
        node(
            "writer",
            "Writer",
            "Drafts the PR",
            SessionState::Pending,
            "Starts when the tests pass",
            0,
        )
        .handoff(Some("Summarize the change for review".to_owned())),
    )
}

/// The page.
pub fn render() -> Element {
    once::component(|| {
        let live = stack(576.0, 0.0).child(agent_hierarchy(
            AgentHierarchyProps::new(team()).selected_id(Some("coder".to_owned())),
        ));
        let failed = node(
            "orch",
            "Orchestrator",
            "Plans and delegates",
            SessionState::Error,
            "Stopped: a subagent failed",
            240,
        )
        .child(
            node(
                "migrator",
                "Migrator",
                "Runs the migration",
                SessionState::Error,
                "Lock timeout on orders after 30 s",
                41,
            )
            .handoff(Some("Dry run 0042 on staging".to_owned())),
        );
        let states = stack(768.0, 32.0)
            .child(agent_hierarchy(
                AgentHierarchyProps::new(team()).default_expanded(Some(Vec::new())),
            ))
            .child(agent_hierarchy(AgentHierarchyProps::new(node(
                "notes",
                "Release notes",
                "Writer",
                SessionState::Complete,
                "Draft ready for review",
                120,
            ))))
            .child(agent_hierarchy(AgentHierarchyProps::new(failed)));
        page_frame(
            "Agent hierarchy",
            "An orchestrator and its subagents as a live tree, with the reason for each handoff on its edge.",
            [example("Agent hierarchy", live), example("States", states)],
        )
    })
    .into_element()
}

/// Select a node, then walk the tree by keys.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    click_named(s, "agent-hierarchy-node")?;
    s.press(NamedKey::ArrowDown, gui::Modifiers::default());
    s.frame("down")?;
    s.press(NamedKey::ArrowLeft, gui::Modifiers::default());
    s.frame("out")?;
    Ok(())
}
