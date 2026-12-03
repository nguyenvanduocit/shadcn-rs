//! Scripted streams: a deterministic agent run, written once with [`script`] and played on `gui::clock`, so every
//! gallery page and test runs without a model or a key and frames land at the same times on every run.
//!
//! ```
//! # use chatcn::stream::script;
//! # use chatcn::contract::{ApprovalScope, Decision};
//! # use serde_json::json;
//! let run = script()
//!     .assistant()
//!     .tool_call("edit_file")
//!     .stream_input(json!({ "path": "src/app/page.tsx" }))
//!     .await_approval("edit")
//!     .output(json!({ "ok": true }))
//!     .build();
//! # let _ = run;
//! // In a component's setup: `let s = ChatcnStream::play(run);` then, from the approval's button,
//! // `s.resolve("edit", Decision::approve(ApprovalScope::Once));` continues it.
//! ```
//!
//! A stream belongs to the scope it was made in (a component's setup): its timers are cancelled with it, and a
//! call on it after that ([`ChatcnStream::resolve`], [`ChatcnStream::stop`]) does nothing.

use std::rc::Rc;
use std::time::Duration;

use gui::clock::{self, TimerId};
use gui::{Scope, Signal};

use crate::Json;
use crate::contract::{
    Approval, ChatcnMessage, ChatcnPart, Decision, Role, TextState, ToolDisplayState, ToolPart, ToolState,
};

/// Where a stream is, as AI SDK's chat `status` names it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum StreamStatus {
    /// Nothing is running: before the run, after it, after a stop, or while an approval waits for the user.
    #[default]
    Ready,
    /// The message was sent and no token has come back yet.
    Submitted,
    /// Tokens or tool calls are arriving.
    Streaming,
    /// The run failed ([`ChatcnStream::error`] says why).
    Error,
}

impl StreamStatus {
    /// Submitted or streaming: what a send button turns into Stop for.
    #[must_use]
    pub const fn is_busy(self) -> bool {
        matches!(self, Self::Submitted | Self::Streaming)
    }
}

/// What one step does to the messages.
#[derive(Clone, Debug, PartialEq)]
enum Op {
    Message {
        id: String,
        role: Role,
        text: Option<String>,
    },
    Text(String),
    TextEnd,
    Reasoning(String),
    ReasoningEnd,
    ToolStart {
        id: String,
        name: String,
        dynamic: bool,
    },
    ToolInputDelta {
        id: String,
        delta: String,
    },
    ToolInput {
        id: String,
        input: Json,
    },
    Approval {
        id: String,
        approval: Approval,
    },
    Output {
        id: String,
        output: Json,
    },
    ToolError {
        id: String,
        error: String,
    },
    Part(ChatcnPart),
    Fail(String),
}

/// A step: the time it waits after the one before, then what it does.
#[derive(Clone, Debug, PartialEq)]
struct Step {
    delay: Duration,
    op: Op,
}

/// A built script: the steps of one run, cheap to clone.
#[derive(Clone, Debug, PartialEq)]
pub struct Script(Rc<[Step]>);

impl Script {
    /// How many steps it has.
    #[must_use]
    pub fn len(&self) -> usize {
        self.0.len()
    }

    /// Whether it has none.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// When the last step lands if no approval holds it up: the sum of the delays.
    #[must_use]
    pub fn duration(&self) -> Duration {
        self.0.iter().fold(Duration::ZERO, |t, s| t.saturating_add(s.delay))
    }
}

/// The time between two deltas when a script does not set one ([`ScriptBuilder::tick`]).
pub const TICK: Duration = Duration::from_millis(40);
/// How long a tool runs before its output when a script does not wait otherwise.
pub const TOOL_RUN: Duration = Duration::from_millis(400);
/// How many characters of tool input one delta carries.
const INPUT_CHUNK: usize = 8;

/// Start a script.
pub fn script() -> ScriptBuilder {
    ScriptBuilder {
        steps: Vec::new(),
        tick: TICK,
        pending: Duration::ZERO,
        messages: 0,
        calls: 0,
        tool: None,
    }
}

/// A script being written: each call appends steps that run in order.
#[must_use]
#[derive(Debug)]
pub struct ScriptBuilder {
    steps: Vec<Step>,
    tick: Duration,
    /// Extra time the next step waits ([`Self::wait`]).
    pending: Duration,
    messages: u32,
    calls: u32,
    /// The tool call the tool steps act on: the last one started.
    tool: Option<String>,
}

