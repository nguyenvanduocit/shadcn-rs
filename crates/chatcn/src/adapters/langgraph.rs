//! LangGraph history mapping, stream reduction and interrupt resume commands.

use super::overview::{
    AdapterActions, AdapterCapabilities, AdapterCommand, AdapterStatus, file_part, finish_text, media_part, parsed,
    quiet_part, role, string, tool_mut, unique_id,
};
use crate::contract::{Approval, Decision, TextState, ToolPart};
use crate::{ChatcnMessage, ChatcnPart, Json, Role, ToolState};
use serde_json::json;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ResumeShape {
    Decision,
    Middleware,
    Inbox,
}

/// One decision extracted from a graph interrupt. Several decisions can share a parent interrupt.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LangGraphInterrupt {
    /// The stable ID identifying this request.
    pub id: String,
    /// The graph interrupt ID that groups this request with its siblings.
    pub interrupt_id: Option<String>,
    /// The invocation ID that owns the tool result.
    pub tool_call_id: String,
    /// The original request payload carried by the graph.
    pub request: Json,
    /// The decision kinds accepted by the request, when the provider supplies a list.
    pub allowed: Vec<String>,
    /// The answer recorded for the request.
    pub decision: Option<Decision>,
    shape: ResumeShape,
}

/// Stream modes requested by the host when opening a graph run.
pub const LANGGRAPH_STREAM_MODES: [&str; 3] = ["values", "messages-tuple", "updates"];

/// The client operations needed to drive a graph thread.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LangGraphRequest {
    /// Start a run. An absent thread id asks the host to create a thread first.
    Run {
        /// The owning graph thread ID, when known.
        thread_id: Option<String>,
        /// The graph or assistant to run.
        assistant_id: String,
        /// The configured graph input for the user's message.
        input: Json,
    },
    /// Cancel the active run. The host can also abort its local stream.
    Cancel {
        /// The owning graph thread ID, when known.
        thread_id: Option<String>,
        /// The active run ID, when the server supplied one.
        run_id: Option<String>,
    },
    /// Some approvals are still waiting.
    Hold,
    /// Send `command.resume` with the thread's current checkpoint.
    Resume {
        /// The owning graph thread ID, when known.
        thread_id: Option<String>,
        /// The graph or assistant to run.
        assistant_id: String,
        /// The command containing the checkpoint resume payload.
        command: Json,
    },
}

/// A graph run reduced to chat parts. Use a fresh state for a different thread.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LangGraphState {
    /// The current normalized transcript, in message order.
    pub messages: Vec<ChatcnMessage>,
    /// The projected run status.
    pub status: AdapterStatus,
    /// The last run failure, when present.
    pub error: Option<String>,
    /// The requests in the open batch, in arrival order.
    pub interrupts: Vec<LangGraphInterrupt>,
    /// The owning graph thread ID, when known.
    pub thread_id: Option<String>,
    /// The active run ID, when the server supplied one.
    pub run_id: Option<String>,
    /// The graph or assistant to run.
    pub assistant_id: String,
    /// The key that stores messages in graph state.
    pub messages_key: String,
    text_slots: BTreeMap<(String, String, bool, usize), (String, usize)>,
    call_slots: BTreeMap<(String, String, u64), String>,
    active_ids: BTreeMap<String, String>,
    /// A message may be provided as a complete node result after its chunks.
    completed: BTreeSet<(String, String)>,
}

impl Default for LangGraphState {
    fn default() -> Self {
        Self {
            messages: Vec::new(),
            status: AdapterStatus::Ready,
            error: None,
            interrupts: Vec::new(),
            thread_id: None,
            run_id: None,
            assistant_id: String::new(),
            messages_key: "messages".to_owned(),
            text_slots: BTreeMap::new(),
            call_slots: BTreeMap::new(),
            active_ids: BTreeMap::new(),
            completed: BTreeSet::new(),
        }
    }
}

/// Expose the actions native to a LangGraph thread. Checkpoint branching is host policy.
pub fn langgraph_actions(dispatch: impl Fn(AdapterCommand) -> bool + 'static) -> AdapterActions {
    AdapterActions::from_dispatch(
        AdapterCapabilities {
            send: true,
            stop: true,
            answer: true,
            ..AdapterCapabilities::default()
        },
        dispatch,
    )
}

