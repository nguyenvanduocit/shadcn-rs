//! Coding thread, workspace, permission modes and turn queue.
use super::chatbot::{
    BlockChatActions, BlockPrompt, BlockSlot, ChatSlots, ChatbotHeader, ChatbotProps, KeyHook, chat_surface, column,
    control, row, title_of,
};
use crate::agents::renderers::loose_name;
use crate::agents::{
    RunState, RunStatusProps, TOOL_BASH_NAMES, TOOL_FILE_EDIT_NAMES, TOOL_FILE_WRITE_NAMES, ToolRenderers, run_status,
};
use crate::code::{
    ChangedFile, ChangedFilesProps, DiffFile, DiffViewerProps, TerminalProps, changed_files, diff_viewer, parse_patch,
    terminal,
};
use crate::composer::FileDrop;
use crate::planning::{
    ContextMeterProps, QueuedMessage, TodoItem, TodoListProps, context_meter, queued_messages, todo_list,
};
use crate::runs::{PermissionModeOption, PermissionModeProps, next_permission_mode, permission_mode, permission_modes};
use crate::workspace::{resizable_group, resizable_handle, resizable_panel};
use crate::{ChatcnMessage, StreamStatus, ToolDisplayState};
use crate::{read, use_chatcn};
use gui::component::once::component;
use gui::component::{dynamic_view, once::use_model, show};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Bind, Computed, Key, NamedKey, Signal};
use gui::{Callback, Element, div, text, text_bound};
use std::{collections::BTreeMap, rc::Rc};

/// The pane a narrow block shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum NarrowPane {
    Chat,
    Workspace,
    Side,
}

