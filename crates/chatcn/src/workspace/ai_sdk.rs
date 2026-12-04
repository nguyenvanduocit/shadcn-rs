//! AI SDK adapter: a chat ([`use_chatcn_chat`]) that keeps chatcn messages, sends them through a transport and
//! hands the elements their actions ([`ChatcnActions`]), plus a transport that plays chatcn scripts
//! ([`mock_transport`]) so a page or a test runs the whole flow, approvals included, with no model and no key.
//!
//! AI SDK's `useChat` is a React hook over a network stream; here the chat is signals and the transport is a
//! trait: [`ChatTransport::send`] gets the request (the trigger and the messages) and a [`ChatSink`] it writes the
//! response into. The chat merges what arrives by message id (a message the response continues is replaced),
//! so a response that resumes an assistant message after an approval keeps writing the same message.
//!
//! Late answers are dropped: every send, stop and regenerate starts a new session, and a sink of an older session
//! (a transport that answers after a stop, or after the chat is gone) writes nothing. One check decides it,
//! [`ChatSink::is_live`], read by every sink call.
//!
//! An approval resumes the run on its own: when the user answers the last approval the assistant message waits
//! on (approve or deny), the chat sends again, as AI SDK's `lastAssistantMessageIsCompleteWithApprovalResponses`
//! does. The check runs once, in the action that answered.

use std::cell::Cell;
use std::rc::Rc;

use gui::{Effect, Scope, Signal};

use crate::Json;
use crate::contract::{
    ApprovalScope, ChatcnMessage, ChatcnPart, Decision, Role, TextState, ToolDisplayState, ToolPart, ToolState,
};
use crate::stream::{ChatcnStream, Script, StreamStatus};

/// Why a request is sent.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum ChatTrigger {
    /// A new user message, an edited one, or a resubmit after approvals.
    Submit,
    /// The answer from `message_id` (an assistant message) is written again.
    Regenerate {
        /// The assistant message replaced.
        message_id: String,
    },
}

/// What a transport is asked: why, and the whole conversation so far.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct ChatRequest {
    /// Why it is sent.
    pub trigger: ChatTrigger,
    /// Every message, the last one the one to answer.
    pub messages: Vec<ChatcnMessage>,
}

/// The chat's state, shared by its handles. Signals only, so it is `Copy`.
#[derive(Clone, Copy, Debug)]
struct State {
    messages: Signal<Vec<ChatcnMessage>>,
    status: Signal<StreamStatus>,
    error: Signal<Option<String>>,
    /// The session: bumped by every send, stop and regenerate.
    session: Signal<u64>,
    /// The session whose response still accepts writes (cleared by finish, fail and stop).
    open: Signal<Option<u64>>,
    /// Ids given to user messages.
    next_id: Signal<u64>,
}

impl State {
    fn alive(self) -> bool {
        self.messages.is_alive() && self.session.is_alive()
    }
}

/// Whether `t` still takes an answer (an output, an error, a stop): the one check every action that writes a call
/// makes. A call that finished, or one the user stopped (shown as cancelled), takes none.
fn takes_output(t: &ToolPart) -> bool {
    !t.display_state().is_final()
}

/// Whether `t` waits on the user's approval: the check approve, deny and the resume make.
fn waits_on_approval(t: &ToolPart) -> bool {
    t.display_state() == ToolDisplayState::ApprovalRequested
}

/// Where a transport writes one response. `Copy`; a sink of a session that ended writes nothing.
#[derive(Clone, Copy, Debug)]
pub struct ChatSink {
    state: State,
    session: u64,
    /// How many messages came before this response: it writes after them (and over the assistant message it
    /// resumes, which is its own), never over them.
    base: usize,
}

/// `id`, or, when a message before the response holds it, the first `id~N` none does. The same for every update of
/// one response (the messages before it do not change while it is open), so the response keeps writing one
/// message.
fn own_id(before: &[ChatcnMessage], id: String) -> String {
    let taken = |id: &str| before.iter().any(|m| m.id == id);
    if !taken(&id) {
        return id;
    }
    let mut n = 0_u64;
    loop {
        n = n.wrapping_add(1);
        let candidate = format!("{id}~{n}");
        if !taken(&candidate) {
            return candidate;
        }
    }
}

