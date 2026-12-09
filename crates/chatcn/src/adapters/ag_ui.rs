//! An AG-UI event reducer and typed commands for a host-owned agent.

use super::overview::AdapterStatus;
use super::overview::{
    AdapterActions, AdapterCapabilities, AdapterCommand, AdapterToolOutput, data_part, file_part, finish_text,
    media_part, parsed, quiet_part, role, string, tool_mut, unique_id,
};
use crate::contract::{Approval, Decision, TextState, ToolPart};
use crate::{ChatcnMessage, ChatcnPart, Json, Role, ToolState};
use serde_json::json;
use std::collections::BTreeMap;

/// One pending resume item, including the protocol payload the host supplied.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AgUiInterrupt {
    /// The stable ID identifying this request.
    pub id: String,
    /// The invocation ID that owns the tool result.
    pub tool_call_id: String,
    /// The original interrupt object passed to a resume formatter.
    pub raw: Json,
    /// The answer recorded for the request.
    pub decision: Option<Decision>,
}

/// Event-folding state. A host can keep it across runs on the same agent.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AgUiState {
    /// The current normalized transcript, in message order.
    pub messages: Vec<ChatcnMessage>,
    /// The projected run status.
    pub status: AdapterStatus,
    /// The last run failure, when present.
    pub error: Option<String>,
    /// The runtime's shared state after the most recent valid snapshot or patch.
    pub agent_state: Json,
    /// The active step's name, when provided.
    pub step: Option<String>,
    /// The requests in the open batch, in arrival order.
    pub interrupts: Vec<AgUiInterrupt>,
    assistant: Option<String>,
    assistant_wire_id: Option<String>,
    text_chunk: Option<String>,
    tool_chunk: Option<String>,
    run_id: Option<String>,
    parts: BTreeMap<(bool, String), (String, usize)>,
    subagents: BTreeMap<String, Box<AgUiState>>,
}

/// An operation for the host's AG-UI agent.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AgUiRequest {
    /// Accept the local answer while other requests in the batch remain open.
    Hold,
    /// Abort the active agent run.
    Abort,
    /// Append a wire user message and start a new run.
    AddMessageAndRun(Json),
    /// Replace the agent transcript and start another run.
    ReplaceHistoryAndRun(Vec<ChatcnMessage>),
    /// The add tool message case.
    AddToolMessage {
        /// The message for this event.
        message: Json,
        /// The run for this event.
        run: bool,
    },
    /// Supply the answers to a paused run.
    Resume(Json),
}

/// Bind the AG-UI action surface to a native or remote agent dispatcher.
pub fn ag_ui_actions(dispatch: impl Fn(AdapterCommand) -> bool + 'static) -> AdapterActions {
    AdapterActions::from_dispatch(
        AdapterCapabilities {
            send: true,
            stop: true,
            regenerate: true,
            answer: true,
            submit_tool_output: true,
            edit_message: true,
        },
        dispatch,
    )
}

/// Create an empty transcript and agent state.
#[must_use]
pub fn create_ag_ui_state() -> AgUiState {
    AgUiState::default()
}

/// Fold one event into an owned state.
#[must_use]
pub fn ag_ui_reducer(mut state: AgUiState, event: &Json) -> AgUiState {
    state.apply(event);
    state
}

/// Fold a recording without copying the transcript between events.
#[must_use]
pub fn reduce_ag_ui_events<'a>(events: impl IntoIterator<Item = &'a Json>) -> AgUiState {
    let mut state = create_ag_ui_state();
    for event in events {
        state.apply(event);
    }
    state
}

fn text_part(reasoning: bool, text: String, state: TextState) -> ChatcnPart {
    if reasoning {
        ChatcnPart::Reasoning { text, state }
    } else {
        ChatcnPart::Text { text, state }
    }
}

fn complete_input(tool: &mut ToolPart) {
    tool.input = tool
        .input_text
        .as_deref()
        .and_then(|args| serde_json::from_str(args).ok());
    tool.state = ToolState::InputAvailable;
}

fn pending(tool: &ToolPart) -> bool {
    !tool.display_state().is_final()
}

fn content_parts(content: &Json, parts: &mut Vec<ChatcnPart>) {
    if let Some(text) = content.as_str() {
        parts.push(ChatcnPart::text(text));
    } else if let Some(content) = content.as_array() {
        parts.extend(content.iter().map(|part| match string(part, &["type"]) {
            Some("text") => ChatcnPart::text(string(part, &["text"]).unwrap_or_default()),
            Some("reasoning" | "thinking") => {
                ChatcnPart::reasoning(string(part, &["text", "thinking"]).unwrap_or_default())
            }
            _ => media_part(part).unwrap_or_else(|| quiet_part(part)),
        }));
    }
}

fn result(messages: &mut [ChatcnMessage], id: &str, value: Option<&Json>, error: Option<String>) {
    let Some(tool) = tool_mut(messages, id) else { return };
    if !pending(tool) {
        return;
    }
    tool.output = value.map(parsed);
    tool.state = if let Some(error) = error {
        tool.error_text = Some(error);
        ToolState::OutputError
    } else {
        ToolState::OutputAvailable
    };
}

