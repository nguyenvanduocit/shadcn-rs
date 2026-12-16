//! Full chat surface over the shared Conversation, MessageParts and PromptInput.
use crate::agents::{ToolCallProps, ToolCallVariant, ToolRenderers, render_tool_part};
use crate::chat_layouts::core::{Chat, ThreadParts, thread};
use crate::composer::{
    AttachmentProps, AttachmentStatus, ComposerFile, FileDrop, FileRules, ModelOption, ModelPickerProps, ModelProvider,
    PromptEditor, PromptInputProps, ReasoningEffortProps, SendStatus, attachment, attachment_list, model_picker,
    prompt_input, prompt_input_attach_button, reasoning_effort,
};
use crate::content::{MarkdownProps, markdown};
use crate::contract::{ApprovalScope, ToolPart};
use crate::conversation::{
    EmptyStateProps, Feedback, MessageErrorKind, MessageErrorProps, MessagePartsProps, ScrollToBottomProps, Suggestion,
    ThinkingIndicatorProps, empty_state, message_error, message_feedback, scroll_to_bottom, thinking_indicator,
};
use crate::evals::scores_parts::OnePress;
use crate::workspace::ChatcnChat;
use crate::{ChatcnMessage, ChatcnPart, Json, StreamStatus, ToolDisplayState};
use crate::{read, use_chatcn};
use gui::component::once::component;
use gui::component::{dynamic_view, each, once::use_model, show};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Bind, Computed, Div, Key, Signal, TextField};
use gui::{Callback, Element, div, text, text_bound};
use shadcn::{ButtonSize, ButtonVariant, button};
use std::rc::Rc;

/// A block slot rendered in the scope that displays it.
pub type BlockSlot = Rc<dyn Fn() -> Element>;
/// Provide column handling for this component.
pub(crate) fn column(gap: f32) -> Div {
    div()
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(gap)
        .min_width(0.0)
}
/// Provide row handling for this component.
pub(crate) fn row(gap: f32) -> Div {
    div()
        .display(Display::Flex)
        .align_items(Align::Center)
        .gap(gap)
        .min_width(0.0)
}
/// Provide control handling for this component.
pub(crate) fn control(name: &'static str, words: impl Into<String>, f: impl Fn() + 'static) -> Div {
    button(ButtonVariant::Ghost, ButtonSize::Sm)
        .named(name)
        .child(text(words))
        .on_click(move |_| f())
        .into_div()
}

/// One requested prompt, including the option values in effect at send time.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BlockPrompt {
    /// Prompt text including intentional whitespace.
    pub text: String,
    /// Model id, when a model is selected.
    pub model: Option<String>,
    /// Reasoning effort, when the block shows the control.
    pub reasoning_effort: Option<String>,
    /// Resolved attachments or local files available to the host.
    pub attachments: Vec<BlockAttachment>,
}
/// A composer attachment and the address that the host supplied.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BlockAttachment {
    /// Stable id scoped to this composer.
    pub id: String,
    /// File metadata and any pasted text.
    pub file: ComposerFile,
    /// Resolved URL, when supplied by an uploader.
    pub url: Option<String>,
}
/// Latest report from an application's uploader.
#[derive(Clone, Debug, PartialEq)]
pub struct BlockUpload {
    /// Attachment id from the upload request.
    pub id: String,
    /// Fraction sent, when known.
    pub progress: Option<f32>,
    /// Final upload address.
    pub url: Option<String>,
    /// Actionable failure, if any.
    pub error: Option<String>,
}
/// Callbacks shared by the chat blocks.
#[derive(Clone, Default)]
pub struct BlockChatActions {
    /// Send a request and return whether it was accepted.
    pub send: Option<Callback<BlockPrompt, bool>>,
    /// Stop the current answer.
    pub stop: Option<Callback<()>>,
    /// Regenerate the named answer or retry the latest answer.
    pub regenerate: Option<Callback<Option<String>>>,
    /// Approve a pending call.
    pub approve: Option<Callback<(String, ApprovalScope)>>,
    /// Deny a pending call, with an optional reason.
    pub deny: Option<Callback<(String, Option<String>)>>,
    /// Hand a request sent while a run is busy to the caller's queue, and return whether it was taken. Set, the
    /// coding block keeps no queue of its own and delivers nothing when the run ends: the caller's queue is the
    /// truth.
    pub enqueue: Option<Callback<BlockPrompt, bool>>,
    /// Edit a sent request: hears the message's id and its text. Set, user messages show Edit.
    pub edit: Option<Callback<(String, String)>>,
}
impl BlockChatActions {
    /// Register a sender whose result decides whether the draft clears.
    pub fn on_send(mut self, f: impl Fn(BlockPrompt) -> bool + 'static) -> Self {
        self.send = Some(Callback::new(f));
        self
    }
    /// Register an editor for sent requests; it hears the message's id and text.
    pub fn on_edit(mut self, f: impl Fn((String, String)) + 'static) -> Self {
        self.edit = Some(Callback::new(f));
        self
    }
    /// Register the caller's queue for requests sent while a run is busy.
    pub fn on_enqueue(mut self, f: impl Fn(BlockPrompt) -> bool + 'static) -> Self {
        self.enqueue = Some(Callback::new(f));
        self
    }
    setters!(stop:Option<Callback<()>>,regenerate:Option<Callback<Option<String>>>,
         approve:Option<Callback<(String,ApprovalScope)>>,deny:Option<Callback<(String,Option<String>)>>);
    /// Provide with runtime handling for block chat actions.
    pub(crate) fn with_runtime(mut self, chat: Option<&ChatcnChat>) -> Self {
        let Some(chat) = chat else {
            return self;
        };
        let runtime = chat.actions.clone();
        self.send.get_or_insert_with(|| {
            let a = runtime.clone();
            Callback::new(move |prompt: BlockPrompt| prompt.attachments.is_empty() && a.send(prompt.text))
        });
        self.stop.get_or_insert_with(|| {
            let a = runtime.clone();
            Callback::new(move |()| a.stop())
        });
        self.regenerate.get_or_insert_with(|| {
            let a = runtime.clone();
            Callback::new(move |id: Option<String>| {
                a.regenerate(id.as_deref());
            })
        });
        self.approve.get_or_insert_with(|| {
            let a = runtime.clone();
            Callback::new(move |(id, scope): (String, ApprovalScope)| {
                a.approve(&id, scope);
            })
        });
        self.deny.get_or_insert_with(|| {
            Callback::new(move |(id, reason): (String, Option<String>)| {
                runtime.deny(&id, reason);
            })
        });
        self
    }
}