/// Component state or visual treatment.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum CodingWorkspaceTab {
    /// Changes.
    #[default]
    Changes,
    /// Terminal.
    Terminal,
}
/// Independently supplied workspace panels. Omitted panels derive from tools.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CodingWorkspace {
    /// Changed files and patches.
    pub files: Option<Vec<(ChangedFile, DiffFile)>>,
    /// Current terminal session.
    pub terminal: Option<TerminalProps>,
    /// Current pinned plan.
    pub todos: Option<Vec<TodoItem>>,
}
/// Inputs and actions for this component.
#[non_exhaustive]
#[derive(Clone)]
pub struct CodingAgentProps {
    /// Messages.
    pub messages: Value<Vec<ChatcnMessage>>,
    /// Status.
    pub status: Value<StreamStatus>,
    /// Actions.
    pub actions: BlockChatActions,
    /// Title.
    pub title: Value<Option<String>>,
    /// Branch.
    pub branch: Value<String>,
    /// Model.
    pub model: Value<String>,
    /// Header actions.
    pub header_actions: Option<BlockSlot>,
    /// Shown above the thread.
    pub before_thread: Option<BlockSlot>,
    /// Shown above the todo, queue and context dock, under the thread.
    pub banner: Option<BlockSlot>,
    /// A third pane after the workspace, shown while [`side_panel_open`](Self::side_panel_open) holds.
    pub side_panel: Option<BlockSlot>,
    /// Whether the side panel is open.
    pub side_panel_open: Bind<bool>,
    /// Workspace.
    pub workspace: Value<CodingWorkspace>,
    /// Tool renderers.
    pub tool_renderers: Option<ToolRenderers>,
    /// Workspace tab.
    pub workspace_tab: Bind<CodingWorkspaceTab>,
    /// Follow activity.
    pub follow_activity: Value<bool>,
    /// Whether queued messages can be switched to steer the run (on by default).
    pub steer: bool,
    /// Whether the permission mode can change while a run is busy (off by default).
    pub mode_while_busy: bool,
    /// The composer's draft when the caller owns it, to put an edited request back; the block's own otherwise.
    pub draft: Option<Signal<String>>,
    /// Extends how each message's parts draw, e.g. the caller's data parts with
    /// [`MessagePartsProps::data`](crate::conversation::MessagePartsProps::data).
    #[expect(
        clippy::type_complexity,
        reason = "the parts hook's whole signature, read at the call site"
    )]
    pub message_parts: Option<
        Rc<
            dyn Fn(
                gui::Computed<ChatcnMessage>,
                crate::conversation::MessagePartsProps,
            ) -> crate::conversation::MessagePartsProps,
        >,
    >,
    /// Permission modes.
    pub permission_modes: Value<Vec<PermissionModeOption>>,
    /// Permission mode.
    pub permission_mode: Bind<String>,
    /// Context.
    pub context: Value<Option<ContextMeterProps>>,
    /// Queue.
    pub queue: Bind<Vec<QueuedMessage>>,
    /// Placeholder.
    pub placeholder: Value<String>,
    /// Queue placeholder.
    pub queue_placeholder: Value<String>,
    /// Empty title.
    pub empty_title: Value<String>,
    /// Empty description.
    pub empty_description: Value<String>,
    /// Split at.
    pub split_at: Value<f32>,
    /// Full height.
    pub full_height: Value<bool>,
    /// Whether the composer takes files (default off).
    pub attachments: Value<bool>,
    /// The failure the thread shows, if any.
    pub error: Value<Option<String>>,
    /// The host's channel for files dropped or pasted on the composer.
    pub file_drop: Option<FileDrop>,
    /// Opens the host's file picker; the picked files land on the given channel.
    pub on_pick_files: Option<Callback<FileDrop>>,
}
impl Default for CodingAgentProps {
    fn default() -> Self {
        Self {
            messages: Value::Fixed(Vec::new()),
            status: Value::Fixed(StreamStatus::Ready),
            actions: BlockChatActions::default(),
            title: Value::Fixed(None),
            branch: Value::Fixed("".to_owned()),
            model: Value::Fixed("".to_owned()),
            header_actions: None,
            before_thread: None,
            banner: None,
            side_panel: None,
            side_panel_open: Bind::default_value(false),
            workspace: Value::Fixed(CodingWorkspace::default()),
            tool_renderers: None,
            workspace_tab: Bind::default(),
            follow_activity: Value::Fixed(true),
            steer: true,
            mode_while_busy: false,
            draft: None,
            message_parts: None,
            permission_modes: Value::Fixed(permission_modes()),
            permission_mode: Bind::default_value("ask".to_owned()),
            context: Value::Fixed(None),
            queue: Bind::default(),
            placeholder: Value::Fixed("Ask the coding agent…".to_owned()),
            queue_placeholder: Value::Fixed("Queue a follow-up…".to_owned()),
            empty_title: Value::Fixed("What are we building?".to_owned()),
            empty_description: Value::Fixed("Describe a change or ask about this workspace.".to_owned()),
            split_at: Value::Fixed(768.0),
            full_height: Value::Fixed(false),
            attachments: Value::Fixed(false),
            error: Value::Fixed(None),
            file_drop: None,
            on_pick_files: None,
        }
    }
}
impl CodingAgentProps {
    setters!(actions: BlockChatActions, header_actions: Option<BlockSlot>, before_thread: Option<BlockSlot>, banner: Option<BlockSlot>, side_panel: Option<BlockSlot>, side_panel_open: Bind<bool>, tool_renderers: Option<ToolRenderers>, workspace_tab: Bind<CodingWorkspaceTab>, permission_mode: Bind<String>, queue: Bind<Vec<QueuedMessage>>, file_drop: Option<FileDrop>);
    /// Bind messages to a value or getter.
    #[must_use]
    pub fn messages<M>(mut self, value: impl IntoValue<Vec<ChatcnMessage>, M>) -> Self {
        self.messages = value.into_value();
        self
    }

    /// Bind status to a value or getter.
    #[must_use]
    pub fn status<M>(mut self, value: impl IntoValue<StreamStatus, M>) -> Self {
        self.status = value.into_value();
        self
    }

    /// Bind title to a value or getter.
    #[must_use]
    pub fn title<M>(mut self, value: impl IntoValue<Option<String>, M>) -> Self {
        self.title = value.into_value();
        self
    }

    /// Bind branch to a value or getter.
    #[must_use]
    pub fn branch<M>(mut self, value: impl IntoValue<String, M>) -> Self {
        self.branch = value.into_value();
        self
    }

    /// Bind model to a value or getter.
    #[must_use]
    pub fn model<M>(mut self, value: impl IntoValue<String, M>) -> Self {
        self.model = value.into_value();
        self
    }

    /// Bind workspace to a value or getter.
    #[must_use]
    pub fn workspace<M>(mut self, value: impl IntoValue<CodingWorkspace, M>) -> Self {
        self.workspace = value.into_value();
        self
    }

