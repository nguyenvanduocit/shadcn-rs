//! A host agent streams recorded AG-UI events and waits for the review response.
use crate::adapters::{AgUiRequest, ag_ui_resume_payload, create_ag_ui_state, use_chatcn_ag_ui};
use crate::gallery::{example, page_frame};
use gui::component::once;
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError, Scope, Signal};
use serde_json::json;
use std::time::Duration;

fn ids(number: u64) -> (String, String, String) {
    (
        format!("ag-demo-reply-{number}"),
        format!("reserve-room-{number}"),
        format!("confirm-room-{number}"),
    )
}

/// Provide recording handling for this component.
pub(super) fn recording(number: u64) -> Vec<crate::Json> {
    let (reply, call, approval) = ids(number);
    vec![
        json!({"type":"RUN_STARTED","runId":"ag-demo-1"}),
        json!({"type":"TEXT_MESSAGE_START","messageId":reply,"role":"assistant"}),
        json!({"type":"TEXT_MESSAGE_CONTENT","messageId":reply,"delta":"I found an available rehearsal room."}),
        json!({"type":"TEXT_MESSAGE_END","messageId":reply}),
        json!({"type":"STEP_STARTED","stepName":"Prepare reservation"}),
        json!({"type":"TOOL_CALL_START","toolCallId":call,"toolCallName":"reserve_room","parentMessageId":reply}),
        json!({"type":"TOOL_CALL_ARGS","toolCallId":call,"delta":"{\"room\":\"Studio B\","}),
        json!({"type":"TOOL_CALL_ARGS","toolCallId":call,"delta":"\"time\":\"14:00\"}"}),
        json!({"type":"TOOL_CALL_END","toolCallId":call}),
        json!({"type":"RUN_FINISHED","outcome":{"type":"interrupt","interrupts":[
            {"id":approval,"toolCallId":call,"message":"Reserve Studio B at 14:00?"}
        ]}}),
    ]
}

fn chat() -> Element {
    once::component(|| {
        let scope = Scope::new();
        let sequence = Signal::new(0_u64);
        let runtime = use_chatcn_ag_ui(create_ag_ui_state(), ag_ui_resume_payload, move |request, run| {
            let events = match request {
                AgUiRequest::AddMessageAndRun(_) | AgUiRequest::ReplaceHistoryAndRun(_) => {
                    let number = sequence.get_untracked().wrapping_add(1);
                    sequence.set(number);
                    recording(number)
                }
                AgUiRequest::Resume(resume) => {
                    let (reply, call, _) = ids(sequence.get_untracked());
                    let approved = resume.pointer("/0/payload/approved").and_then(crate::Json::as_bool) == Some(true);
                    let mut events = vec![json!({"type":"RUN_STARTED","runId":"ag-demo-resume"})];
                    if approved {
                        events
                            .push(json!({"type":"TOOL_CALL_RESULT","toolCallId":call,"content":"{\"reserved\":true}"}));
                    }
                    events.push(json!({"type":"TEXT_MESSAGE_CHUNK","messageId":reply,"role":"assistant",
                        "delta": if approved {" Studio B is reserved."} else {" The room was left available."}}));
                    events.push(json!({"type":"RUN_FINISHED"}));
                    events
                }
                _ => return,
            };
            let last = events.len();
            for (index, event) in events.into_iter().enumerate() {
                let delay = u64::try_from(index.saturating_add(1))
                    .unwrap_or(u64::MAX)
                    .saturating_mul(42);
                scope.run(|| {
                    gui::clock::after(Duration::from_millis(delay), move || {
                        run.event(event.clone());
                        if index.saturating_add(1) == last {
                            run.finish();
                        }
                    })
                });
            }
        });
        let read = runtime.clone();
        let status = runtime.clone();
        let send = runtime.actions.clone();
        super::stack(8.0)
            .child(
                shadcn::button(shadcn::ButtonVariant::Outline, shadcn::ButtonSize::Sm)
                    .named("ag-ui-play")
                    .child(gui::text("Start recorded run"))
                    .on_click(move |_| {
                        send.dispatch(crate::adapters::AdapterCommand::Send {
                            text: "Find a room for rehearsal.".to_owned(),
                            files: Vec::new(),
                        });
                    }),
            )
            .child(super::transcript(
                "AG-UI agent",
                move || {
                    read.with_state(|state| super::visible_messages(&state.messages))
                        .unwrap_or_default()
                },
                move || status.with_state(|state| state.status).unwrap_or_default(),
                runtime.actions,
            ))
    })
    .into_element()
}

/// Build the recorded agent view.
pub fn render() -> Element {
    page_frame(
        "AG-UI",
        "A recorded agent run pauses for a reservation decision.",
        [example("Agent run", chat())],
    )
    .into_element()
}

/// Play a run to its review gate, then resume it.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    crate::gallery::click_named(s, "ag-ui-play")?;
    s.wait(Duration::from_millis(600));
    s.frame("review")?;
    crate::gallery::click_named(s, "tool-call-allow")?;
    s.wait(Duration::from_millis(350));
    s.frame("resumed")?;
    Ok(())
}