/// Convert a stored thread snapshot, including a multi-node assistant turn.
#[must_use]
pub fn from_langgraph_messages(messages: &[Json]) -> Vec<ChatcnMessage> {
    let mut state = LangGraphState::default();
    for message in messages {
        state.apply_message(message, "", false);
    }
    state.messages
}

/// Reduce one SDK event of shape `{event, data}` into the state.
#[must_use]
pub fn langgraph_reducer(mut state: LangGraphState, event: &Json) -> LangGraphState {
    state.apply(event);
    state
}

fn tool_in<'a>(messages: &'a mut [ChatcnMessage], at: usize, id: &str) -> Option<&'a mut ToolPart> {
    let turn = messages.get_mut(at)?;
    if turn.role != Role::Assistant {
        return None;
    }
    tool_mut(std::slice::from_mut(turn), id)
}

fn record(raw: &Json) -> &Json {
    raw.get("kwargs").filter(|kwargs| kwargs.is_object()).unwrap_or(raw)
}

fn message_kind(raw: &Json) -> Option<&str> {
    if let Some(kind) = string(raw, &["type", "role"]).filter(|kind| *kind != "constructor") {
        return Some(kind);
    }
    raw.get("id").and_then(Json::as_array)?.last()?.as_str()
}

fn part_text(piece: &Json) -> Option<(bool, String)> {
    let kind = string(piece, &["type"])?;
    match kind {
        "text" => Some((false, string(piece, &["text"]).unwrap_or_default().to_owned())),
        "thinking" => Some((
            true,
            string(piece, &["thinking", "text"]).unwrap_or_default().to_owned(),
        )),
        "reasoning" => {
            let summary = piece.get("summary").and_then(Json::as_array).map(|summary| {
                summary
                    .iter()
                    .filter_map(|summary| string(summary, &["text"]))
                    .collect::<Vec<_>>()
                    .join("\n")
            });
            Some((
                true,
                string(piece, &["reasoning", "text"])
                    .map(str::to_owned)
                    .or(summary)
                    .unwrap_or_default(),
            ))
        }
        _ => None,
    }
}

impl LangGraphState {
    /// Select the assistant and optional existing thread.
    #[must_use]
    pub fn new(assistant_id: impl Into<String>, thread_id: Option<String>) -> Self {
        Self {
            assistant_id: assistant_id.into(),
            thread_id,
            ..Self::default()
        }
    }

    fn assistant_index(&mut self, raw_id: Option<&str>) -> usize {
        if self.messages.last().is_some_and(|m| m.role == Role::Assistant) {
            return self.messages.len().saturating_sub(1);
        }
        let id = raw_id
            .filter(|id| !id.is_empty() && !self.messages.iter().any(|m| m.id == *id))
            .map_or_else(|| unique_id(&self.messages, "langgraph-assistant"), str::to_owned);
        let at = self.messages.len();
        self.messages.push(ChatcnMessage::new(id, Role::Assistant));
        at
    }

    fn text(&mut self, at: usize, key: (String, String, bool, usize), value: String, streaming: bool) {
        let Some(message) = self.messages.get_mut(at) else {
            return;
        };
        let reasoning = key.2;
        let state = if streaming {
            TextState::Streaming
        } else {
            TextState::Done
        };
        if let Some((id, index)) = self.text_slots.get(&key)
            && *id == message.id
            && let Some(ChatcnPart::Text { text, state: old } | ChatcnPart::Reasoning { text, state: old }) =
                message.parts.get_mut(*index)
        {
            if !streaming {
                *text = value;
                *old = state;
            } else if *old == TextState::Streaming {
                text.push_str(&value);
            }
            return;
        }
        let part = if reasoning {
            ChatcnPart::Reasoning { text: value, state }
        } else {
            ChatcnPart::Text { text: value, state }
        };
        self.text_slots.insert(key, (message.id.clone(), message.parts.len()));
        message.parts.push(part);
    }

