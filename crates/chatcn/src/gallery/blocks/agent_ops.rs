//! Agent ops gallery example.
use gui::component::once::component;
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError, div};
use std::time::Duration;

use crate::blocks::{AgentOpsNotification, AgentOpsProps, AgentOpsRun, agent_ops};
use crate::gallery::{example, page_frame};

/// Mount the block and its deterministic fixture.
pub fn render() -> Element {
    component(|| {
        let stream = crate::ChatcnStream::play(
            crate::script()
                .user("Prepare the release")
                .assistant()
                .tool_call("review_release")
                .input(serde_json::json!({"path":"release.md"}))
                .await_approval("release-approval")
                .reason("Review the release notes")
                .output(serde_json::json!({"ok":true}))
                .build(),
        );
        page_frame(
            "Agent ops",
            "Open a run, review a pending approval, and inspect recent activity.",
            [example(
                "Interactive example",
                div().height(570.0).child(agent_ops(
                    AgentOpsProps::default()
                        .runs(move || {
                            let waiting = stream.with_messages(|m| {
                                m.iter()
                                    .flat_map(crate::ChatcnMessage::tools)
                                    .any(|t| t.display_state() == crate::ToolDisplayState::ApprovalRequested)
                            });
                            vec![
                                AgentOpsRun {
                                    run: crate::runs::BackgroundRunData::new(
                                        "release",
                                        "Prepare release",
                                        if waiting {
                                            crate::runs::BackgroundRunStatus::NeedsInput
                                        } else if stream.status().is_busy() {
                                            crate::runs::BackgroundRunStatus::Running
                                        } else {
                                            crate::runs::BackgroundRunStatus::Done
                                        },
                                    )
                                    .unread(waiting),
                                    messages: stream.messages(),
                                },
                                AgentOpsRun {
                                    run: crate::runs::BackgroundRunData::new(
                                        "docs",
                                        "Update documentation",
                                        crate::runs::BackgroundRunStatus::Done,
                                    ),
                                    messages: Vec::new(),
                                },
                            ]
                        })
                        .on_approve(move |(id, scope, _)| {
                            let _ = stream.resolve(&id, crate::contract::Decision::approve(scope));
                        })
                        .on_deny(move |(id, reason, _)| {
                            let _ = stream.resolve(&id, crate::contract::Decision::deny(reason));
                        })
                        .notifications(vec![AgentOpsNotification {
                            id: "docs-done".into(),
                            kind: crate::runs::AgentNoticeKind::Done,
                            title: "Documentation updated".into(),
                            description: Some("Ready for review".into()),
                            run_id: Some("docs".into()),
                            created_at: None,
                        }]),
                )),
            )],
        )
    })
    .into_element()
}

/// Capture the significant states of the demo.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    s.wait(Duration::from_millis(1800));
    s.frame("needs-you")?;
    Ok(())
}
