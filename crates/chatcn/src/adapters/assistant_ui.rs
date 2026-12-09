//! Message conversion and native host actions for assistant-ui threads.

use super::overview::{
    AdapterActions, AdapterCapabilities, AdapterCommand, AdapterFile, AdapterToolOutput, data_part, media_part,
    quiet_part, role, string,
};
use crate::contract::{Approval, ApprovalScope, Decision, TextState, ToolPart};
use crate::{ChatcnMessage, ChatcnPart, Json, Role, ToolState};
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Computed, Element};
use serde_json::json;
use std::{collections::HashMap, rc::Rc};

fn status(part: &Json) -> Option<&str> {
    part.get("status")
        .and_then(|status| status.as_str().or_else(|| string(status, &["type"])))
}

fn reason(part: &Json) -> Option<&str> {
    part.get("status").and_then(|status| string(status, &["reason"]))
}

fn approval_options(approval: &Json) -> impl Iterator<Item = (&str, Option<&str>)> {
    approval
        .get("options")
        .and_then(Json::as_array)
        .into_iter()
        .flatten()
        .filter_map(|option| {
            let id = option.as_str().or_else(|| string(option, &["id", "value", "type"]))?;
            Some((id, string(option, &["type", "value"])))
        })
}

fn always_option(approval: &Json) -> Option<&str> {
    approval_options(approval)
        .find_map(|(id, kind)| (id == "allow-always" || kind == Some("allow-always")).then_some(id))
}

fn tool_from_part(
    part: &Json,
    fallback_id: &str,
    message_status: Option<&str>,
    message_reason: Option<&str>,
) -> ToolPart {
    let id = string(part, &["toolCallId", "tool_call_id", "id"]).unwrap_or(fallback_id);
    let name = string(part, &["toolName", "tool_name", "name"]).unwrap_or("Tool");
    let mut tool = ToolPart::new(id, name);
    tool.dynamic = true;
    let raw_status = status(part).or(message_status);
    let cancelled = raw_status == Some("incomplete") && reason(part).or(message_reason) == Some("cancelled");
    let args = part.get("args").filter(|args| !args.is_null());
    let raw_args = string(part, &["argsText", "args_text"]);
    let complete_args = raw_args.and_then(|raw| serde_json::from_str::<Json>(raw).ok());
    let partial = raw_args.is_some() && complete_args.is_none() && raw_status == Some("running");
    if !partial {
        tool.input = complete_args.or_else(|| args.cloned());
    }
    tool.input_text = raw_args.map(str::to_owned);

    let approval = part.get("approval").filter(|a| a.is_object());
    let interrupt = part.get("interrupt").filter(|a| a.is_object());
    if let Some(approval) = approval {
        let message = string(approval, &["prompt", "reason", "description", "message"]);
        tool.approval = Some(Approval {
            id: string(approval, &["id"]).unwrap_or(id).to_owned(),
            reason: message.map(str::to_owned),
        });
        if let Some(answer) = approval.get("approved").and_then(Json::as_bool) {
            let scope = if string(approval, &["optionId", "option"])
                .is_some_and(|option| Some(option) == always_option(approval))
            {
                ApprovalScope::Always
            } else {
                ApprovalScope::Once
            };
            tool.decision = Some(if answer {
                Decision::approve(scope)
            } else {
                Decision::deny(message.map(str::to_owned))
            });
        }
    } else if let Some(interrupt) = interrupt {
        let description = interrupt.get("payload").and_then(|payload| {
            payload
                .as_str()
                .or_else(|| string(payload, &["question", "message", "description"]))
        });
        tool.approval = Some(Approval {
            id: string(interrupt, &["id"]).unwrap_or(id).to_owned(),
            reason: description.map(str::to_owned),
        });
    }

    let output = part.get("result");
    let error = part
        .get("isError")
        .or_else(|| part.get("is_error"))
        .and_then(Json::as_bool)
        == Some(true)
        || raw_status == Some("incomplete") && reason(part) == Some("error");
    let preliminary = part.get("isPreliminary").and_then(Json::as_bool) == Some(true);
    tool.output = output.cloned();
    tool.state = if tool.decision.as_ref().is_some_and(|decision| !decision.approved) {
        ToolState::OutputDenied
    } else if !preliminary && error {
        tool.error_text = part
            .get("status")
            .and_then(|status| string(status, &["error", "message"]))
            .or_else(|| output.and_then(|out| out.as_str().or_else(|| string(out, &["error", "message"]))))
            .map(str::to_owned)
            .or_else(|| Some("Tool failed".to_owned()));
        ToolState::OutputError
    } else if output.is_some() && !preliminary {
        ToolState::OutputAvailable
    } else if tool.approval.is_some() && tool.decision.is_none() && !cancelled {
        ToolState::ApprovalRequested
    } else if tool.decision.is_some() {
        ToolState::ApprovalResponded
    } else if partial || raw_status == Some("running") && tool.input.is_none() {
        ToolState::InputStreaming
    } else {
        ToolState::InputAvailable
    };
    tool.cancelled = cancelled && !tool.display_state().is_final();
    tool
}