/// Map a message snapshot in wire order, joining tool results to their call.
#[must_use]
pub fn from_ag_ui_messages(messages: &[Json]) -> Vec<ChatcnMessage> {
    let mut mapped = Vec::new();
    for raw in messages {
        let raw_role = string(raw, &["role"]).unwrap_or_default();
        if raw_role == "tool" {
            if let Some(id) = string(raw, &["toolCallId", "tool_call_id"]) {
                let error = string(raw, &["error"]).map(str::to_owned);
                result(&mut mapped, id, raw.get("content"), error);
            }
            continue;
        }
        let Some(role) =
            role(raw_role).or_else(|| matches!(raw_role, "activity" | "reasoning").then_some(Role::Assistant))
        else {
            continue;
        };
        let id = string(raw, &["id"])
            .filter(|id| !id.is_empty())
            .filter(|id| !mapped.iter().any(|m: &ChatcnMessage| m.id == *id))
            .map_or_else(|| unique_id(&mapped, "ag-ui-message"), str::to_owned);
        let mut message = ChatcnMessage::new(id, role);
        if raw_role == "activity" {
            message
                .parts
                .push(data_part("activity", Some(message.id.clone()), raw.clone()));
        } else if raw_role == "reasoning" {
            message
                .parts
                .push(ChatcnPart::reasoning(string(raw, &["content"]).unwrap_or_default()));
        } else {
            if let Some(content) = raw.get("content") {
                content_parts(content, &mut message.parts);
            }
            if let Some(reasoning) = string(raw, &["reasoning"]) {
                message.parts.push(ChatcnPart::reasoning(reasoning));
            }
            for call in raw.get("toolCalls").and_then(Json::as_array).into_iter().flatten() {
                let Some(id) = string(call, &["id"]) else { continue };
                let function = call.get("function").unwrap_or(call);
                let name = string(function, &["name"]).unwrap_or("Tool");
                let mut tool = ToolPart::new(id, name);
                tool.state = ToolState::InputAvailable;
                tool.input = function.get("arguments").map(parsed);
                message.parts.push(ChatcnPart::Tool(Box::new(tool)));
            }
        }
        mapped.push(message);
    }
    mapped
}

impl AgUiState {
    fn message(&mut self, id: &str, role: Role) -> Option<&mut ChatcnMessage> {
        let index = self.messages.iter().position(|message| message.id == id);
        if let Some(index) = index {
            return self.messages.get_mut(index);
        }
        self.messages.push(ChatcnMessage::new(id, role));
        self.messages.last_mut()
    }

    fn assistant_id(&mut self) -> String {
        if let Some(id) = &self.assistant {
            return id.clone();
        }
        let id = unique_id(&self.messages, "ag-ui-assistant");
        self.assistant = Some(id.clone());
        id
    }

    fn assistant_for_wire(&mut self, wire_id: &str) -> String {
        if self.assistant_wire_id.as_deref() == Some(wire_id) {
            return self.assistant_id();
        }
        if self.assistant_wire_id.is_none()
            && !self.messages.iter().any(|message| message.id == wire_id)
            && let Some(current) = &self.assistant
            && let Some(message) = self.messages.iter_mut().find(|message| message.id == *current)
        {
            if message.parts.is_empty() {
                // An empty placeholder has no child state to preserve.
                message.id = wire_id.to_owned();
                self.assistant = Some(wire_id.to_owned());
            }
        } else {
            self.assistant = Some(wire_id.to_owned());
        }
        self.assistant_wire_id = Some(wire_id.to_owned());
        self.assistant_id()
    }

    fn text_location(&mut self, event: &Json, reasoning: bool) -> Option<(String, usize)> {
        let id = string(event, &["messageId", "reasoningMessageId", "id"])
            .map(str::to_owned)
            .or_else(|| (!reasoning).then(|| self.text_chunk.clone()).flatten())?;
        if self.messages.iter().any(|message| {
            message.id == id
                && message.parts.iter().any(|part| {
                    matches!(
                        part, ChatcnPart::Data { name, .. } if name == "activity"
                    )
                })
        }) {
            return None;
        }
        let key = (reasoning, id.clone());
        if let Some(at) = self.parts.get(&key) {
            return Some(at.clone());
        }
        let role = string(event, &["role"]).and_then(role).unwrap_or(Role::Assistant);
        let message_id = if reasoning {
            if let Some(wire) = string(event, &["parentMessageId"]) {
                self.assistant_for_wire(wire)
            } else {
                self.assistant_id()
            }
        } else if role == Role::Assistant {
            self.assistant_for_wire(&id)
        } else {
            id
        };
        let message = self.message(&message_id, role)?;
        let index = message.parts.len();
        message
            .parts
            .push(text_part(reasoning, String::new(), TextState::Streaming));
        let at = (message_id, index);
        self.parts.insert(key, at.clone());
        Some(at)
    }