    fn calls(&mut self, at: usize, raw: &Json, ns: &str, raw_id: &str, streaming: bool) {
        let chunks = raw
            .get("tool_call_chunks")
            .or_else(|| raw.get("toolCallChunks"))
            .and_then(Json::as_array);
        let complete = raw
            .get("tool_calls")
            .or_else(|| raw.get("toolCalls"))
            .and_then(Json::as_array);
        let invalid = raw
            .get("invalid_tool_calls")
            .or_else(|| raw.get("invalidToolCalls"))
            .and_then(Json::as_array);
        let chunks = chunks.filter(|chunks| streaming || complete.is_none_or(Vec::is_empty) && !chunks.is_empty());
        for (calls, incremental, failed) in [(chunks, true, false), (complete, false, false), (invalid, false, true)] {
            for (ordinal, call) in calls.into_iter().flatten().enumerate() {
                let index = call
                    .get("index")
                    .and_then(Json::as_u64)
                    .unwrap_or_else(|| u64::try_from(ordinal).unwrap_or(u64::MAX));
                let key = (ns.to_owned(), raw_id.to_owned(), index);
                let existing = self.call_slots.get(&key).cloned();
                let wire = string(call, &["id", "toolCallId"]).filter(|id| !id.is_empty());
                let id = wire.map(str::to_owned).or_else(|| existing.clone()).unwrap_or_else(|| {
                    let mut id = format!("langgraph-pending:{ns}:{raw_id}:{index}");
                    while self
                        .messages
                        .get(at)
                        .is_some_and(|m| m.tools().any(|tool| tool.tool_call_id == id))
                    {
                        id.push(':');
                    }
                    id
                });
                if let Some(previous) = &existing
                    && *previous != id
                    && let Some(tool) = tool_in(&mut self.messages, at, previous)
                {
                    tool.tool_call_id.clone_from(&id);
                }
                self.call_slots.insert(key, id.clone());
                if tool_in(&mut self.messages, at, &id).is_none()
                    && let Some(message) = self.messages.get_mut(at)
                {
                    message
                        .parts
                        .push(ChatcnPart::Tool(Box::new(ToolPart::new(&id, "Tool"))));
                }
                let Some(tool) = tool_in(&mut self.messages, at, &id) else {
                    continue;
                };
                if tool.display_state().is_final() {
                    continue;
                }
                if let Some(name) = string(call, &["name", "toolName"]).filter(|name| !name.is_empty()) {
                    tool.name = name.to_owned();
                }
                let args = call.get("args").or_else(|| call.get("arguments"));
                if incremental {
                    if tool.state != ToolState::InputStreaming {
                        continue;
                    }
                    if let Some(delta) = args.and_then(Json::as_str) {
                        tool.input_text.get_or_insert_with(String::new).push_str(delta);
                    } else if let Some(args) = args {
                        tool.input = Some(args.clone());
                    }
                } else if failed {
                    tool.state = ToolState::OutputError;
                    tool.error_text = Some(
                        string(call, &["error", "message"])
                            .unwrap_or("Invalid tool arguments")
                            .to_owned(),
                    );
                    tool.input = args.map(parsed);
                } else {
                    if tool.state == ToolState::InputStreaming {
                        tool.state = ToolState::InputAvailable;
                    }
                    if let Some(args) = args {
                        tool.input = Some(parsed(args));
                        tool.input_text = None;
                    }
                }
            }
        }
    }

