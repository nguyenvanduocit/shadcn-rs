//! The export helpers behind [`export_menu`](crate::conversation::export_menu): a conversation as Markdown, as
//! lossless JSON (read back with [`from_json`]), as print HTML, and the file name for each. Unknown or empty parts
//! are skipped, never fatal.

use crate::Json;
use crate::contract::{
    Approval, ApprovalScope, ChatcnMessage, ChatcnPart, Decision, Role, TextState, ToolPart, ToolState,
};

/// How tool calls are written in Markdown.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum ExportTools {
    /// One line per call: Used `edit_file` on `src/a.ts`, done.
    #[default]
    Summary,
    /// Left out.
    Omit,
}

/// What an export includes.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct ExportOptions {
    /// The heading, print title and file names.
    pub title: Option<String>,
    /// Keep the model's reasoning.
    pub include_reasoning: bool,
    /// Keep system messages.
    pub include_system: bool,
    /// How tool calls are written.
    pub tools: ExportTools,
    /// The names authors go by: user, assistant, system.
    pub role_labels: [String; 3],
}

impl Default for ExportOptions {
    fn default() -> Self {
        Self {
            title: None,
            include_reasoning: false,
            include_system: false,
            tools: ExportTools::Summary,
            role_labels: ["You".to_owned(), "Assistant".to_owned(), "System".to_owned()],
        }
    }
}

impl ExportOptions {
    setters!(
        title: Option<String>,
        include_reasoning: bool,
        include_system: bool,
        tools: ExportTools,
        role_labels: [String; 3],
    );

    fn label(&self, role: Role) -> &str {
        let [user, assistant, system] = &self.role_labels;
        match role {
            Role::User => user,
            Role::Assistant => assistant,
            Role::System => system,
        }
    }
}

/// The most telling argument of a tool call: a path, a file, a query, a URL or a command.
fn tool_target(t: &ToolPart) -> Option<String> {
    let input = t.input_so_far()?;
    [
        "path",
        "file",
        "file_path",
        "filename",
        "query",
        "url",
        "command",
        "name",
    ]
    .iter()
    .find_map(|k| input.get(*k).and_then(Json::as_str).map(str::to_owned))
}

/// One line for a tool call: Used `edit_file` on `src/a.ts`, done.
#[must_use]
pub fn tool_summary(t: &ToolPart) -> String {
    let how = match t.state {
        ToolState::OutputAvailable => "done",
        ToolState::OutputError => "failed",
        ToolState::OutputDenied => "denied",
        ToolState::ApprovalRequested => "waiting for approval",
        _ if t.cancelled => "cancelled",
        _ => "running",
    };
    match tool_target(t) {
        Some(target) => format!("Used `{}` on `{target}`, {how}.", t.name),
        None => format!("Used `{}`, {how}.", t.name),
    }
}

/// `text` as written, less only the blank lines before it and the whitespace after it: the first line keeps its
/// indentation, so indented code stays code.
fn verbatim(text: &str) -> &str {
    let mut start = 0_usize;
    for line in text.split_inclusive('\n') {
        if !line.trim().is_empty() {
            break;
        }
        start = start.saturating_add(line.len());
    }
    text.get(start..).unwrap_or(text).trim_end()
}

