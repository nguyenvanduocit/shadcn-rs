//! Adapter wire mappings, runtime actions and native review scenarios.

use crate::support::{act, click, has, mount, shows};
use chatcn::adapters::*;
use chatcn::contract::{ApprovalScope, Decision, TextState};
use chatcn::{ChatcnMessage, ChatcnPart, Json, Role, ToolDisplayState, ToolState};
use gui::prelude::*;
use gui::text_bound;
use serde_json::json;
use std::{
    cell::{Cell, OnceCell},
    rc::Rc,
};

fn send(text: &str) -> AdapterCommand {
    AdapterCommand::Send {
        text: text.to_owned(),
        files: Vec::new(),
    }
}

fn answer(id: &str) -> AdapterCommand {
    AdapterCommand::Answer {
        approval_id: id.to_owned(),
        decision: Decision::approve(ApprovalScope::Once),
    }
}

fn tool<'a>(messages: &'a [ChatcnMessage], id: &str) -> Option<&'a chatcn::contract::ToolPart> {
    messages
        .iter()
        .flat_map(ChatcnMessage::tools)
        .find(|part| part.tool_call_id == id)
}

#[test]
fn adapters_expose_only_supported_actions() {
    let calls = Rc::new(Cell::new(0_usize));
    let sink = calls.clone();
    let actions = AdapterActions::from_dispatch(
        AdapterCapabilities {
            send: true,
            ..Default::default()
        },
        move |command| {
            if let AdapterCommand::Send { text, files } = command {
                assert_eq!(text, "Hello");
                assert!(files.is_empty());
                sink.set(sink.get().saturating_add(1));
                true
            } else {
                false
            }
        },
    );
    assert!(actions.stop.is_none());
    assert!(actions.answer.is_none());
    assert!(!actions.dispatch(answer("missing")));
    assert!(actions.dispatch(send("Hello")));
    assert_eq!(calls.get(), 1);
}

#[test]
fn ag_ui_interleaved_text_and_chunk_arguments_keep_their_own_identity() {
    let events = [
        json!({"type":"RUN_STARTED","runId":"run"}),
        json!({"type":"REASONING_START","messageId":"r"}),
        json!({"type":"REASONING_MESSAGE_CONTENT","messageId":"r","delta":"Check the calendar."}),
        json!({"type":"TEXT_MESSAGE_CHUNK","messageId":"a","delta":"Found "}),
        json!({"type":"TEXT_MESSAGE_CHUNK","delta":"a time."}),
        json!({"type":"TOOL_CALL_CHUNK","toolCallId":"c","toolCallName":"reserve","delta":"{\"room\":\"Stud"}),
        json!({"type":"TOOL_CALL_CHUNK","delta":"io\"}"}),
        json!({"type":"RUN_FINISHED","runId":"run"}),
    ];
    let state = reduce_ag_ui_events(&events);
    assert_eq!(
        state.messages.iter().map(ChatcnMessage::text).collect::<String>(),
        "Found a time."
    );
    assert_eq!(
        tool(&state.messages, "c").map(|tool| tool.state),
        Some(ToolState::InputAvailable)
    );
    assert_eq!(
        tool(&state.messages, "c").and_then(|tool| tool.input_so_far()),
        Some(json!({"room":"Studio"}))
    );
    assert!(state.messages.iter().flat_map(|m| &m.parts).any(|p| matches!(
        p, ChatcnPart::Reasoning { text, state: TextState::Done } if text == "Check the calendar."
    )));
}

#[test]
fn ag_ui_patches_are_atomic_and_support_json_pointer_escapes() {
    let base = json!({"a/b":{"~key":[1,2]},"leave":true});
    let operations = [
        json!({"op":"test","path":"/a~1b/~0key/0","value":1.0}),
        json!({"op":"copy","from":"/a~1b/~0key/1","path":"/copied"}),
        json!({"op":"move","from":"/a~1b/~0key/0","path":"/a~1b/~0key/-"}),
        json!({"op":"add","path":"/a~1b/~0key/1","value":3}),
        json!({"op":"remove","path":"/leave"}),
        json!({"op":"replace","path":"/copied","value":4}),
    ];
    assert_eq!(
        apply_json_patch(&base, &operations),
        Some(json!({"a/b":{"~key":[2,3,1]},"copied":4}))
    );
    let mut invalid = operations.to_vec();
    invalid.push(json!({"op":"remove","path":"/missing"}));
    let state = reduce_ag_ui_events(&[
        json!({"type":"STATE_SNAPSHOT","snapshot":base}),
        json!({"type":"STATE_DELTA","delta":invalid}),
    ]);
    assert_eq!(state.agent_state, base);
    assert_eq!(
        apply_json_patch(&base, &[json!({"op":"move","from":"/a~1b","path":"/a~1b/self"})]),
        None
    );
    assert_eq!(
        apply_json_patch(&base, &[json!({"op":"remove","path":"/a~1b/~0key/01"})]),
        None
    );
}

