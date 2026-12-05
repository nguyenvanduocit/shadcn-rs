//! A workflow that forks from an earlier saved state.

use gui::{Element, IntoElement, Scenario, ScenarioError};

use crate::gallery::{click_named, example, page_frame};
use crate::observability::{Checkpoint, CheckpointTravelProps, checkpoint_travel};

/// Mount two branches and an empty viewer.
pub fn render() -> Element {
    let checkpoints = [
        (
            "start",
            "Intake",
            "09:30",
            None,
            None,
            serde_json::json!({"status": "waiting"}),
        ),
        (
            "accept",
            "Review",
            "09:31",
            Some("start"),
            None,
            serde_json::json!({"status": "accepted"}),
        ),
        (
            "audit",
            "Audit",
            "09:32",
            Some("start"),
            Some("Audit"),
            serde_json::json!({"status": "waiting", "audit": true}),
        ),
    ]
    .into_iter()
    .map(|(id, node, at, parent_id, branch, state)| Checkpoint {
        id: id.to_owned(),
        node: node.to_owned(),
        at: at.to_owned(),
        parent_id: parent_id.map(str::to_owned),
        branch: branch.map(str::to_owned),
        state,
    })
    .collect();
    page_frame(
        "Checkpoint travel",
        "Inspect the state saved at each point in a run.",
        [
            example(
                "Review and audit branches",
                checkpoint_travel(
                    CheckpointTravelProps::default()
                        .checkpoints(checkpoints)
                        .on_fork(|request| request.finish(Err("This branch is locked.".to_owned())))
                        .on_replay(|_| {}),
                )
                .default_value("audit".to_owned()),
            ),
            example("Empty history", checkpoint_travel(CheckpointTravelProps::default())),
        ],
    )
    .into_element()
}

/// Capture a rejected fork.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    click_named(s, "checkpoint-travel-fork")?;
    s.frame("fork rejected")?;
    Ok(())
}
