//! The data contract: one message shape every chatcn element reads, structurally the AI SDK's `UIMessage` and its
//! parts, so an app holding AI SDK messages maps them one to one. Tool input and output and data parts are
//! [`Json`]; tool input that is still streaming is read by [`parse_partial_json`].
//!
//! Elements take plain props. Use these types where an element renders whole messages or parts
//! (`ToolCallProps::from_part` in `agents::tool_call`), and [`crate::stream`] plays scripts of them.

use crate::Json;

/// Who wrote a message.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Role {
    /// Instructions to the model, usually hidden.
    System,
    /// The person using the app.
    User,
    /// The model or agent.
    Assistant,
}

/// A message: an id, its author and its parts in the order they arrived.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChatcnMessage {
    /// Unique within the conversation; the key a list renders the message under.
    pub id: String,
    /// Who wrote it.
    pub role: Role,
    /// The parts, in arrival order.
    pub parts: Vec<ChatcnPart>,
}

impl ChatcnMessage {
    /// A message with no parts yet.
    #[must_use]
    pub fn new(id: impl Into<String>, role: Role) -> Self {
        Self {
            id: id.into(),
            role,
            parts: Vec::new(),
        }
    }

    /// With `part` appended.
    #[must_use]
    pub fn part(mut self, part: ChatcnPart) -> Self {
        self.parts.push(part);
        self
    }

    /// The text of its text parts, joined.
    #[must_use]
    pub fn text(&self) -> String {
        self.parts
            .iter()
            .filter_map(|p| match p {
                ChatcnPart::Text { text, .. } => Some(text.as_str()),
                _ => None,
            })
            .collect()
    }

    /// Its tool parts, in order.
    pub fn tools(&self) -> impl Iterator<Item = &ToolPart> {
        self.parts.iter().filter_map(ChatcnPart::as_tool)
    }
}

/// Whether a text or reasoning part is still arriving.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum TextState {
    /// Deltas are still arriving.
    Streaming,
    /// Complete.
    #[default]
    Done,
}

/// One part of a message (AI SDK's `UIMessagePart`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ChatcnPart {
    /// Answer text (`text`).
    Text {
        /// The text so far.
        text: String,
        /// Whether more is coming.
        state: TextState,
    },
    /// The model's visible reasoning (`reasoning`).
    Reasoning {
        /// The reasoning so far.
        text: String,
        /// Whether more is coming.
        state: TextState,
    },
    /// A tool call, static (`tool-<name>`) or dynamic (`dynamic-tool`); boxed, as it is many times the size of the
    /// other parts.
    Tool(Box<ToolPart>),
    /// A web source (`source-url`).
    SourceUrl {
        /// The source's id, which citations point at.
        source_id: String,
        /// Its address.
        url: String,
        /// Its title, when known.
        title: Option<String>,
    },
    /// A document source (`source-document`).
    SourceDocument {
        /// The source's id, which citations point at.
        source_id: String,
        /// Its media type (`application/pdf`).
        media_type: String,
        /// Its title.
        title: String,
        /// Its file name, when known.
        filename: Option<String>,
    },
    /// A file the message carries (`file`).
    File {
        /// Its media type (`image/png`).
        media_type: String,
        /// Its file name, when known.
        filename: Option<String>,
        /// Where its bytes are (a URL or a data URL).
        url: String,
    },
    /// The start of an agent step (`step-start`): elements draw a boundary.
    StepStart,
    /// App data (`data-<name>`).
    Data {
        /// The name after `data-`.
        name: String,
        /// An id that later parts of the same name replace, when given.
        id: Option<String>,
        /// The payload.
        data: Json,
    },
}

impl ChatcnPart {
    /// A finished text part.
    #[must_use]
    pub fn text(text: impl Into<String>) -> Self {
        Self::Text {
            text: text.into(),
            state: TextState::Done,
        }
    }

    /// A finished reasoning part.
    #[must_use]
    pub fn reasoning(text: impl Into<String>) -> Self {
        Self::Reasoning {
            text: text.into(),
            state: TextState::Done,
        }
    }

    /// The tool call this part is, if it is one.
    #[must_use]
    pub fn as_tool(&self) -> Option<&ToolPart> {
        match self {
            Self::Tool(t) => Some(t),
            _ => None,
        }
    }

    /// Whether it is still arriving: streaming text or reasoning, or a tool that has not finished.
    #[must_use]
    pub fn is_streaming(&self) -> bool {
        match self {
            Self::Text { state, .. } | Self::Reasoning { state, .. } => *state == TextState::Streaming,
            Self::Tool(t) => !t.display_state().is_final(),
            _ => false,
        }
    }