#[test]
fn ag_ui_snapshot_keeps_interrupts_and_resume_waits_for_every_answer() {
    let mut state = reduce_ag_ui_events(&[
        json!({"type":"RUN_STARTED","runId":"initial"}),
        json!({"type":"TOOL_CALL_START","toolCallId":"reserve","toolCallName":"reserve"}),
        json!({"type":"TOOL_CALL_END","toolCallId":"reserve"}),
        json!({"type":"RUN_FINISHED","outcome":{"type":"interrupt","interrupts":[
            {"id":"one","toolCallId":"reserve","message":"Reserve the room?"},
            {"id":"two","message":"Notify the team?"}
        ]}}),
        json!({"type":"MESSAGES_SNAPSHOT","messages":[{"id":"srv","role":"assistant","toolCalls":[
            {"id":"reserve","function":{"name":"reserve","arguments":"{}"}}
        ]}]}),
    ]);
    assert_eq!(state.status, AdapterStatus::Interrupted);
    assert_eq!(
        tool(&state.messages, "reserve").map(|t| t.state),
        Some(ToolState::ApprovalRequested)
    );
    assert_eq!(
        state.command(answer("one"), ag_ui_resume_payload),
        Some(AgUiRequest::Hold)
    );
    assert_eq!(state.command(answer("one"), ag_ui_resume_payload), None);
    let resume = state.command(
        AdapterCommand::Answer {
            approval_id: "two".to_owned(),
            decision: Decision::deny(Some("Ask later".to_owned())),
        },
        ag_ui_resume_payload,
    );
    assert_eq!(
        resume,
        Some(AgUiRequest::Resume(json!([
            {"interruptId":"one","status":"resolved","payload":{"approved":true,"reason":null}},
            {"interruptId":"two","status":"resolved","payload":{"approved":false,"reason":"Ask later"}}
        ])))
    );
    assert_eq!(state.command(answer("two"), ag_ui_resume_payload), None);
}

#[test]
fn ag_ui_activity_and_attributed_subagent_events_do_not_overwrite_the_parent() {
    let state = reduce_ag_ui_events(&[
        json!({"type":"RUN_STARTED","runId":"outer"}),
        json!({"type":"ACTIVITY_SNAPSHOT","messageId":"activity","activityType":"PLAN","content":{"step":1}}),
        json!({"type":"ACTIVITY_DELTA","messageId":"activity","activityType":"PLAN","patch":[{"op":"replace","path":"/step","value":2}]}),
        json!({"type":"SUBAGENT_STARTED","subagentRunId":"child","name":"Calendar"}),
        json!({"type":"TEXT_MESSAGE_CHUNK","subagentRunId":"child","messageId":"child-message","delta":"Child result"}),
        json!({"type":"STATE_SNAPSHOT","subagentRunId":"child","snapshot":{"count":1}}),
        json!({"type":"SUBAGENT_FINISHED","subagentRunId":"child"}),
        json!({"type":"TEXT_MESSAGE_CHUNK","messageId":"main","delta":"Parent result"}),
        json!({"type":"RUN_FINISHED","runId":"outer"}),
    ]);
    assert_eq!(state.agent_state, json!({"count":1}));
    assert_eq!(
        state.messages.iter().map(ChatcnMessage::text).collect::<String>(),
        "Parent result"
    );
    assert!(state.messages.iter().flat_map(|m| &m.parts).any(|part| matches!(
        part, ChatcnPart::Data { name, data, .. } if name == "activity" && data.pointer("/content/step") == Some(&json!(2))
    )));
    assert!(state.messages.iter().flat_map(|m| &m.parts).any(|part| matches!(
        part, ChatcnPart::Data { name, data, .. } if name == "subagent" && data.pointer("/messages/0/parts/0/text") == Some(&json!("Child result"))
    )));
}