    fn text_event(&mut self, event: &Json, kind: &str, reasoning: bool) {
        if kind == "TEXT_MESSAGE_CHUNK" {
            if let Some(id) = string(event, &["messageId"]) {
                if self.text_chunk.as_deref().is_some_and(|last| last != id)
                    && let Some((message, index)) = self
                        .text_chunk
                        .as_ref()
                        .and_then(|last| self.parts.get(&(false, last.clone())))
                    && let Some(ChatcnPart::Text { state, .. }) = self
                        .messages
                        .iter_mut()
                        .find(|m| m.id == *message)
                        .and_then(|m| m.parts.get_mut(*index))
                {
                    *state = TextState::Done;
                }
                self.text_chunk = Some(id.to_owned());
            }
        }
        let Some((id, index)) = self.text_location(event, reasoning) else {
            return;
        };
        let Some(part) = self
            .messages
            .iter_mut()
            .find(|m| m.id == id)
            .and_then(|m| m.parts.get_mut(index))
        else {
            return;
        };
        if let ChatcnPart::Text { text, state } | ChatcnPart::Reasoning { text, state } = part {
            if kind.ends_with("_END")
                || (reasoning && kind.ends_with("_CHUNK") && string(event, &["delta"]) == Some(""))
            {
                *state = TextState::Done;
            } else if *state == TextState::Streaming
                && let Some(delta) = string(event, &["delta", "text", "content"])
            {
                text.push_str(delta);
            }
        }
    }

    fn ensure_tool(&mut self, id: &str, name: &str, parent: Option<&str>) {
        if let Some(tool) = tool_mut(&mut self.messages, id) {
            if tool.name == "Tool" && !name.is_empty() {
                tool.name = name.to_owned();
            }
            return;
        }
        let parent = if let Some(parent) = parent {
            self.assistant_for_wire(parent)
        } else {
            self.assistant_id()
        };
        if let Some(message) = self.message(&parent, Role::Assistant) {
            message.parts.push(ChatcnPart::Tool(Box::new(ToolPart::new(
                id,
                if name.is_empty() { "Tool" } else { name },
            ))));
        }
    }

    fn tool_event(&mut self, event: &Json, kind: &str) {
        let wire_id = string(event, &["toolCallId", "id"]);
        if kind == "TOOL_CALL_CHUNK"
            && let Some(id) = wire_id
        {
            if let Some(old) = &self.tool_chunk
                && old != id
                && let Some(tool) = tool_mut(&mut self.messages, old)
                && tool.state == ToolState::InputStreaming
            {
                complete_input(tool);
            }
            self.tool_chunk = Some(id.to_owned());
        }
        let Some(id) = wire_id
            .or_else(|| {
                (kind == "TOOL_CALL_CHUNK")
                    .then(|| self.tool_chunk.as_deref())
                    .flatten()
            })
            .map(str::to_owned)
        else {
            return;
        };
        let id = id.as_str();
        if kind == "TOOL_CALL_RESULT" {
            let error = string(event, &["error", "message"]).map(str::to_owned).or_else(|| {
                (event.get("isError").and_then(Json::as_bool) == Some(true))
                    .then(|| string(event, &["content"]).unwrap_or("Tool failed").to_owned())
            });
            result(
                &mut self.messages,
                id,
                event.get("content").or_else(|| event.get("result")),
                error,
            );
            return;
        }
        self.ensure_tool(
            id,
            string(event, &["toolCallName", "name"]).unwrap_or_default(),
            string(event, &["parentMessageId"]),
        );
        let Some(tool) = tool_mut(&mut self.messages, id) else {
            return;
        };
        if tool.state != ToolState::InputStreaming || !pending(tool) {
            return;
        }
        if let Some(delta) = string(event, &["delta", "args"]) {
            tool.input_text.get_or_insert_with(String::new).push_str(delta);
        }
        if kind == "TOOL_CALL_END" {
            complete_input(tool);
        }
    }

    fn attach_interrupt(&mut self, interrupt: &AgUiInterrupt) {
        let name = string(&interrupt.raw, &["title", "name", "reason"]).unwrap_or("Approval required");
        let already_present = tool_mut(&mut self.messages, &interrupt.tool_call_id).is_some();
        self.ensure_tool(&interrupt.tool_call_id, name, None);
        let Some(tool) = tool_mut(&mut self.messages, &interrupt.tool_call_id) else {
            return;
        };
        if !pending(tool) {
            return;
        }
        tool.dynamic |= !already_present;
        tool.approval = Some(Approval {
            id: interrupt.id.clone(),
            reason: string(&interrupt.raw, &["message", "description", "reason"])
                .or_else(|| {
                    interrupt
                        .raw
                        .get("payload")
                        .and_then(|p| string(p, &["message", "description", "question"]))
                })
                .map(str::to_owned),
        });
        tool.decision.clone_from(&interrupt.decision);
        tool.state = match &interrupt.decision {
            None => ToolState::ApprovalRequested,
            Some(answer) if answer.approved => ToolState::ApprovalResponded,
            Some(_) => ToolState::OutputDenied,
        };
    }

    fn interrupt(&mut self, raw: &Json) {
        let Some(id) = string(raw, &["id", "interruptId"]) else {
            return;
        };
        if self.interrupts.iter().any(|entry| entry.id == id) {
            return;
        }
        let generated = || {
            let mut suffix = 0_usize;
            loop {
                let candidate = format!("ag-ui-interrupt:{id}:{suffix}");
                if !self
                    .messages
                    .iter()
                    .flat_map(ChatcnMessage::tools)
                    .any(|tool| tool.tool_call_id == candidate)
                {
                    break candidate;
                }
                suffix = suffix.saturating_add(1);
            }
        };
        let wire_id = string(raw, &["toolCallId", "tool_call_id"]);
        let tool_call_id = wire_id
            .filter(|id| {
                self.messages
                    .iter()
                    .flat_map(ChatcnMessage::tools)
                    .find(|tool| tool.tool_call_id == *id)
                    .is_none_or(|tool| pending(tool) && tool.approval.is_none())
            })
            .map_or_else(generated, str::to_owned);
        let interrupt = AgUiInterrupt {
            id: id.to_owned(),
            tool_call_id,
            raw: raw.clone(),
            decision: None,
        };
        self.attach_interrupt(&interrupt);
        self.interrupts.push(interrupt);
    }