/// The default, absent or caller-rendered chat header.
#[derive(Clone, Default)]
pub enum ChatbotHeader {
    /// Title and reset control.
    #[default]
    Default,
    /// Omit the header.
    Hidden,
    /// Draw a replacement.
    Custom(BlockSlot),
}

/// Inputs and actions for this component.
#[non_exhaustive]
#[derive(Clone)]
pub struct ChatbotProps {
    /// Chat.
    pub chat: Option<ChatcnChat>,
    /// Messages.
    pub messages: Value<Option<Vec<ChatcnMessage>>>,
    /// Status.
    pub status: Value<Option<StreamStatus>>,
    /// Error.
    pub error: Value<Option<String>>,
    /// Actions.
    pub actions: BlockChatActions,
    /// Title.
    pub title: Value<Option<String>>,
    /// Header.
    pub header: ChatbotHeader,
    /// Header actions.
    pub header_actions: Option<BlockSlot>,
    /// Footer.
    pub footer: Option<BlockSlot>,
    /// On new chat.
    pub on_new_chat: Option<Callback<()>>,
    /// Empty title.
    pub empty_title: Value<String>,
    /// Empty description.
    pub empty_description: Value<String>,
    /// Suggestions.
    pub suggestions: Value<Vec<Suggestion>>,
    /// Models.
    pub models: Value<Vec<ModelOption>>,
    /// Providers.
    pub providers: Value<Vec<ModelProvider>>,
    /// Model.
    pub model: Bind<Option<String>>,
    /// Reasoning effort.
    pub reasoning_effort: Bind<Option<String>>,
    /// Placeholder.
    pub placeholder: Value<String>,
    /// Attachments.
    pub attachments: Value<bool>,
    /// Accept.
    pub accept: String,
    /// Max file size.
    pub max_file_size: u64,
    /// Upload file.
    pub upload_file: Option<Callback<(String, ComposerFile)>>,
    /// Uploads.
    pub uploads: Value<Vec<BlockUpload>>,
    /// File drop.
    pub file_drop: Option<FileDrop>,
    /// On pick files.
    pub on_pick_files: Option<Callback<FileDrop>>,
    /// Tool renderers.
    pub tool_renderers: Option<ToolRenderers>,
    /// Tool variant.
    pub tool_variant: ToolCallVariant,
    /// On feedback.
    pub on_feedback: Option<Callback<(String, Feedback, Vec<String>)>>,
    /// Full height.
    pub full_height: Value<bool>,
    /// Auto focus.
    pub auto_focus: Value<bool>,
}
impl Default for ChatbotProps {
    fn default() -> Self {
        Self {
            chat: None,
            messages: Value::Fixed(None),
            status: Value::Fixed(None),
            error: Value::Fixed(None),
            actions: BlockChatActions::default(),
            title: Value::Fixed(None),
            header: ChatbotHeader::Default,
            header_actions: None,
            footer: None,
            on_new_chat: None,
            empty_title: Value::Fixed("How can I help?".to_owned()),
            empty_description: Value::Fixed("Ask a question or choose a starter.".to_owned()),
            suggestions: Value::Fixed(Vec::new()),
            models: Value::Fixed(Vec::new()),
            providers: Value::Fixed(Vec::new()),
            model: Bind::default(),
            reasoning_effort: Bind::default(),
            placeholder: Value::Fixed("Ask anything…".to_owned()),
            attachments: Value::Fixed(true),
            accept: String::new(),
            max_file_size: 20 * 1024 * 1024,
            upload_file: None,
            uploads: Value::Fixed(Vec::new()),
            file_drop: None,
            on_pick_files: None,
            tool_renderers: None,
            tool_variant: ToolCallVariant::Inline,
            on_feedback: None,
            full_height: Value::Fixed(false),
            auto_focus: Value::Fixed(false),
        }
    }
}
impl ChatbotProps {
    setters!(chat: Option<ChatcnChat>, actions: BlockChatActions, header: ChatbotHeader, header_actions: Option<BlockSlot>, footer: Option<BlockSlot>, model: Bind<Option<String>>, reasoning_effort: Bind<Option<String>>, accept: String, max_file_size: u64, file_drop: Option<FileDrop>, tool_renderers: Option<ToolRenderers>, tool_variant: ToolCallVariant);
    /// Bind messages to a value or getter.
    #[must_use]
    pub fn messages<M>(mut self, value: impl IntoValue<Option<Vec<ChatcnMessage>>, M>) -> Self {
        self.messages = value.into_value();
        self
    }