    /// Bind follow activity to a value or getter.
    #[must_use]
    pub fn follow_activity<M>(mut self, value: impl IntoValue<bool, M>) -> Self {
        self.follow_activity = value.into_value();
        self
    }

    /// Whether queued messages can be switched to steer the run.
    #[must_use]
    pub const fn steer(mut self, on: bool) -> Self {
        self.steer = on;
        self
    }

    /// Extend how each message's parts draw: `f` gets the message and the block's props and returns them, e.g.
    /// with the caller's data renderers added.
    #[must_use]
    pub fn message_parts(
        mut self,
        f: impl Fn(
            gui::Computed<ChatcnMessage>,
            crate::conversation::MessagePartsProps,
        ) -> crate::conversation::MessagePartsProps
        + 'static,
    ) -> Self {
        self.message_parts = Some(Rc::new(f));
        self
    }

    /// Own the composer's draft.
    #[must_use]
    pub const fn draft(mut self, draft: Signal<String>) -> Self {
        self.draft = Some(draft);
        self
    }

    /// Whether the permission mode can change while a run is busy: for a runtime that applies it mid-run.
    #[must_use]
    pub const fn mode_while_busy(mut self, on: bool) -> Self {
        self.mode_while_busy = on;
        self
    }

    /// Bind permission modes to a value or getter.
    #[must_use]
    pub fn permission_modes<M>(mut self, value: impl IntoValue<Vec<PermissionModeOption>, M>) -> Self {
        self.permission_modes = value.into_value();
        self
    }

    /// Bind context to a value or getter.
    #[must_use]
    pub fn context<M>(mut self, value: impl IntoValue<Option<ContextMeterProps>, M>) -> Self {
        self.context = value.into_value();
        self
    }

    /// Bind placeholder to a value or getter.
    #[must_use]
    pub fn placeholder<M>(mut self, value: impl IntoValue<String, M>) -> Self {
        self.placeholder = value.into_value();
        self
    }

