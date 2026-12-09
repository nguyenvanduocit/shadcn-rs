//! Protocol-neutral data and optional actions at the host boundary.

use crate::contract::{Decision, TextState, ToolPart};
use crate::{ChatcnMessage, ChatcnPart, Json, Role};
use std::rc::Rc;

/// A file whose URL or data URL is owned by the host.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AdapterFile {
    /// The URL or data URL carrying the file.
    pub url: String,
    /// The MIME type of the file.
    pub media_type: String,
    /// The original file name, when known.
    pub filename: Option<String>,
}

/// How a frontend tool completed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AdapterToolOutput {
    /// A successful result to send back to the runtime.
    Value(Json),
    /// A run or tool failure.
    Error(String),
}

/// A request from chat controls to the selected runtime.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AdapterCommand {
    /// The send case.
    Send {
        /// The user's message text.
        text: String,
        /// Attachments chosen by the user, in message order.
        files: Vec<AdapterFile>,
    },
    /// Request cancellation of the active run.
    Stop,
    /// The regenerate case.
    Regenerate {
        /// The target message ID. An optional ID can select the default target.
        message_id: Option<String>,
    },
    /// The answer case.
    Answer {
        /// The approval request's ID.
        approval_id: String,
        /// The answer recorded for the request.
        decision: Decision,
    },
    /// The submit tool output case.
    SubmitToolOutput {
        /// The invocation ID that owns the tool result.
        tool_call_id: String,
        /// The value returned by the tool or its failure.
        output: AdapterToolOutput,
    },
    /// The edit message case.
    EditMessage {
        /// The target message ID. An optional ID can select the default target.
        message_id: String,
        /// The user's message text.
        text: String,
    },
}

/// Actions a runtime can choose to expose. A read-only runtime exposes none.
#[derive(Clone, Default)]
pub struct AdapterActions {
    /// Host callback to send a message.
    pub send: Option<Rc<dyn Fn(String, Vec<AdapterFile>) -> bool>>,
    /// Host callback to stop a run.
    pub stop: Option<Rc<dyn Fn() -> bool>>,
    /// Host callback to replay an assistant turn.
    pub regenerate: Option<Rc<dyn Fn(Option<String>) -> bool>>,
    /// Host callback to answer approval requests.
    pub answer: Option<Rc<dyn Fn(String, Decision) -> bool>>,
    /// Host callback to deliver a tool result.
    pub submit_tool_output: Option<Rc<dyn Fn(String, AdapterToolOutput) -> bool>>,
    /// Host callback to edit an existing user message.
    pub edit_message: Option<Rc<dyn Fn(String, String) -> bool>>,
}

/// Select which of the optional controls a dispatcher exposes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AdapterCapabilities {
    /// Whether this runtime can send a message.
    pub send: bool,
    /// Whether this runtime can stop a run.
    pub stop: bool,
    /// Whether this runtime can replay an assistant turn.
    pub regenerate: bool,
    /// Whether this runtime can answer approval requests.
    pub answer: bool,
    /// Whether this runtime accepts a frontend tool result.
    pub submit_tool_output: bool,
    /// Whether this runtime can edit an existing user message.
    pub edit_message: bool,
}

impl AdapterActions {
    /// Bind supported commands to a host dispatcher.
    #[must_use]
    pub fn from_dispatch(
        capabilities: AdapterCapabilities,
        dispatch: impl Fn(AdapterCommand) -> bool + 'static,
    ) -> Self {
        let dispatch = Rc::new(dispatch);
        let mut actions = Self::default();
        if capabilities.send {
            let dispatch = dispatch.clone();
            actions.send = Some(Rc::new(move |text, files| {
                dispatch(AdapterCommand::Send { text, files })
            }));
        }
        if capabilities.stop {
            let dispatch = dispatch.clone();
            actions.stop = Some(Rc::new(move || dispatch(AdapterCommand::Stop)));
        }
        if capabilities.regenerate {
            let dispatch = dispatch.clone();
            actions.regenerate = Some(Rc::new(move |message_id| {
                dispatch(AdapterCommand::Regenerate { message_id })
            }));
        }
        if capabilities.answer {
            let dispatch = dispatch.clone();
            actions.answer = Some(Rc::new(move |approval_id, decision| {
                dispatch(AdapterCommand::Answer { approval_id, decision })
            }));
        }
        if capabilities.submit_tool_output {
            let dispatch = dispatch.clone();
            actions.submit_tool_output = Some(Rc::new(move |tool_call_id, output| {
                dispatch(AdapterCommand::SubmitToolOutput { tool_call_id, output })
            }));
        }
        if capabilities.edit_message {
            actions.edit_message = Some(Rc::new(move |message_id, text| {
                dispatch(AdapterCommand::EditMessage { message_id, text })
            }));
        }
        actions
    }