    /// Bind status to a value or getter.
    #[must_use]
    pub fn status<M>(mut self, value: impl IntoValue<Option<StreamStatus>, M>) -> Self {
        self.status = value.into_value();
        self
    }

    /// Bind error to a value or getter.
    #[must_use]
    pub fn error<M>(mut self, value: impl IntoValue<Option<String>, M>) -> Self {
        self.error = value.into_value();
        self
    }

    /// Bind title to a value or getter.
    #[must_use]
    pub fn title<M>(mut self, value: impl IntoValue<Option<String>, M>) -> Self {
        self.title = value.into_value();
        self
    }

    /// Register the new chat handler.
    #[must_use]
    pub fn on_new_chat(mut self, f: impl Fn() + 'static) -> Self {
        self.on_new_chat = Some(Callback::from(move |()| f()));
        self
    }

    /// Bind empty title to a value or getter.
    #[must_use]
    pub fn empty_title<M>(mut self, value: impl IntoValue<String, M>) -> Self {
        self.empty_title = value.into_value();
        self
    }

    /// Bind empty description to a value or getter.
    #[must_use]
    pub fn empty_description<M>(mut self, value: impl IntoValue<String, M>) -> Self {
        self.empty_description = value.into_value();
        self
    }

    /// Bind suggestions to a value or getter.
    #[must_use]
    pub fn suggestions<M>(mut self, value: impl IntoValue<Vec<Suggestion>, M>) -> Self {
        self.suggestions = value.into_value();
        self
    }

    /// Bind models to a value or getter.
    #[must_use]
    pub fn models<M>(mut self, value: impl IntoValue<Vec<ModelOption>, M>) -> Self {
        self.models = value.into_value();
        self
    }

    /// Bind providers to a value or getter.
    #[must_use]
    pub fn providers<M>(mut self, value: impl IntoValue<Vec<ModelProvider>, M>) -> Self {
        self.providers = value.into_value();
        self
    }

    /// Bind placeholder to a value or getter.
    #[must_use]
    pub fn placeholder<M>(mut self, value: impl IntoValue<String, M>) -> Self {
        self.placeholder = value.into_value();
        self
    }

    /// Bind attachments to a value or getter.
    #[must_use]
    pub fn attachments<M>(mut self, value: impl IntoValue<bool, M>) -> Self {
        self.attachments = value.into_value();
        self
    }

    /// Register the upload file handler.
    #[must_use]
    pub fn upload_file(mut self, f: impl Fn((String, ComposerFile)) + 'static) -> Self {
        self.upload_file = Some(Callback::from(f));
        self
    }

    /// Bind uploads to a value or getter.
    #[must_use]
    pub fn uploads<M>(mut self, value: impl IntoValue<Vec<BlockUpload>, M>) -> Self {
        self.uploads = value.into_value();
        self
    }

    /// Register the pick files handler.
    #[must_use]
    pub fn on_pick_files(mut self, f: impl Fn(FileDrop) + 'static) -> Self {
        self.on_pick_files = Some(Callback::from(f));
        self
    }

    /// Register the feedback handler.
    #[must_use]
    pub fn on_feedback(mut self, f: impl Fn((String, Feedback, Vec<String>)) + 'static) -> Self {
        self.on_feedback = Some(Callback::from(f));
        self
    }