#[test]
fn ag_ui_history_maps_multimodal_sources_and_parses_tool_output() {
    let transcript = from_ag_ui_messages(&[
        json!({"id":"u","role":"user","content":[
            {"type":"text","text":"Check these files"},
            {"type":"document","source":{"type":"url","value":"https://example.test/notes.pdf","mimeType":"application/pdf"}},
            {"type":"image","source":{"type":"data","value":"AA==","mimeType":"image/png"}}
        ]}),
        json!({"id":"a","role":"assistant","toolCalls":[{"id":"c","function":{"name":"index","arguments":"{}"}}]}),
        json!({"id":"t","role":"tool","toolCallId":"c","content":"{\"items\":2}"}),
    ]);
    assert_eq!(transcript.len(), 2);
    assert!(transcript.first().is_some_and(|message| message.parts.iter().any(|part| matches!(
        part, ChatcnPart::File { media_type, url, .. } if media_type == "image/png" && url == "data:image/png;base64,AA=="
    ))));
    assert_eq!(
        tool(&transcript, "c").and_then(|tool| tool.output.clone()),
        Some(json!({"items":2}))
    );
}

#[test]
fn ag_ui_runtime_stop_and_restart_drop_stale_transport_events() {
    let first = Rc::new(OnceCell::new());
    let revision = Rc::new(Cell::new(None::<AdapterRun>));
    let exposed = Rc::new(OnceCell::new());
    let (initial, new, actions) = (first.clone(), revision.clone(), exposed.clone());
    let mut s = mount(move || {
        let (initial, new) = (initial.clone(), new.clone());
        let runtime = use_chatcn_ag_ui(create_ag_ui_state(), ag_ui_resume_payload, move |request, run| {
            if matches!(request, AgUiRequest::AddMessageAndRun(_)) {
                initial.get_or_init(|| run);
                new.set(Some(run));
            }
        });
        actions.get_or_init(|| runtime.actions.clone());
        text_bound(move || {
            runtime
                .with_state(|state| {
                    state
                        .messages
                        .iter()
                        .map(ChatcnMessage::text)
                        .collect::<Vec<_>>()
                        .join("\n")
                })
                .unwrap_or_default()
        })
    });
    assert!(exposed.get().is_some());
    let Some(actions) = exposed.get() else { return };
    act(&mut s, || {
        assert!(actions.dispatch(send("First")));
    });
    act(&mut s, || {
        assert!(actions.dispatch(AdapterCommand::Stop));
    });
    act(&mut s, || {
        assert!(actions.dispatch(send("Second")));
    });
    assert!(first.get().is_some() && revision.get().is_some());
    let (Some(stale), Some(current)) = (first.get().copied(), revision.get()) else {
        return;
    };
    act(&mut s, || {
        stale.event(json!({"type":"TEXT_MESSAGE_CHUNK","messageId":"old","delta":"STALE"}));
        stale.finish();
        current.event(json!({"type":"RUN_STARTED","runId":"r2"}));
        current.event(json!({"type":"TEXT_MESSAGE_CHUNK","messageId":"fresh","delta":"CURRENT"}));
    });
    assert!(shows(&s, "First\nSecond\nCURRENT"));
}

#[test]
fn langgraph_history_keeps_one_assistant_turn_and_tool_errors() {
    let messages = from_langgraph_messages(&[
        json!({"id":"u","type":"human","content":"Review the calendar"}),
        json!({"id":"r","type":"ai","content":[{"type":"reasoning","summary":[{"text":"Check availability."}]}]}),
        json!({"id":"a","type":"ai","content":"I found a time.", "tool_calls":[{"id":"c","name":"add_event","args":{"start":"14:00"}}]}),
        json!({"id":"t","type":"tool","tool_call_id":"c","content":"Schedule changed","status":"error"}),
        json!({"id":"u2","type":"human","content":"Try again"}),
    ]);
    assert_eq!(
        messages
            .iter()
            .filter(|message| message.role == Role::Assistant)
            .count(),
        1
    );
    assert_eq!(
        tool(&messages, "c").and_then(|tool| tool.error_text.as_deref()),
        Some("Schedule changed")
    );
    assert!(
        messages
            .iter()
            .flat_map(|message| &message.parts)
            .any(|part| matches!(part,
                ChatcnPart::Reasoning { text, .. } if text == "Check availability."
            ))
    );
}