    fn activity(&mut self, event: &Json, delta: bool) {
        let Some(id) = string(event, &["messageId"]) else {
            return;
        };
        let existing = self.messages.iter().position(|m| m.id == id);
        let previous = existing.and_then(|index| self.messages.get(index)).and_then(|m| {
            m.parts.iter().find_map(|p| match p {
                ChatcnPart::Data { name, data, .. } if name == "activity" => Some(data),
                _ => None,
            })
        });
        if existing.is_some() && previous.is_none() {
            return;
        }
        let data = if delta {
            let Some(operations) = event.get("patch").and_then(Json::as_array) else {
                return;
            };
            let Some(previous) = previous else { return };
            if let Some(kind) = string(event, &["activityType"])
                && string(previous, &["activityType"]) != Some(kind)
            {
                return;
            }
            let mut updated = previous.clone();
            let Some(content) = updated.get_mut("content") else {
                return;
            };
            let Some(next) = apply_json_patch(content, operations) else {
                return;
            };
            *content = next;
            updated
        } else {
            if previous.is_some() && event.get("replace").and_then(Json::as_bool) == Some(false) {
                return;
            }
            event.clone()
        };
        let value = data_part("activity", Some(id.to_owned()), data);
        let Some(message) = self.message(id, Role::Assistant) else {
            return;
        };
        if let Some(existing) = message.parts.iter_mut().find(|p| p.same_data(&value)) {
            *existing = value;
        } else {
            message.parts.push(value);
        }
    }

    fn subagent(&mut self, event: &Json, kind: &str) -> bool {
        if !kind.starts_with("SUBAGENT_") && string(event, &["subagentRunId", "subagentId", "subAgentId"]).is_none() {
            return false;
        }
        let Some(id) = string(event, &["subagentRunId", "subagentId", "subAgentId", "id", "runId"]) else {
            return true;
        };
        let child = self.subagents.entry(id.to_owned()).or_default();
        let mut title = string(event, &["name", "agentName"]).map(str::to_owned);
        match kind {
            "SUBAGENT_STARTED" => child.status = AdapterStatus::Running,
            "SUBAGENT_FINISHED" => {
                finish_text(&mut child.messages);
                child.status = if event.pointer("/outcome/type").and_then(Json::as_str) == Some("suspended") {
                    AdapterStatus::Interrupted
                } else {
                    AdapterStatus::Ready
                };
            }
            "SUBAGENT_ERROR" => child.fail(string(event, &["message", "error"]).unwrap_or("Subagent failed")),
            _ => {
                let mut event = event.clone();
                if let Some(object) = event.as_object_mut() {
                    object.remove("subagentRunId");
                    object.remove("subagentId");
                    object.remove("subAgentId");
                }
                child.apply(&event);
            }
        }
        let status = match child.status {
            AdapterStatus::Ready => "finished",
            AdapterStatus::Running => "running",
            AdapterStatus::Interrupted => "suspended",
            AdapterStatus::Stopped => "cancelled",
            AdapterStatus::Error => "error",
        };
        let error = child.error.clone();
        let messages: Vec<_> = child.messages.iter().map(message_json).collect();
        let assistant_id = self.assistant_id();
        let Some(parent) = self.message(&assistant_id, Role::Assistant) else {
            return true;
        };
        if title.is_none() {
            title = parent.parts.iter().find_map(|part| match part {
                ChatcnPart::Data {
                    name,
                    id: Some(key),
                    data,
                } if name == "subagent" && key == id => string(data, &["name"]).map(str::to_owned),
                _ => None,
            });
        }
        let value = data_part(
            "subagent",
            Some(id.to_owned()),
            json!({"id": id, "name": title, "status": status, "error": error, "messages": messages}),
        );
        if let Some(part) = parent.parts.iter_mut().find(|part| part.same_data(&value)) {
            *part = value;
        } else {
            parent.parts.push(value);
        }
        true
    }