    /// Notify the application after it accepts an Always decision. Persistence belongs to the host.
    #[must_use]
    pub fn on_approval_scope(mut self, persist: impl Fn(String) + 'static) -> Self {
        if let Some(answer) = self.answer.take() {
            self.answer = Some(Rc::new(move |id, decision| {
                let always = decision.approved && decision.scope == Some(crate::contract::ApprovalScope::Always);
                let accepted = answer(id.clone(), decision);
                if accepted && always {
                    persist(id);
                }
                accepted
            }));
        }
        self
    }

    /// Route a command if its action exists. Returns the host's acceptance result.
    pub fn dispatch(&self, command: AdapterCommand) -> bool {
        match command {
            AdapterCommand::Send { text, files } => self.send.as_ref().is_some_and(|f| f(text, files)),
            AdapterCommand::Stop => self.stop.as_ref().is_some_and(|f| f()),
            AdapterCommand::Regenerate { message_id } => self.regenerate.as_ref().is_some_and(|f| f(message_id)),
            AdapterCommand::Answer { approval_id, decision } => {
                self.answer.as_ref().is_some_and(|f| f(approval_id, decision))
            }
            AdapterCommand::SubmitToolOutput { tool_call_id, output } => self
                .submit_tool_output
                .as_ref()
                .is_some_and(|f| f(tool_call_id, output)),
            AdapterCommand::EditMessage { message_id, text } => {
                self.edit_message.as_ref().is_some_and(|f| f(message_id, text))
            }
        }
    }
}

/// Run status shared by the reducers.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AdapterStatus {
    #[default]
    /// The adapter can accept another action.
    Ready,
    /// A run is sending events.
    Running,
    /// The runtime is waiting for answers.
    Interrupted,
    /// The active run was cancelled.
    Stopped,
    /// A run or tool failure.
    Error,
}

/// Provide string handling for adapter status.
pub(super) fn string<'a>(value: &'a Json, keys: &[&str]) -> Option<&'a str> {
    keys.iter().find_map(|key| value.get(*key).and_then(Json::as_str))
}

/// Provide role handling for adapter status.
pub(super) fn role(role: &str) -> Option<Role> {
    match role {
        "human" | "user" => Some(Role::User),
        "ai" | "assistant" => Some(Role::Assistant),
        "system" | "developer" => Some(Role::System),
        _ => None,
    }
}

/// Provide parsed handling for adapter status.
pub(super) fn parsed(value: &Json) -> Json {
    value
        .as_str()
        .and_then(|text| serde_json::from_str(text).ok())
        .unwrap_or_else(|| value.clone())
}

/// Provide tool mut handling for adapter status.
pub(super) fn tool_mut<'a>(messages: &'a mut [ChatcnMessage], id: &str) -> Option<&'a mut ToolPart> {
    messages
        .iter_mut()
        .rev()
        .flat_map(|message| message.parts.iter_mut())
        .find_map(|part| match part {
            ChatcnPart::Tool(tool) if tool.tool_call_id == id => Some(tool.as_mut()),
            _ => None,
        })
}

/// Provide finish text handling for adapter status.
pub(super) fn finish_text(messages: &mut [ChatcnMessage]) {
    for part in messages.iter_mut().flat_map(|message| &mut message.parts) {
        if let ChatcnPart::Text { state, .. } | ChatcnPart::Reasoning { state, .. } = part {
            *state = TextState::Done;
        }
    }
}

/// Provide unique id handling for adapter status.
pub(super) fn unique_id(messages: &[ChatcnMessage], stem: &str) -> String {
    let mut ordinal = 0_usize;
    loop {
        let id = format!("{stem}-{ordinal}");
        if !messages.iter().any(|message| message.id == id) {
            return id;
        }
        ordinal = ordinal.saturating_add(1);
    }
}