impl ChatSink {
    /// Whether what this sink writes still lands: the chat is alive, its session is the current one, and the
    /// response has not finished.
    #[must_use]
    pub fn is_live(&self) -> bool {
        self.state.alive() && self.state.open.get_untracked() == Some(self.session)
    }

    /// The response so far: each message replaces the response's message with its id, or is added after the
    /// others. Ids stay unique: a message named like one before the response (the user's question, an earlier
    /// answer) is kept under its own id (`id~1`) instead of writing over that one.
    pub fn update(&self, messages: Vec<ChatcnMessage>) {
        if !self.is_live() {
            return;
        }
        let shows = messages.iter().any(|m| !m.parts.is_empty());
        gui::batch(|| {
            self.state.messages.update(|all| {
                let base = self.base.min(all.len());
                for mut m in messages {
                    let (before, response) = all.split_at_mut(base);
                    m.id = own_id(before, m.id);
                    match response.iter_mut().find(|x| x.id == m.id) {
                        Some(at) => *at = m,
                        None => all.push(m),
                    }
                }
            });
            if shows {
                self.state.status.set(StreamStatus::Streaming);
            }
        });
    }

    /// The response is complete (or waits on the user, as at an approval).
    pub fn finish(&self) {
        if !self.is_live() {
            return;
        }
        gui::batch(|| {
            self.state.open.set(None);
            self.state.status.set(StreamStatus::Ready);
        });
    }

    /// The response failed with `error`.
    pub fn fail(&self, error: impl Into<String>) {
        if !self.is_live() {
            return;
        }
        let error = error.into();
        gui::batch(|| {
            self.state.open.set(None);
            self.state.error.set(Some(error));
            self.state.status.set(StreamStatus::Error);
        });
    }
}

/// Carries a request to a model and its response back.
pub trait ChatTransport {
    /// Send `request`; write the response into `sink`, now or later.
    fn send(&self, request: ChatRequest, sink: ChatSink);

    /// The response being written is no longer wanted (the user stopped it). The sink is already dead.
    fn stop(&self) {}
}

/// The calls an element makes on the chat, as chatcn's `ChatcnActions` names them. Cheap to clone.
#[derive(Clone)]
pub struct ChatcnActions {
    state: State,
    transport: Rc<dyn ChatTransport>,
}

impl ChatcnActions {
    /// Open a new session and send the messages as they are now.
    fn request(&self, trigger: ChatTrigger) {
        let s = self.state;
        if !s.alive() {
            return;
        }
        let session = s.session.get_untracked().wrapping_add(1);
        gui::batch(|| {
            s.session.set(session);
            s.open.set(Some(session));
            s.error.set(None);
            s.status.set(StreamStatus::Submitted);
        });
        let messages = s.messages.get_untracked();
        // A response continues the assistant message it answers after (a resume after approvals); otherwise it
        // starts after the last message.
        let resumes = messages.last().is_some_and(|m| m.role == Role::Assistant);
        let base = messages.len().saturating_sub(usize::from(resumes));
        let request = ChatRequest { trigger, messages };
        self.transport.send(
            request,
            ChatSink {
                state: s,
                session,
                base,
            },
        );
    }

    fn busy(&self) -> bool {
        self.state.status.get_untracked().is_busy()
    }

    /// Send `text` as a user message. Nothing while a response is arriving (the send button is Stop then) or
    /// when `text` is blank; whether it was sent.
    pub fn send(&self, text: impl Into<String>) -> bool {
        let text = text.into();
        if !self.state.alive() || self.busy() || text.trim().is_empty() {
            return false;
        }
        // The first `user-N` no message holds: a transport names its messages as it likes, so the chat checks.
        let (n, id) = self.state.messages.with_untracked(|all| {
            let mut n = self.state.next_id.get_untracked();
            loop {
                n = n.wrapping_add(1);
                let id = format!("user-{n}");
                if !all.iter().any(|m| m.id == id) {
                    return (n, id);
                }
            }
        });
        self.state.next_id.set(n);
        let message = ChatcnMessage::new(id, Role::User).part(ChatcnPart::text(text));
        self.state.messages.update(|m| m.push(message));
        self.request(ChatTrigger::Submit);
        true
    }