    /// Apply one decoded event, including events from a plain SSE JSON parser.
    pub fn apply(&mut self, event: &Json) {
        let Some(kind) = string(event, &["type"]) else { return };
        if kind != "RUN_STARTED"
            && self
                .run_id
                .as_deref()
                .zip(string(event, &["runId"]))
                .is_some_and(|(current, event)| current != event)
        {
            return;
        }
        if matches!(self.status, AdapterStatus::Stopped | AdapterStatus::Error)
            && !matches!(
                kind,
                "RUN_STARTED" | "MESSAGES_SNAPSHOT" | "STATE_SNAPSHOT" | "STATE_DELTA"
            )
        {
            return;
        }
        if matches!(kind, "RAW" | "CUSTOM") {
            return;
        }
        if !matches!(kind, "STATE_SNAPSHOT" | "STATE_DELTA" | "MESSAGES_SNAPSHOT") && self.subagent(event, kind) {
            return;
        }
        match kind {
            "RUN_STARTED" => {
                let run = string(event, &["runId"]);
                if run.is_some() && run == self.run_id.as_deref() && self.status == AdapterStatus::Running {
                    return;
                }
                if self.interrupts.is_empty() && self.status != AdapterStatus::Interrupted {
                    self.assistant = None;
                    self.assistant_wire_id = None;
                }
                self.run_id = run.map(str::to_owned);
                self.parts.clear();
                self.text_chunk = None;
                self.tool_chunk = None;
                self.error = None;
                self.step = None;
                self.status = AdapterStatus::Running;
                let id = self.assistant_id();
                let _message = self.message(&id, Role::Assistant);
            }
            "TEXT_MESSAGE_START" | "TEXT_MESSAGE_CONTENT" | "TEXT_MESSAGE_END" | "TEXT_MESSAGE_CHUNK" => {
                self.text_event(event, kind, false)
            }
            "REASONING_START"
            | "REASONING_MESSAGE_START"
            | "REASONING_MESSAGE_CONTENT"
            | "REASONING_MESSAGE_END"
            | "REASONING_END"
            | "REASONING_MESSAGE_CHUNK" => self.text_event(event, kind, true),
            "REASONING_ENCRYPTED_VALUE" => {
                if string(event, &["subtype"]) == Some("message")
                    && let Some(id) = string(event, &["entityId"])
                    && !self.parts.contains_key(&(true, id.to_owned()))
                {
                    let marker = json!({"messageId":id});
                    self.text_event(&marker, "REASONING_END", true);
                }
            }
            "TOOL_CALL_START" | "TOOL_CALL_ARGS" | "TOOL_CALL_END" | "TOOL_CALL_CHUNK" | "TOOL_CALL_RESULT" => {
                self.tool_event(event, kind)
            }
            "RUN_FINISHED" => {
                if let Some(id) = self.tool_chunk.take()
                    && let Some(tool) = tool_mut(&mut self.messages, &id)
                    && tool.state == ToolState::InputStreaming
                {
                    complete_input(tool);
                }
                finish_text(&mut self.messages);
                self.step = None;
                let outcome = event.get("outcome").unwrap_or(&Json::Null);
                match string(outcome, &["type"]).or_else(|| outcome.as_str()) {
                    Some("cancelled" | "canceled") => stop_ag_ui_run(self),
                    Some("interrupt") => {
                        self.status = AdapterStatus::Interrupted;
                        for interrupt in outcome
                            .get("interrupts")
                            .or_else(|| event.get("interrupts"))
                            .and_then(Json::as_array)
                            .into_iter()
                            .flatten()
                        {
                            self.interrupt(interrupt);
                        }
                    }
                    _ => {
                        self.status = AdapterStatus::Ready;
                        self.interrupts.clear();
                    }
                }
            }
            "RUN_ERROR" => self.fail(string(event, &["message", "error"]).unwrap_or("Agent run failed")),
            "STATE_SNAPSHOT" => {
                if let Some(snapshot) = event.get("snapshot") {
                    self.agent_state = snapshot.clone();
                }
            }
            "STATE_DELTA" => {
                if let Some(ops) = event.get("delta").and_then(Json::as_array)
                    && let Some(next) = apply_json_patch(&self.agent_state, ops)
                {
                    self.agent_state = next;
                }
            }
            "MESSAGES_SNAPSHOT" => {
                if let Some(snapshot) = event.get("messages").and_then(Json::as_array) {
                    self.replace_snapshot(snapshot);
                    self.assistant = self
                        .messages
                        .last()
                        .filter(|m| m.role == Role::Assistant)
                        .map(|m| m.id.clone());
                    self.assistant_wire_id.clone_from(&self.assistant);
                    self.parts.clear();
                    for interrupt in self.interrupts.clone() {
                        self.attach_interrupt(&interrupt);
                    }
                }
            }
            "ACTIVITY_SNAPSHOT" | "ACTIVITY_DELTA" => self.activity(event, kind == "ACTIVITY_DELTA"),
            "STEP_STARTED" => self.step = string(event, &["stepName", "name"]).map(str::to_owned),
            "STEP_FINISHED"
                if string(event, &["stepName", "name"]).is_none_or(|name| self.step.as_deref() == Some(name)) =>
            {
                self.step = None
            }
            _ => {}
        }
    }

    fn replace_snapshot(&mut self, snapshot: &[Json]) {
        let contains_activity = snapshot.iter().any(|m| string(m, &["role"]) == Some("activity"));
        let contains_reasoning = snapshot.iter().any(|m| string(m, &["role"]) == Some("reasoning"));
        let mut messages = from_ag_ui_messages(snapshot);
        for previous in &self.messages {
            let kept: Vec<_> = previous
                .parts
                .iter()
                .filter(|part| {
                    (!contains_activity && matches!(part, ChatcnPart::Data { name, .. } if name == "activity"))
                        || (!contains_reasoning && matches!(part, ChatcnPart::Reasoning { .. }))
                })
                .cloned()
                .collect();
            if kept.is_empty() {
                continue;
            }
            if let Some(message) = messages.iter_mut().find(|m| m.id == previous.id) {
                for part in kept {
                    if !message.parts.contains(&part) {
                        message.parts.insert(0, part);
                    }
                }
            } else {
                let mut message = previous.clone();
                message.parts = kept;
                let later = self
                    .messages
                    .iter()
                    .skip_while(|m| m.id != previous.id)
                    .skip(1)
                    .find_map(|next| messages.iter().position(|m| m.id == next.id));
                if let Some(at) = later {
                    messages.insert(at, message);
                } else {
                    messages.push(message);
                }
            }
        }
        self.messages = messages;
    }