    /// Bind full height to a value or getter.
    #[must_use]
    pub fn full_height<M>(mut self, value: impl IntoValue<bool, M>) -> Self {
        self.full_height = value.into_value();
        self
    }

    /// Bind auto focus to a value or getter.
    #[must_use]
    pub fn auto_focus<M>(mut self, value: impl IntoValue<bool, M>) -> Self {
        self.auto_focus = value.into_value();
        self
    }
}
impl ChatbotProps {
    /// Initial model when locally owned.
    pub fn default_model(mut self, value: Option<String>) -> Self {
        self.model = self.model.with_default(value);
        self
    }
    /// Observe model changes.
    pub fn on_model_change(mut self, action: impl Into<Callback<Option<String>>>) -> Self {
        self.model = self.model.on_change(action);
        self
    }
}
impl ChatbotProps {
    /// Initial reasoning effort when locally owned.
    pub fn default_reasoning_effort(mut self, value: Option<String>) -> Self {
        self.reasoning_effort = self.reasoning_effort.with_default(value);
        self
    }
    /// Observe reasoning effort changes.
    pub fn on_reasoning_effort_change(mut self, action: impl Into<Callback<Option<String>>>) -> Self {
        self.reasoning_effort = self.reasoning_effort.on_change(action);
        self
    }
}

/// A composer key hook: true when it handled the key.
pub(crate) type KeyHook = Rc<dyn Fn(&gui::KeyEvent) -> bool>;

/// Optional composition used by the agent blocks.
#[derive(Clone, Default)]
pub(crate) struct ChatSlots {
    /// Shown above the thread.
    pub(crate) before_thread: Option<BlockSlot>,
    /// The before composer for this record.
    pub(crate) before_composer: Option<BlockSlot>,
    /// The tools for this record.
    pub(crate) tools: Option<BlockSlot>,
    /// The parts for this record.
    pub(crate) parts: Option<crate::chat_layouts::core::Parts>,
    /// The key for this record.
    pub(crate) key: Option<KeyHook>,
    /// The queue while busy for this record.
    pub(crate) queue_while_busy: bool,
    /// Whether to hide the composer.
    pub(crate) hide_composer: bool,
    /// The draft for this record.
    pub(crate) draft: Option<Signal<String>>,
}

/// Provide title of handling for chat slots.
pub(crate) fn title_of(messages: &[ChatcnMessage], fallback: &str) -> String {
    messages
        .iter()
        .find(|m| m.role == crate::Role::User)
        .map(ChatcnMessage::text)
        .and_then(|t| t.lines().find(|line| !line.trim().is_empty()).map(str::to_owned))
        .unwrap_or_else(|| fallback.to_owned())
}
fn error_kind(error: &str) -> MessageErrorKind {
    let text = error.to_ascii_lowercase();
    if ["429", "rate limit", "too many requests"]
        .iter()
        .any(|needle| text.contains(needle))
    {
        MessageErrorKind::RateLimit
    } else if ["context length", "context window", "maximum context"]
        .iter()
        .any(|needle| text.contains(needle))
    {
        MessageErrorKind::Context
    } else if ["safety filter", "content filter", "moderation"]
        .iter()
        .any(|needle| text.contains(needle))
    {
        MessageErrorKind::Filtered
    } else if ["network", "connection", "offline", "timeout"]
        .iter()
        .any(|needle| text.contains(needle))
    {
        MessageErrorKind::Network
    } else {
        MessageErrorKind::Generic
    }
}
/// Provide tool props handling for chat slots.
pub(crate) fn tool_props(
    tool: &ToolPart,
    variant: ToolCallVariant,
    actions: &BlockChatActions,
    stopped: bool,
) -> ToolCallProps {
    let mut p = ToolCallProps::from_part(tool).variant(variant);
    if stopped && !p.state.is_final() {
        p.state = ToolDisplayState::Cancelled;
    }
    p.on_approve = actions.approve.clone();
    p.on_deny = actions.deny.clone();
    p
}

fn parts_with_tools(
    m: Computed<ChatcnMessage>,
    props: MessagePartsProps,
    renderers: ToolRenderers,
    variant: ToolCallVariant,
    actions: BlockChatActions,
    stopped: impl Fn() -> bool + Clone + 'static,
) -> MessagePartsProps {
    // MessageParts supports custom keyed data views. Represent each tool
    // there without changing the ordering of the other message parts.
    let mut p = props.data("block-tool-renderer", move |key| {
        let source = key;
        let tool = move || {
            m.with(|message| {
                source.with(|id| {
                    message
                        .tools()
                        .find(|t| Some(t.tool_call_id.as_str()) == id.as_str())
                        .cloned()
                })
            })
            .unwrap_or_default()
        };
        let r = renderers.clone();
        let action = actions.clone();
        let stopped = stopped.clone();
        render_tool_part(move || tool_props(&tool(), variant, &action, stopped()), &r)
    });
    p.message = (move || {
        let mut message = m.get();
        for part in &mut message.parts {
            if let ChatcnPart::Tool(tool) = part {
                let id = tool.tool_call_id.clone();
                *part = ChatcnPart::Data {
                    name: "block-tool-renderer".to_owned(),
                    id: Some(id.clone()),
                    data: Json::String(id),
                };
            }
        }
        message
    })
    .into_value();
    p.render_text(|words, streaming| {
        markdown(
            MarkdownProps::default()
                .text(move || words.get())
                .streaming(move || streaming.get())
                .announce(false),
        )
    })
}