/// The conversation as Markdown: the title as a heading, each author in bold, turns separated by a rule, tool calls
/// as one line each, reasoning only when asked.
#[must_use]
pub fn to_markdown(messages: &[ChatcnMessage], options: &ExportOptions) -> String {
    let mut out = String::new();
    if let Some(t) = options.title.as_deref().filter(|t| !t.is_empty()) {
        out.push_str(&format!("# {t}\n\n"));
    }
    let mut turns = Vec::new();
    for m in messages {
        if m.role == Role::System && !options.include_system {
            continue;
        }
        let mut blocks = Vec::new();
        for p in &m.parts {
            match p {
                ChatcnPart::Text { text, .. } if !text.trim().is_empty() => blocks.push(verbatim(text).to_owned()),
                ChatcnPart::Reasoning { text, .. } if options.include_reasoning && !text.trim().is_empty() => {
                    let quoted: Vec<String> = verbatim(text).lines().map(|l| format!("> {l}")).collect();
                    blocks.push(format!("> *Reasoning*\n>\n{}", quoted.join("\n")));
                }
                ChatcnPart::Tool(t) if options.tools == ExportTools::Summary => blocks.push(tool_summary(t)),
                ChatcnPart::SourceUrl { url, title, .. } => {
                    blocks.push(format!("[{}]({url})", title.clone().unwrap_or_else(|| url.clone())));
                }
                ChatcnPart::File { filename, url, .. } => {
                    blocks.push(format!(
                        "[{}]({url})",
                        filename.clone().unwrap_or_else(|| "File".to_owned())
                    ));
                }
                _ => {}
            }
        }
        if blocks.is_empty() {
            continue;
        }
        turns.push(format!("**{}**\n\n{}", options.label(m.role), blocks.join("\n\n")));
    }
    out.push_str(&turns.join("\n\n---\n\n"));
    out.push('\n');
    out
}

fn role_name(r: Role) -> &'static str {
    match r {
        Role::User => "user",
        Role::Assistant => "assistant",
        Role::System => "system",
    }
}

fn state_name(s: ToolState) -> &'static str {
    match s {
        ToolState::InputStreaming => "input-streaming",
        ToolState::InputAvailable => "input-available",
        ToolState::ApprovalRequested => "approval-requested",
        ToolState::ApprovalResponded => "approval-responded",
        ToolState::OutputAvailable => "output-available",
        ToolState::OutputError => "output-error",
        ToolState::OutputDenied => "output-denied",
    }
}

fn text_state(s: TextState) -> &'static str {
    match s {
        TextState::Streaming => "streaming",
        TextState::Done => "done",
    }
}

fn part_json(p: &ChatcnPart) -> Json {
    use serde_json::json;
    match p {
        ChatcnPart::Text { text, state } => json!({ "type": "text", "text": text, "state": text_state(*state) }),
        ChatcnPart::Reasoning { text, state } => {
            json!({ "type": "reasoning", "text": text, "state": text_state(*state) })
        }
        ChatcnPart::Tool(t) => {
            let mut v = json!({
                "type": if t.dynamic { "dynamic-tool".to_owned() } else { format!("tool-{}", t.name) },
                "toolName": t.name,
                "toolCallId": t.tool_call_id,
                "state": state_name(t.state),
            });
            if let Some(o) = v.as_object_mut() {
                if let Some(i) = &t.input {
                    o.insert("input".into(), i.clone());
                }
                if let Some(i) = &t.input_text {
                    o.insert("inputText".into(), Json::from(i.clone()));
                }
                if let Some(i) = &t.output {
                    o.insert("output".into(), i.clone());
                }
                if let Some(e) = &t.error_text {
                    o.insert("errorText".into(), Json::from(e.clone()));
                }
                if let Some(a) = &t.approval {
                    o.insert("approval".into(), json!({ "id": a.id, "reason": a.reason }));
                }
                if let Some(d) = &t.decision {
                    let scope = d.scope.map(|s| match s {
                        ApprovalScope::Once => "once",
                        ApprovalScope::Always => "always",
                    });
                    o.insert(
                        "decision".into(),
                        json!({ "approved": d.approved, "scope": scope, "reason": d.reason }),
                    );
                }
                if t.cancelled {
                    o.insert("cancelled".into(), Json::Bool(true));
                }
            }
            v
        }
        ChatcnPart::SourceUrl { source_id, url, title } => {
            json!({ "type": "source-url", "sourceId": source_id, "url": url, "title": title })
        }
        ChatcnPart::SourceDocument {
            source_id,
            media_type,
            title,
            filename,
        } => json!({
            "type": "source-document", "sourceId": source_id, "mediaType": media_type, "title": title,
            "filename": filename,
        }),
        ChatcnPart::File {
            media_type,
            filename,
            url,
        } => json!({ "type": "file", "mediaType": media_type, "filename": filename, "url": url }),
        ChatcnPart::StepStart => json!({ "type": "step-start" }),
        ChatcnPart::Data { name, id, data } => json!({ "type": format!("data-{name}"), "id": id, "data": data }),
    }
}

