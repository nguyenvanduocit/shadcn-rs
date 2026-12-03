//! Tool call: an agent run on a scripted stream (read a file, ask to edit it, run the tests), every display
//! state side by side, a failure with Retry, and the inline variant.

use std::time::Duration;

use gui::component::{each, once};
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError, div};
use serde_json::json;
use shadcn::{ButtonSize, ButtonVariant, button};

use crate::agents::{ToolCallProps, ToolCallVariant, tool_call};
use crate::contract::{Approval, ApprovalScope, Decision, ToolDisplayState};
use crate::gallery::{example, page_frame};
use crate::stream::{ChatcnStream, Script, script as run};

/// The agent run every demo of this page plays.
#[must_use]
pub fn agent_run() -> Script {
    run()
        .user("Limit the runs query to 20 and make sure the tests pass.")
        .wait(Duration::from_millis(400))
        .assistant()
        .tool_call("read_file")
        .stream_input(json!({ "path": "src/app/runs/page.tsx" }))
        .output(json!(
            "export default async function Page() {\n  const runs = await db.runs.findMany()\n}"
        ))
        .tool_call("edit_file")
        .stream_input(json!({ "path": "src/app/runs/page.tsx", "limit": 20 }))
        .await_approval("edit")
        .reason("Limit the runs query to 20 so the page loads fast.")
        .output(json!({ "ok": true, "lines_changed": 1 }))
        .tool_call("run_tests")
        .input(json!({ "command": "pnpm test runs" }))
        .wait(Duration::from_millis(1_400))
        .output(json!({ "passed": 12, "failed": 0 }))
        .build()
}

/// The page.
pub fn render() -> Element {
    once::component(|| {
        let stream = ChatcnStream::play(agent_run());
        let tools = move || {
            stream.with_messages(|m| {
                m.iter()
                    .flat_map(|m| m.tools().map(|t| t.tool_call_id.clone()))
                    .collect::<Vec<_>>()
            })
        };
        let trace = div()
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .gap(8.0)
            .width(520.0)
            .child(each(tools, String::clone, move |row| {
                let id = row.key();
                tool_call(move || {
                    ToolCallProps::from_part(&stream.tool(&id).unwrap_or_default())
                        .on_approve(move |approval, scope| {
                            let _ = stream.resolve(&approval, Decision::approve(scope));
                        })
                        .on_deny(move |approval, note| {
                            let _ = stream.resolve(&approval, Decision::deny(note));
                        })
                })
            }))
            .child(
                div().child(
                    button(ButtonVariant::Outline, ButtonSize::Sm)
                        .named("tool-call-replay")
                        .child("Replay")
                        .on_click(move |_| stream.start()),
                ),
            );
        let states = div()
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .gap(8.0)
            .width(520.0)
            .children(ToolDisplayState::ALL.map(|state| tool_call(sample(state))));
        let failure = div().width(520.0).child(
            tool_call(
                ToolCallProps::new("run_command", ToolDisplayState::OutputError)
                    .input(Some(json!({ "command": "pnpm build" })))
                    .error_text(Some(
                        "Type error: Property 'limit' does not exist on type 'FindManyArgs'.".into(),
                    ))
                    .on_retry(|| ()),
            )
            .default_open(true),
        );
        let inline = div()
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .gap(2.0)
            .width(520.0)
            .children(
                [
                    ("read_file", ToolDisplayState::OutputAvailable),
                    ("search_code", ToolDisplayState::OutputAvailable),
                    ("run_tests", ToolDisplayState::InputAvailable),
                ]
                .map(|(name, state)| tool_call(sample(state).name(name.to_owned()).variant(ToolCallVariant::Inline))),
            );
        page_frame(
            "Tool call",
            "An agent's tool call through its whole life: input, approval, running, output, failure, denial.",
            [
                example("Agent run", trace),
                example("Every state", states),
                example("Error and retry", failure),
                example("Inline", inline),
            ],
        )
    })
    .into_element()
}

/// A call to `edit_file` in `state`, with what that state shows.
fn sample(state: ToolDisplayState) -> ToolCallProps {
    let props = ToolCallProps::new("edit_file", state).input(Some(json!({ "path": "src/app/page.tsx" })));
    match state {
        ToolDisplayState::InputStreaming => {
            ToolCallProps::new("edit_file", state).input_text(Some(r#"{"path": "src/app/pa"#.to_owned()))
        }
        ToolDisplayState::ApprovalRequested => {
            props.approval(Some(Approval::new("approval-1").reason("Limit the runs query to 20.")))
        }
        ToolDisplayState::ApprovalResponded => props.decision(Some(Decision::approve(ApprovalScope::Once))),
        ToolDisplayState::OutputAvailable => props
            .output(Some(json!({ "ok": true })))
            .duration(Some(Duration::from_millis(1_240))),
        ToolDisplayState::OutputError => props.error_text(Some("EACCES: permission denied".to_owned())),
        ToolDisplayState::OutputDenied => props.decision(Some(Decision::deny(Some("Use 50 instead.".into())))),
        ToolDisplayState::InputAvailable | ToolDisplayState::Cancelled => props,
    }
}

/// The run reads the file, asks to edit it (the details open by themselves), is allowed, and runs the tests.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("submitted")?;
    s.wait(Duration::from_millis(900));
    s.frame("reading the file")?;
    s.wait(Duration::from_millis(1_600));
    s.frame("waiting for approval")?;
    crate::gallery::click_named(s, "tool-call-allow")?;
    s.wait(Duration::from_millis(600));
    s.frame("edited, running the tests")?;
    s.wait(Duration::from_millis(1_800));
    s.frame("done")?;
    Ok(())
}