fn feedback_row(
    message: Computed<ChatcnMessage>,
    status: impl Fn() -> StreamStatus + Clone + 'static,
    active: impl Fn() -> bool + Clone + 'static,
    on_feedback: Option<Callback<(String, Feedback, Vec<String>)>>,
    regenerate: Option<Callback<Option<String>>>,
) -> Element {
    let guard = OnePress::new(|| ());
    let state = Signal::new(None::<Feedback>);
    let copy = crate::hooks::use_copy();
    let chosen = on_feedback.clone();
    let reason = on_feedback;
    row(4.0)
        .child(show(
            move || {
                status() == StreamStatus::Ready
                    && message.with(|m| m.role == crate::Role::Assistant && !m.text().is_empty())
                    && !active()
            },
            move || {
                let (chosen, reason, regenerate) = (chosen.clone(), reason.clone(), regenerate.clone());
                row(4.0)
                    .child(control("chatbot-copy", "Copy response", move || {
                        copy.copy(message.with(ChatcnMessage::text))
                    }))
                    .when_some(chosen, |d, f| {
                        d.child(
                            message_feedback()
                                .value(state)
                                .on_value_change(move |next: Option<Feedback>| {
                                    if next == Some(Feedback::Up) {
                                        f.call((message.with(|m| m.id.clone()), Feedback::Up, Vec::new()));
                                    }
                                })
                                .on_reason(move |reasons, note| {
                                    let mut reasons = reasons;
                                    reasons.extend(note);
                                    if let Some(f) = &reason {
                                        f.call((message.with(|m| m.id.clone()), Feedback::Down, reasons));
                                    }
                                }),
                        )
                    })
                    .when_some(regenerate, |d, f| {
                        d.child(control("chatbot-retry-answer", "Retry response", move || {
                            guard.run(|| {
                                f.call(Some(message.with(|m| m.id.clone())));
                            })
                        }))
                    })
            },
        ))
        .into_element()
}

/// Mount a full, transport-independent chat.
pub fn chatbot(p: ChatbotProps) -> Element {
    chat_surface(p, ChatSlots::default())
}