    fn fail(&mut self, error: &str) {
        finish_text(&mut self.messages);
        for part in self.messages.iter_mut().flat_map(|message| &mut message.parts) {
            if let ChatcnPart::Tool(tool) = part
                && pending(tool)
            {
                tool.state = ToolState::OutputError;
                tool.error_text = Some(error.to_owned());
            }
        }
        self.status = AdapterStatus::Error;
        self.error = Some(error.to_owned());
        self.step = None;
        self.interrupts.clear();
    }

    /// Translate one control action and apply the corresponding optimistic transcript update.
    /// The host executes a returned request against the same agent.
    pub fn command(
        &mut self,
        command: AdapterCommand,
        resume_payload: impl Fn(&Decision, &AgUiInterrupt) -> Json,
    ) -> Option<AgUiRequest> {
        match command {
            AdapterCommand::Stop if matches!(self.status, AdapterStatus::Running | AdapterStatus::Interrupted) => {
                stop_ag_ui_run(self);
                Some(AgUiRequest::Abort)
            }
            AdapterCommand::Answer { approval_id, decision } => {
                if !answer_ag_ui_interrupt(self, &approval_id, decision) {
                    return None;
                }
                let Some(resume) = to_ag_ui_resume(self, resume_payload) else {
                    return Some(AgUiRequest::Hold);
                };
                self.interrupts.clear();
                self.status = AdapterStatus::Interrupted;
                Some(AgUiRequest::Resume(resume))
            }
            AdapterCommand::Send { text, files }
                if !matches!(self.status, AdapterStatus::Running | AdapterStatus::Interrupted)
                    && (!text.trim().is_empty() || !files.is_empty()) =>
            {
                let id = unique_id(&self.messages, "ag-ui-user");
                let mut message = ChatcnMessage::new(&id, Role::User);
                let mut content = Vec::new();
                if !text.is_empty() {
                    content.push(json!({"type":"text","text":text}));
                    message.parts.push(ChatcnPart::text(text));
                }
                for file in &files {
                    let kind = file
                        .media_type
                        .split('/')
                        .next()
                        .filter(|kind| matches!(*kind, "image" | "audio" | "video"))
                        .unwrap_or("document");
                    let source = file
                        .url
                        .strip_prefix("data:")
                        .and_then(|data| data.split_once(";base64,"))
                        .map_or_else(
                            || json!({"type":"url","value":file.url,"mimeType":file.media_type}),
                            |(mime, value)| json!({"type":"data","value":value,"mimeType":mime}),
                        );
                    content.push(json!({"type":kind,"source":source,"metadata":{"filename":file.filename}}));
                    message.parts.push(file_part(file));
                }
                self.messages.push(message);
                self.status = AdapterStatus::Running;
                Some(AgUiRequest::AddMessageAndRun(
                    json!({"id":id,"role":"user","content":content}),
                ))
            }
            AdapterCommand::Regenerate { message_id } if self.status != AdapterStatus::Running => {
                let at = if let Some(id) = message_id {
                    let at = self
                        .messages
                        .iter()
                        .position(|m| m.id == id && m.role == Role::Assistant)?;
                    self.messages.get(..at)?.iter().rposition(|m| m.role == Role::User)?
                } else {
                    self.messages.iter().rposition(|m| m.role == Role::User)?
                };
                rewind_ag_ui_state(self, at.saturating_add(1));
                self.status = AdapterStatus::Running;
                Some(AgUiRequest::ReplaceHistoryAndRun(self.messages.clone()))
            }
            AdapterCommand::EditMessage { message_id, text }
                if self.status != AdapterStatus::Running && !text.trim().is_empty() =>
            {
                let at = self
                    .messages
                    .iter()
                    .position(|m| m.id == message_id && m.role == Role::User)?;
                rewind_ag_ui_state(self, at.saturating_add(1));
                let message = self.messages.get_mut(at)?;
                message.parts.retain(|part| !matches!(part, ChatcnPart::Text { .. }));
                message.parts.insert(0, ChatcnPart::text(text));
                self.status = AdapterStatus::Running;
                Some(AgUiRequest::ReplaceHistoryAndRun(self.messages.clone()))
            }
            AdapterCommand::SubmitToolOutput { tool_call_id, output } if self.status == AdapterStatus::Ready => {
                let tool = tool_mut(&mut self.messages, &tool_call_id)?;
                if !pending(tool) || !matches!(tool.state, ToolState::InputAvailable | ToolState::ApprovalResponded) {
                    return None;
                }
                let (content, error) = match output {
                    AdapterToolOutput::Value(value) => (value, None),
                    AdapterToolOutput::Error(error) => (Json::String(error.clone()), Some(error)),
                };
                result(&mut self.messages, &tool_call_id, Some(&content), error.clone());
                let run = self
                    .messages
                    .iter()
                    .rev()
                    .take_while(|m| m.role != Role::User)
                    .flat_map(ChatcnMessage::tools)
                    .all(|tool| !pending(tool));
                if run {
                    self.status = AdapterStatus::Running;
                }
                let id = unique_id(&self.messages, &format!("ag-ui-result:{tool_call_id}"));
                Some(AgUiRequest::AddToolMessage {
                    message: json!({"id":id,"role":"tool",
                    "toolCallId":tool_call_id,"content":content.as_str().map_or_else(|| content.to_string(),str::to_owned),"error":error}),
                    run,
                })
            }
            _ => None,
        }
    }
}