    /// Bind queue placeholder to a value or getter.
    #[must_use]
    pub fn queue_placeholder<M>(mut self, value: impl IntoValue<String, M>) -> Self {
        self.queue_placeholder = value.into_value();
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

    /// Bind split at to a value or getter.
    #[must_use]
    pub fn split_at<M>(mut self, value: impl IntoValue<f32, M>) -> Self {
        self.split_at = value.into_value();
        self
    }

    /// Bind full height to a value or getter.
    #[must_use]
    pub fn full_height<M>(mut self, value: impl IntoValue<bool, M>) -> Self {
        self.full_height = value.into_value();
        self
    }

    /// Bind attachments to a value or getter.
    #[must_use]
    pub fn attachments<M>(mut self, value: impl IntoValue<bool, M>) -> Self {
        self.attachments = value.into_value();
        self
    }

    /// Bind error to a value or getter.
    #[must_use]
    pub fn error<M>(mut self, value: impl IntoValue<Option<String>, M>) -> Self {
        self.error = value.into_value();
        self
    }

    /// Open the host's file picker from the composer's attach button.
    #[must_use]
    pub fn on_pick_files(mut self, f: impl Fn(FileDrop) + 'static) -> Self {
        self.on_pick_files = Some(Callback::from(f));
        self
    }
}
impl CodingAgentProps {
    /// Whether the side panel starts open when locally owned.
    pub fn default_side_panel_open(mut self, value: bool) -> Self {
        self.side_panel_open = self.side_panel_open.with_default(value);
        self
    }
    /// Observe the side panel opening and closing.
    pub fn on_side_panel_open_change(mut self, action: impl Into<Callback<bool>>) -> Self {
        self.side_panel_open = self.side_panel_open.on_change(action);
        self
    }
}
impl CodingAgentProps {
    /// Initial workspace tab when locally owned.
    pub fn default_workspace_tab(mut self, value: CodingWorkspaceTab) -> Self {
        self.workspace_tab = self.workspace_tab.with_default(value);
        self
    }
    /// Observe workspace tab changes.
    pub fn on_workspace_tab_change(mut self, action: impl Into<Callback<CodingWorkspaceTab>>) -> Self {
        self.workspace_tab = self.workspace_tab.on_change(action);
        self
    }
}
impl CodingAgentProps {
    /// Initial permission mode when locally owned.
    pub fn default_permission_mode(mut self, value: String) -> Self {
        self.permission_mode = self.permission_mode.with_default(value);
        self
    }
    /// Observe permission mode changes.
    pub fn on_permission_mode_change(mut self, action: impl Into<Callback<String>>) -> Self {
        self.permission_mode = self.permission_mode.on_change(action);
        self
    }
}
impl CodingAgentProps {
    /// Initial queue when locally owned.
    pub fn default_queue(mut self, value: Vec<QueuedMessage>) -> Self {
        self.queue = self.queue.with_default(value);
        self
    }
    /// Observe queue changes.
    pub fn on_queue_change(mut self, action: impl Into<Callback<Vec<QueuedMessage>>>) -> Self {
        self.queue = self.queue.on_change(action);
        self
    }
}

fn field(tool: &crate::contract::ToolPart, name: &str) -> Option<String> {
    tool.output
        .as_ref()
        .and_then(|v| v.get(name))
        .or_else(|| tool.input.as_ref()?.get(name))
        .and_then(crate::Json::as_str)
        .map(str::to_owned)
}
fn workspace(
    messages: &[ChatcnMessage],
    mut given: CodingWorkspace,
) -> (CodingWorkspace, Option<(String, CodingWorkspaceTab)>) {
    let mut files = BTreeMap::new();
    let mut terminal_view = None;
    let mut todos = None;
    let mut touched = None;
    let named = |names: &[&str], name: &str| names.iter().any(|n| loose_name(n) == name);
    for tool in messages.iter().flat_map(ChatcnMessage::tools) {
        let name = loose_name(&tool.name);
        if matches!(name.as_str(), "todowrite" | "updateplan")
            && let Some(input) = &tool.input
        {
            todos = Some(TodoItem::from_todo_write(input));
        }
        if named(TOOL_BASH_NAMES, &name) {
            let output = field(tool, "output")
                .or_else(|| field(tool, "stdout"))
                .or_else(|| tool.output.as_ref()?.as_str().map(str::to_owned))
                .unwrap_or_default();
            let command = field(tool, "command")
                .or_else(|| field(tool, "cmd"))
                .unwrap_or_default();
            terminal_view = Some(
                TerminalProps::new(command, output)
                    .running(tool.display_state().is_running())
                    .exit_code(
                        tool.output
                            .as_ref()
                            .and_then(|output| output.get("exitCode"))
                            .and_then(crate::Json::as_i64)
                            .and_then(|v| i32::try_from(v).ok()),
                    ),
            );
            touched = Some((tool.tool_call_id.clone(), CodingWorkspaceTab::Terminal));
        }
        if named(TOOL_FILE_EDIT_NAMES, &name) || named(TOOL_FILE_WRITE_NAMES, &name) {
            if let Some(patch) = field(tool, "patch").or_else(|| field(tool, "diff")) {
                for diff in parse_patch(&patch, tool.display_state().is_running()) {
                    files.insert(diff.path.clone(), (diff.changed(), diff));
                }
            } else if let Some(path) = field(tool, "path").or_else(|| field(tool, "file_path")) {
                let old = field(tool, "old_text")
                    .or_else(|| field(tool, "old_string"))
                    .unwrap_or_default();
                if let Some(new) = field(tool, "content")
                    .or_else(|| field(tool, "new_text"))
                    .or_else(|| field(tool, "new_string"))
                {
                    let diff = DiffViewerProps::of_texts(path.clone(), old, new).shown_file();
                    files.insert(path, (diff.changed(), diff));
                }
            }
            touched = Some((tool.tool_call_id.clone(), CodingWorkspaceTab::Changes));
        }
    }
    if given.files.is_none() {
        given.files = Some(files.into_values().collect());
    }
    if given.terminal.is_none() {
        given.terminal = terminal_view;
    }
    if given.todos.is_none() {
        given.todos = todos;
    }
    (given, touched)
}

/// Mount the coding block over the caller's tool parts and transport.
pub fn coding_agent(p: CodingAgentProps) -> Element {
    component(move || {
        let c = use_chatcn();
        let tab = use_model(p.workspace_tab.clone());
        let permission = use_model(p.permission_mode.clone());
        let queue = use_model(p.queue.clone());
        let listed = Signal::new(Vec::<QueuedMessage>::new());
        gui::on_mounted(move || listed.set(queue.get_untracked().unwrap_or_default()));
        let _queue = gui::watch(
            move || queue.get(),
            move |q, _| listed.set(q.clone().unwrap_or_default()),
        );
        let manual = Signal::new(false);
        let narrow_pane = Signal::new(NarrowPane::Chat);
        let side_open = use_model(p.side_panel_open.clone());
        let has_side = p.side_panel.is_some();
        let side_shown = move || has_side && side_open.get().unwrap_or(false);
        let measured = Signal::new(0.0_f32);
        let threshold = p.split_at.clone();
        let wide = move || measured.get() >= read(&threshold).max(480.0);
        let data = p.clone();
        let current = Computed::new(move || workspace(&read(&data.messages), read(&data.workspace)));
        let follow = p.follow_activity.clone();
        let _follow = gui::watch(
            move || (current.with(|x| x.1.clone()), read(&follow)),
            move |(touched, follow), _| {
                if !manual.get_untracked()
                    && *follow
                    && !tab.is_controlled()
                    && let Some((_, next)) = touched
                {
                    tab.set(*next);
                }
            },
        );
        let source = p.status.clone();
        let status = Computed::new(move || read(&source));
        let serial = Signal::new(0_u64);
        let out = p.actions.send.clone();
        let enqueue = p.actions.enqueue.clone();
        let queued_ready = out.clone().filter(|_| enqueue.is_none());
        let mut actions = p.actions.clone();
        actions.send = out.map(|out| {
            Callback::new(move |prompt: BlockPrompt| {
                if status.get_untracked().is_busy() {
                    if let Some(enqueue) = &enqueue {
                        return enqueue.call(prompt).unwrap_or(false);
                    }
                    let mut next = queue.get_untracked().unwrap_or_default();
                    let id = loop {
                        let n = serial.get_untracked();
                        serial.set(n.wrapping_add(1));
                        let id = format!("coding-queue-{n}");
                        if !next.iter().any(|q| q.id == id) {
                            break id;
                        }
                    };
                    next.push(QueuedMessage::new(id.clone(), prompt.text));
                    queue.set(next);
                    queue
                        .get_untracked()
                        .is_some_and(|q| q.iter().any(|item| item.id == id))
                } else {
                    manual.set(false);
                    out.call(prompt).unwrap_or(false)
                }
            })
        });
        let _deliver = gui::watch(
            move || status.get(),
            move |new, previous| {
                if !previous.is_busy() || *new != StreamStatus::Ready {
                    return;
                }
                let next = queue.get_untracked().unwrap_or_default();
                if let (Some(first), Some(f)) = (next.first(), &queued_ready) {
                    let id = first.id.clone();
                    let prompt = BlockPrompt {
                        text: first.text.clone(),
                        model: None,
                        reasoning_effort: None,
                        attachments: Vec::new(),
                    };
                    if f.call(prompt) == Some(true) {
                        let mut current = queue.get_untracked().unwrap_or_default();
                        current.retain(|q| q.id != id);
                        queue.set(current);
                    }
                }
            },
        );
        let permits = p.permission_modes.clone();
        let mode_while_busy = p.mode_while_busy;
        let permit_keys = permits.clone();
        let tools: BlockSlot = Rc::new(move || {
            let permits = permits.clone();
            dynamic_view(
                move || (read(&permits), !mode_while_busy && status.get().is_busy()),
                move |(modes, busy)| {
                    permission_mode(PermissionModeProps::default().modes(modes.clone()).disabled(*busy))
                        .value(move || permission.get().unwrap_or_default())
                        .on_change(move |s| permission.set(s))
                },
            )
            .into_element()
        });
        let key: KeyHook = Rc::new(move |e| {
            if e.modifiers.control && matches!(&e.key,Key::Character(k) if k.as_str().as_bytes()==[96]) {
                manual.set(true);
                tab.set(CodingWorkspaceTab::Terminal);
                narrow_pane.set(NarrowPane::Workspace);
                true
            } else if e.is(NamedKey::Tab) && e.modifiers.shift && (mode_while_busy || !status.get_untracked().is_busy())
            {
                let modes = read(&permit_keys);
                let old = permission.get_untracked().unwrap_or_default();
                let next = next_permission_mode(&modes, &old);
                if !next.is_empty() {
                    permission.set(next);
                }
                true
            } else {
                false
            }
        });
        let context = p.context.clone();
        let steer = p.steer;
        let banner = p.banner.clone();
        let dock: BlockSlot = Rc::new(move || {
            column(6.0)
                .children(banner.as_ref().map(|f| f()))
                .child(show(
                    move || current.with(|x| x.0.todos.as_ref().is_some_and(|v| !v.is_empty())),
                    move || {
                        todo_list(move || TodoListProps::new(current.with(|x| x.0.todos.clone().unwrap_or_default())))
                    },
                ))
                .child(show(
                    move || listed.with(|v| !v.is_empty()),
                    move || {
                        queued_messages()
                            .modes(steer)
                            .items(listed)
                            .on_items_change(move |new| {
                                queue.set(new);
                                listed.set(queue.get_untracked().unwrap_or_default());
                            })
                    },
                ))
                .child(show(
                    {
                        let c = context.clone();
                        move || read(&c).is_some()
                    },
                    {
                        let c = context.clone();
                        move || {
                            let c = c.clone();
                            context_meter(move || read(&c).unwrap_or_default())
                        }
                    },
                ))
                .into_element()
        });
        let title = p.clone();
        let header_meta = p.clone();
        let props = p.clone();
        let draft = p.draft.unwrap_or_else(|| Signal::new(String::new()));
        let chat = move || {
            let (messages, placeholder, queued) = (
                props.messages.clone(),
                props.placeholder.clone(),
                props.queue_placeholder.clone(),
            );
            chat_surface(
                ChatbotProps {
                    empty_title: props.empty_title.clone(),
                    empty_description: props.empty_description.clone(),
                    attachments: props.attachments.clone(),
                    error: props.error.clone(),
                    file_drop: props.file_drop,
                    on_pick_files: props.on_pick_files.clone(),
                    ..ChatbotProps::default()
                        .header(ChatbotHeader::Hidden)
                        .messages(move || Some(read(&messages)))
                        .status(move || Some(status.get()))
                        .actions(actions.clone())
                        .placeholder(move || {
                            if status.get().is_busy() {
                                read(&queued)
                            } else {
                                read(&placeholder)
                            }
                        })
                        .tool_renderers(props.tool_renderers.clone())
                },
                ChatSlots {
                    draft: Some(draft),
                    before_thread: props.before_thread.clone(),
                    parts: props.message_parts.clone(),
                    before_composer: Some(dock.clone()),
                    tools: Some(tools.clone()),
                    key: Some(key.clone()),
                    queue_while_busy: true,
                    ..Default::default()
                },
            )
        };
        let selected_file = Signal::new(String::new());
        let path = Computed::new(move || {
            current.with(|x| {
                let files = x.0.files.as_deref().unwrap_or_default();
                let selected = selected_file.get();
                files
                    .iter()
                    .find(|(row, _)| row.path == selected)
                    .map(|(row, _)| row.path.clone())
                    .or_else(|| files.first().map(|(row, _)| row.path.clone()))
            })
        });
        let editor = move || {
            shadcn::tabs(
                Bind::value(move || tab.get().unwrap_or_default()).on_change(move |next| {
                    manual.set(true);
                    tab.set(next);
                }),
                move |cx| {
                    vec![
                        cx.list(|r| {
                            vec![
                                r.trigger(CodingWorkspaceTab::Changes, "Changes".to_owned()),
                                r.trigger(CodingWorkspaceTab::Terminal, "Terminal".to_owned()),
                            ]
                        }),
                        cx.content(CodingWorkspaceTab::Changes)
                            .child(
                                column(8.0)
                                    .named("coding-agent-changes")
                                    .child(
                                        changed_files(move || {
                                            ChangedFilesProps::new(current.with(|x| {
                                                x.0.files
                                                    .clone()
                                                    .unwrap_or_default()
                                                    .into_iter()
                                                    .map(|(row, _)| row)
                                                    .collect()
                                            }))
                                        })
                                        .value(selected_file)
                                        .on_value_change(move |path| selected_file.set(path)),
                                    )
                                    .child(show(
                                        move || path.with(Option::is_some),
                                        move || {
                                            diff_viewer(move || {
                                                let id = path.get();
                                                let file = current.with(|x| {
                                                    x.0.files.as_ref().and_then(|files| {
                                                        files
                                                            .iter()
                                                            .find(|(row, _)| Some(&row.path) == id.as_ref())
                                                            .map(|(_, diff)| diff.clone())
                                                    })
                                                });
                                                file.map_or_else(DiffViewerProps::default, DiffViewerProps::of)
                                            })
                                        },
                                    ))
                                    .child(show(move || path.with(Option::is_none), || text("No changes yet"))),
                            )
                            .finish(),
                        cx.content(CodingWorkspaceTab::Terminal)
                            .child(column(6.0).named("coding-agent-terminal").child(terminal(move || {
                                current.with(|x| {
                                    x.0.terminal
                                        .clone()
                                        .unwrap_or_else(|| TerminalProps::default().title(Some("Terminal".into())))
                                })
                            })))
                            .finish(),
                    ]
                },
            )
            .keep_mounted(true)
            .height(pct(100.0))
            .into_element()
        };
        let header_status = p.messages.clone();
        let height = p.full_height.clone();
        let show_meta = wide.clone();
        let narrow = wide.clone();
        let chat_wide = wide.clone();
        let side_wide = wide.clone();
        let side = p.side_panel.clone();
        column(0.0)
            .named("coding-agent")
            .width(pct(100.0))
            .height(pct(100.0))
            .min_height(move || if read(&height) { 480.0 } else { 0.0 })
            .overflow(Overflow::Hidden)
            .on_measured(move |gui::Placed { bounds: b, .. }| measured.set(b.width))
            .child(
                row(8.0)
                    .min_height(48.0)
                    .padding_x(12.0)
                    .border_bottom(1.0)
                    .border_color(move || c.get().border)
                    .child(
                        text_bound(move || {
                            read(&title.title).unwrap_or_else(|| title_of(&read(&title.messages), "Coding agent"))
                        })
                        .font_weight(600)
                        .flex_grow(1.0),
                    )
                    .child(show(show_meta, move || {
                        let p = header_meta.clone();
                        text_bound(move || {
                            [read(&p.branch), read(&p.model)]
                                .into_iter()
                                .filter(|s| !s.is_empty())
                                .collect::<Vec<_>>()
                                .join(" · ")
                        })
                        .text_size(12.0)
                        .text_color(move || c.get().fg_muted)
                    }))
                    .child(run_status(move || {
                        let pending = read(&header_status)
                            .iter()
                            .flat_map(ChatcnMessage::tools)
                            .any(|t| t.display_state() == ToolDisplayState::ApprovalRequested);
                        let state = if pending {
                            RunState::Waiting
                        } else {
                            match status.get() {
                                StreamStatus::Submitted | StreamStatus::Streaming => RunState::Running,
                                StreamStatus::Error => RunState::Failed,
                                _ => RunState::Idle,
                            }
                        };
                        RunStatusProps::default()
                            .status(state)
                            .label(pending.then(|| "Needs approval".to_owned()))
                    }))
                    .children(p.header_actions.as_ref().map(|f| f())),
            )
            .child(show(
                move || !narrow(),
                move || {
                    row(4.0)
                        .padding(6.0)
                        .child(control("coding-agent-show-chat", "Chat", move || {
                            narrow_pane.set(NarrowPane::Chat)
                        }))
                        .child(control("coding-agent-show-workspace", "Workspace", move || {
                            narrow_pane.set(NarrowPane::Workspace)
                        }))
                        .child(show(side_shown, move || {
                            control("coding-agent-show-side", "Panel", move || {
                                narrow_pane.set(NarrowPane::Side)
                            })
                        }))
                },
            ))
            .child(
                div().height(pct(100.0)).flex_grow(1.0).min_height(0.0).child(
                    resizable_group()
                        .panel(
                            resizable_panel(chat)
                                .default_size(55.0)
                                .min_size(28.0)
                                .shown(move || chat_wide() || narrow_pane.get() == NarrowPane::Chat),
                        )
                        .handle(resizable_handle())
                        .panel(
                            resizable_panel(editor)
                                .default_size(45.0)
                                .min_size(24.0)
                                .shown(move || wide() || narrow_pane.get() == NarrowPane::Workspace),
                        )
                        .handle(resizable_handle())
                        .panel(
                            resizable_panel(move || {
                                div()
                                    .named("coding-agent-side")
                                    .height(pct(100.0))
                                    .children(side.as_ref().map(|f| f()))
                            })
                            .default_size(30.0)
                            .min_size(18.0)
                            .shown(move || side_shown() && (side_wide() || narrow_pane.get() == NarrowPane::Side)),
                        ),
                ),
            )
    })
    .into_element()
}