/// Provide chat surface handling for chat slots.
pub(crate) fn chat_surface(p: ChatbotProps, slots: ChatSlots) -> Element {
    component(move || {
        let c = use_chatcn();
        let (msg_source, status_source, error_source) = (p.clone(), p.clone(), p.clone());
        let messages = Computed::new(move || {
            read(&msg_source.messages)
                .unwrap_or_else(|| msg_source.chat.as_ref().map_or_else(Vec::new, ChatcnChat::messages))
        });
        let status = Computed::new(move || {
            read(&status_source.status)
                .or_else(|| status_source.chat.as_ref().map(ChatcnChat::status))
                .unwrap_or_default()
        });
        let error = Computed::new(move || {
            read(&error_source.error).or_else(|| error_source.chat.as_ref().and_then(ChatcnChat::error))
        });
        let actions = p.actions.clone().with_runtime(p.chat.as_ref());
        let model = use_model(p.model.clone());
        let effort = use_model(p.reasoning_effort.clone());
        let field = TextField::new("");
        let draft = slots.draft;
        let autofocus = p.auto_focus.clone();
        gui::on_mounted(move || {
            if let Some(draft) = draft {
                field.set_text(draft.get_untracked());
            }
            if read(&autofocus) {
                field.focus.focus();
            }
        });
        let last_stopped = Signal::new(None::<String>);
        let files = Signal::new(Vec::<BlockAttachment>::new());
        let serial = Signal::new(0_u64);
        let file_error = Signal::new(String::new());
        let drop = p.file_drop.unwrap_or_default();
        let attachment_props = p.clone();
        let uploads = Computed::new(move || read(&attachment_props.uploads));
        let send_guard = OnePress::new(|| ());
        let stop_guard = OnePress::new(move || status.get());
        let waiting = Signal::new(false);
        let _answered = gui::watch(
            move || (status.get(), messages.with(Vec::len)),
            move |_, _| waiting.set(false),
        );
        let stop_callback = actions.stop.clone();
        let can_stop = stop_callback.is_some();
        let stop = move || {
            if !status.get_untracked().is_busy() {
                return false;
            }
            if let Some(f) = &stop_callback {
                if stop_guard.take() {
                    last_stopped.set(messages.with_untracked(|m| {
                        m.last()
                            .filter(|m| m.role == crate::Role::Assistant)
                            .map(|m| m.id.clone())
                    }));
                    f.call(());
                }
                return true;
            }
            false
        };
        let send_action = actions.send.clone();
        let queue = slots.queue_while_busy;
        let allow_attachments = p.attachments.clone();
        let uploader = p.upload_file.is_some();
        let can_send = send_action.is_some();
        let ready = move || {
            can_send
                && !waiting.get()
                && (queue || !status.get().is_busy())
                && (!read(&allow_attachments)
                    || !uploader
                    || files.with(|files| {
                        uploads.with(|uploads| {
                            files.iter().all(|file| {
                                uploads.iter().any(|upload| {
                                    upload.id == file.id && upload.url.is_some() && upload.error.is_none()
                                })
                            })
                        })
                    }))
        };
        let send_ready = ready.clone();
        let model_fallback = p.models.clone();
        let file_policy = p.attachments.clone();
        let send = move |text: String| {
            if field.edit.with_untracked(|edit| edit.preedit().is_some()) || !gui::untracked(&send_ready) {
                return;
            }
            let using_files = read(&file_policy);
            let listed = if using_files { files.get_untracked() } else { Vec::new() };
            if text.trim().is_empty() && listed.is_empty() {
                return;
            }
            let attachment = uploads.get_untracked();
            let attachments = listed
                .into_iter()
                .map(|mut f| {
                    f.url = attachment
                        .iter()
                        .find(|upload| upload.id == f.id)
                        .and_then(|u| u.url.clone());
                    f
                })
                .collect();
            let prompt = BlockPrompt {
                text,
                model: model
                    .get_untracked()
                    .flatten()
                    .or_else(|| read(&model_fallback).first().map(|item| item.id.clone())),
                reasoning_effort: effort.get_untracked().flatten(),
                attachments,
            };
            let queued = queue && status.get_untracked().is_busy();
            let mut sent = false;
            send_guard.run(|| {
                waiting.set(!queued);
                sent = send_action.as_ref().and_then(|f| f.call(prompt)).unwrap_or(false);
                if !sent {
                    waiting.set(false);
                }
            });
            if sent {
                field.set_text("");
                files.set(Vec::new());
                file_error.set(String::new());
                last_stopped.set(None);
            }
        };
        let reset = p.on_new_chat.clone();
        let can_reset = reset.is_some();
        let reset_stop = stop.clone();
        let new_chat = move || {
            if let Some(f) = &reset {
                let _ = reset_stop();
                f.call(());
                field.set_text("");
                files.set(Vec::new());
                file_error.set(String::new());
                last_stopped.set(None);
            }
        };
        let stop_keys = stop.clone();
        let add_key = slots.key.clone();
        let start_key = new_chat.clone();
        let prompt_label = p.placeholder.clone();
        let files_present = p.attachments.clone();
        let incoming = p.attachments.clone();
        let drop_for_host = drop;
        let picker = p.on_pick_files.clone();
        let upload = p.upload_file.clone();
        let rejected = p.clone();
        let send_submit = send.clone();
        let stop_action = stop.clone();
        let has_send = actions.send.is_some();
        let composer_props = PromptInputProps::default()
            .status(move || {
                if queue || !can_stop {
                    SendStatus::Idle
                } else {
                    SendStatus::from(status.get())
                }
            })
            .placeholder(move || read(&prompt_label))
            .ready(ready)
            .has_content(move || read(&files_present) && files.with(|v| !v.is_empty()))
            .clear_on_submit(false)
            .rules(FileRules::accept(&p.accept).max_size(Some(p.max_file_size)))
            .drop(drop)
            .on_files(move |incoming_files, _| {
                if !read(&incoming) {
                    return;
                }
                for file in incoming_files {
                    let id = serial.get_untracked().to_string();
                    serial.update(|n| *n = n.wrapping_add(1));
                    files.update(|files| {
                        files.push(BlockAttachment {
                            id: id.clone(),
                            file: file.clone(),
                            url: None,
                        })
                    });
                    if let Some(f) = &upload {
                        f.call((id, file));
                    }
                }
                file_error.set(String::new());
            })
            .on_files_rejected(move |_| {
                file_error.set(format!(
                    "Choose an accepted file under {} bytes.",
                    rejected.max_file_size
                ))
            })
            .on_pick(move || {
                if let Some(f) = &picker {
                    f.call(drop_for_host);
                }
            })
            .on_stop(move || {
                stop_action();
            })
            .on_submit(move |submission| send_submit(submission.text));
        let (picker_props, attach_display) = (p.clone(), p.clone());
        let can_pick = p.on_pick_files.is_some();
        let model_opts = Computed::new(move || (read(&picker_props.models), read(&picker_props.providers)));
        let custom_tools = slots.tools.clone();
        let live_stop = stop;
        let send_files = p.attachments.clone();
        let prompt = prompt_input(composer_props);
        let prompt = match draft {
            Some(draft) => prompt.model(draft),
            None => prompt,
        };
        let prompt = prompt
            .editor(PromptEditor::default().field(field).keys(move |h, ev| {
                if ev.is(gui::NamedKey::Escape) && (!queue || h.text().trim().is_empty()) && stop_keys() {
                    return true;
                }
                add_key.as_ref().is_some_and(|handler| handler(ev))
            }))
            .tools(move || {
                row(4.0)
                    .children(custom_tools.as_ref().map(|f| f()))
                    .child(show(
                        {
                            let v = attach_display.attachments.clone();
                            move || can_pick && read(&v)
                        },
                        prompt_input_attach_button,
                    ))
                    .child(dynamic_view(
                        move || model_opts.get(),
                        move |(options, providers)| {
                            if options.is_empty() {
                                return Element::Empty;
                            }
                            let first = options.first().map(|m| m.id.clone()).unwrap_or_default();
                            model_picker(ModelPickerProps::new(options.clone(), providers.clone()))
                                .value(move || model.get().flatten().unwrap_or_else(|| first.clone()))
                                .on_change(move |v| model.set(Some(v)))
                                .into_element()
                        },
                    ))
                    .child(show(
                        {
                            let any = effort.is_controlled();
                            move || any || effort.get().flatten().is_some()
                        },
                        move || {
                            reasoning_effort(ReasoningEffortProps::default())
                                .value(move || effort.get().flatten().unwrap_or_else(|| "medium".to_owned()))
                                .on_change(move |v| effort.set(Some(v)))
                        },
                    ))
                    .child(show(move || can_stop && queue && status.get().is_busy(), {
                        let live_stop = live_stop.clone();
                        move || {
                            control("chatbot-stop", "Stop", {
                                let f = live_stop.clone();
                                move || {
                                    f();
                                }
                            })
                        }
                    }))
            })
            .attachments(
                move || read(&send_files) && files.with(|v| !v.is_empty()),
                move || {
                    attachment_list(
                        Some(field.focus),
                        each(
                            move || files.get(),
                            |f| f.id.clone(),
                            move |entry| {
                                let id = entry.key();
                                let item = entry.item_untracked();
                                let kick = id.clone();
                                let mut a = AttachmentProps::new(item.file.name.clone());
                                a.size = Some(item.file.size);
                                a.media_type = item.file.media_type;
                                a.preview = item.file.preview;
                                a.status = (move || {
                                    uploads.with(|u| match u.iter().find(|u| u.id == entry.key()) {
                                        Some(r) if r.error.is_some() => AttachmentStatus::Error,
                                        Some(r) if r.url.is_some() => AttachmentStatus::Ready,
                                        _ if uploader => AttachmentStatus::Uploading,
                                        _ => AttachmentStatus::Ready,
                                    })
                                })
                                .into_value();
                                let matches = id;
                                a.progress = (move || {
                                    uploads.with(|u| {
                                        u.iter()
                                            .find(|u| u.id == matches)
                                            .and_then(|u| u.progress)
                                            .unwrap_or_default()
                                    })
                                })
                                .into_value();
                                a.on_remove =
                                    Some(Callback::new(move |()| files.update(|f| f.retain(|v| v.id != kick))));
                                attachment(a)
                            },
                        ),
                    )
                },
            );
        let source = p.clone();
        let empty_send = send;
        let chat = Chat {
            messages: (move || messages.get()).into_value(),
            status: (move || {
                if status.get() == StreamStatus::Error {
                    StreamStatus::Ready
                } else {
                    status.get()
                }
            })
            .into_value(),
            ..Chat::default()
        };
        let renderers = p.tool_renderers.clone().unwrap_or_else(ToolRenderers::all);
        let part_actions = actions.clone();
        let variant = p.tool_variant;
        let parts_next = slots.parts.clone();
        let feedback = p.on_feedback.clone();
        let edit = actions.edit.clone();
        let retry = actions.regenerate;
        let feedback_retry = retry.clone();
        let head = p.title.clone();
        let bar = p.header_actions.clone();
        let reset_button = new_chat;
        let latest = Computed::new(move || messages.with(|m| m.last().map(|x| x.id.clone())));
        let stopped = Computed::new(move || last_stopped.get());
        let error_slot = error;
        let pending_thought = move || {
            status.get() == StreamStatus::Submitted
                && messages.with(|m| m.last().is_none_or(|m| m.role != crate::Role::Assistant))
        };
        let height = p.full_height.clone();
        column(0.0)
            .named("chatbot")
            .width(pct(100.0))
            .height(move || pct(100.0))
            .min_height(move || if read(&height) { 100.0 } else { 0.0 })
            .overflow(Overflow::Hidden)
            .background(move || Some(c.get().bg))
            .on_key_down(move |ev| {
                if can_reset
                    && ev.modifiers.primary()
                    && ev.modifiers.shift
                    && matches!(&ev.key,Key::Character(k) if k.eq_ignore_ascii_case("o"))
                {
                    if !ev.repeat {
                        start_key();
                    }
                    return true;
                }
                false
            })
            .child(match p.header {
                ChatbotHeader::Default => row(8.0)
                    .named("chatbot-header")
                    .min_height(48.0)
                    .padding_x(16.0)
                    .border_bottom(1.0)
                    .border_color(move || c.get().border)
                    .child(
                        text_bound(move || read(&head).unwrap_or_else(|| messages.with(|m| title_of(m, "New chat"))))
                            .font_weight(600)
                            .flex_grow(1.0),
                    )
                    .children(bar.as_ref().map(|f| f()))
                    .when(can_reset, |d| d.child(control("chatbot-new", "New chat", reset_button)))
                    .into_element(),
                ChatbotHeader::Custom(f) => f(),
                ChatbotHeader::Hidden => Element::Empty,
            })
            .children(slots.before_thread.as_ref().map(|f| f()))
            .child(thread(
                c,
                &chat,
                ThreadParts::new(
                    ["chatbot-thread", "chatbot-thread-error", "chatbot-thread-retry"],
                    "Conversation",
                    "Try again",
                )
                .empty(move || {
                    let (title, description, suggestions, send) = (
                        source.empty_title.clone(),
                        source.empty_description.clone(),
                        source.suggestions.clone(),
                        empty_send.clone(),
                    );
                    empty_state(
                        EmptyStateProps::default()
                            .title(move || read(&title))
                            .description(move || read(&description))
                            .suggestions(move || {
                                if has_send {
                                    read(&suggestions).into_iter().take(4).collect()
                                } else {
                                    Vec::new()
                                }
                            })
                            .on_suggestion(send),
                        Element::Empty,
                    )
                    .into_element()
                })
                .overlay(|| scroll_to_bottom(ScrollToBottomProps::default()))
                .parts(move |m, props| {
                    let custom = parts_next
                        .as_ref()
                        .map_or_else(|| props.clone(), |f| f(m, props.clone()));
                    parts_with_tools(m, custom, renderers.clone(), variant, part_actions.clone(), move || {
                        stopped.get() == Some(m.with(|m| m.id.clone()))
                    })
                })
                .below(move |m, _| {
                    let feedback = feedback.clone();
                    let retry = feedback_retry.clone();
                    let edit = edit.clone();
                    column(2.0)
                        .when_some(edit, |d, f| {
                            d.child(show(
                                move || m.with(|m| m.role == crate::Role::User),
                                move || {
                                    let f = f.clone();
                                    control("chatbot-edit", "Edit message", move || {
                                        f.call(m.with(|m| (m.id.clone(), m.text())));
                                    })
                                },
                            ))
                        })
                        .child(feedback_row(
                            m,
                            move || status.get(),
                            move || status.get().is_busy() && latest.get() == Some(m.with(|m| m.id.clone())),
                            feedback,
                            retry,
                        ))
                        .child(show(
                            move || stopped.get() == Some(m.with(|m| m.id.clone())),
                            move || text("Stopped").text_size(12.0).text_color(move || c.get().fg_muted),
                        ))
                }),
            ))
            .child(thinking_indicator(
                ThinkingIndicatorProps::default().active(pending_thought),
            ))
            .child(show(
                move || status.get() == StreamStatus::Error,
                move || {
                    let retry = retry.clone();
                    dynamic_view(
                        move || error_slot.get(),
                        move |error| {
                            let detail = error.clone().unwrap_or_default();
                            let mut p = MessageErrorProps::new(error_kind(&detail))
                                .details((!detail.is_empty()).then_some(detail));
                            if let Some(f) = retry.clone() {
                                p = p.on_retry(move || {
                                    f.call(None);
                                });
                            }
                            message_error(p)
                        },
                    )
                },
            ))
            .children(slots.before_composer.as_ref().map(|f| f()))
            .when(!slots.hide_composer, |d| {
                d.child(
                    column(4.0)
                        .padding(12.0)
                        .child(prompt)
                        .child(crate::conversation::parts::announcer("chatbot-file-error", move || {
                            file_error.get()
                        }))
                        .children(p.footer.as_ref().map(|f| f())),
                )
            })
    })
    .into_element()
}