#[test]
fn langgraph_subgraph_chunks_replace_partial_args_with_final_args() {
    let mut state = LangGraphState::default();
    for event in [
        json!({"event":"messages|one","data":[{"type":"AIMessageChunk","id":"a","content":"Checking. ","tool_call_chunks":[{"index":0,"id":"c","name":"lookup","args":"{\"q\":\"ro"}]},{}]}),
        json!({"event":"messages|two","data":[{"type":"AIMessageChunk","id":"b","content":"More details. "},{}]}),
        json!({"event":"messages|one","data":[{"type":"AIMessageChunk","id":"a","content":"","tool_call_chunks":[{"index":0,"args":"om\"}"}]},{}]}),
        json!({"event":"values|one","data":{"messages":[{"type":"human","id":"wrong","content":"Ignore subgraph snapshot"}]}}),
    ] {
        state.apply(&event);
    }
    assert_eq!(
        tool(&state.messages, "c").and_then(|tool| tool.input_so_far()),
        Some(json!({"q":"room"}))
    );
    state.apply(
        &json!({"event":"messages|one","data":[{"type":"AIMessage","id":"a","content":"Checked. ",
        "tool_calls":[{"id":"c","name":"lookup","args":{"q":"Studio B"}}]},{}]}),
    );
    assert_eq!(state.messages.len(), 1);
    assert_eq!(
        state.messages.first().map(ChatcnMessage::text).as_deref(),
        Some("Checked. More details. ")
    );
    assert_eq!(
        tool(&state.messages, "c").and_then(|tool| tool.input_so_far()),
        Some(json!({"q":"Studio B"}))
    );
}

#[test]
fn langgraph_waits_for_a_mixed_interrupt_batch() {
    let mut state = LangGraphState::new("graph", Some("thread".to_owned()));
    state.apply(&json!({"event":"updates","data":{"__interrupt__":[
        {"id":"middleware","value":{"action_requests":[{"name":"invite"},{"name":"reserve"}]}},
        {"id":"generic","value":{"question":"Continue?"}},
        {"id":"inbox","value":[{"action_request":{"action":"Review"},"config":{"allow_respond":true}}]}
    ]}}));
    let requests: Vec<_> = state.interrupts.iter().map(|item| item.id.clone()).collect();
    let (Some(invite), Some(reserve), Some(generic), Some(inbox)) =
        (requests.first(), requests.get(1), requests.get(2), requests.get(3))
    else {
        assert_eq!(requests.len(), 4);
        return;
    };
    assert!(state.answer(invite, Decision::approve(ApprovalScope::Once)));
    assert!(state.answer(reserve, Decision::deny(Some("Wrong room".to_owned()))));
    assert!(state.answer(generic, Decision::approve(ApprovalScope::Once)));
    assert!(!state.answer(inbox, Decision::approve(ApprovalScope::Once)));
    assert_eq!(state.resume_value(), None);
    assert!(state.answer(inbox, Decision::deny(Some("Try another time".to_owned()))));
    assert_eq!(
        state.resume_value(),
        Some(json!({
            "middleware":{"decisions":[{"type":"approve"},{"type":"reject","message":"Wrong room"}]},
            "generic":{"approved":true,"reason":null},
            "inbox":[{"type":"response","args":"Try another time"}]
        }))
    );
}

#[test]
fn langgraph_actions_omit_forking_and_stop_cancels_unfinished_calls() {
    let actions = langgraph_actions(|_| true);
    assert!(actions.regenerate.is_none());
    assert!(actions.edit_message.is_none());
    assert!(actions.submit_tool_output.is_none());
    let mut state = LangGraphState::default();
    state.apply(
        &json!({"event":"messages","data":[{"type":"AIMessageChunk","id":"a","content":"",
        "tool_call_chunks":[{"id":"c","name":"wait","args":"{}", "index":0}]},{}]}),
    );
    state.stop();
    state.apply(&json!({"event":"messages","data":[{"type":"ToolMessage","tool_call_id":"c","content":"late"},{}]}));
    assert_eq!(
        tool(&state.messages, "c").map(|tool| tool.display_state()),
        Some(ToolDisplayState::Cancelled)
    );
}