    fn apply_message(&mut self, source: &Json, ns: &str, stream: bool) {
        let Some(kind) = message_kind(source) else { return };
        let raw = record(source);
        if matches!(kind, "tool" | "ToolMessage" | "ToolMessageChunk") {
            let at = self.messages.len().saturating_sub(1);
            if let Some(id) = string(raw, &["tool_call_id", "toolCallId"])
                && let Some(tool) = tool_in(&mut self.messages, at, id)
                && !tool.display_state().is_final()
            {
                let output = raw
                    .get("artifact")
                    .filter(|v| !v.is_null())
                    .or_else(|| raw.get("content"));
                if let Some(output) = output {
                    if kind == "ToolMessageChunk" {
                        if let (Some(Json::String(current)), Some(delta)) = (&mut tool.output, output.as_str()) {
                            current.push_str(delta);
                        } else {
                            tool.output = Some(output.clone());
                        }
                    } else {
                        tool.output = Some(parsed(output));
                    }
                }
                if string(raw, &["status"]) == Some("error") {
                    tool.state = ToolState::OutputError;
                    tool.error_text = Some(string(raw, &["content", "error"]).unwrap_or("Tool failed").to_owned());
                } else if !stream || kind != "ToolMessageChunk" {
                    tool.state = ToolState::OutputAvailable;
                }
            }
            return;
        }
        let mapped_role = role(kind).or(match kind {
            "AIMessage" | "AIMessageChunk" => Some(Role::Assistant),
            "HumanMessage" | "HumanMessageChunk" => Some(Role::User),
            "SystemMessage" => Some(Role::System),
            _ => None,
        });
        let Some(role) = mapped_role else { return };
        let raw_id = string(raw, &["id"]).filter(|id| !id.is_empty());
        if role != Role::Assistant {
            if raw_id.is_some_and(|id| self.messages.iter().any(|m| m.id == id && m.role == role)) {
                return;
            }
            finish_text(&mut self.messages);
            self.text_slots.clear();
            self.call_slots.clear();
            self.active_ids.clear();
            self.completed.clear();
            let id = raw_id
                .filter(|id| !self.messages.iter().any(|m| m.id == *id))
                .map_or_else(|| unique_id(&self.messages, "langgraph-message"), str::to_owned);
            let mut message = ChatcnMessage::new(id, role);
            if let Some(content) = raw.get("content") {
                if let Some(text) = content.as_str() {
                    message.parts.push(ChatcnPart::text(text));
                }
                if let Some(parts) = content.as_array() {
                    message.parts.extend(parts.iter().map(|part| {
                        part_text(part).map_or_else(
                            || media_part(part).unwrap_or_else(|| quiet_part(part)),
                            |(reason, text)| {
                                if reason {
                                    ChatcnPart::reasoning(text)
                                } else {
                                    ChatcnPart::text(text)
                                }
                            },
                        )
                    }));
                }
            }
            self.messages.push(message);
            return;
        }

        let at = self.assistant_index(raw_id);
        let is_chunk = stream && !matches!(kind, "AIMessage");
        let id = raw_id
            .map(str::to_owned)
            .or_else(|| self.active_ids.get(ns).cloned())
            .unwrap_or_else(|| format!("anonymous:{}", self.text_slots.len()));
        if is_chunk {
            self.active_ids.insert(ns.to_owned(), id.clone());
        }
        let scope = (ns.to_owned(), id.clone());
        if is_chunk && self.completed.contains(&scope) {
            return;
        }
        let content = raw.get("content");
        if let Some(text) = content.and_then(Json::as_str).filter(|text| !text.is_empty()) {
            self.text(at, (ns.to_owned(), id.clone(), false, 0), text.to_owned(), is_chunk);
        }
        if let Some(blocks) = content.and_then(Json::as_array) {
            for (ordinal, block) in blocks.iter().enumerate() {
                let index = block
                    .get("index")
                    .and_then(Json::as_u64)
                    .and_then(|n| usize::try_from(n).ok())
                    .unwrap_or(ordinal);
                if let Some((reasoning, content)) = part_text(block) {
                    self.text(at, (ns.to_owned(), id.clone(), reasoning, index), content, is_chunk);
                } else if let Some(message) = self.messages.get_mut(at) {
                    let part = media_part(block).unwrap_or_else(|| quiet_part(block));
                    if !message.parts.contains(&part) {
                        message.parts.push(part);
                    }
                }
            }
        }
        if let Some(reasoning) = raw
            .get("additional_kwargs")
            .or_else(|| raw.get("additionalKwargs"))
            .and_then(|extra| string(extra, &["reasoning_content"]))
        {
            self.text(
                at,
                (ns.to_owned(), id.clone(), true, usize::MAX),
                reasoning.to_owned(),
                is_chunk,
            );
        }
        self.calls(at, raw, ns, &id, is_chunk);
        if !is_chunk {
            self.completed.insert(scope);
            self.active_ids.remove(ns);
            // A complete message is also the end marker for parts absent from its final content.
            if let Some(message) = self.messages.get_mut(at) {
                for (key, (message_id, index)) in &self.text_slots {
                    if key.0 == ns
                        && key.1 == id
                        && *message_id == message.id
                        && let Some(ChatcnPart::Text { state, .. } | ChatcnPart::Reasoning { state, .. }) =
                            message.parts.get_mut(*index)
                    {
                        *state = TextState::Done;
                    }
                }
            }
        }
    }