impl ScriptBuilder {
    fn push(mut self, delay: Duration, op: Op) -> Self {
        let delay = delay.saturating_add(std::mem::take(&mut self.pending));
        self.steps.push(Step { delay, op });
        self
    }

    fn next_message(&mut self) -> String {
        self.messages = self.messages.saturating_add(1);
        format!("msg-{}", self.messages)
    }

    fn tool_id(&self) -> String {
        self.tool.clone().unwrap_or_default()
    }

    /// The time between deltas from here on (40 ms by default).
    pub fn tick(mut self, tick: Duration) -> Self {
        self.tick = tick;
        self
    }

    /// Wait `time` more before the next step: the model thinking, a tool running.
    pub fn wait(mut self, time: Duration) -> Self {
        self.pending = self.pending.saturating_add(time);
        self
    }

    /// The user sends `text`: a whole user message, and the stream is submitted.
    pub fn user(mut self, text: impl Into<String>) -> Self {
        let id = self.next_message();
        self.push(
            Duration::ZERO,
            Op::Message {
                id,
                role: Role::User,
                text: Some(text.into()),
            },
        )
    }

    /// An assistant message starts; the steps after it fill it.
    pub fn assistant(mut self) -> Self {
        let id = self.next_message();
        self.push(
            Duration::ZERO,
            Op::Message {
                id,
                role: Role::Assistant,
                text: None,
            },
        )
    }

    /// Answer text, streamed a word at a time.
    pub fn text(self, text: &str) -> Self {
        let tick = self.tick;
        words(text)
            .fold(self, |b, w| b.push(tick, Op::Text(w.to_owned())))
            .push(Duration::ZERO, Op::TextEnd)
    }

    /// Reasoning, streamed a word at a time.
    pub fn reasoning(self, text: &str) -> Self {
        let tick = self.tick;
        words(text)
            .fold(self, |b, w| b.push(tick, Op::Reasoning(w.to_owned())))
            .push(Duration::ZERO, Op::ReasoningEnd)
    }

    fn start_tool(mut self, name: &str, dynamic: bool) -> Self {
        self.calls = self.calls.saturating_add(1);
        let id = format!("call-{}", self.calls);
        self.tool = Some(id.clone());
        let tick = self.tick;
        self.push(
            tick,
            Op::ToolStart {
                id,
                name: name.to_owned(),
                dynamic,
            },
        )
    }

    /// A call to the tool `name` starts (`call-1`, `call-2`, …); the tool steps after it act on it.
    pub fn tool_call(self, name: &str) -> Self {
        self.start_tool(name, false)
    }

    /// A call to a tool the app did not declare ahead (`dynamic-tool`).
    pub fn dynamic_tool_call(self, name: &str) -> Self {
        self.start_tool(name, true)
    }

    /// The call's arguments, streamed as JSON text a few characters at a time, then whole.
    pub fn stream_input(self, input: Json) -> Self {
        let id = self.tool_id();
        let tick = self.tick;
        let text = input.to_string();
        let chunks: Vec<String> = chunks(&text, INPUT_CHUNK).map(str::to_owned).collect();
        chunks
            .into_iter()
            .fold(self, |b, delta| {
                b.push(tick, Op::ToolInputDelta { id: id.clone(), delta })
            })
            .push(Duration::ZERO, Op::ToolInput { id, input })
    }

    /// The call's arguments, whole at once.
    pub fn input(self, input: Json) -> Self {
        let id = self.tool_id();
        let tick = self.tick;
        self.push(tick, Op::ToolInput { id, input })
    }

    /// The call asks for approval under `approval_id`; the run waits until [`ChatcnStream::resolve`] answers it.
    pub fn await_approval(self, approval_id: &str) -> Self {
        let id = self.tool_id();
        let tick = self.tick;
        self.push(
            tick,
            Op::Approval {
                id,
                approval: Approval::new(approval_id),
            },
        )
    }

    /// The reason the last [`Self::await_approval`] gives.
    pub fn reason(mut self, reason: &str) -> Self {
        if let Some(Step {
            op: Op::Approval { approval, .. },
            ..
        }) = self.steps.last_mut()
        {
            approval.reason = Some(reason.to_owned());
        }
        self
    }