/// Convert one tool part, for a custom native tool renderer.
#[must_use]
pub fn to_chatcn_tool_part(part: &Json) -> Option<ToolPart> {
    (string(part, &["type"]) == Some("tool-call") && string(part, &["toolCallId", "tool_call_id", "id"]).is_some())
        .then(|| tool_from_part(part, "", None, None))
}

fn source_part(part: &Json) -> Option<ChatcnPart> {
    let id = string(part, &["id", "sourceId"])?;
    let title = string(part, &["title", "name"]);
    if let Some(url) = string(part, &["url"]) {
        Some(ChatcnPart::SourceUrl {
            source_id: id.to_owned(),
            url: url.to_owned(),
            title: title.map(str::to_owned),
        })
    } else {
        Some(ChatcnPart::SourceDocument {
            source_id: id.to_owned(),
            media_type: string(part, &["mediaType", "mimeType"])
                .unwrap_or("application/octet-stream")
                .to_owned(),
            title: title.unwrap_or("Document").to_owned(),
            filename: string(part, &["filename"]).map(str::to_owned),
        })
    }
}

fn map_part(part: &Json, fallback_id: &str, message_status: Option<&str>, message_reason: Option<&str>) -> ChatcnPart {
    let kind = string(part, &["type"]).unwrap_or_default();
    let text = string(part, &["text"]).unwrap_or_default().to_owned();
    let state = if status(part).or(message_status) == Some("running") {
        TextState::Streaming
    } else {
        TextState::Done
    };
    match kind {
        "text" => ChatcnPart::Text { text, state },
        "reasoning" => ChatcnPart::Reasoning { text, state },
        "tool-call" => ChatcnPart::Tool(Box::new(tool_from_part(
            part,
            fallback_id,
            message_status,
            message_reason,
        ))),
        "source" | "source-url" | "source-document" => source_part(part).unwrap_or_else(|| quiet_part(part)),
        "image" | "file" | "audio" | "video" => media_part(part).unwrap_or_else(|| quiet_part(part)),
        "data" => data_part(
            string(part, &["name"]).unwrap_or("assistant-ui"),
            string(part, &["id"]).map(str::to_owned),
            part.get("data").cloned().unwrap_or(Json::Null),
        ),
        kind if kind.starts_with("data-") => data_part(
            kind.strip_prefix("data-").unwrap_or(kind),
            string(part, &["id"]).map(str::to_owned),
            part.get("data").cloned().unwrap_or(Json::Null),
        ),
        _ => quiet_part(part),
    }
}

/// Convert an assistant-ui snapshot including its ordered content and attachment parts.
#[must_use]
pub fn to_chatcn_message(message: &Json) -> Option<ChatcnMessage> {
    let id = string(message, &["id"])?;
    let role = role(string(message, &["role"])?)?;
    let mut result = ChatcnMessage::new(id, role);
    let state = status(message);
    let why = reason(message);
    if let Some(content) = message.get("content") {
        if let Some(text) = content.as_str() {
            result.parts.push(ChatcnPart::text(text));
        }
        let content = content.as_array();
        for (index, part) in content.into_iter().flatten().enumerate() {
            let mut fallback = format!("{id}:tool:{index}");
            while content
                .into_iter()
                .flatten()
                .any(|part| string(part, &["toolCallId", "id"]) == Some(fallback.as_str()))
            {
                fallback.push(':');
            }
            let mapped = map_part(part, &fallback, state, why);
            if let ChatcnPart::Tool(tool) = &mapped
                && let Some(existing) = result.parts.iter_mut().find(|part| {
                    part.as_tool()
                        .is_some_and(|prior| prior.tool_call_id == tool.tool_call_id)
                })
            {
                *existing = mapped;
            } else {
                result.parts.push(mapped);
            }
        }
    }
    for attachment in message
        .get("attachments")
        .and_then(Json::as_array)
        .into_iter()
        .flatten()
    {
        let Some(content) = attachment.get("content").and_then(Json::as_array) else {
            if let Some(part) = media_part(attachment) {
                result.parts.push(part);
            }
            continue;
        };
        for part in content {
            let mut mapped = map_part(part, id, None, None);
            if let ChatcnPart::File { filename, .. } = &mut mapped
                && filename.is_none()
            {
                *filename = string(attachment, &["name"]).map(str::to_owned);
            }
            result.parts.push(mapped);
        }
    }
    Some(result)
}