#[test]
fn assistant_ui_maps_all_supported_parts_and_preserves_partial_arguments() {
    let message = to_chatcn_message(
        &json!({"id":"reply","role":"assistant","status":{"type":"running"},"content":[
        {"type":"text","text":"Still checking"},
        {"type":"reasoning","text":"","status":{"type":"complete"}},
        {"type":"tool-call","toolCallId":"tool","toolName":"lookup","args":{},"argsText":"{\"room\":\"Stu"},
        {"type":"source","id":"guide","url":"https://example.test/guide"},
        {"type":"data","name":"metrics","id":"metric","data":{"count":1}},
        {"type":"future-part","new":true}
    ], "attachments":[{"id":"file","name":"brief.pdf","content":[{"type":"file","data":"https://example.test/brief.pdf","mimeType":"application/pdf"}]}]}),
    );
    assert!(message.is_some());
    let Some(message) = message else { return };
    assert_eq!(message.parts.len(), 7);
    assert_eq!(
        message.tools().next().map(|tool| tool.state),
        Some(ToolState::InputStreaming)
    );
    assert_eq!(
        message.tools().next().and_then(|tool| tool.input_so_far()),
        Some(json!({"room":"Stu"}))
    );
    assert!(
        message
            .parts
            .iter()
            .any(|part| matches!(part, ChatcnPart::File { filename: Some(name), url, .. }
        if name == "brief.pdf" && url == "https://example.test/brief.pdf"))
    );
}

#[test]
fn assistant_ui_routes_review_and_human_interrupt_to_distinct_calls() {
    let messages = [
        json!({"id":"m","role":"assistant","status":{"type":"requires-action"},"content":[
            {"type":"tool-call","toolCallId":"reserve","toolName":"reserve","approval":{"id":"a","options":[{"id":"persist","type":"allow-always"}]}},
            {"type":"tool-call","toolCallId":"ask","toolName":"ask","interrupt":{"type":"human","payload":{"question":"Proceed?"}}}
        ]}),
    ];
    let command = AdapterCommand::Answer {
        approval_id: "a".to_owned(),
        decision: Decision::approve(ApprovalScope::Always),
    };
    assert_eq!(
        assistant_ui_request(&messages, command),
        Some(AssistantUiRequest::RespondToApproval {
            message_id: "m".to_owned(),
            tool_call_id: "reserve".to_owned(),
            response: json!({"approved":true,"reason":null,"optionId":"persist"}),
        })
    );
    assert_eq!(
        assistant_ui_request(&messages, answer("ask")),
        Some(AssistantUiRequest::ResumeToolCall {
            message_id: "m".to_owned(),
            tool_call_id: "ask".to_owned(),
            value: json!({"approved":true,"reason":null}),
        })
    );
    assert_eq!(assistant_ui_request(&messages, answer("missing")), None);
}

#[test]
fn assistant_ui_custom_tool_receives_live_data_without_remount() {
    let model = Rc::new(OnceCell::new());
    let stored = model.clone();
    let mounts = Rc::new(Cell::new(0_usize));
    let count = mounts.clone();
    let mut s = mount(move || {
        let input = gui::Signal::new("initial".to_owned());
        stored.get_or_init(|| input);
        let count = count.clone();
        let render: AssistantUiToolRenderer = Rc::new(move |tool, _| {
            let count = count.clone();
            gui::component::once::component(move || {
                let count = count.clone();
                gui::on_mounted(move || count.set(count.get().saturating_add(1)));
                text_bound(move || {
                    tool.with(|tool| {
                        tool.output
                            .as_ref()
                            .and_then(Json::as_str)
                            .unwrap_or_default()
                            .to_owned()
                    })
                })
            })
            .into_element()
        });
        create_chatcn_part_components([("lookup".to_owned(), render)].into()).render(
            move || {
                json!({"id":"m","role":"assistant","content":[
                    {"type":"tool-call","toolCallId":"key","toolName":"lookup","result":input.get()}
                ]})
            },
            AdapterActions::default(),
        )
    });
    assert!(shows(&s, "initial"));
    let before = mounts.get();
    assert!(model.get().is_some());
    let Some(input) = model.get().copied() else { return };
    act(&mut s, || input.set("updated".to_owned()));
    assert!(shows(&s, "updated"));
    assert_eq!(mounts.get(), before);
}