    /// The tool returns `output`, after it ran ([`TOOL_RUN`] unless a [`Self::wait`] says otherwise).
    pub fn output(self, output: Json) -> Self {
        let id = self.tool_id();
        let run = if self.pending.is_zero() {
            TOOL_RUN
        } else {
            Duration::ZERO
        };
        self.push(run, Op::Output { id, output })
    }

    /// The tool fails with `error`, after it ran.
    pub fn error(self, error: &str) -> Self {
        let id = self.tool_id();
        let run = if self.pending.is_zero() {
            TOOL_RUN
        } else {
            Duration::ZERO
        };
        self.push(
            run,
            Op::ToolError {
                id,
                error: error.to_owned(),
            },
        )
    }

    /// Any other part, whole: a source, a file, a step boundary, app data. A data part with the name and id of one
    /// already in the message replaces it in place ([`ChatcnPart::same_data`]).
    pub fn part(self, part: ChatcnPart) -> Self {
        let tick = self.tick;
        self.push(tick, Op::Part(part))
    }

    /// The run fails: the stream's status turns [`StreamStatus::Error`].
    pub fn fail(self, error: &str) -> Self {
        let tick = self.tick;
        self.push(tick, Op::Fail(error.to_owned()))
    }

    /// The script.
    #[must_use]
    pub fn build(self) -> Script {
        Script(self.steps.into())
    }
}

/// `text` cut after each space, so the deltas join back to it.
fn words(text: &str) -> impl Iterator<Item = &str> {
    text.split_inclusive(' ')
}

/// `text` cut every `n` characters, on character boundaries.
fn chunks(text: &str, n: usize) -> impl Iterator<Item = &str> {
    let mut rest = text;
    std::iter::from_fn(move || {
        if rest.is_empty() {
            return None;
        }
        let cut = rest.char_indices().nth(n).map_or(rest.len(), |(i, _)| i);
        let (head, tail) = rest.split_at(cut);
        rest = tail;
        Some(head)
    })
}

/// A script playing: the messages it has written so far, its status, and the approval it waits on.
///
/// `Copy`: capture it in the closures that read it and the handlers that answer it.
#[derive(Clone, Copy, Debug)]
pub struct ChatcnStream {
    messages: Signal<Vec<ChatcnMessage>>,
    status: Signal<StreamStatus>,
    waiting: Signal<Option<String>>,
    error: Signal<Option<String>>,
    /// The next step to run.
    cursor: Signal<usize>,
    timer: Signal<Option<TimerId>>,
    script: Signal<Script>,
    /// Owns the timers, whoever calls in (a click handler, a timer).
    scope: Scope,
}

impl ChatcnStream {
    /// A stream of `script`, not started: [`Self::start`] plays it. Make it in a component's setup.
    #[must_use]
    pub fn new(script: Script) -> Self {
        let scope = Scope::new();
        scope.run(|| Self {
            messages: Signal::labeled("chatcn stream messages", Vec::new()),
            status: Signal::labeled("chatcn stream status", StreamStatus::Ready),
            waiting: Signal::new(None),
            error: Signal::new(None),
            cursor: Signal::new(0),
            timer: Signal::new(None),
            script: Signal::new(script),
            scope,
        })
    }

    /// A stream of `script`, playing from now.
    #[must_use]
    pub fn play(script: Script) -> Self {
        let s = Self::new(script);
        s.start();
        s
    }

    fn alive(self) -> bool {
        self.scope.is_alive() && self.messages.is_alive()
    }

    /// Play from the first step, from empty messages (again, if it ran).
    pub fn start(self) {
        if !self.alive() {
            return;
        }
        self.cancel_timer();
        gui::batch(|| {
            self.messages.set(Vec::new());
            self.status.set(StreamStatus::Ready);
            self.waiting.set(None);
            self.error.set(None);
            self.cursor.set(0);
        });
        self.schedule();
    }

    /// Every message so far (tracked).
    #[must_use]
    pub fn messages(self) -> Vec<ChatcnMessage> {
        self.messages.get()
    }

    /// Read the messages without copying them (tracked).
    pub fn with_messages<R>(self, f: impl FnOnce(&[ChatcnMessage]) -> R) -> R {
        self.messages.with(|m| f(m))
    }

    /// The parts of the last message (tracked): what a single-reply demo renders.
    #[must_use]
    pub fn parts(self) -> Vec<ChatcnPart> {
        self.messages
            .with(|m| m.last().map(|m| m.parts.clone()).unwrap_or_default())
    }