/// The conversation as JSON (AI SDK message shape, pretty printed); [`from_json`] reads it back.
#[must_use]
pub fn to_json(messages: &[ChatcnMessage]) -> String {
    let v = Json::Array(
        messages
            .iter()
            .map(|m| {
                serde_json::json!({
                    "id": m.id,
                    "role": role_name(m.role),
                    "parts": m.parts.iter().map(part_json).collect::<Vec<_>>(),
                })
            })
            .collect(),
    );
    serde_json::to_string_pretty(&v).unwrap_or_default()
}

fn s(v: &Json, k: &str) -> Option<String> {
    v.get(k).and_then(Json::as_str).map(str::to_owned)
}

fn read_text_state(v: &Json) -> TextState {
    if s(v, "state").as_deref() == Some("streaming") {
        TextState::Streaming
    } else {
        TextState::Done
    }
}

fn read_part(v: &Json) -> Option<ChatcnPart> {
    let kind = s(v, "type")?;
    Some(match kind.as_str() {
        "text" => ChatcnPart::Text {
            text: s(v, "text")?,
            state: read_text_state(v),
        },
        "reasoning" => ChatcnPart::Reasoning {
            text: s(v, "text")?,
            state: read_text_state(v),
        },
        "source-url" => ChatcnPart::SourceUrl {
            source_id: s(v, "sourceId").unwrap_or_default(),
            url: s(v, "url")?,
            title: s(v, "title"),
        },
        "source-document" => ChatcnPart::SourceDocument {
            source_id: s(v, "sourceId").unwrap_or_default(),
            media_type: s(v, "mediaType").unwrap_or_default(),
            title: s(v, "title").unwrap_or_default(),
            filename: s(v, "filename"),
        },
        "file" => ChatcnPart::File {
            media_type: s(v, "mediaType").unwrap_or_default(),
            filename: s(v, "filename"),
            url: s(v, "url")?,
        },
        "step-start" => ChatcnPart::StepStart,
        // Exactly the one prefix the encoder adds: a part named `data-chart` is written `data-data-chart`.
        k if k.starts_with("data-") => ChatcnPart::Data {
            name: k.strip_prefix("data-").unwrap_or(k).to_owned(),
            id: s(v, "id"),
            data: v.get("data").cloned().unwrap_or(Json::Null),
        },
        k if k.starts_with("tool-") || k == "dynamic-tool" => {
            let state = match s(v, "state").as_deref() {
                Some("input-available") => ToolState::InputAvailable,
                Some("approval-requested") => ToolState::ApprovalRequested,
                Some("approval-responded") => ToolState::ApprovalResponded,
                Some("output-available") => ToolState::OutputAvailable,
                Some("output-error") => ToolState::OutputError,
                Some("output-denied") => ToolState::OutputDenied,
                _ => ToolState::InputStreaming,
            };
            let name = s(v, "toolName").unwrap_or_else(|| k.trim_start_matches("tool-").to_owned());
            let mut t = ToolPart::new(s(v, "toolCallId").unwrap_or_default(), name);
            t.dynamic = k == "dynamic-tool";
            t.state = state;
            t.input = v.get("input").cloned();
            t.input_text = s(v, "inputText");
            t.output = v.get("output").cloned();
            t.error_text = s(v, "errorText");
            t.approval = v.get("approval").and_then(|a| {
                let ap = Approval::new(s(a, "id")?);
                Some(match s(a, "reason") {
                    Some(r) => ap.reason(r),
                    None => ap,
                })
            });
            // Field by field, as written: the constructors normalise (a blank reason), which would not round-trip.
            t.decision = v.get("decision").map(|d| {
                let mut dec = Decision::deny(None);
                dec.approved = d.get("approved").and_then(Json::as_bool).unwrap_or(false);
                dec.scope = match s(d, "scope").as_deref() {
                    Some("always") => Some(ApprovalScope::Always),
                    Some(_) => Some(ApprovalScope::Once),
                    None => None,
                };
                dec.reason = s(d, "reason");
                dec
            });
            t.cancelled = v.get("cancelled").and_then(Json::as_bool).unwrap_or(false);
            ChatcnPart::Tool(Box::new(t))
        }
        _ => return None,
    })
}