fn message_json(message: &ChatcnMessage) -> Json {
    let role = match message.role {
        Role::Assistant => "assistant",
        Role::User => "user",
        Role::System => "system",
    };
    let parts: Vec<_> = message.parts.iter().map(|part| match part {
        ChatcnPart::Text { text, state } | ChatcnPart::Reasoning { text, state } => {
            let kind = if matches!(part, ChatcnPart::Reasoning { .. }) { "reasoning" } else { "text" };
            json!({"type":kind,"text":text,"state":if *state == TextState::Streaming { "streaming" } else { "done" }})
        }
        ChatcnPart::Tool(tool) => json!({"type":"dynamic-tool","toolCallId":tool.tool_call_id,"toolName":tool.name,
            "state":tool.display_state().as_str(),"input":tool.input_so_far(),"output":tool.output,"errorText":tool.error_text,
            "approval":tool.approval.as_ref().map(|a| json!({"id":a.id,"reason":a.reason}))}),
        ChatcnPart::Data { name, id, data } => json!({"type":format!("data-{name}"),"id":id,"data":data}),
        ChatcnPart::File { media_type, filename, url } => json!({"type":"file","mediaType":media_type,"filename":filename,"url":url}),
        ChatcnPart::SourceUrl { source_id, url, title } => json!({"type":"source-url","sourceId":source_id,"url":url,"title":title}),
        ChatcnPart::SourceDocument { source_id, media_type, title, filename } =>
            json!({"type":"source-document","sourceId":source_id,"mediaType":media_type,"title":title,"filename":filename}),
        ChatcnPart::StepStart => json!({"type":"step-start"}),
    }).collect();
    json!({"id":message.id,"role":role,"parts":parts})
}

/// Record one answer. A second answer for the same interrupt is ignored.
pub fn answer_ag_ui_interrupt(state: &mut AgUiState, id: &str, decision: Decision) -> bool {
    if state.status != AdapterStatus::Interrupted {
        return false;
    }
    let Some(index) = state
        .interrupts
        .iter()
        .position(|item| item.id == id && item.decision.is_none())
    else {
        return false;
    };
    let Some(entry) = state.interrupts.get_mut(index) else {
        return false;
    };
    entry.decision = Some(decision);
    let entry = entry.clone();
    state.attach_interrupt(&entry);
    true
}

/// The entire resume array becomes available only once all requests have answers.
#[must_use]
pub fn to_ag_ui_resume(state: &AgUiState, payload: impl Fn(&Decision, &AgUiInterrupt) -> Json) -> Option<Json> {
    if state.interrupts.is_empty() || state.interrupts.iter().any(|item| item.decision.is_none()) {
        return None;
    }
    Some(Json::Array(
        state
            .interrupts
            .iter()
            .filter_map(|item| {
                let decision = item.decision.as_ref()?;
                Some(json!({"interruptId":item.id,"status":"resolved","payload":payload(decision,item)}))
            })
            .collect(),
    ))
}

/// The protocol's usual allow or deny payload. Persist Always scopes in the host.
#[must_use]
pub fn ag_ui_resume_payload(decision: &Decision, _interrupt: &AgUiInterrupt) -> Json {
    json!({"approved":decision.approved,"reason":decision.reason})
}

/// Close all streaming parts and cancel unfinished calls.
pub fn stop_ag_ui_run(state: &mut AgUiState) {
    finish_text(&mut state.messages);
    for part in state.messages.iter_mut().flat_map(|m| &mut m.parts) {
        if let ChatcnPart::Tool(tool) = part
            && pending(tool)
        {
            tool.cancelled = true;
        }
    }
    state.status = AdapterStatus::Stopped;
    state.step = None;
    state.interrupts.clear();
    state.parts.clear();
}

/// Keep the first `keep` messages and clear session-local cursors and approvals.
pub fn rewind_ag_ui_state(state: &mut AgUiState, keep: usize) {
    state.messages.truncate(keep);
    state.status = AdapterStatus::Ready;
    state.error = None;
    state.step = None;
    state.assistant = None;
    state.assistant_wire_id = None;
    state.parts.clear();
    state.interrupts.clear();
    state.subagents.clear();
}

fn decode_pointer(pointer: &str) -> Option<Vec<String>> {
    if pointer.is_empty() {
        return Some(Vec::new());
    }
    pointer
        .strip_prefix('/')?
        .split('/')
        .map(|token| {
            let mut output = String::new();
            let mut chars = token.chars();
            while let Some(ch) = chars.next() {
                output.push(if ch == '~' {
                    match chars.next()? {
                        '0' => '~',
                        '1' => '/',
                        _ => return None,
                    }
                } else {
                    ch
                });
            }
            Some(output)
        })
        .collect()
}

fn array_index(key: &str) -> Option<usize> {
    if key.is_empty() || (key.starts_with('0') && key.len() != 1) || !key.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    key.parse().ok()
}