    fn open_interrupt(&mut self, raw: &Json) {
        let root = string(raw, &["id", "interrupt_id"]).map(str::to_owned);
        let value = raw.get("value").unwrap_or(raw);
        if root.as_ref().is_some_and(|id| {
            self.interrupts
                .iter()
                .any(|item| item.interrupt_id.as_ref() == Some(id))
        }) {
            return;
        }
        if let Some(requests) = value
            .get("action_requests")
            .or_else(|| value.get("actionRequests"))
            .and_then(Json::as_array)
        {
            let configs = value
                .get("review_configs")
                .or_else(|| value.get("reviewConfigs"))
                .and_then(Json::as_array);
            for request in requests {
                let name = string(request, &["name"]);
                let config = configs.and_then(|configs| {
                    configs
                        .iter()
                        .find(|config| string(config, &["action_name", "actionName"]) == name)
                });
                let allowed = config.and_then(|config| {
                    config
                        .get("allowed_decisions")
                        .or_else(|| config.get("allowedDecisions"))
                });
                self.insert_interrupt(root.clone(), request, ResumeShape::Middleware, allowed);
            }
        } else if let Some(requests) = value
            .as_array()
            .filter(|items| items.iter().any(|request| request.get("action_request").is_some()))
        {
            for request in requests {
                self.insert_interrupt(root.clone(), request, ResumeShape::Inbox, None);
            }
        } else if value
            .get("action_request")
            .or_else(|| value.get("actionRequest"))
            .is_some()
        {
            self.insert_interrupt(root, value, ResumeShape::Inbox, None);
        } else {
            self.insert_interrupt(root, value, ResumeShape::Decision, None);
        }
    }

    fn insert_interrupt(&mut self, root: Option<String>, raw: &Json, shape: ResumeShape, allowed: Option<&Json>) {
        let request = raw
            .get("action_request")
            .or_else(|| raw.get("actionRequest"))
            .unwrap_or(raw);
        let name = string(request, &["name", "action"]);
        let explicit = string(request, &["tool_call_id", "toolCallId", "id"]);
        let call = self
            .messages
            .iter()
            .rev()
            .take_while(|message| message.role == Role::Assistant)
            .flat_map(ChatcnMessage::tools)
            .find(|tool| {
                !tool.display_state().is_final()
                    && tool.approval.is_none()
                    && explicit.map_or_else(
                        || shape != ResumeShape::Decision && name == Some(tool.name.as_str()),
                        |id| tool.tool_call_id == id,
                    )
            });
        let ordinal = self.interrupts.len();
        let stem = root.as_deref().unwrap_or("langgraph-interrupt");
        let mut id = if shape == ResumeShape::Decision && root.is_some() {
            stem.to_owned()
        } else {
            format!("{stem}:{ordinal}")
        };
        while self.interrupts.iter().any(|entry| entry.id == id) {
            id.push(':');
        }
        let approval_id = id.clone();
        let call_id = call.map(|tool| tool.tool_call_id.clone()).unwrap_or_else(|| {
            let mut candidate = format!("langgraph-approval:{approval_id}");
            while self
                .messages
                .iter()
                .flat_map(ChatcnMessage::tools)
                .any(|tool| tool.tool_call_id == candidate)
            {
                candidate.push(':');
            }
            candidate
        });
        let reason = string(raw, &["question", "message", "description"])
            .or_else(|| string(request, &["question", "message", "description"]))
            .or_else(|| raw.as_str());
        let title = name.or(reason).unwrap_or("Review requested");
        let mut allowed: Vec<String> = allowed
            .and_then(Json::as_array)
            .into_iter()
            .flatten()
            .filter_map(Json::as_str)
            .map(str::to_owned)
            .collect();
        if shape == ResumeShape::Inbox
            && let Some(config) = raw.get("config")
        {
            for (key, value) in [
                ("allow_accept", "accept"),
                ("allow_respond", "response"),
                ("allow_ignore", "ignore"),
            ] {
                if config.get(key).and_then(Json::as_bool) == Some(true) {
                    allowed.push(value.to_owned());
                }
            }
        }
        if tool_mut(&mut self.messages, &call_id).is_none() {
            let at = self.assistant_index(None);
            let mut tool = ToolPart::new(&call_id, title);
            tool.dynamic = true;
            tool.input = request.get("args").cloned();
            if let Some(message) = self.messages.get_mut(at) {
                message.parts.push(ChatcnPart::Tool(Box::new(tool)));
            }
        }
        if let Some(tool) = tool_mut(&mut self.messages, &call_id) {
            tool.state = ToolState::ApprovalRequested;
            tool.approval = Some(Approval {
                id: approval_id,
                reason: reason.map(str::to_owned),
            });
        }
        self.interrupts.push(LangGraphInterrupt {
            id,
            interrupt_id: root,
            tool_call_id: call_id,
            request: raw.clone(),
            allowed,
            decision: None,
            shape,
        });
        self.status = AdapterStatus::Interrupted;
        finish_text(&mut self.messages);
    }