/// Messages from [`to_json`]'s text; parts it does not know are skipped, and `None` when the text is not a list of
/// messages.
#[must_use]
pub fn from_json(text: &str) -> Option<Vec<ChatcnMessage>> {
    let v: Json = serde_json::from_str(text).ok()?;
    Some(
        v.as_array()?
            .iter()
            .filter_map(|m| {
                let role = match s(m, "role")?.as_str() {
                    "user" => Role::User,
                    "system" => Role::System,
                    _ => Role::Assistant,
                };
                let mut msg = ChatcnMessage::new(s(m, "id").unwrap_or_default(), role);
                msg.parts = m
                    .get("parts")
                    .and_then(Json::as_array)
                    .map(|ps| ps.iter().filter_map(read_part).collect())
                    .unwrap_or_default();
                Some(msg)
            })
            .collect(),
    )
}

fn escape_html(t: &str) -> String {
    t.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

/// The conversation as a printable HTML page: only the conversation, with the title, authors and text.
#[must_use]
pub fn to_print_html(messages: &[ChatcnMessage], options: &ExportOptions) -> String {
    let title = escape_html(options.title.as_deref().unwrap_or("Conversation"));
    let mut body = String::new();
    for m in messages {
        if m.role == Role::System && !options.include_system {
            continue;
        }
        let mut paras = String::new();
        for p in &m.parts {
            match p {
                ChatcnPart::Text { text, .. } if !text.trim().is_empty() => {
                    paras.push_str(&format!("<p>{}</p>", escape_html(text.trim()).replace('\n', "<br>")));
                }
                ChatcnPart::Reasoning { text, .. } if options.include_reasoning => {
                    paras.push_str(&format!("<blockquote>{}</blockquote>", escape_html(text.trim())));
                }
                ChatcnPart::Tool(t) if options.tools == ExportTools::Summary => {
                    paras.push_str(&format!("<p class=\"tool\">{}</p>", escape_html(&tool_summary(t))));
                }
                _ => {}
            }
        }
        if !paras.is_empty() {
            body.push_str(&format!(
                "<section><h2>{}</h2>{paras}</section>",
                escape_html(options.label(m.role))
            ));
        }
    }
    format!(
        "<!doctype html><html><head><meta charset=\"utf-8\"><title>{title}</title><style>body{{font:15px/1.6 \
         system-ui;max-width:42rem;margin:2rem auto}}h2{{font-size:13px}}section{{border-top:1px solid \
         #ddd;padding:12px 0}}</style></head><body><h1>{title}</h1>{body}</body></html>"
    )
}

/// A file name for `title` with extension `ext`: lower case words joined by hyphens, "conversation" when empty.
#[must_use]
pub fn export_filename(title: &str, ext: &str) -> String {
    let words: Vec<String> = title
        .split(|ch: char| !ch.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(str::to_lowercase)
        .collect();
    let stem = if words.is_empty() {
        "conversation".to_owned()
    } else {
        words.join("-")
    };
    format!("{stem}.{ext}")
}