    /// The tool call `id`, wherever it is (tracked).
    #[must_use]
    pub fn tool(self, id: &str) -> Option<ToolPart> {
        self.messages.with(|m| find_tool(m, id).cloned())
    }

    /// The status (tracked).
    #[must_use]
    pub fn status(self) -> StreamStatus {
        self.status.get()
    }

    /// The approval id the run waits on (tracked).
    #[must_use]
    pub fn awaiting(self) -> Option<String> {
        self.waiting.get()
    }

    /// Why the run failed (tracked).
    #[must_use]
    pub fn error(self) -> Option<String> {
        self.error.get()
    }

    /// Whether the run is over (tracked): every step ran and no approval is still pending. A run whose last step
    /// asks for approval is not done until the approval is answered.
    #[must_use]
    pub fn is_done(self) -> bool {
        let len = self.script.with(Script::len);
        self.cursor.get() >= len && self.waiting.with(Option::is_none)
    }

    /// Answer the approval `approval_id`: the call is approved (and runs on) or denied (and its output never
    /// comes), and the run goes on. Whether the run was waiting on it.
    pub fn resolve(self, approval_id: &str, decision: Decision) -> bool {
        if !self.alive() || self.waiting.get_untracked().as_deref() != Some(approval_id) {
            return false;
        }
        let approved = decision.approved;
        self.messages.update(|m| {
            let call = m
                .iter_mut()
                .rev()
                .flat_map(|m| m.parts.iter_mut().rev())
                .find_map(|p| match p {
                    ChatcnPart::Tool(t) if t.approval.as_ref().is_some_and(|a| a.id == approval_id) => Some(t),
                    _ => None,
                });
            if let Some(t) = call {
                t.state = if approved {
                    ToolState::ApprovalResponded
                } else {
                    ToolState::OutputDenied
                };
                t.decision = Some(decision);
            }
        });
        gui::batch(|| {
            self.waiting.set(None);
            self.status.set(StreamStatus::Submitted);
        });
        self.schedule();
        true
    }

    /// Stop the run: nothing more arrives, streaming text is done and every call that had not finished shows
    /// [`ToolDisplayState::Cancelled`].
    pub fn stop(self) {
        if !self.alive() {
            return;
        }
        self.cancel_timer();
        let len = self.script.with_untracked(Script::len);
        gui::batch(|| {
            self.messages.update(|m| {
                for part in m.iter_mut().flat_map(|m| m.parts.iter_mut()) {
                    match part {
                        ChatcnPart::Text { state, .. } | ChatcnPart::Reasoning { state, .. } => {
                            *state = TextState::Done;
                        }
                        ChatcnPart::Tool(t) if !ToolDisplayState::from(t.state).is_final() => t.cancelled = true,
                        _ => {}
                    }
                }
            });
            self.waiting.set(None);
            self.status.set(StreamStatus::Ready);
            self.cursor.set(len);
        });
    }

    fn cancel_timer(self) {
        if let Some(t) = self.timer.get_untracked() {
            clock::cancel(t);
        }
        self.timer.set(None);
    }

    /// Run the steps due now, and set a timer for the next one that waits.
    fn schedule(self) {
        loop {
            let at = self.cursor.get_untracked();
            let step = self.script.with_untracked(|s| s.0.get(at).cloned());
            let Some(step) = step else {
                self.finish();
                return;
            };
            if !step.delay.is_zero() {
                let timer = self.scope.run(|| {
                    clock::after(step.delay, move || {
                        if !self.alive() {
                            return;
                        }
                        self.timer.set(None);
                        if self.run(at) {
                            self.schedule();
                        }
                    })
                });
                self.timer.set(Some(timer));
                return;
            }
            if !self.run(at) {
                return;
            }
        }
    }

