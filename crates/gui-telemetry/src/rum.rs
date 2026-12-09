//! Datadog RUM events for one run: one session with one view, the window.
//!
//! The format is Datadog's published one (`DataDog/rum-events-format`): one JSON object per line.

use std::collections::VecDeque;
use std::time::Duration;

use gui::observe::{InputKind, InputSeen};
use serde_json::{Map, Value, json};

use crate::{epoch_millis, random_id};

/// The source RUM events name: Datadog takes only its SDKs' names, and the application is registered as this one.
pub(crate) const SOURCE: &str = "flutter";
/// Most events kept for a retry.
const KEEP_EVENTS: usize = 2000;
/// Most characters of typing gathered into one action.
const TYPED: usize = 500;

/// An id in the shape of a UUID v4.
pub(crate) fn uuid() -> String {
    let hex = random_id();
    let part = |from: usize, to: usize| hex.get(from..to).unwrap_or_default();
    format!(
        "{}-{}-4{}-a{}-{}",
        part(0, 8),
        part(8, 12),
        part(13, 16),
        part(17, 20),
        part(20, 32)
    )
}

/// A body to post: where under the intake, its type and its bytes.
pub(crate) struct Request {
    pub(crate) path: &'static str,
    pub(crate) content_type: &'static str,
    /// The body's `Content-Encoding`, when it is encoded.
    pub(crate) encoding: Option<&'static str>,
    pub(crate) body: Vec<u8>,
}

/// Typing paused this long is one finished action.
const TYPING_PAUSE_MILLIS: u64 = 1000;

struct Typing {
    at: u64,
    last: u64,
    target: String,
    text: String,
}

pub(crate) struct Rum {
    application: String,
    service: String,
    version: String,
    session: String,
    view: String,
    started: u64,
    document_version: u64,
    actions: u64,
    errors: u64,
    long_tasks: u64,
    events: VecDeque<Value>,
    typing: Option<Typing>,
    /// The view changed since it was last queued.
    dirty: bool,
}

impl Rum {
    pub(crate) fn new(application: String, service: &str, version: &str, session: String) -> Self {
        Self {
            application,
            service: service.to_owned(),
            version: version.to_owned(),
            session,
            view: uuid(),
            started: epoch_millis(),
            document_version: 0,
            actions: 0,
            errors: 0,
            long_tasks: 0,
            events: VecDeque::new(),
            typing: None,
            dirty: true,
        }
    }

    fn event(&self, kind: &str, date: u64) -> Map<String, Value> {
        let mut event = Map::new();
        let fields = json!({
            "type": kind,
            "date": date,
            "application": { "id": self.application },
            "session": { "id": self.session, "type": "user" },
            "view": { "id": self.view, "url": "app://window", "name": self.service },
            "service": self.service,
            "version": self.version,
            "source": SOURCE,
            "os": { "name": std::env::consts::OS, "version": "-", "version_major": "-" },
            "device": { "type": "desktop", "architecture": std::env::consts::ARCH },
            "_dd": { "format_version": 2 },
        });
        if let Value::Object(fields) = fields {
            event.extend(fields);
        }
        event
    }

    fn push(&mut self, event: Map<String, Value>) {
        self.events.push_back(Value::Object(event));
        while self.events.len() > KEEP_EVENTS {
            self.events.pop_front();
        }
        self.dirty = true;
    }

    fn action(&mut self, kind: &str, date: u64, name: &str, context: Value) {
        let mut event = self.event("action", date);
        event.insert(
            "action".to_owned(),
            json!({ "id": uuid(), "type": kind, "target": { "name": name } }),
        );
        event.insert("context".to_owned(), context);
        self.actions = self.actions.saturating_add(1);
        self.push(event);
    }

    pub(crate) fn error(&mut self, message: &str, context: Value) {
        let mut event = self.event("error", epoch_millis());
        event.insert(
            "error".to_owned(),
            json!({ "id": uuid(), "message": message, "source": "source" }),
        );
        event.insert("context".to_owned(), context);
        self.errors = self.errors.saturating_add(1);
        self.push(event);
    }

    pub(crate) fn long_task(&mut self, at: u64, took: Duration) {
        let mut event = self.event("long_task", at);
        let nanos = u64::try_from(took.as_nanos()).unwrap_or(u64::MAX);
        event.insert("long_task".to_owned(), json!({ "id": uuid(), "duration": nanos }));
        self.long_tasks = self.long_tasks.saturating_add(1);
        self.push(event);
    }