/// The specific assistant-ui method the host should call.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AssistantUiRequest {
    /// The append case.
    Append {
        /// The ordered wire content parts.
        content: Vec<Json>,
        /// The user message from which the new branch starts.
        source_id: Option<String>,
    },
    /// Cancel the runtime's active generation.
    CancelRun,
    /// The reload case.
    Reload {
        /// The target message ID. An optional ID can select the default target.
        message_id: String,
    },
    /// The respond to approval case.
    RespondToApproval {
        /// The target message ID. An optional ID can select the default target.
        message_id: String,
        /// The invocation ID that owns the tool result.
        tool_call_id: String,
        /// The wire object sent to the approval gate.
        response: Json,
    },
    /// The resume tool call case.
    ResumeToolCall {
        /// The target message ID. An optional ID can select the default target.
        message_id: String,
        /// The invocation ID that owns the tool result.
        tool_call_id: String,
        /// The payload returned to the paused tool.
        value: Json,
    },
    /// The add tool result case.
    AddToolResult {
        /// The target message ID. An optional ID can select the default target.
        message_id: String,
        /// The invocation ID that owns the tool result.
        tool_call_id: String,
        /// The value returned by the tool or its failure.
        output: AdapterToolOutput,
    },
}

fn outgoing_content(text: String, files: Vec<AdapterFile>) -> Vec<Json> {
    let mut content = Vec::new();
    if !text.is_empty() {
        content.push(json!({"type":"text","text":text}));
    }
    for file in files {
        if file.media_type.starts_with("image/") {
            content.push(json!({"type":"image","image":file.url,"filename":file.filename,"mimeType":file.media_type}));
        } else {
            content.push(json!({"type":"file","data":file.url,"filename":file.filename,"mimeType":file.media_type}));
        }
    }
    content
}

/// Route a control against the live message snapshot. Approval and human input use different host methods.
#[must_use]
pub fn assistant_ui_request(messages: &[Json], command: AdapterCommand) -> Option<AssistantUiRequest> {
    let busy = messages
        .last()
        .is_some_and(|message| status(message) == Some("running"));
    match command {
        AdapterCommand::Send { text, files } if !busy && (!text.trim().is_empty() || !files.is_empty()) => {
            Some(AssistantUiRequest::Append {
                content: outgoing_content(text, files),
                source_id: None,
            })
        }
        AdapterCommand::Stop => Some(AssistantUiRequest::CancelRun),
        AdapterCommand::Regenerate { message_id } => {
            let target = messages.iter().rev().find(|message| {
                string(message, &["role"]) == Some("assistant")
                    && message_id
                        .as_deref()
                        .is_none_or(|id| string(message, &["id"]) == Some(id))
            })?;
            Some(AssistantUiRequest::Reload {
                message_id: string(target, &["id"])?.to_owned(),
            })
        }
        AdapterCommand::EditMessage { message_id, text } if !busy && !text.trim().is_empty() => {
            let message = messages.iter().find(|message| {
                string(message, &["id"]) == Some(message_id.as_str()) && string(message, &["role"]) == Some("user")
            })?;
            let mut content = outgoing_content(text, Vec::new());
            content.extend(
                message
                    .get("content")
                    .and_then(Json::as_array)
                    .into_iter()
                    .flatten()
                    .filter(|part| string(part, &["type"]) != Some("text"))
                    .cloned(),
            );
            Some(AssistantUiRequest::Append {
                content,
                source_id: Some(message_id),
            })
        }
        AdapterCommand::Answer { approval_id, decision } => {
            if busy {
                return None;
            }
            let (message_id, part, tool) = pending_tool(messages, |tool| {
                tool.approval
                    .as_ref()
                    .is_some_and(|approval| approval.id == approval_id)
            })?;
            let tool_call_id = tool.tool_call_id;
            if let Some(approval) = part.get("approval").filter(|approval| approval.is_object()) {
                let option = if decision.approved && decision.scope == Some(ApprovalScope::Always) {
                    always_option(approval)
                } else {
                    None
                };
                let mut response = json!({"approved":decision.approved,"reason":decision.reason});
                if let Some(option) = option
                    && let Some(response) = response.as_object_mut()
                {
                    response.insert("optionId".to_owned(), json!(option));
                }
                Some(AssistantUiRequest::RespondToApproval {
                    message_id,
                    tool_call_id,
                    response,
                })
            } else {
                Some(AssistantUiRequest::ResumeToolCall {
                    message_id,
                    tool_call_id,
                    value: json!({"approved":decision.approved,"reason":decision.reason}),
                })
            }
        }
        AdapterCommand::SubmitToolOutput { tool_call_id, output } if !busy => {
            let (message_id, _, _) = pending_tool(messages, |tool| {
                tool.tool_call_id == tool_call_id && tool.approval.is_none()
            })?;
            Some(AssistantUiRequest::AddToolResult {
                message_id,
                tool_call_id,
                output,
            })
        }
        _ => None,
    }
}