    /// Accept values, message tuples, updates and lifecycle events from the run stream.
    pub fn apply(&mut self, envelope: &Json) {
        let Some(event) = string(envelope, &["event", "type"]) else {
            return;
        };
        let bytes = envelope.get("data").unwrap_or(envelope);
        let (kind, ns) = event.split_once('|').unwrap_or((event, ""));
        if matches!(self.status, AdapterStatus::Stopped | AdapterStatus::Error) && kind != "metadata" {
            return;
        }
        match kind {
            "metadata" => {
                self.run_id = string(bytes, &["run_id", "runId"]).map(str::to_owned);
                if let Some(thread) = string(bytes, &["thread_id", "threadId"]) {
                    self.thread_id = Some(thread.to_owned());
                }
                self.error = None;
                self.status = AdapterStatus::Running;
            }
            "values" if ns.is_empty() => {
                if let Some(snapshot) = bytes.get(&self.messages_key).and_then(Json::as_array) {
                    let old = std::mem::take(&mut self.messages);
                    let mut mapped = LangGraphState::default();
                    for message in snapshot {
                        mapped.apply_message(message, "", false);
                    }
                    self.messages = mapped.messages;
                    self.text_slots = mapped.text_slots;
                    self.call_slots = mapped.call_slots;
                    self.active_ids.clear();
                    self.completed = mapped.completed;
                    let mut synthetic = Vec::new();
                    for item in &self.interrupts {
                        if let Some(tool) = tool_mut(&mut self.messages, &item.tool_call_id) {
                            tool.approval = Some(Approval::new(&item.id));
                            tool.decision.clone_from(&item.decision);
                            tool.state = match &item.decision {
                                None => ToolState::ApprovalRequested,
                                Some(decision) if decision.approved => ToolState::ApprovalResponded,
                                Some(_) => ToolState::OutputDenied,
                            };
                        } else if let Some(tool) = old
                            .iter()
                            .flat_map(ChatcnMessage::tools)
                            .find(|tool| tool.tool_call_id == item.tool_call_id)
                        {
                            synthetic.push(ChatcnPart::Tool(Box::new(tool.clone())));
                        }
                    }
                    if !synthetic.is_empty() {
                        let at = self.assistant_index(None);
                        if let Some(message) = self.messages.get_mut(at) {
                            message.parts.extend(synthetic);
                        }
                    }
                }
            }
            "messages" | "messages-tuple" => {
                let message = if let Some(tuple) = bytes.as_array() {
                    tuple.first()
                } else {
                    Some(bytes)
                };
                if let Some(message) = message {
                    if self.status == AdapterStatus::Ready {
                        self.status = AdapterStatus::Running;
                    }
                    self.apply_message(message, ns, true);
                }
            }
            "updates" => {
                if let Some(interrupts) = bytes.get("__interrupt__").and_then(Json::as_array) {
                    for interrupt in interrupts {
                        self.open_interrupt(interrupt);
                    }
                }
                // The configured stream already carries token and final-message events.
                // Updates are used for interrupts, rather than replaying node outputs.
            }
            "end" | "done" => {
                finish_text(&mut self.messages);
                if self.interrupts.is_empty() {
                    self.status = AdapterStatus::Ready;
                }
            }
            "error" => {
                let error = string(bytes, &["message", "error"])
                    .or_else(|| bytes.as_str())
                    .unwrap_or("Graph run failed");
                finish_text(&mut self.messages);
                for part in self.messages.iter_mut().flat_map(|message| &mut message.parts) {
                    if let ChatcnPart::Tool(tool) = part
                        && !tool.display_state().is_final()
                    {
                        tool.state = ToolState::OutputError;
                        tool.error_text = Some(error.to_owned());
                    }
                }
                self.status = AdapterStatus::Error;
                self.error = Some(error.to_owned());
                self.interrupts.clear();
            }
            _ => {}
        }
    }