    /// Stop the response: nothing more arrives (a late answer is dropped), streaming text is done and every call
    /// that had not finished shows as cancelled.
    pub fn stop(&self) {
        let s = self.state;
        if !s.alive() || !self.busy() {
            return;
        }
        gui::batch(|| {
            s.session.update(|n| *n = n.wrapping_add(1));
            s.open.set(None);
            s.messages.update(|m| {
                for part in m.iter_mut().flat_map(|m| m.parts.iter_mut()) {
                    match part {
                        ChatcnPart::Text { state, .. } | ChatcnPart::Reasoning { state, .. } => {
                            *state = TextState::Done
                        }
                        ChatcnPart::Tool(t) if takes_output(t) => t.cancelled = true,
                        _ => {}
                    }
                }
            });
            s.status.set(StreamStatus::Ready);
        });
        self.transport.stop();
    }

    /// Write the answer again: `message_id`'s, or the last one's. Whether there was one to write again.
    pub fn regenerate(&self, message_id: Option<&str>) -> bool {
        let s = self.state;
        if !s.alive() {
            return false;
        }
        if self.busy() {
            self.stop();
        }
        let at = s.messages.with_untracked(|m| {
            m.iter()
                .rposition(|x| x.role == Role::Assistant && message_id.is_none_or(|id| x.id == id))
        });
        let Some(at) = at else {
            return false;
        };
        let id = s
            .messages
            .with_untracked(|m| m.get(at).map(|x| x.id.clone()).unwrap_or_default());
        s.messages.update(|m| m.truncate(at));
        self.request(ChatTrigger::Regenerate { message_id: id });
        true
    }

    /// Answer the approval `approval_id` yes, for `scope`.
    pub fn approve(&self, approval_id: &str, scope: ApprovalScope) -> bool {
        self.answer(approval_id, Decision::approve(scope))
    }

    /// Answer the approval `approval_id` no, with what to do instead.
    pub fn deny(&self, approval_id: &str, reason: Option<String>) -> bool {
        self.answer(approval_id, Decision::deny(reason))
    }

    /// Record `decision` on the call waiting on `approval_id`; when no call of the last assistant message still
    /// waits, send again so the run resumes. Whether a call was waiting on it.
    fn answer(&self, approval_id: &str, decision: Decision) -> bool {
        let s = self.state;
        if !s.alive() {
            return false;
        }
        let approved = decision.approved;
        let mut found = false;
        let mut resume = false;
        s.messages.update(|m| {
            let Some(last) = m.iter_mut().rev().find(|x| x.role == Role::Assistant) else {
                return;
            };
            for part in &mut last.parts {
                if let ChatcnPart::Tool(t) = part
                    && waits_on_approval(t)
                    && t.approval.as_ref().is_some_and(|a| a.id == approval_id)
                {
                    t.state = if approved {
                        ToolState::ApprovalResponded
                    } else {
                        ToolState::OutputDenied
                    };
                    t.decision = Some(decision.clone());
                    found = true;
                }
            }
            resume = found && !last.tools().any(waits_on_approval);
        });
        if resume && !self.busy() {
            self.request(ChatTrigger::Submit);
        }
        found
    }

    /// Give the call `tool_call_id` its output (`Ok`) or its error (`Err`), for a tool the app runs. Whether
    /// the call was waiting for one.
    pub fn submit_tool_output(&self, tool_call_id: &str, output: Result<Json, String>) -> bool {
        let s = self.state;
        if !s.alive() {
            return false;
        }
        let mut found = false;
        s.messages.update(|m| {
            for part in m.iter_mut().flat_map(|m| m.parts.iter_mut()) {
                if let ChatcnPart::Tool(t) = part
                    && t.tool_call_id == tool_call_id
                    && takes_output(t)
                {
                    match &output {
                        Ok(v) => {
                            t.output = Some(v.clone());
                            t.state = ToolState::OutputAvailable;
                        }
                        Err(e) => {
                            t.error_text = Some(e.clone());
                            t.state = ToolState::OutputError;
                        }
                    }
                    found = true;
                }
            }
        });
        found
    }