fn pending_tool(messages: &[Json], matches: impl Fn(&ToolPart) -> bool) -> Option<(String, &Json, ToolPart)> {
    messages
        .iter()
        .rev()
        .take_while(|message| string(message, &["role"]) != Some("user"))
        .find_map(|message| {
            let id = string(message, &["id"])?;
            message
                .get("content")
                .and_then(Json::as_array)?
                .iter()
                .find_map(|part| {
                    if string(part, &["type"]) != Some("tool-call") || string(part, &["toolCallId", "id"]).is_none() {
                        return None;
                    }
                    let tool = tool_from_part(part, "", status(message), reason(message));
                    if tool.display_state().is_final() || tool.decision.is_some() || !matches(&tool) {
                        return None;
                    }
                    Some((id.to_owned(), part, tool))
                })
        })
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct PendingKey {
    message_id: String,
    tool_id: String,
    approval_id: Option<String>,
}

fn still_pending(messages: &[Json], key: &PendingKey) -> bool {
    pending_tool(messages, |tool| {
        tool.tool_call_id == key.tool_id
            && tool.approval.as_ref().map(|approval| &approval.id) == key.approval_id.as_ref()
    })
    .is_some_and(|(id, _, _)| id == key.message_id)
}

/// Build block actions inside the native thread's setup. The host supplies its current snapshot and executes requests.
pub fn use_chatcn_assistant_ui_actions(
    capabilities: AdapterCapabilities,
    messages: impl Fn() -> Vec<Json> + 'static,
    dispatch: impl Fn(AssistantUiRequest) -> bool + 'static,
) -> AdapterActions {
    let guard = crate::evals::scores_parts::OnePress::new(|| ());
    let answered = gui::Signal::new(Vec::<PendingKey>::new());
    let messages = Rc::new(messages);
    let watched = messages.clone();
    let _snapshot = gui::watch(
        move || watched(),
        move |messages, _| {
            answered.update(|keys| keys.retain(|key| still_pending(messages, key)));
        },
    );
    AdapterActions::from_dispatch(capabilities, move |command| {
        if !answered.is_alive() {
            return false;
        }
        let messages = messages();
        if !answered.is_alive() {
            return false;
        }
        answered.update(|keys| keys.retain(|key| still_pending(&messages, key)));
        let Some(request) = assistant_ui_request(&messages, command) else {
            return false;
        };
        let key = match &request {
            AssistantUiRequest::RespondToApproval {
                message_id,
                tool_call_id,
                ..
            }
            | AssistantUiRequest::ResumeToolCall {
                message_id,
                tool_call_id,
                ..
            }
            | AssistantUiRequest::AddToolResult {
                message_id,
                tool_call_id,
                ..
            } => pending_tool(&messages, |tool| &tool.tool_call_id == tool_call_id).map(|(_, _, tool)| PendingKey {
                message_id: message_id.clone(),
                tool_id: tool.tool_call_id,
                approval_id: tool.approval.map(|approval| approval.id),
            }),
            _ => None,
        };
        if key
            .as_ref()
            .is_some_and(|key| answered.with_untracked(|all| all.contains(key)))
        {
            return false;
        }
        let mut accepted = false;
        guard.run(|| {
            if let Some(key) = &key {
                answered.update(|all| all.push(key.clone()));
            }
            accepted = dispatch(request);
            if !accepted
                && answered.is_alive()
                && let Some(key) = &key
            {
                answered.update(|all| all.retain(|item| item != key));
            }
        });
        accepted
    })
}

/// A registered native renderer gets the live tool and the runtime's available actions.
pub type AssistantUiToolRenderer = Rc<dyn Fn(Computed<ToolPart>, AdapterActions) -> Element>;

/// A stable registry for tool renderers keyed by tool name.
#[derive(Clone, Default)]
pub struct AssistantUiPartComponents {
    /// Overrides keyed by the tool name supplied by the runtime.
    pub renderers: HashMap<String, AssistantUiToolRenderer>,
}

/// Build the registry once and share it among message views.
#[must_use]
pub fn create_chatcn_part_components(renderers: HashMap<String, AssistantUiToolRenderer>) -> AssistantUiPartComponents {
    AssistantUiPartComponents { renderers }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
enum PartId {
    Tool(String),
    Data(String, String),
    Position(usize),
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct NativePart {
    key: (String, PartId),
    component: ChatcnPart,
}

impl AssistantUiPartComponents {
    /// Render a changing assistant-ui message through registered and ordinary chatcn parts.
    #[must_use]
    pub fn render<M>(&self, message: impl IntoValue<Json, M>, actions: AdapterActions) -> Element {
        let source = message.into_value();
        let renderers = Rc::new(self.renderers.clone());
        gui::component::once::component(move || {
            let source = source.clone();
            let renderers = renderers.clone();
            let actions = actions.clone();
            let mapped = Computed::new(move || to_chatcn_message(&crate::read(&source)));
            gui::div()
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .gap(8.0)
                .child(gui::component::each(
                    move || {
                        mapped.with(|message| {
                            message.as_ref().map_or_else(Vec::new, |message| {
                                let mut rows: Vec<NativePart> = Vec::new();
                                for (index, component) in message.parts.iter().enumerate() {
                                    let key = match component {
                                        ChatcnPart::Tool(tool) => PartId::Tool(tool.tool_call_id.clone()),
                                        ChatcnPart::Data { name, id: Some(id), .. } => {
                                            PartId::Data(name.clone(), id.clone())
                                        }
                                        _ => PartId::Position(index),
                                    };
                                    let row = NativePart {
                                        key: (message.id.clone(), key),
                                        component: component.clone(),
                                    };
                                    if let Some(position) = rows.iter_mut().find(|p| p.key == row.key) {
                                        *position = row;
                                    } else {
                                        rows.push(row);
                                    }
                                }
                                rows
                            })
                        })
                    },
                    |row| row.key.clone(),
                    move |row| {
                        let name = move || row.with_item(|item| item.component.as_tool().map(|tool| tool.name.clone()));
                        let renderers = renderers.clone();
                        let actions = actions.clone();
                        gui::component::dynamic_view(name, move |name| {
                            if let Some(renderer) = name.as_ref().and_then(|name| renderers.get(name)) {
                                return renderer(
                                    Computed::new(move || {
                                        row.with_item(|item| item.component.as_tool().cloned().unwrap_or_default())
                                    }),
                                    actions.clone(),
                                );
                            }
                            let props = crate::conversation::MessagePartsProps::new(move || {
                                let (id, role) = mapped.with(|message| {
                                    message
                                        .as_ref()
                                        .map_or_else(|| (String::new(), Role::Assistant), |m| (m.id.clone(), m.role))
                                });
                                ChatcnMessage::new(id, role).part(row.with_item(|item| item.component.clone()))
                            })
                            .render_text(|text, streaming| {
                                crate::content::markdown(
                                    crate::content::MarkdownProps::default()
                                        .text(move || text.get())
                                        .streaming(move || streaming.get()),
                                )
                            })
                            .tool_props({
                                let actions = actions.clone();
                                move |_, props| super::overview::tool_actions(props, &actions)
                            });
                            crate::conversation::message_parts(props)
                        })
                    },
                ))
        })
        .into_element()
    }
}