    /// Whether `other` is a later version of this data part: both are data parts with the same name and the same
    /// id. A message keeps one part per such identity, and a later one replaces it where it stands. A data part
    /// without an id has no identity and is never replaced.
    #[must_use]
    pub fn same_data(&self, other: &Self) -> bool {
        match (self, other) {
            (
                Self::Data {
                    name: a, id: Some(x), ..
                },
                Self::Data {
                    name: b, id: Some(y), ..
                },
            ) => a == b && x == y,
            _ => false,
        }
    }
}

/// Whether `part` is a tool call (AI SDK's `isToolUIPart`), for `parts.iter().filter(is_tool_part)`.
#[must_use]
pub fn is_tool_part(part: &&ChatcnPart) -> bool {
    matches!(part, ChatcnPart::Tool(_))
}

/// Where a tool call is in its life (AI SDK's tool part `state`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum ToolState {
    /// The model is still writing the arguments.
    #[default]
    InputStreaming,
    /// The arguments are complete; the tool runs.
    InputAvailable,
    /// The tool waits for the user's approval.
    ApprovalRequested,
    /// The user answered; an approved tool runs.
    ApprovalResponded,
    /// The tool returned.
    OutputAvailable,
    /// The tool failed.
    OutputError,
    /// The user denied it.
    OutputDenied,
}

/// What an element shows for a tool call: [`ToolState`] and `Cancelled`, a call that will not finish because the
/// response stopped. UI only.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum ToolDisplayState {
    /// The model is still writing the arguments.
    #[default]
    InputStreaming,
    /// The arguments are complete; the tool runs.
    InputAvailable,
    /// The tool waits for the user's approval.
    ApprovalRequested,
    /// The user answered; an approved tool runs.
    ApprovalResponded,
    /// The tool returned.
    OutputAvailable,
    /// The tool failed.
    OutputError,
    /// The user denied it.
    OutputDenied,
    /// The response stopped before it finished.
    Cancelled,
}

impl ToolDisplayState {
    /// Every display state, in life order.
    pub const ALL: [Self; 8] = [
        Self::InputStreaming,
        Self::InputAvailable,
        Self::ApprovalRequested,
        Self::ApprovalResponded,
        Self::OutputAvailable,
        Self::OutputError,
        Self::OutputDenied,
        Self::Cancelled,
    ];

    /// Whether nothing more happens to the call.
    #[must_use]
    pub const fn is_final(self) -> bool {
        matches!(
            self,
            Self::OutputAvailable | Self::OutputError | Self::OutputDenied | Self::Cancelled
        )
    }

    /// Whether the tool is working: its input arrives or it runs.
    #[must_use]
    pub const fn is_running(self) -> bool {
        matches!(
            self,
            Self::InputStreaming | Self::InputAvailable | Self::ApprovalResponded
        )
    }

    /// The contract's name for it (`"input-streaming"`, …, `"cancelled"`).
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::InputStreaming => "input-streaming",
            Self::InputAvailable => "input-available",
            Self::ApprovalRequested => "approval-requested",
            Self::ApprovalResponded => "approval-responded",
            Self::OutputAvailable => "output-available",
            Self::OutputError => "output-error",
            Self::OutputDenied => "output-denied",
            Self::Cancelled => "cancelled",
        }
    }
}

impl From<ToolState> for ToolDisplayState {
    fn from(state: ToolState) -> Self {
        match state {
            ToolState::InputStreaming => Self::InputStreaming,
            ToolState::InputAvailable => Self::InputAvailable,
            ToolState::ApprovalRequested => Self::ApprovalRequested,
            ToolState::ApprovalResponded => Self::ApprovalResponded,
            ToolState::OutputAvailable => Self::OutputAvailable,
            ToolState::OutputError => Self::OutputError,
            ToolState::OutputDenied => Self::OutputDenied,
        }
    }
}

/// How long an approval holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum ApprovalScope {
    /// This call only.
    #[default]
    Once,
    /// This tool from now on.
    Always,
}

/// An approval the tool asks for.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct Approval {
    /// The id the answer is sent back under.
    pub id: String,
    /// Why the agent wants to run it.
    pub reason: Option<String>,
}

impl Approval {
    /// An approval under `id`, with no reason.
    #[must_use]
    pub fn new(id: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            reason: None,
        }
    }

    /// With the agent's reason.
    #[must_use]
    pub fn reason(mut self, reason: impl Into<String>) -> Self {
        self.reason = Some(reason.into());
        self
    }
}

/// The user's answer to an approval.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Decision {
    /// Allowed or denied.
    pub approved: bool,
    /// For an allowed call, how long it holds.
    pub scope: Option<ApprovalScope>,
    /// For a denied call, what the user told the agent to do instead.
    pub reason: Option<String>,
}