    /// Replace the user message `message_id` with `text` and answer again from it. Whether it was found.
    pub fn edit_message(&self, message_id: &str, text: impl Into<String>) -> bool {
        let s = self.state;
        let text = text.into();
        if !s.alive() || text.trim().is_empty() {
            return false;
        }
        let at = s
            .messages
            .with_untracked(|m| m.iter().position(|x| x.id == message_id && x.role == Role::User));
        let Some(at) = at else {
            return false;
        };
        if self.busy() {
            self.stop();
        }
        s.messages.update(|m| {
            m.truncate(at.saturating_add(1));
            if let Some(x) = m.get_mut(at) {
                x.parts = vec![ChatcnPart::text(text)];
            }
        });
        self.request(ChatTrigger::Submit);
        true
    }
}

/// A chat: its messages, status and actions. Cheap to clone.
#[derive(Clone)]
pub struct ChatcnChat {
    state: State,
    /// What elements call.
    pub actions: ChatcnActions,
}

impl ChatcnChat {
    /// Every message (tracked).
    #[must_use]
    pub fn messages(&self) -> Vec<ChatcnMessage> {
        self.state.messages.get()
    }

    /// Read the messages without copying them (tracked).
    pub fn with_messages<R>(&self, f: impl FnOnce(&[ChatcnMessage]) -> R) -> R {
        self.state.messages.with(|m| f(m))
    }

    /// The status (tracked).
    #[must_use]
    pub fn status(&self) -> StreamStatus {
        self.state.status.get()
    }

    /// Whether a response is arriving (tracked).
    #[must_use]
    pub fn is_streaming(&self) -> bool {
        self.state.status.get().is_busy()
    }

    /// Why the last response failed (tracked).
    #[must_use]
    pub fn error(&self) -> Option<String> {
        self.state.error.get()
    }
}

/// A chat over `transport`. Make it in a component's setup: its state belongs to the component.
#[must_use]
pub fn use_chatcn_chat(transport: Rc<dyn ChatTransport>) -> ChatcnChat {
    let state = State {
        messages: Signal::labeled("chatcn chat messages", Vec::new()),
        status: Signal::new(StreamStatus::Ready),
        error: Signal::new(None),
        session: Signal::new(0),
        open: Signal::new(None),
        next_id: Signal::new(0),
    };
    ChatcnChat {
        state,
        actions: ChatcnActions { state, transport },
    }
}

/// What a script function is told.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct MockTurn {
    /// Which user turn this answers, from 0.
    pub turn: usize,
    /// Why it was sent.
    pub trigger: ChatTrigger,
    /// The conversation so far.
    pub messages: Vec<ChatcnMessage>,
}

/// The scripts a mock transport plays.
#[derive(Clone)]
pub enum MockScripts {
    /// The same script every turn.
    One(Script),
    /// One per user turn; the last repeats.
    Turns(Vec<Script>),
    /// A script chosen per turn.
    Of(Rc<dyn Fn(&MockTurn) -> Script>),
}

impl From<Script> for MockScripts {
    fn from(s: Script) -> Self {
        Self::One(s)
    }
}

impl From<Vec<Script>> for MockScripts {
    fn from(s: Vec<Script>) -> Self {
        Self::Turns(s)
    }
}

impl MockScripts {
    fn pick(&self, turn: &MockTurn) -> Option<Script> {
        match self {
            Self::One(s) => Some(s.clone()),
            Self::Turns(list) => list.get(turn.turn).or_else(|| list.last()).cloned(),
            Self::Of(f) => Some(f(turn)),
        }
    }
}

/// One run of a script: its stream and the scope that owns it.
#[derive(Clone, Copy)]
struct Session {
    stream: ChatcnStream,
    scope: Scope,
}