/// Provide data part handling for adapter status.
pub(super) fn data_part(name: &str, id: Option<String>, data: Json) -> ChatcnPart {
    ChatcnPart::Data {
        name: name.to_owned(),
        id,
        data,
    }
}

/// Provide quiet part handling for adapter status.
pub(super) fn quiet_part(value: &Json) -> ChatcnPart {
    data_part("adapter-part", None, value.clone())
}

/// Provide file part handling for adapter status.
pub(super) fn file_part(file: &AdapterFile) -> ChatcnPart {
    ChatcnPart::File {
        url: file.url.clone(),
        media_type: file.media_type.clone(),
        filename: file.filename.clone(),
    }
}

/// Provide media part handling for adapter status.
pub(super) fn media_part(value: &Json) -> Option<ChatcnPart> {
    let kind = string(value, &["type"])?;
    let media = value
        .get(kind)
        .filter(|part| part.is_object())
        .or_else(|| value.get("source").filter(|source| source.is_object()))
        .unwrap_or(value);
    let mime = string(media, &["mediaType", "media_type", "mimeType", "mime_type"])
        .or_else(|| string(value, &["mediaType", "media_type", "mimeType", "mime_type"]))
        .unwrap_or(match kind {
            "image" | "image_url" => "image/*",
            "audio" | "input_audio" => "audio/*",
            "video" => "video/*",
            _ => "application/octet-stream",
        });
    let sourced = match (string(media, &["type"]), string(media, &["value"])) {
        (Some("url"), Some(value)) => Some(value.to_owned()),
        (Some("data" | "base64"), Some(value)) => Some(format!("data:{mime};base64,{value}")),
        _ => None,
    };
    let url = sourced
        .or_else(|| {
            string(media, &["url", "image", "image_url", "file"])
                .or_else(|| string(value, &["url", "image", "image_url", "file"]))
                .map(str::to_owned)
        })
        .or_else(|| {
            string(media, &["data", "base64"]).map(|data| {
                if data.starts_with("data:") || data.starts_with("https://") || data.starts_with("http://") {
                    data.to_owned()
                } else {
                    format!("data:{mime};base64,{data}")
                }
            })
        })?;
    Some(ChatcnPart::File {
        media_type: mime.to_owned(),
        filename: string(media, &["filename", "name"])
            .or_else(|| {
                value
                    .get("metadata")
                    .and_then(|meta| string(meta, &["filename", "name"]))
            })
            .map(str::to_owned),
        url,
    })
}

/// Provide tool actions handling for adapter status.
pub(crate) fn tool_actions(
    mut props: crate::agents::ToolCallProps,
    actions: &AdapterActions,
) -> crate::agents::ToolCallProps {
    if let Some(answer) = &actions.answer {
        let allow = answer.clone();
        let deny = answer.clone();
        props = props
            .on_approve(move |id, scope| {
                allow(id, Decision::approve(scope));
            })
            .on_deny(move |id, reason| {
                deny(id, Decision::deny(reason));
            });
    }
    props
}

/// Bridge the crate's AI SDK-shaped transport into the same action surface. That transport accepts text sends.
#[must_use]
pub fn ai_sdk_adapter_actions(actions: crate::workspace::ChatcnActions) -> AdapterActions {
    AdapterActions::from_dispatch(
        AdapterCapabilities {
            send: true,
            stop: true,
            regenerate: true,
            answer: true,
            submit_tool_output: true,
            edit_message: true,
        },
        move |command| match command {
            AdapterCommand::Send { text, files } => files.is_empty() && actions.send(text),
            AdapterCommand::Stop => {
                actions.stop();
                true
            }
            AdapterCommand::Regenerate { message_id } => actions.regenerate(message_id.as_deref()),
            AdapterCommand::Answer { approval_id, decision } => {
                if decision.approved {
                    actions.approve(&approval_id, decision.scope.unwrap_or_default())
                } else {
                    actions.deny(&approval_id, decision.reason)
                }
            }
            AdapterCommand::SubmitToolOutput { tool_call_id, output } => actions.submit_tool_output(
                &tool_call_id,
                match output {
                    AdapterToolOutput::Value(value) => Ok(value),
                    AdapterToolOutput::Error(error) => Err(error),
                },
            ),
            AdapterCommand::EditMessage { message_id, text } => actions.edit_message(&message_id, text),
        },
    )
}