impl Decision {
    /// Allow, for `scope`.
    #[must_use]
    pub fn approve(scope: ApprovalScope) -> Self {
        Self {
            approved: true,
            scope: Some(scope),
            reason: None,
        }
    }

    /// Deny, with the user's note when there is one.
    #[must_use]
    pub fn deny(reason: Option<String>) -> Self {
        Self {
            approved: false,
            scope: None,
            reason: reason.filter(|r| !r.trim().is_empty()),
        }
    }
}

/// A tool call part: its name, state, input (whole or still streaming), output or error, and the approval.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct ToolPart {
    /// The call's id.
    pub tool_call_id: String,
    /// The tool's name (`edit_file`).
    pub name: String,
    /// A tool the app did not declare ahead (`dynamic-tool`).
    pub dynamic: bool,
    /// Where the call is.
    pub state: ToolState,
    /// The arguments: whole once [`ToolState::InputAvailable`], else what [`Self::input_text`] parses to so far.
    pub input: Option<Json>,
    /// The raw arguments while they stream.
    pub input_text: Option<String>,
    /// What the tool returned.
    pub output: Option<Json>,
    /// Why it failed.
    pub error_text: Option<String>,
    /// The approval it asks for.
    pub approval: Option<Approval>,
    /// The user's answer to it.
    pub decision: Option<Decision>,
    /// UI only, not in the AI SDK: the response stopped before the call finished.
    pub cancelled: bool,
}

impl ToolPart {
    /// A call to `name` under `id`, its input streaming.
    #[must_use]
    pub fn new(id: impl Into<String>, name: impl Into<String>) -> Self {
        Self {
            tool_call_id: id.into(),
            name: name.into(),
            ..Self::default()
        }
    }

    /// What an element shows: [`Self::state`], or `Cancelled` once a call that had not finished was stopped.
    #[must_use]
    pub fn display_state(&self) -> ToolDisplayState {
        let state = ToolDisplayState::from(self.state);
        if self.cancelled && !state.is_final() {
            ToolDisplayState::Cancelled
        } else {
            state
        }
    }

    /// The input as far as it is known: the whole input, else the streamed text parsed tolerantly.
    #[must_use]
    pub fn input_so_far(&self) -> Option<Json> {
        self.input
            .clone()
            .or_else(|| self.input_text.as_deref().and_then(parse_partial_json))
    }
}

/// Parse JSON that may be cut off anywhere, as tool arguments are while they stream: an open string is closed,
/// a dangling key gets `null`, a cut literal or number is dropped, and open objects and arrays are closed.
/// `None` when nothing parses (an empty text).
///
/// ```
/// let v = chatcn::contract::parse_partial_json(r#"{"path": "src/ap"#).unwrap();
/// assert_eq!(v["path"], "src/ap");
/// ```
#[must_use]
pub fn parse_partial_json(text: &str) -> Option<Json> {
    if let Ok(v) = serde_json::from_str(text) {
        return Some(v);
    }
    // One scan: where each cut may fall (after an opener or a colon, before a comma), outside strings.
    let mut cuts = Vec::new();
    let mut in_string = false;
    let mut escaped = false;
    for (i, c) in text.char_indices() {
        if in_string {
            match (escaped, c) {
                (true, _) => escaped = false,
                (false, '\\') => escaped = true,
                (false, '"') => in_string = false,
                _ => {}
            }
            continue;
        }
        match c {
            '"' => in_string = true,
            '{' | '[' | ':' => cuts.push(i.saturating_add(1)),
            ',' => cuts.push(i),
            _ => {}
        }
    }
    if let Some(v) = close(text) {
        return Some(v);
    }
    cuts.iter().rev().find_map(|&cut| text.get(..cut).and_then(close))
}

