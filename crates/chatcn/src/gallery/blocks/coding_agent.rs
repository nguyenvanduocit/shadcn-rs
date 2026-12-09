//! Coding agent gallery example.
use gui::component::once::component;
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError, div};
use std::time::Duration;

use crate::blocks::{BlockChatActions, CodingAgentProps, coding_agent};
use crate::gallery::{example, page_frame};

/// Mount the block and its deterministic fixture.
pub fn render() -> Element {
    component(|| {
        let run=crate::ChatcnStream::play(crate::script().user("Add a release note").assistant()
            .tool_call("write_file").input(serde_json::json!({"path":"docs/release.md","content":"# Release notes\n\nExport is now available."}))
            .output(serde_json::json!({"path":"docs/release.md"}))
            .tool_call("bash").input(serde_json::json!({"command":"docs check"})).wait(Duration::from_millis(900))
            .output(serde_json::json!({"stdout":"Documentation checks passed","exitCode":0})).text("The release note is ready.").build());
        let actions=BlockChatActions::default().on_send(|_|true).stop(Some(gui::Callback::new(move |()|run.stop())));
        page_frame("Coding agent","Follow file edits and terminal output while queuing another request.",[
            example("Interactive example",div().height(560.0).child(coding_agent(CodingAgentProps::default().messages(move ||run.messages())
           .status(move ||run.status()).actions(actions).branch("docs/release".to_owned()).model("Workspace agent".to_owned())
           .context(Some(crate::planning::ContextMeterProps::new(64_000, Vec::new()).used(Some(8_600))))))),
        ])
    }).into_element()
}

/// Capture the significant states of the demo.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    s.wait(Duration::from_millis(3000));
    s.frame("workspace")?;
    Ok(())
}
