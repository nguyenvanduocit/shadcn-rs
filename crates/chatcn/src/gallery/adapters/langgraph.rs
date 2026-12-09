//! Replay a graph that streams reasoning and pauses before sending an invitation.
use crate::adapters::{LangGraphRequest, LangGraphState, use_chatcn_langgraph};
use crate::gallery::{example, page_frame};
use gui::component::once;
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError, Scope, Signal};
use serde_json::json;
use std::time::Duration;

fn recording(number: u64) -> Vec<crate::Json> {
    let tool = format!("g-send-{number}");
    let answer = format!("g-answer-{number}");
    let message = format!("g-tool-{number}");
    let approval = format!("g-review-{number}");
    vec![
        json!({"event":"metadata","data":{"run_id":"g-run","thread_id":"g-thread"}}),
        json!({"event":"messages","data":[{"type":"AIMessageChunk","id":answer,"content":[{"type":"thinking","thinking":"Check studio availability first."}]},{}]}),
        json!({"event":"messages|calendar","data":[{"type":"AIMessageChunk","id":message,"content":"",
            "tool_call_chunks":[{"id":tool,"name":"send_invitation","args":"{\"start\":\"14:00\"}","index":0}]},{}]}),
        json!({"event":"messages|calendar","data":[{"type":"AIMessage","id":message,"content":"",
            "tool_calls":[{"id":tool,"name":"send_invitation","args":{"start":"14:00"}}]},{}]}),
        json!({"event":"updates","data":{"__interrupt__":[{"id":approval,"value":{
            "action_requests":[{"name":"send_invitation","tool_call_id":tool,"description":"Send a calendar invitation?"}],
            "review_configs":[{"action_name":"send_invitation","allowed_decisions":["approve","reject"]}]
        }}]}}),
    ]
}

fn chat() -> Element {
    once::component(|| {
        let scope = Scope::new();
        let sequence = Signal::new(0_u64);
        let graph = use_chatcn_langgraph(LangGraphState::new("calendar", None), LangGraphState::default_input, None,
            move |request, run| {
                let events = match request {
                    LangGraphRequest::Run { .. } => {
                        let number = sequence.get_untracked().wrapping_add(1);
                        sequence.set(number);
                        recording(number)
                    }
                    LangGraphRequest::Resume { command, .. } => {
                        let tool = format!("g-send-{}", sequence.get_untracked());
                        let approved = command.pointer("/resume/decisions/0/type").and_then(crate::Json::as_str) == Some("approve");
                        vec![
                            json!({"event":"metadata","data":{"run_id":"g-resumed","thread_id":"g-thread"}}),
                            json!({"event":"messages","data":[{"type":"ToolMessage","tool_call_id":tool,"content":{"sent":approved}},{}]}),
                            json!({"event":"messages","data":[{"type":"AIMessage","id":"g-finish","content":
                                if approved {"The invitation was sent."} else {"The invitation was skipped."}},{}]}),
                        ]
                    }
                    _ => return,
                };
                let last = events.len();
                for (index, event) in events.into_iter().enumerate() {
                    let delay = u64::try_from(index.saturating_add(1)).unwrap_or(u64::MAX).saturating_mul(75);
                    scope.run(|| gui::clock::after(Duration::from_millis(delay), move || {
                        run.event(event.clone());
                        if index.saturating_add(1) == last { run.finish(); }
                    }));
                }
            });
        let read = graph.clone();
        let status = graph.clone();
        let send = graph.actions.clone();
        super::stack(8.0)
            .child(shadcn::button(shadcn::ButtonVariant::Outline, shadcn::ButtonSize::Sm)
                .named("langgraph-play").child(gui::text("Start recorded run")).on_click(move |_| {
                    send.dispatch(crate::adapters::AdapterCommand::Send { text: "Prepare the calendar invitation.".to_owned(), files: Vec::new() });
                }))
            .child(super::transcript("Calendar graph", move || read.with_state(|state| super::visible_messages(&state.messages)).unwrap_or_default(),
                move || status.with_state(|state| state.status).unwrap_or_default(), graph.actions))
    }).into_element()
}

/// Build the graph preview.
pub fn render() -> Element {
    page_frame(
        "LangGraph",
        "Model and subgraph events appear in one turn before the review gate.",
        [example("Calendar approval", chat())],
    )
    .into_element()
}

/// Play to the middleware review and submit its answer.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    crate::gallery::click_named(s, "langgraph-play")?;
    s.wait(Duration::from_millis(550));
    s.frame("review")?;
    crate::gallery::click_named(s, "tool-call-allow")?;
    s.wait(Duration::from_millis(350));
    s.frame("sent")?;
    Ok(())
}