#[derive(Clone)]
enum Inbound {
    Event(Json),
    Finish,
    Fail(String),
}

/// A transport's handle to its own run on the UI thread. Events from superseded runs are ignored.
#[derive(Clone, Copy)]
pub struct AdapterRun {
    generation: Option<u64>,
    port: gui::Port<(u64, Inbound)>,
}

impl AdapterRun {
    /// Feed a decoded protocol event.
    pub fn event(self, event: Json) {
        if let Some(generation) = self.generation {
            self.port.post((generation, Inbound::Event(event)));
        }
    }

    /// Close this stream after its last event.
    pub fn finish(self) {
        if let Some(generation) = self.generation {
            self.port.post((generation, Inbound::Finish));
        }
    }

    /// Terminate this stream with an error.
    pub fn fail(self, error: impl Into<String>) {
        if let Some(generation) = self.generation {
            self.port.post((generation, Inbound::Fail(error.into())));
        }
    }
}

/// State and actions owned by the instance that set up the adapter.
#[derive(Clone)]
pub struct AdapterRuntime<S: 'static> {
    state: gui::Signal<S>,
    /// The controls supported by this runtime.
    pub actions: AdapterActions,
}

impl<S: Clone + 'static> AdapterRuntime<S> {
    /// The tracked state, or none after the owning instance is disposed.
    #[must_use]
    pub fn state(&self) -> Option<S> {
        self.with_state(Clone::clone)
    }

    /// Borrow the tracked state without copying the transcript.
    pub fn with_state<T>(&self, f: impl FnOnce(&S) -> T) -> Option<T> {
        self.state.is_alive().then(|| self.state.with(f))
    }
}

/// Effect for this component.
pub(super) enum Effect<R> {
    /// The hold case.
    Hold,
    /// The open case.
    Open(R),
    /// The stop case.
    Stop(R),
    /// The notify case.
    Notify(R),
}

/// Runtime state for this component.
pub(super) trait RuntimeState: Clone + PartialEq + 'static {
    fn event(&mut self, event: &Json);
    fn finish(&mut self);
    fn fail(&mut self, error: String);
}

/// Provide runtime handling for runtime state.
pub(super) fn runtime<S: RuntimeState, R: 'static>(
    initial: S,
    capabilities: AdapterCapabilities,
    command: impl Fn(&mut S, AdapterCommand) -> Option<Effect<R>> + 'static,
    transport: impl Fn(R, AdapterRun) + 'static,
) -> AdapterRuntime<S> {
    let state = gui::Signal::new(initial);
    let generation = gui::Signal::new(0_u64);
    let active = gui::Signal::new(None);
    let owner = gui::Scope::new();
    let guard = crate::evals::scores_parts::OnePress::new(|| ());
    let port = gui::port(move |(id, inbound): (u64, Inbound)| {
        if active.get_untracked() != Some(id) {
            return;
        }
        gui::batch(|| {
            if !matches!(&inbound, Inbound::Event(_)) {
                active.set(None);
            }
            state.update(move |state| match inbound {
                Inbound::Event(event) => state.event(&event),
                Inbound::Finish => state.finish(),
                Inbound::Fail(error) => state.fail(error),
            });
        });
    });
    let actions = AdapterActions::from_dispatch(capabilities, move |action| {
        if !owner.is_alive() {
            return false;
        }
        let mut handled = false;
        guard.run(|| {
            let mut next = state.get_untracked();
            // Formatters and other host code run outside the signal's borrow.
            let operation = command(&mut next, action);
            if !owner.is_alive() {
                return;
            }
            let Some(operation) = operation else {
                state.set(next);
                return;
            };
            let mut run = None;
            let request = gui::batch(|| {
                let request = match operation {
                    Effect::Hold => None,
                    Effect::Open(request) => {
                        let next = generation.get_untracked().wrapping_add(1);
                        generation.set(next);
                        active.set(Some(next));
                        run = Some(next);
                        Some(request)
                    }
                    Effect::Stop(request) => {
                        active.set(None);
                        Some(request)
                    }
                    Effect::Notify(request) => Some(request),
                };
                state.set(next);
                request
            });
            handled = true;
            if owner.is_alive()
                && let Some(request) = request
            {
                transport(request, AdapterRun { generation: run, port });
            }
        });
        handled
    });
    AdapterRuntime { state, actions }
}