    /// Run step `at`; whether the run goes on past it (an approval holds it).
    fn run(self, at: usize) -> bool {
        let Some(step) = self.script.with_untracked(|s| s.0.get(at).cloned()) else {
            return false;
        };
        self.cursor.set(at.saturating_add(1));
        let mut goes_on = true;
        gui::batch(|| match step.op {
            Op::Message { id, role, text } => {
                let mut message = ChatcnMessage::new(id, role);
                if let Some(text) = text {
                    message.parts.push(ChatcnPart::text(text));
                }
                self.messages.update(|m| m.push(message));
                self.status.set(StreamStatus::Submitted);
            }
            Op::Fail(error) => {
                self.error.set(Some(error));
                self.status.set(StreamStatus::Error);
                self.cursor.set(usize::MAX);
            }
            Op::Approval { id, approval } => {
                let approval_id = approval.id.clone();
                let mut held = false;
                self.messages.update(|m| {
                    if let Some(t) = find_tool_mut(m, &id).filter(|t| t.state != ToolState::OutputDenied) {
                        t.state = ToolState::ApprovalRequested;
                        t.approval = Some(approval);
                        held = true;
                    }
                });
                if held {
                    self.waiting.set(Some(approval_id));
                    self.status.set(StreamStatus::Ready);
                    goes_on = false;
                }
            }
            op => {
                self.status.set(StreamStatus::Streaming);
                self.messages.update(|m| apply(m, op));
            }
        });
        goes_on
    }

    fn finish(self) {
        if self.status.get_untracked() != StreamStatus::Error && self.waiting.get_untracked().is_none() {
            self.status.set(StreamStatus::Ready);
        }
    }
}

/// The last tool call `id` in `messages`.
fn find_tool<'m>(messages: &'m [ChatcnMessage], id: &str) -> Option<&'m ToolPart> {
    messages
        .iter()
        .rev()
        .flat_map(|m| m.parts.iter().rev())
        .find_map(|p| p.as_tool().filter(|t| t.tool_call_id == id))
}

fn find_tool_mut<'m>(messages: &'m mut [ChatcnMessage], id: &str) -> Option<&'m mut ToolPart> {
    messages
        .iter_mut()
        .rev()
        .flat_map(|m| m.parts.iter_mut().rev())
        .find_map(|p| match p {
            ChatcnPart::Tool(t) if t.tool_call_id == id => Some(&mut **t),
            _ => None,
        })
}

/// Write `op` into the last message (an assistant one is started if there is none).
fn apply(messages: &mut Vec<ChatcnMessage>, op: Op) {
    if messages.is_empty() {
        messages.push(ChatcnMessage::new("msg-0", Role::Assistant));
    }
    let mut empty = Vec::new();
    let tool = |op: &Op| match op {
        Op::ToolInputDelta { id, .. } | Op::ToolInput { id, .. } | Op::Output { id, .. } | Op::ToolError { id, .. } => {
            Some(id.clone())
        }
        _ => None,
    };
    if let Some(id) = tool(&op) {
        if let Some(t) = find_tool_mut(messages, &id) {
            apply_tool(t, op);
        }
        return;
    }
    let parts = messages.last_mut().map_or(&mut empty, |m| &mut m.parts);
    match op {
        Op::Text(delta) => match parts.last_mut() {
            Some(ChatcnPart::Text {
                text,
                state: TextState::Streaming,
            }) => text.push_str(&delta),
            _ => parts.push(ChatcnPart::Text {
                text: delta,
                state: TextState::Streaming,
            }),
        },
        Op::Reasoning(delta) => match parts.last_mut() {
            Some(ChatcnPart::Reasoning {
                text,
                state: TextState::Streaming,
            }) => text.push_str(&delta),
            _ => parts.push(ChatcnPart::Reasoning {
                text: delta,
                state: TextState::Streaming,
            }),
        },
        Op::TextEnd | Op::ReasoningEnd => {
            for part in parts.iter_mut() {
                if let ChatcnPart::Text { state, .. } | ChatcnPart::Reasoning { state, .. } = part {
                    *state = TextState::Done;
                }
            }
        }
        Op::ToolStart { id, name, dynamic } => {
            let mut t = ToolPart::new(id, name);
            t.dynamic = dynamic;
            t.input_text = Some(String::new());
            parts.push(ChatcnPart::Tool(Box::new(t)));
        }
        Op::Part(part) => match parts.iter_mut().find(|p| p.same_data(&part)) {
            Some(earlier) => *earlier = part,
            None => parts.push(part),
        },
        _ => {}
    }
}