    /// Dispatch through the native thread host. `input` wraps the new user message for a custom graph state.
    pub fn command(&mut self, command: AdapterCommand, input: impl FnOnce(Json) -> Json) -> Option<LangGraphRequest> {
        match command {
            AdapterCommand::Send { text, files }
                if !matches!(self.status, AdapterStatus::Running | AdapterStatus::Interrupted)
                    && (!text.trim().is_empty() || !files.is_empty()) =>
            {
                let id = unique_id(&self.messages, "langgraph-user");
                let mut message = ChatcnMessage::new(&id, Role::User);
                let mut content = Vec::new();
                if !text.is_empty() {
                    content.push(json!({"type":"text","text":text}));
                    message.parts.push(ChatcnPart::text(text));
                }
                for file in &files {
                    content.push(
                        json!({"type":"file","url":file.url,"mime_type":file.media_type,"filename":file.filename}),
                    );
                    message.parts.push(file_part(file));
                }
                self.messages.push(message);
                self.error = None;
                self.status = AdapterStatus::Running;
                self.run_id = None;
                Some(LangGraphRequest::Run {
                    thread_id: self.thread_id.clone(),
                    assistant_id: self.assistant_id.clone(),
                    input: input(json!({"id":id,"role":"user","content":content})),
                })
            }
            AdapterCommand::Stop if matches!(self.status, AdapterStatus::Running | AdapterStatus::Interrupted) => {
                self.stop();
                Some(LangGraphRequest::Cancel {
                    thread_id: self.thread_id.clone(),
                    run_id: self.run_id.clone(),
                })
            }
            AdapterCommand::Answer { approval_id, decision } => {
                if !self.answer(&approval_id, decision) {
                    return None;
                }
                let Some(resume) = self.resume_value() else {
                    return Some(LangGraphRequest::Hold);
                };
                Some(self.take_resume(resume))
            }
            _ => None,
        }
    }

    /// Consume the answered batch using a host-supplied resume format.
    pub fn resume_with(&mut self, format: impl FnOnce(&[LangGraphInterrupt]) -> Json) -> Option<LangGraphRequest> {
        if !self.all_answered() {
            return None;
        }
        let resume = format(&self.interrupts);
        Some(self.take_resume(resume))
    }

    fn take_resume(&mut self, resume: Json) -> LangGraphRequest {
        self.interrupts.clear();
        self.status = AdapterStatus::Running;
        self.run_id = None;
        LangGraphRequest::Resume {
            thread_id: self.thread_id.clone(),
            assistant_id: self.assistant_id.clone(),
            command: json!({"resume": resume}),
        }
    }

    /// Standard input for the configured message key.
    #[must_use]
    pub fn default_input(&self, message: Json) -> Json {
        Json::Object(
            [(self.messages_key.clone(), Json::Array(vec![message]))]
                .into_iter()
                .collect(),
        )
    }

    /// Close text and mark unfinished calls cancelled. Future chunks are ignored until a new run.
    pub fn stop(&mut self) {
        finish_text(&mut self.messages);
        for part in self.messages.iter_mut().flat_map(|message| &mut message.parts) {
            if let ChatcnPart::Tool(tool) = part
                && !tool.display_state().is_final()
            {
                tool.cancelled = true;
            }
        }
        self.interrupts.clear();
        self.status = AdapterStatus::Stopped;
    }

    /// Apply one answer and reject duplicate, stale or disallowed responses.
    pub fn answer(&mut self, id: &str, decision: Decision) -> bool {
        if self.status != AdapterStatus::Interrupted {
            return false;
        }
        let Some(item) = self
            .interrupts
            .iter_mut()
            .find(|item| item.id == id && item.decision.is_none())
        else {
            return false;
        };
        let action = decision_type(item.shape, &decision);
        if !item.allowed.is_empty() && !item.allowed.iter().any(|allowed| allowed == action) {
            return false;
        }
        if let Some(tool) = tool_mut(&mut self.messages, &item.tool_call_id) {
            tool.state = if decision.approved {
                ToolState::ApprovalResponded
            } else {
                ToolState::OutputDenied
            };
            tool.decision = Some(decision.clone());
        }
        item.decision = Some(decision);
        true
    }