/// A transport that plays chatcn scripts: an approval step ends the response; when the chat sends again with
/// the answer, the same run resumes where it waited.
struct MockTransport {
    scripts: MockScripts,
    owner: Scope,
    session: Cell<Option<Session>>,
    sink: Rc<Cell<Option<ChatSink>>>,
    runs: Cell<u64>,
}

impl MockTransport {
    fn end_session(&self) {
        if let Some(old) = self.session.take()
            && old.scope.is_alive()
        {
            old.stream.stop();
            old.scope.dispose();
        }
    }

    /// The decision the request carries for the approval the current run waits on.
    fn answer_for(&self, request: &ChatRequest) -> Option<(String, Decision)> {
        let session = self.session.get()?;
        let waiting = gui::untrack(|| session.stream.awaiting())?;
        let last = request.messages.last().filter(|m| m.role == Role::Assistant)?;
        last.tools().find_map(|t| {
            let hit = t.approval.as_ref().is_some_and(|a| a.id == waiting);
            hit.then(|| t.decision.clone().map(|d| (waiting.clone(), d))).flatten()
        })
    }
}

impl ChatTransport for MockTransport {
    fn send(&self, request: ChatRequest, sink: ChatSink) {
        if !self.owner.is_alive() {
            sink.fail("The transport is gone");
            return;
        }
        if request.trigger == ChatTrigger::Submit
            && let Some((id, decision)) = self.answer_for(&request)
        {
            let stream = self.session.get().map(|s| s.stream);
            self.sink.set(Some(sink));
            // One batch: the forwarder must not see the answered call while the run still reads as held, or it
            // would end the new response at once.
            if let Some(stream) = stream
                && gui::batch(|| stream.resolve(&id, decision))
            {
                return;
            }
        }
        // The old run is cancelled before the new sink is set, so nothing it writes as it ends lands there.
        self.sink.set(None);
        self.end_session();
        self.sink.set(Some(sink));
        let turn = MockTurn {
            turn: request
                .messages
                .iter()
                .filter(|m| m.role == Role::User)
                .count()
                .saturating_sub(1),
            trigger: request.trigger,
            messages: request.messages,
        };
        let Some(script) = self.scripts.pick(&turn) else {
            sink.finish();
            return;
        };
        let run = self.runs.get().wrapping_add(1);
        self.runs.set(run);
        let prefix = format!("run-{run}-");
        let current = Rc::clone(&self.sink);
        let scope = self.owner.run(Scope::new);
        let stream = scope.run(|| {
            let stream = ChatcnStream::new(script);
            // Forward every change to the sink of the moment; an approval or the end finishes the response.
            let _forward = Effect::new(move || {
                let messages: Vec<ChatcnMessage> = stream.with_messages(|all| {
                    all.iter()
                        .filter(|m| m.role != Role::User)
                        .map(|m| {
                            let mut m = m.clone();
                            m.id = format!("{prefix}{}", m.id);
                            m
                        })
                        .collect()
                });
                let failed = stream.error();
                let held = stream.awaiting().is_some();
                let done = stream.is_done();
                gui::untrack(|| {
                    let Some(sink) = current.get() else {
                        return;
                    };
                    sink.update(messages);
                    if let Some(e) = failed {
                        sink.fail(e);
                    } else if held || done {
                        sink.finish();
                    }
                });
            });
            stream
        });
        self.session.set(Some(Session { stream, scope }));
        stream.start();
    }

    fn stop(&self) {
        self.sink.set(None);
        self.end_session();
    }
}

/// A transport playing `scripts` (one script, one per turn, or a function of the turn). Make it in a
/// component's setup: its runs belong to the component.
#[must_use]
pub fn mock_transport(scripts: impl Into<MockScripts>) -> Rc<dyn ChatTransport> {
    Rc::new(MockTransport {
        scripts: scripts.into(),
        owner: Scope::new(),
        session: Cell::new(None),
        sink: Rc::new(Cell::new(None)),
        runs: Cell::new(0),
    })
}