/// `prefix` with its open string, dangling key and open containers closed, parsed.
fn close(prefix: &str) -> Option<Json> {
    let mut stack = Vec::new();
    let mut in_string = false;
    let mut escaped = false;
    // The open string's tail that cannot stand yet, from this byte: a backslash, a `\u` with fewer than four hex
    // digits, or a whole high surrogate (`\ud83d`) still waiting for the low half it pairs with.
    let mut unfinished: Option<usize> = None;
    // Inside a `\u` escape: where its backslash is and how many hex digits it has so far.
    let mut unicode: Option<(usize, u8)> = None;
    for (i, c) in prefix.char_indices() {
        if in_string {
            if let Some((at, digits)) = unicode {
                let digits = digits.saturating_add(1);
                if digits < 4 {
                    unicode = Some((at, digits));
                    continue;
                }
                unicode = None;
                // A complete escape: a high surrogate still waits for its pair; anything else stands, and a low
                // surrogate completes the pair before it.
                let hex = prefix.get(at.saturating_add(2)..=i).unwrap_or_default();
                let high = u16::from_str_radix(hex, 16).is_ok_and(|v| (0xD800..0xDC00).contains(&v));
                if high {
                    unfinished = Some(at);
                } else {
                    unfinished = None;
                }
                continue;
            }
            match (escaped, c) {
                (true, 'u') => {
                    escaped = false;
                    unicode = Some((i.saturating_sub(1), 0));
                    unfinished = unfinished.or(Some(i.saturating_sub(1)));
                }
                (true, _) => {
                    escaped = false;
                    unfinished = None;
                }
                (false, '\\') => {
                    escaped = true;
                    unfinished = unfinished.or(Some(i));
                }
                (false, '"') => {
                    in_string = false;
                    unfinished = None;
                }
                _ => unfinished = None,
            }
            continue;
        }
        match c {
            '"' => in_string = true,
            '{' => stack.push('}'),
            '[' => stack.push(']'),
            '}' | ']' => {
                stack.pop();
            }
            _ => {}
        }
    }
    let mut out = String::with_capacity(prefix.len().saturating_add(stack.len()).saturating_add(6));
    if in_string {
        out.push_str(prefix.get(..unfinished.unwrap_or(prefix.len())).unwrap_or(prefix));
        out.push('"');
    } else {
        out.push_str(prefix);
    }
    let trimmed = out.trim_end().trim_end_matches(',').trim_end().len();
    out.truncate(trimmed);
    if out.ends_with(':') {
        out.push_str("null");
    }
    while let Some(closer) = stack.pop() {
        out.push(closer);
    }
    serde_json::from_str(&out).ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn partial_json_drops_an_unfinished_unicode_escape_and_keeps_the_text_before_it() {
        for cut in [
            r#"{"path":"src/\u"#,
            r#"{"path":"src/\u0"#,
            r#"{"path":"src/\u00"#,
            r#"{"path":"src/\u004"#,
        ] {
            assert_eq!(parse_partial_json(cut), Some(json!({ "path": "src/" })), "{cut}");
        }
        assert_eq!(
            parse_partial_json(r#"{"path":"src/A"#),
            Some(json!({ "path": "src/A" })),
            "a whole escape stays"
        );
        assert_eq!(
            parse_partial_json(r#"{"face":"ok \ud83d"#),
            Some(json!({ "face": "ok " })),
            "half of a surrogate pair waits for its other half"
        );
        assert_eq!(
            parse_partial_json(r#"{"face":"ok \ud83d\ude0"#),
            Some(json!({ "face": "ok " })),
        );
        assert_eq!(
            parse_partial_json(r#"{"face":"ok 😀"#),
            Some(json!({ "face": "ok \u{1f600}" })),
        );
        assert_eq!(
            parse_partial_json(r#"{"path":"a\\u00"#),
            Some(json!({ "path": "a\\u00" })),
            "an escaped backslash starts no escape"
        );
    }

    #[test]
    fn partial_json_renders_every_prefix_of_an_object() {
        let whole = r#"{"path": "src/app/page.tsx", "lines": [1, 20], "force": true}"#;
        let mut last = json!({});
        for end in 1..=whole.len() {
            let Some(prefix) = whole.get(..end) else { continue };
            let v = parse_partial_json(prefix).unwrap_or_else(|| panic!("prefix {prefix:?} parses"));
            assert!(v.is_object(), "{prefix:?} -> {v}");
            last = v;
        }
        assert_eq!(last, serde_json::from_str::<Json>(whole).unwrap());
    }

    #[test]
    fn partial_json_closes_strings_keys_and_literals() {
        assert_eq!(
            parse_partial_json(r#"{"path": "src/ap"#),
            Some(json!({"path": "src/ap"}))
        );
        assert_eq!(parse_partial_json(r#"{"path":"#), Some(json!({"path": null})));
        assert_eq!(parse_partial_json(r#"{"a": 1, "pa"#), Some(json!({"a": 1})));
        assert_eq!(parse_partial_json(r#"{"a": tr"#), Some(json!({"a": null})));
        assert_eq!(parse_partial_json(r#"{"q": "a\"#), Some(json!({"q": "a"})));
        assert_eq!(parse_partial_json(r#"[{"a": [1, 2"#), Some(json!([{"a": [1, 2]}])));
        assert_eq!(parse_partial_json(""), None);
    }

    #[test]
    fn a_stopped_unfinished_tool_shows_cancelled_and_a_finished_one_keeps_its_state() {
        let mut t = ToolPart::new("c1", "edit_file");
        t.cancelled = true;
        assert_eq!(t.display_state(), ToolDisplayState::Cancelled);
        t.state = ToolState::OutputAvailable;
        assert_eq!(t.display_state(), ToolDisplayState::OutputAvailable);
    }
}