    /// An input that came at `at`.
    pub(crate) fn input(&mut self, at: u64, input: &InputSeen) {
        let components = input.path.join(" > ");
        let target = match (&input.label, input.at) {
            (Some(label), _) if components.is_empty() => format!("\"{label}\""),
            (Some(label), _) => format!("{components} \"{label}\""),
            (None, Some((x, y))) if components.is_empty() => format!("({x:.0}, {y:.0})"),
            (None, _) => components.clone(),
        };
        let context = json!({
            "components": input.path,
            "x": input.at.map(|(x, _)| x),
            "y": input.at.map(|(_, y)| y),
            "key": input.key,
            "to_components": input.to_path,
            "to_x": input.to.map(|(x, _)| x),
            "to_y": input.to.map(|(_, y)| y),
            "duration_ms": input.took.map(|d| u64::try_from(d.as_millis()).unwrap_or(u64::MAX)),
        });
        match input.kind {
            InputKind::Key | InputKind::Text => {
                let piece = match (&input.key, input.secure) {
                    (_, true) => "•".to_owned(),
                    (Some(key), false) if key.chars().count() == 1 || input.kind == InputKind::Text => key.clone(),
                    (Some(key), false) => format!("[{key}]"),
                    (None, false) => return,
                };
                if self.typing.as_ref().is_some_and(|t| t.target != components) {
                    self.end_typing();
                }
                let typing = self.typing.get_or_insert_with(|| Typing {
                    at,
                    last: at,
                    target: components,
                    text: String::new(),
                });
                typing.last = at;
                typing.text.push_str(&piece);
                if typing.text.chars().count() >= TYPED {
                    self.end_typing();
                }
            }
            InputKind::Click => {
                self.end_typing();
                self.action("click", at, &target, context);
            }
            InputKind::SecondaryClick => {
                self.end_typing();
                self.action("click", at, &format!("secondary: {target}"), context);
            }
            // RUM has no hover or drag type: both are custom actions.
            InputKind::Hover => self.action("custom", at, &format!("hover {target}"), context),
            InputKind::Drag => {
                self.end_typing();
                let to = match (&input.to_label, input.to) {
                    (Some(label), _) => format!("{} \"{label}\"", input.to_path.join(" > ")),
                    (None, Some((x, y))) => format!("{} ({x:.0}, {y:.0})", input.to_path.join(" > ")),
                    (None, None) => input.to_path.join(" > "),
                };
                self.action("custom", at, &format!("drag {target} → {}", to.trim_start()), context);
            }
            InputKind::Scroll => self.action("scroll", at, "window", context),
            _ => {}
        }
    }

    /// Whether typing is gathered and not ended yet.
    pub(crate) fn typing(&self) -> bool {
        self.typing.is_some()
    }

    fn end_typing(&mut self) {
        if let Some(typing) = self.typing.take() {
            let name = format!("type \"{}\"", typing.text);
            let context = json!({ "components": typing.target, "text": typing.text });
            self.action("custom", typing.at, &name, context);
        }
    }

    /// Send what is pending through `post`; what it refuses stays for the next time. At the `last` send, typing
    /// still going on goes too.
    pub(crate) fn send(&mut self, last: bool, mut post: impl FnMut(Request) -> bool) {
        let paused = |t: &Typing| epoch_millis().saturating_sub(t.last) >= TYPING_PAUSE_MILLIS;
        if last || self.typing.as_ref().is_some_and(paused) {
            self.end_typing();
        }
        if self.dirty {
            self.dirty = false;
            self.document_version = self.document_version.saturating_add(1);
            let mut view = self.event("view", self.started);
            let spent = epoch_millis().saturating_sub(self.started).saturating_mul(1_000_000);
            view.insert(
                "view".to_owned(),
                json!({
                    "id": self.view,
                    "url": "app://window",
                    "name": self.service,
                    "time_spent": spent,
                    "is_active": true,
                    "action": { "count": self.actions },
                    "error": { "count": self.errors },
                    "long_task": { "count": self.long_tasks },
                    "resource": { "count": 0 },
                }),
            );
            view.insert(
                "_dd".to_owned(),
                json!({ "format_version": 2, "document_version": self.document_version }),
            );
            self.events.push_back(Value::Object(view));
        }
        if !self.events.is_empty() {
            let body: String = self.events.iter().map(|e| format!("{e}\n")).collect();
            let request = Request {
                path: "rum",
                content_type: "text/plain;charset=UTF-8",
                // FIELD-SPIKE measured deflate on the logs intake only.
                encoding: None,
                body: body.into_bytes(),
            };
            if post(request) {
                self.events.clear();
            }
        }
    }
}