#[test]
fn assistant_ui_native_allow_is_reported_once_until_snapshot_changes() {
    let calls = Rc::new(Cell::new(0_usize));
    let capture = calls.clone();
    let mut s = mount(move || {
        let decided = gui::Signal::new(false);
        let snapshot = move || {
            json!({"id":"m","role":"assistant","status":{"type":"requires-action"},"content":[
                {"type":"tool-call","toolCallId":"reserve","toolName":"reserve",
                    "approval":{"id":"gate","prompt":"Reserve?","approved":decided.get().then_some(true)}}
            ]})
        };
        let capture = capture.clone();
        let actions = use_chatcn_assistant_ui_actions(
            AdapterCapabilities {
                answer: true,
                ..Default::default()
            },
            move || vec![snapshot()],
            move |request| {
                if !matches!(request, AssistantUiRequest::RespondToApproval { .. }) {
                    return false;
                }
                capture.set(capture.get().saturating_add(1));
                decided.set(true);
                true
            },
        );
        create_chatcn_part_components(Default::default()).render(snapshot, actions)
    });
    assert!(has(&s, "tool-call-allow"));
    click(&mut s, "tool-call-allow");
    assert!(!has(&s, "tool-call-allow"));
    assert_eq!(calls.get(), 1);
}

#[test]
fn ag_ui_frontend_results_resume_once_after_the_last_tool() {
    let mut state = reduce_ag_ui_events(&[
        json!({"type":"RUN_STARTED","runId":"run"}),
        json!({"type":"TOOL_CALL_START","toolCallId":"one","toolCallName":"choose_room"}),
        json!({"type":"TOOL_CALL_END","toolCallId":"one"}),
        json!({"type":"TOOL_CALL_START","toolCallId":"two","toolCallName":"choose_time"}),
        json!({"type":"TOOL_CALL_END","toolCallId":"two"}),
        json!({"type":"RUN_FINISHED"}),
    ]);
    let result = |id: &str, output| AdapterCommand::SubmitToolOutput {
        tool_call_id: id.to_owned(),
        output,
    };
    let first = result("one", AdapterToolOutput::Value(json!({"room":"A"})));
    assert!(matches!(
        state.command(first.clone(), ag_ui_resume_payload),
        Some(AgUiRequest::AddToolMessage { run: false, .. })
    ));
    assert_eq!(state.command(first, ag_ui_resume_payload), None);
    let last = result("two", AdapterToolOutput::Error("No time selected".to_owned()));
    assert!(matches!(
        state.command(last, ag_ui_resume_payload),
        Some(AgUiRequest::AddToolMessage { run: true, .. })
    ));
    assert_eq!(
        tool(&state.messages, "two").and_then(|tool| tool.error_text.as_deref()),
        Some("No time selected")
    );
}

#[test]
fn assistant_ui_accepts_a_new_gate_on_the_same_tool_after_holding_duplicates() {
    let gate = Rc::new(OnceCell::new());
    let exposed = Rc::new(OnceCell::new());
    let (stored, actions) = (gate.clone(), exposed.clone());
    let count = Rc::new(Cell::new(0_usize));
    let sink = count.clone();
    let mut s = mount(move || {
        let gate = gui::Signal::new("first".to_owned());
        stored.get_or_init(|| gate);
        let actions_value = use_chatcn_assistant_ui_actions(
            AdapterCapabilities {
                answer: true,
                ..Default::default()
            },
            move || {
                vec![json!({"id":"m","role":"assistant","content":[
                    {"type":"tool-call","toolCallId":"same","toolName":"calendar","approval":{"id":gate.get()}}
                ]})]
            },
            move |_| {
                sink.set(sink.get().saturating_add(1));
                true
            },
        );
        actions.get_or_init(|| actions_value);
        text_bound(move || gate.get())
    });
    assert!(gate.get().is_some() && exposed.get().is_some());
    let (Some(gate), Some(actions)) = (gate.get().copied(), exposed.get()) else {
        return;
    };
    act(&mut s, || {
        assert!(actions.dispatch(answer("first")));
        assert!(!actions.dispatch(answer("first")));
    });
    act(&mut s, || gate.set("second".to_owned()));
    act(&mut s, || {
        assert!(!actions.dispatch(answer("first")));
        assert!(actions.dispatch(answer("second")));
    });
    assert_eq!(count.get(), 2);
}