fn at<'a>(mut value: &'a Json, path: &[String]) -> Option<&'a Json> {
    for key in path {
        value = match value {
            Json::Object(object) => object.get(key)?,
            Json::Array(array) => array.get(array_index(key)?)?,
            _ => return None,
        };
    }
    Some(value)
}

fn parent<'a, 'b>(mut value: &'a mut Json, path: &'b [String]) -> Option<(&'a mut Json, &'b str)> {
    let (key, parents) = path.split_last()?;
    for key in parents {
        value = match value {
            Json::Object(object) => object.get_mut(key)?,
            Json::Array(array) => array.get_mut(array_index(key)?)?,
            _ => return None,
        };
    }
    Some((value, key))
}

fn add(value: &mut Json, path: &[String], entry: Json, replace: bool) -> Option<()> {
    if path.is_empty() {
        *value = entry;
        return Some(());
    }
    let (parent, key) = parent(value, path)?;
    match parent {
        Json::Object(object) => {
            if replace && !object.contains_key(key) {
                return None;
            }
            object.insert(key.to_owned(), entry);
        }
        Json::Array(array) => {
            if replace {
                *array.get_mut(array_index(key)?)? = entry;
            } else if key == "-" {
                array.push(entry);
            } else {
                let index = array_index(key)?;
                if index > array.len() {
                    return None;
                }
                array.insert(index, entry);
            }
        }
        _ => return None,
    }
    Some(())
}

fn remove(value: &mut Json, path: &[String]) -> Option<Json> {
    if path.is_empty() {
        return Some(std::mem::take(value));
    }
    let (parent, key) = parent(value, path)?;
    match parent {
        Json::Object(object) => object.shift_remove(key),
        Json::Array(array) => {
            let index = array_index(key)?;
            (index < array.len()).then(|| array.remove(index))
        }
        _ => None,
    }
}

fn patch_equal(a: &Json, b: &Json) -> bool {
    match (a, b) {
        (Json::Number(a), Json::Number(b)) => {
            if a == b {
                true
            } else if a.is_f64() != b.is_f64() {
                let (float, integer) = if a.is_f64() { (a, b) } else { (b, a) };
                float.as_f64().is_some_and(|float| {
                    float.fract() == 0.0
                        && (float == 0.0 && integer.as_u64() == Some(0) || format!("{float:.0}") == integer.to_string())
                })
            } else {
                false
            }
        }
        (Json::Array(a), Json::Array(b)) => a.len() == b.len() && a.iter().zip(b).all(|(a, b)| patch_equal(a, b)),
        (Json::Object(a), Json::Object(b)) => {
            a.len() == b.len()
                && a.iter()
                    .all(|(key, value)| b.get(key).is_some_and(|other| patch_equal(value, other)))
        }
        _ => a == b,
    }
}

/// Apply RFC 6902 operations in order. A failed operation discards the whole candidate.
#[must_use]
pub fn apply_json_patch(document: &Json, operations: &[Json]) -> Option<Json> {
    let mut next = document.clone();
    for operation in operations {
        let path = decode_pointer(string(operation, &["path"])?)?;
        match string(operation, &["op"])? {
            "add" => add(&mut next, &path, operation.get("value")?.clone(), false)?,
            "replace" => add(&mut next, &path, operation.get("value")?.clone(), true)?,
            "remove" => {
                remove(&mut next, &path)?;
            }
            "test" if patch_equal(at(&next, &path)?, operation.get("value")?) => {}
            "copy" | "move" => {
                let from = decode_pointer(string(operation, &["from"])?)?;
                let moved = string(operation, &["op"]) == Some("move");
                if moved && path.starts_with(&from) {
                    if path != from {
                        return None;
                    }
                    at(&next, &from)?;
                    continue;
                }
                let value = if moved {
                    remove(&mut next, &from)?
                } else {
                    at(&next, &from)?.clone()
                };
                add(&mut next, &path, value, false)?;
            }
            _ => return None,
        }
    }
    Some(next)
}

impl super::overview::RuntimeState for AgUiState {
    fn event(&mut self, event: &Json) {
        self.apply(event);
    }

    fn finish(&mut self) {
        if self.status == AdapterStatus::Running {
            finish_text(&mut self.messages);
            self.status = AdapterStatus::Ready;
            self.step = None;
        }
    }

    fn fail(&mut self, error: String) {
        AgUiState::fail(self, &error);
    }
}

/// Connect a host agent to one native component instance. The host sends decoded SSE events to each run handle.
pub fn use_chatcn_ag_ui(
    initial: AgUiState,
    resume_payload: impl Fn(&Decision, &AgUiInterrupt) -> Json + 'static,
    transport: impl Fn(AgUiRequest, super::overview::AdapterRun) + 'static,
) -> super::overview::AdapterRuntime<AgUiState> {
    use super::overview::{Effect, runtime};
    runtime(
        initial,
        AdapterCapabilities {
            send: true,
            stop: true,
            regenerate: true,
            answer: true,
            submit_tool_output: true,
            edit_message: true,
        },
        move |state, action| {
            let request = state.command(action, &resume_payload)?;
            Some(match request {
                AgUiRequest::Hold => Effect::Hold,
                AgUiRequest::Abort => Effect::Stop(request),
                AgUiRequest::AddToolMessage { run: false, .. } => Effect::Notify(request),
                _ => Effect::Open(request),
            })
        },
        transport,
    )
}