    fn all_answered(&self) -> bool {
        self.status == AdapterStatus::Interrupted
            && !self.interrupts.is_empty()
            && self.interrupts.iter().all(|item| item.decision.is_some())
    }

    /// Build the middleware, inbox or generic resume payload when every request has an answer.
    #[must_use]
    pub fn resume_value(&self) -> Option<Json> {
        if !self.all_answered() {
            return None;
        }
        let mut groups: BTreeMap<Option<&str>, Vec<&LangGraphInterrupt>> = BTreeMap::new();
        for item in &self.interrupts {
            groups.entry(item.interrupt_id.as_deref()).or_default().push(item);
        }
        if groups.len() == 1 {
            return groups.values().next().and_then(|items| resume_group(items));
        }
        let mut output = serde_json::Map::new();
        for (id, items) in groups {
            output.insert(id?.to_owned(), resume_group(&items)?);
        }
        Some(Json::Object(output))
    }
}

fn decision_type(shape: ResumeShape, decision: &Decision) -> &'static str {
    match shape {
        ResumeShape::Inbox if decision.approved => "accept",
        ResumeShape::Inbox if decision.reason.is_some() => "response",
        ResumeShape::Inbox => "ignore",
        _ if decision.approved => "approve",
        _ => "reject",
    }
}

fn resume_group(items: &[&LangGraphInterrupt]) -> Option<Json> {
    let shape = items.first()?.shape;
    let answers: Vec<_> = items
        .iter()
        .filter_map(|item| {
            let decision = item.decision.as_ref()?;
            let kind = decision_type(item.shape, decision);
            Some(match item.shape {
                ResumeShape::Decision => json!({"approved":decision.approved,"reason":decision.reason}),
                ResumeShape::Middleware if decision.approved => json!({"type":kind}),
                ResumeShape::Middleware => {
                    json!({"type":kind,"message":decision.reason.as_deref().unwrap_or_default()})
                }
                ResumeShape::Inbox => json!({"type":kind,"args":decision.reason}),
            })
        })
        .collect();
    match shape {
        ResumeShape::Middleware => Some(json!({"decisions":answers})),
        ResumeShape::Inbox => Some(Json::Array(answers)),
        ResumeShape::Decision => {
            if answers.len() == 1 {
                answers.into_iter().next()
            } else {
                Some(Json::Array(answers))
            }
        }
    }
}

impl super::overview::RuntimeState for LangGraphState {
    fn event(&mut self, event: &Json) {
        self.apply(event);
    }

    fn finish(&mut self) {
        self.apply(&json!({"event":"end"}));
    }

    fn fail(&mut self, error: String) {
        self.apply(&json!({"event":"error","data":{"message":error}}));
    }
}

/// Connect a graph SDK host to the native UI. Match the host's thread id to the first metadata event.
pub fn use_chatcn_langgraph(
    initial: LangGraphState,
    input: impl Fn(&LangGraphState, Json) -> Json + 'static,
    resume: Option<LangGraphResume>,
    transport: impl Fn(LangGraphRequest, super::overview::AdapterRun) + 'static,
) -> super::overview::AdapterRuntime<LangGraphState> {
    use super::overview::{Effect, runtime};
    runtime(
        initial,
        AdapterCapabilities {
            send: true,
            stop: true,
            answer: true,
            ..AdapterCapabilities::default()
        },
        move |state, action| {
            let request = if let (Some(resume), AdapterCommand::Answer { approval_id, decision }) = (&resume, &action) {
                if !state.answer(approval_id, decision.clone()) {
                    return None;
                }
                state
                    .resume_with(|interrupts| resume(interrupts))
                    .unwrap_or(LangGraphRequest::Hold)
            } else {
                let before = state.clone();
                state.command(action, |message| input(&before, message))?
            };
            Some(match request {
                LangGraphRequest::Hold => Effect::Hold,
                LangGraphRequest::Cancel { .. } => Effect::Stop(request),
                _ => Effect::Open(request),
            })
        },
        transport,
    )
}

/// Override the resume payload for graphs with custom interrupt schemas.
pub type LangGraphResume = std::rc::Rc<dyn Fn(&[LangGraphInterrupt]) -> Json>;