/// Write a tool step into its call. A denied call takes no more steps; the input only while it streams.
fn apply_tool(t: &mut ToolPart, op: Op) {
    let open = !ToolDisplayState::from(t.state).is_final();
    match op {
        Op::ToolInputDelta { delta, .. } if t.state == ToolState::InputStreaming => {
            t.input_text.get_or_insert_default().push_str(&delta);
        }
        Op::ToolInput { input, .. } if t.state == ToolState::InputStreaming => {
            t.input = Some(input);
            t.input_text = None;
            t.state = ToolState::InputAvailable;
        }
        Op::Output { output, .. } if open => {
            t.output = Some(output);
            t.state = ToolState::OutputAvailable;
        }
        Op::ToolError { error, .. } if open => {
            t.error_text = Some(error);
            t.state = ToolState::OutputError;
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use std::cell::OnceCell;

    use serde_json::json;

    use super::*;
    use crate::contract::ApprovalScope;

    fn edit_run() -> Script {
        script()
            .user("Limit the runs query")
            .wait(Duration::from_millis(300))
            .assistant()
            .text("Let me edit it.")
            .tool_call("edit_file")
            .stream_input(json!({ "path": "src/app/page.tsx" }))
            .await_approval("edit")
            .reason("Limit the runs query to 20.")
            .output(json!({ "ok": true }))
            .text("Done.")
            .build()
    }

    /// A scenario holding a stream of `run`, made in its setup, and the handle.
    fn mounted(run: Script) -> (gui::Scenario, ChatcnStream) {
        let slot = Rc::new(OnceCell::new());
        let keep = slot.clone();
        let mut s = gui::Scenario::measuring(
            move || {
                gui::component::once::component(move || {
                    let stream = ChatcnStream::play(run);
                    slot.get_or_init(|| stream);
                    gui::text_bound(move || format!("{:?}", stream.status()))
                })
            },
            200,
            80,
            1.0,
        )
        .expect("scenario");
        s.settle().expect("mounted");
        let stream = *keep.get().expect("stream made");
        (s, stream)
    }

    #[test]
    fn a_script_plays_on_the_clock_waits_for_approval_and_goes_on_when_resolved() {
        let (mut s, stream) = mounted(edit_run());
        assert_eq!(s.read(|| stream.status()), StreamStatus::Submitted);
        assert_eq!(s.read(|| stream.messages().len()), 1, "the user message lands at once");
        s.wait(Duration::from_millis(350));
        assert_eq!(s.read(|| stream.status()), StreamStatus::Streaming);
        s.wait(Duration::from_secs(2));
        assert_eq!(s.read(|| stream.awaiting()), Some("edit".to_owned()));
        assert_eq!(s.read(|| stream.status()), StreamStatus::Ready);
        let tool = s.read(|| stream.tool("call-1")).expect("the call");
        assert_eq!(tool.display_state(), ToolDisplayState::ApprovalRequested);
        assert_eq!(tool.input, Some(json!({ "path": "src/app/page.tsx" })));
        assert_eq!(
            tool.approval.and_then(|a| a.reason).as_deref(),
            Some("Limit the runs query to 20.")
        );
        // It holds however long the user takes.
        s.wait(Duration::from_secs(10));
        assert_eq!(s.read(|| stream.awaiting()), Some("edit".to_owned()));
        assert!(!s.read(|| stream.resolve("other", Decision::approve(ApprovalScope::Once))));
        assert!(s.read(|| stream.resolve("edit", Decision::approve(ApprovalScope::Always))));
        assert_eq!(
            s.read(|| stream.tool("call-1")).map(|t| t.state),
            Some(ToolState::ApprovalResponded)
        );
        s.wait(Duration::from_secs(2));
        assert!(s.read(|| stream.is_done()));
        assert_eq!(s.read(|| stream.status()), StreamStatus::Ready);
        let messages = s.read(|| stream.messages());
        assert_eq!(
            messages.get(1).map(ChatcnMessage::text).as_deref(),
            Some("Let me edit it.Done.")
        );
        assert_eq!(
            s.read(|| stream.tool("call-1")).map(|t| (t.state, t.output)),
            Some((ToolState::OutputAvailable, Some(json!({ "ok": true }))))
        );
    }

    #[test]
    fn streamed_input_is_readable_part_way() {
        let (mut s, stream) = mounted(edit_run());
        // The user message, 300 ms, five words (with the start tick), the tool start, two input chunks.
        s.wait(Duration::from_millis(300 + 40 * 8 + 5));
        let tool = s.read(|| stream.tool("call-1")).expect("started");
        assert_eq!(tool.state, ToolState::InputStreaming);
        let text = tool.input_text.clone().unwrap_or_default();
        assert!(!text.is_empty() && text.len() < 30, "part of the input: {text:?}");
        assert!(tool.input_so_far().is_some_and(|v| v.is_object()));
    }

    #[test]
    fn a_denied_call_never_gets_its_output() {
        let (mut s, stream) = mounted(edit_run());
        s.wait(Duration::from_secs(3));
        assert!(s.read(|| stream.resolve("edit", Decision::deny(Some("Use 50".into())))));
        s.wait(Duration::from_secs(3));
        let tool = s.read(|| stream.tool("call-1")).expect("the call");
        assert_eq!(tool.state, ToolState::OutputDenied);
        assert_eq!(tool.output, None);
        assert_eq!(tool.decision.and_then(|d| d.reason).as_deref(), Some("Use 50"));
        assert!(s.read(|| stream.is_done()));
    }

    #[test]
    fn stop_cancels_unfinished_calls_and_ends_the_text() {
        let (mut s, stream) = mounted(edit_run());
        s.wait(Duration::from_millis(300 + 40 * 8 + 5));
        s.act("stop", || stream.stop());
        let tool = s.read(|| stream.tool("call-1")).expect("the call");
        assert_eq!(tool.display_state(), ToolDisplayState::Cancelled);
        assert_eq!(s.read(|| stream.status()), StreamStatus::Ready);
        let before = s.read(|| stream.messages());
        s.wait(Duration::from_secs(5));
        assert_eq!(s.read(|| stream.messages()), before, "nothing arrives after a stop");
        assert!(before.iter().flat_map(|m| &m.parts).all(|p| !matches!(
            p,
            ChatcnPart::Text {
                state: TextState::Streaming,
                ..
            }
        )));
    }

    #[test]
    fn a_failing_run_reports_its_error() {
        let run = script().assistant().text("Working").fail("rate limited").build();
        let (mut s, stream) = mounted(run);
        s.wait(Duration::from_secs(1));
        assert_eq!(s.read(|| stream.status()), StreamStatus::Error);
        assert_eq!(s.read(|| stream.error()).as_deref(), Some("rate limited"));
    }

    #[test]
    fn the_same_script_lands_its_steps_at_the_same_times() {
        let times = || {
            let (mut s, stream) = mounted(edit_run());
            (0..40)
                .map(|_| {
                    s.wait(Duration::from_millis(50));
                    s.read(|| stream.messages())
                })
                .collect::<Vec<_>>()
        };
        assert_eq!(times(), times());
    }

    fn data(id: Option<&str>, n: u32) -> ChatcnPart {
        ChatcnPart::Data {
            name: "progress".to_owned(),
            id: id.map(str::to_owned),
            data: json!(n),
        }
    }

    #[test]
    fn a_data_part_with_the_same_name_and_id_replaces_the_earlier_one_in_place() {
        let run = script()
            .assistant()
            .part(data(Some("p"), 10))
            .text("Working")
            .part(data(Some("p"), 20))
            .part(data(None, 1))
            .part(data(None, 2))
            .part(data(Some("q"), 5))
            .build();
        let (mut s, stream) = mounted(run);
        s.wait(Duration::from_secs(1));
        let parts = s.read(|| stream.parts());
        let datas: Vec<&ChatcnPart> = parts.iter().filter(|p| matches!(p, ChatcnPart::Data { .. })).collect();
        assert_eq!(
            datas,
            [
                &data(Some("p"), 20),
                &data(None, 1),
                &data(None, 2),
                &data(Some("q"), 5)
            ],
            "the update replaced p where it stood; parts without an id always append"
        );
        assert!(
            matches!(parts.first(), Some(ChatcnPart::Data { .. })),
            "the replaced part kept its place before the text"
        );
    }

    #[test]
    fn a_run_waiting_on_its_last_step_approval_is_not_done() {
        let run = script().assistant().tool_call("edit").await_approval("a").build();
        let (mut s, stream) = mounted(run);
        s.wait(Duration::from_millis(1_000));
        assert_eq!(s.read(|| stream.awaiting()).as_deref(), Some("a"));
        assert!(!s.read(|| stream.is_done()), "a pending approval keeps the run open");
        s.act("allow", || {
            let _ = stream.resolve("a", Decision::approve(ApprovalScope::Once));
        });
        assert!(s.read(|| stream.is_done()), "done once it is answered");
    }

    #[test]
    fn a_scripts_duration_saturates_instead_of_overflowing() {
        let run = script()
            .wait(Duration::MAX)
            .assistant()
            .wait(Duration::MAX)
            .assistant()
            .build();
        assert_eq!(run.duration(), Duration::MAX);
    }
}
