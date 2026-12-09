//! App-building conversation, versioned preview and generated source browser.
use super::chatbot::{
    BlockChatActions, BlockPrompt, BlockSlot, ChatSlots, ChatbotHeader, ChatbotProps, chat_surface, column, control,
    row,
};
use crate::agents::ToolRenderers;
use crate::app_builder::{
    AnnotationPinsProps, ElementPickerProps, PickNode, PickedElement, TargetAt, annotation_pins, element_picker,
    format_annotation_message, path_text, pick_at, picked,
};
use crate::code::{
    FileStatus, FileTreeNode, FileTreeProps, PreviewTool, PreviewToolbarProps, file_tree, preview_toolbar,
};
use crate::composer::{ContextChipsProps, ContextItem, ContextKind, context_chips};
use crate::computer_use::Screen;
use crate::content::{CodeBlockProps, code_block, language_of};
use crate::conversation::Suggestion;
use crate::evals::scores_parts::OnePress;
use crate::workspace::{
    ArtifactVersion, WebPage, WebPreviewDevice, WebPreviewError, WebPreviewLog, artifact_versions, resizable_group,
    resizable_handle, resizable_panel, web_preview,
};
use crate::{ChatcnMessage, ChatcnPart, Json, StreamStatus};
use crate::{read, use_chatcn};
use gui::component::once::component;
use gui::component::{dynamic_view, once::use_model, show};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Bind, Computed, Signal};
use gui::{Callback, Element, div, text, text_bound};
use shadcn::{ButtonSize, ButtonVariant, button};
use std::{
    collections::{BTreeMap, BTreeSet},
    rc::Rc,
};

/// Component state or visual treatment.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum AppBuilderView {
    /// Preview.
    #[default]
    Preview,
    /// Code.
    Code,
}
/// One generated file in the current version.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AppBuilderFile {
    /// Workspace-relative path.
    pub path: String,
    /// Source text supplied by the host.
    pub code: String,
    /// Added, modified, deleted or renamed.
    pub status: FileStatus,
    /// Number of inserted and removed lines.
    pub churn: Option<(usize, usize)>,
}
/// Versioned preview and the generated workspace.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct AppBuilderVersion {
    /// Stable version id.
    pub id: String,
    /// Optional short release name.
    pub label: Option<String>,
    /// What changed.
    pub summary: Option<String>,
    /// Preview address, when mounted by the host.
    pub url: Option<String>,
    /// HTML payload for a host web surface, if supplied.
    pub src_doc: Option<String>,
    /// The version's files.
    pub files: Vec<AppBuilderFile>,
    /// Laid-out elements, provided by the preview host.
    pub elements: Vec<PickNode>,
    /// Preview console output.
    pub logs: Vec<WebPreviewLog>,
}
/// Paint a version in the host's preview surface.
pub type AppBuilderPreview = Rc<dyn Fn(AppBuilderVersion, WebPage) -> Element>;
/// Turn an edit and selected element into an agent prompt.
pub type AppBuilderPromptFormat = Rc<dyn Fn(String, PickedElement) -> String>;

/// Inputs and actions for this component.
#[non_exhaustive]
#[derive(Clone)]
pub struct AppBuilderProps {
    /// Chat.
    pub chat: Option<crate::workspace::ChatcnChat>,
    /// Messages.
    pub messages: Value<Option<Vec<ChatcnMessage>>>,
    /// Status.
    pub status: Value<Option<StreamStatus>>,
    /// Actions.
    pub actions: BlockChatActions,
    /// Title.
    pub title: Value<String>,
    /// On publish.
    pub on_publish: Option<Callback<()>>,
    /// Publish label.
    pub publish_label: Value<String>,
    /// Header actions.
    pub header_actions: Option<BlockSlot>,
    /// Versions.
    pub versions: Value<Option<Vec<AppBuilderVersion>>>,
    /// Version.
    pub version: Bind<Option<String>>,
    /// On restore version.
    pub on_restore_version: Option<Callback<String>>,
    /// View.
    pub view: Bind<AppBuilderView>,
    /// Device.
    pub device: Bind<WebPreviewDevice>,
    /// Preview url.
    pub preview_url: Value<String>,
    /// Preview error.
    pub preview_error: Value<Option<WebPreviewError>>,
    /// Building.
    pub building: Value<Option<bool>>,
    /// Visual edit.
    pub visual_edit: Value<bool>,
    /// Format prompt.
    pub format_prompt: Option<AppBuilderPromptFormat>,
    /// Empty title.
    pub empty_title: Value<String>,
    /// Empty description.
    pub empty_description: Value<String>,
    /// Suggestions.
    pub suggestions: Value<Vec<Suggestion>>,
    /// Placeholder.
    pub placeholder: Value<String>,
    /// Tool renderers.
    pub tool_renderers: Option<ToolRenderers>,
    /// Full height.
    pub full_height: Value<bool>,
    /// Preview.
    pub preview: Option<AppBuilderPreview>,
    /// On reload.
    pub on_reload: Option<Callback<()>>,
    /// On open url.
    pub on_open_url: Option<Callback<String>>,
}
impl Default for AppBuilderProps {
    fn default() -> Self {
        Self {
            chat: None,
            messages: Value::Fixed(None),
            status: Value::Fixed(None),
            actions: BlockChatActions::default(),
            title: Value::Fixed("App builder".to_owned()),
            on_publish: None,
            publish_label: Value::Fixed("Publish".to_owned()),
            header_actions: None,
            versions: Value::Fixed(None),
            version: Bind::default(),
            on_restore_version: None,
            view: Bind::default(),
            device: Bind::default(),
            preview_url: Value::Fixed("localhost:5173".to_owned()),
            preview_error: Value::Fixed(None),
            building: Value::Fixed(None),
            visual_edit: Value::Fixed(true),
            format_prompt: None,
            empty_title: Value::Fixed("What should we build?".to_owned()),
            empty_description: Value::Fixed("Describe the app you want to preview.".to_owned()),
            suggestions: Value::Fixed(Vec::new()),
            placeholder: Value::Fixed("Describe a change…".to_owned()),
            tool_renderers: None,
            full_height: Value::Fixed(false),
            preview: None,
            on_reload: None,
            on_open_url: None,
        }
    }
}
impl AppBuilderProps {
    setters!(chat: Option<crate::workspace::ChatcnChat>, actions: BlockChatActions, header_actions: Option<BlockSlot>, version: Bind<Option<String>>, view: Bind<AppBuilderView>, device: Bind<WebPreviewDevice>, format_prompt: Option<AppBuilderPromptFormat>, tool_renderers: Option<ToolRenderers>, preview: Option<AppBuilderPreview>);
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

    /// Bind title to a value or getter.
    #[must_use]
    pub fn title<M>(mut self, value: impl IntoValue<String, M>) -> Self {
        self.title = value.into_value();
        self
    }

    /// Register the publish handler.
    #[must_use]
    pub fn on_publish(mut self, f: impl Fn() + 'static) -> Self {
        self.on_publish = Some(Callback::from(move |()| f()));
        self
    }

    /// Bind publish label to a value or getter.
    #[must_use]
    pub fn publish_label<M>(mut self, value: impl IntoValue<String, M>) -> Self {
        self.publish_label = value.into_value();
        self
    }

    /// Bind versions to a value or getter.
    #[must_use]
    pub fn versions<M>(mut self, value: impl IntoValue<Option<Vec<AppBuilderVersion>>, M>) -> Self {
        self.versions = value.into_value();
        self
    }

    /// Register the restore version handler.
    #[must_use]
    pub fn on_restore_version(mut self, f: impl Fn(String) + 'static) -> Self {
        self.on_restore_version = Some(Callback::from(f));
        self
    }

    /// Bind preview url to a value or getter.
    #[must_use]
    pub fn preview_url<M>(mut self, value: impl IntoValue<String, M>) -> Self {
        self.preview_url = value.into_value();
        self
    }

    /// Bind preview error to a value or getter.
    #[must_use]
    pub fn preview_error<M>(mut self, value: impl IntoValue<Option<WebPreviewError>, M>) -> Self {
        self.preview_error = value.into_value();
        self
    }

    /// Bind building to a value or getter.
    #[must_use]
    pub fn building<M>(mut self, value: impl IntoValue<Option<bool>, M>) -> Self {
        self.building = value.into_value();
        self
    }

    /// Bind visual edit to a value or getter.
    #[must_use]
    pub fn visual_edit<M>(mut self, value: impl IntoValue<bool, M>) -> Self {
        self.visual_edit = value.into_value();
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

    /// Bind placeholder to a value or getter.
    #[must_use]
    pub fn placeholder<M>(mut self, value: impl IntoValue<String, M>) -> Self {
        self.placeholder = value.into_value();
        self
    }

    /// Bind full height to a value or getter.
    #[must_use]
    pub fn full_height<M>(mut self, value: impl IntoValue<bool, M>) -> Self {
        self.full_height = value.into_value();
        self
    }

    /// Register the reload handler.
    #[must_use]
    pub fn on_reload(mut self, f: impl Fn() + 'static) -> Self {
        self.on_reload = Some(Callback::from(move |()| f()));
        self
    }

    /// Register the open url handler.
    #[must_use]
    pub fn on_open_url(mut self, f: impl Fn(String) + 'static) -> Self {
        self.on_open_url = Some(Callback::from(f));
        self
    }
}
impl AppBuilderProps {
    /// Initial version when locally owned.
    pub fn default_version(mut self, value: Option<String>) -> Self {
        self.version = self.version.with_default(value);
        self
    }
    /// Observe version changes.
    pub fn on_version_change(mut self, action: impl Into<Callback<Option<String>>>) -> Self {
        self.version = self.version.on_change(action);
        self
    }
}
impl AppBuilderProps {
    /// Initial view when locally owned.
    pub fn default_view(mut self, value: AppBuilderView) -> Self {
        self.view = self.view.with_default(value);
        self
    }
    /// Observe view changes.
    pub fn on_view_change(mut self, action: impl Into<Callback<AppBuilderView>>) -> Self {
        self.view = self.view.on_change(action);
        self
    }
}
impl AppBuilderProps {
    /// Initial device when locally owned.
    pub fn default_device(mut self, value: WebPreviewDevice) -> Self {
        self.device = self.device.with_default(value);
        self
    }
    /// Observe device changes.
    pub fn on_device_change(mut self, action: impl Into<Callback<WebPreviewDevice>>) -> Self {
        self.device = self.device.on_change(action);
        self
    }
}

fn field(v: &Json, k: &str) -> Option<String> {
    v.get(k)?.as_str().map(str::to_owned)
}
fn versions(messages: &[ChatcnMessage]) -> Vec<AppBuilderVersion> {
    let mut ordered: Vec<AppBuilderVersion> = Vec::new();
    let mut positions = BTreeMap::new();
    for part in messages.iter().flat_map(|m| &m.parts) {
        if let ChatcnPart::Data { name, id, data } = part {
            if name != "app-version" {
                continue;
            }
            let Some(key) = id.clone().or_else(|| field(data, "id")) else {
                continue;
            };
            let files = data
                .get("files")
                .and_then(Json::as_array)
                .into_iter()
                .flatten()
                .filter_map(|v| {
                    let path = field(v, "path")?;
                    let status = match v.get("status").and_then(Json::as_str) {
                        Some("added") => FileStatus::Added,
                        Some("deleted") => FileStatus::Deleted,
                        Some("renamed") => FileStatus::Renamed,
                        _ => FileStatus::Modified,
                    };
                    let churn = v
                        .get("additions")
                        .and_then(Json::as_u64)
                        .and_then(|v| usize::try_from(v).ok())
                        .zip(
                            v.get("deletions")
                                .and_then(Json::as_u64)
                                .and_then(|v| usize::try_from(v).ok()),
                        );
                    Some(AppBuilderFile {
                        path,
                        code: field(v, "content").or_else(|| field(v, "code")).unwrap_or_default(),
                        status,
                        churn,
                    })
                })
                .collect();
            let updated = AppBuilderVersion {
                id: key.clone(),
                label: field(data, "label"),
                summary: field(data, "summary"),
                url: field(data, "url"),
                src_doc: field(data, "srcDoc").or_else(|| field(data, "src_doc")),
                files,
                ..Default::default()
            };
            if let Some(index) = positions.get(&key).copied() {
                if let Some(slot) = ordered.get_mut(index) {
                    *slot = updated;
                }
            } else {
                positions.insert(key, ordered.len());
                ordered.push(updated);
            }
        }
    }
    ordered
}
#[derive(Default)]
struct Branch {
    folders: BTreeMap<String, Branch>,
    files: BTreeMap<String, FileTreeNode>,
}
impl Branch {
    fn add(&mut self, file: &AppBuilderFile) {
        let mut parts = file.path.split('/').filter(|s| !s.is_empty()).peekable();
        let mut parent = self;
        while let Some(name) = parts.next() {
            if parts.peek().is_some() {
                parent = parent.folders.entry(name.to_owned()).or_default();
            } else {
                parent.files.insert(
                    name.to_owned(),
                    FileTreeNode::file(name).status(Some(file.status)).churn(file.churn),
                );
            }
        }
    }
    fn nodes(self) -> Vec<FileTreeNode> {
        self.folders
            .into_iter()
            .map(|(name, branch)| FileTreeNode::folder(name, branch.nodes()))
            .chain(self.files.into_values())
            .collect()
    }
}
fn files_view(v: &[AppBuilderFile]) -> Vec<FileTreeNode> {
    let mut tree = Branch::default();
    for f in v {
        tree.add(f);
    }
    tree.nodes()
}

fn live_files(messages: &[ChatcnMessage]) -> Vec<AppBuilderFile> {
    let mut working = BTreeMap::new();
    for part in messages.iter().flat_map(|message| &message.parts) {
        if matches!(part, ChatcnPart::Data { name, .. } if name == "app-version") {
            working.clear();
        }
        let Some(tool) = part.as_tool() else {
            continue;
        };
        if !matches!(
            tool.name.as_str(),
            "write_file" | "edit_file" | "file_write" | "file_edit"
        ) || matches!(
            tool.display_state(),
            crate::ToolDisplayState::OutputDenied
                | crate::ToolDisplayState::Cancelled
                | crate::ToolDisplayState::OutputError
        ) {
            continue;
        }
        let Some(input) = tool.input_so_far() else {
            continue;
        };
        if let Some((path, code)) = field(&input, "path")
            .or_else(|| field(&input, "file_path"))
            .zip(field(&input, "content").or_else(|| field(&input, "new_text")))
        {
            let status = if matches!(tool.name.as_str(), "write_file" | "file_write") {
                FileStatus::Added
            } else {
                FileStatus::Modified
            };
            working.insert(
                path.clone(),
                AppBuilderFile {
                    path,
                    code,
                    status,
                    churn: None,
                },
            );
        }
    }
    working.into_values().collect()
}

fn format_edit(prompt: String, target: PickedElement) -> String {
    format!(
        "{}

Selected element: {}",
        prompt,
        target.label()
    )
}

/// Compose the chat, previews and source workspace.
pub fn app_builder(p: AppBuilderProps) -> Element {
    component(move || {
        let c = use_chatcn();
        let msg = p.clone();
        let raw = p.clone();
        let documents = p.clone();
        let messages = Computed::new(move || {
            read(&msg.messages).unwrap_or_else(|| {
                msg.chat
                    .as_ref()
                    .map_or_else(Vec::new, crate::workspace::ChatcnChat::messages)
            })
        });
        let status = Computed::new(move || {
            read(&raw.status)
                .or_else(|| raw.chat.as_ref().map(crate::workspace::ChatcnChat::status))
                .unwrap_or_default()
        });
        let building_value = p.building.clone();
        let building = Computed::new(move || read(&building_value).unwrap_or_else(|| status.get().is_busy()));
        let all = Computed::new(move || {
            let mut seen = BTreeSet::new();
            read(&documents.versions)
                .unwrap_or_else(|| messages.with(|m| versions(m)))
                .into_iter()
                .filter(|v| seen.insert(v.id.clone()))
                .collect::<Vec<_>>()
        });
        let version = use_model(p.version.clone());
        let selected = Computed::new(move || {
            all.with(|v| {
                version
                    .get()
                    .flatten()
                    .and_then(|id| v.iter().find(|v| v.id == id).cloned())
                    .or_else(|| v.last().cloned())
            })
        });
        let older =
            move || all.with(|v| v.last().map(|v| v.id.clone())) != selected.with(|v| v.as_ref().map(|v| v.id.clone()));
        let view = use_model(p.view.clone());
        let device = use_model(p.device.clone());
        let device_model = Signal::new(WebPreviewDevice::default());
        gui::on_mounted(move || device_model.set(device.get_untracked().unwrap_or_default()));
        let _device = gui::watch(
            move || device.get(),
            move |new, _| device_model.set(new.unwrap_or_default()),
        );
        let manual = Signal::new(false);
        let focus_pane = Signal::new(false);
        let width = Signal::new(0.0_f32);
        let wide = move || width.get() >= 760.0;
        let _follow = gui::watch(
            move || (building.get(), all.with(|v| v.last().map(|v| v.id.clone()))),
            move |(busy, _), _| {
                if !manual.get_untracked() && !view.is_controlled() {
                    view.set(if *busy {
                        AppBuilderView::Code
                    } else {
                        AppBuilderView::Preview
                    });
                }
            },
        );
        let tool = Signal::new(None::<PreviewTool>);
        let marked = Signal::new(None::<PickedElement>);
        let attached = Signal::new(None::<PickedElement>);
        let _change = gui::watch(
            move || selected.with(|v| v.as_ref().map(|v| v.id.clone())),
            move |_, _| {
                marked.set(None);
                attached.set(None);
                tool.set(None);
            },
        );
        let chrome = p.visual_edit.clone();
        let _hide = gui::watch(
            move || building.get() || !read(&chrome),
            move |off, _| {
                if *off {
                    tool.set(None);
                }
            },
        );
        let caption = p.clone();
        let editor_props = p.clone();
        let restore_policy = p.clone();
        let restore_available = p.on_restore_version.is_some();
        let publish = p.on_publish.clone();
        let publish_available = publish.is_some();
        let publish_label = p.publish_label.clone();
        let guard = OnePress::new(|| ());
        let out = p.actions.clone().with_runtime(p.chat.as_ref());
        let mut patched = out.clone();
        let format = p.format_prompt.clone();
        if let Some(send) = out.send.clone() {
            patched.send = Some(Callback::new(move |mut request: BlockPrompt| {
                if let Some(target) = attached.get_untracked() {
                    request.text = if let Some(f) = &format {
                        f(request.text, target)
                    } else {
                        format_edit(request.text, target)
                    };
                }
                if send.call(request) == Some(true) {
                    attached.set(None);
                    marked.set(None);
                    manual.set(false);
                    tool.set(None);
                    true
                } else {
                    false
                }
            }));
        }
        let send_notes = out.send.clone();
        let tools: BlockSlot = Rc::new(move || {
            context_chips(
                ContextChipsProps::default()
                    .items(move || {
                        attached
                            .get()
                            .into_iter()
                            .map(|node| ContextItem::new("app-builder-element", ContextKind::Selection, node.label()))
                            .collect::<Vec<_>>()
                    })
                    .on_remove(move |_| attached.set(None)),
            )
        });
        let adorn: crate::chat_layouts::core::Parts = Rc::new(move |_, props| {
            props.data("app-version", move |part| {
                let id = part.with(|v| field(v, "id")).unwrap_or_default();
                if id.is_empty() {
                    return Element::Empty;
                }
                let title = move || part.with(|v| field(v, "label").unwrap_or_else(|| "Open version".to_owned()));
                button(ButtonVariant::Ghost, ButtonSize::Sm)
                    .named("app-builder-open-version")
                    .aria_pressed({
                        let id = id.clone();
                        move || {
                            Some(gui::Toggled::from(
                                selected.with(|v| v.as_ref().is_some_and(|v| v.id == id)),
                            ))
                        }
                    })
                    .child(text_bound(title))
                    .on_click(move |_| {
                        version.set(Some(id.clone()));
                        view.set(AppBuilderView::Preview);
                        focus_pane.set(true);
                    })
                    .into_element()
            })
        });
        let compose = p.clone();
        let draft = Signal::new(String::new());
        let chat = move || {
            chat_surface(
                ChatbotProps {
                    placeholder: compose.placeholder.clone(),
                    empty_title: compose.empty_title.clone(),
                    empty_description: compose.empty_description.clone(),
                    suggestions: compose.suggestions.clone(),
                    ..ChatbotProps::default()
                        .header(ChatbotHeader::Hidden)
                        .messages(move || Some(messages.get()))
                        .status(move || Some(status.get()))
                        .error({
                            let chat = compose.chat.clone();
                            move || chat.as_ref().and_then(crate::workspace::ChatcnChat::error)
                        })
                        .actions(patched.clone())
                        .tool_renderers(compose.tool_renderers.clone())
                        .attachments(false)
                },
                ChatSlots {
                    draft: Some(draft),
                    tools: Some(tools.clone()),
                    parts: Some(adorn.clone()),
                    key: Some(Rc::new(move |event| {
                        if event.is(gui::NamedKey::Escape) && tool.get_untracked().is_some() {
                            tool.set(None);
                        }
                        false
                    })),
                    ..Default::default()
                },
            )
        };
        let selected_path = Signal::new(None::<String>);
        let files = Computed::new(move || {
            let mut files = selected.with(|v| v.as_ref().map_or_else(Vec::new, |v| v.files.clone()));
            if building.get() && !older() {
                for change in messages.with(|m| live_files(m)) {
                    if let Some(current) = files.iter_mut().find(|f| f.path == change.path) {
                        *current = change;
                    } else {
                        files.push(change);
                    }
                }
            }
            files
        });
        let tree = Computed::new(move || files.with(|files| files_view(files)));
        let file = Computed::new(move || {
            files.with(|files| {
                selected_path
                    .get()
                    .and_then(|path| files.iter().find(|f| f.path == path).cloned())
                    .or_else(|| files.first().cloned())
            })
        });
        let fallback = editor_props.preview_url.clone();
        let url_value = move || {
            selected
                .with(|v| v.as_ref().and_then(|v| v.url.clone()))
                .unwrap_or_else(|| read(&fallback))
        };
        let url = Signal::new(String::new());
        let first_url = url_value.clone();
        gui::on_mounted(move || url.set(first_url()));
        let _url = gui::watch(url_value, move |new, _| url.set(new.clone()));
        let preview = move || {
            let props = editor_props.clone();
            let draw = props.preview.clone();
            let preview_visual = props.visual_edit.clone();
            let draw_page = move |page: WebPage| {
                let draw = draw.clone();
                let page_copy = page.clone();
                let screen = Screen::new(move || {
                    let Some(doc) = selected.get_untracked() else {
                        return text("Build a version to see the preview.").into_element();
                    };
                    if let Some(f) = &draw {
                        f(doc, page_copy.clone())
                    } else {
                        column(8.0)
                            .align_items(Align::Center)
                            .justify_content(Justify::Center)
                            .height(220.0)
                            .child(text(doc.label.unwrap_or_else(|| doc.id.clone())).font_weight(600))
                            .child(text_bound(move || {
                                selected.with(|v| v.as_ref().and_then(|v| v.summary.clone()).unwrap_or_default())
                            }))
                            .child(
                                text("Connect a preview renderer to open this version.")
                                    .text_size(12.0)
                                    .text_color(move || c.get().fg_muted),
                            )
                            .into_element()
                    }
                });
                let visual = preview_visual.clone();
                let note_action = send_notes.clone();
                let screen_for_comment = screen.clone();
                column(8.0)
                    .position(Position::Relative)
                    .named("app-builder-preview")
                    .aria_label(move || {
                        format!(
                            "Preview, {}",
                            selected.with(|v| v
                                .as_ref()
                                .and_then(|v| v.label.clone().or_else(|| Some(v.id.clone())))
                                .unwrap_or_default())
                        )
                    })
                    .child(dynamic_view(
                        move || {
                            let active = if read(&visual) && !building.get() {
                                tool.get()
                            } else {
                                None
                            };
                            (selected.with(|v| v.as_ref().map(|v| v.id.clone())), active)
                        },
                        move |(_, active)| {
                            if *active == Some(PreviewTool::Comment) {
                                let screen = screen_for_comment.clone();
                                let send = note_action.clone();
                                let p = AnnotationPinsProps::default().screen(screen).target_at(TargetAt::new(
                                    move |x, y| {
                                        selected.with(|v| {
                                            let tree = &v.as_ref()?.elements;
                                            picked(tree, &path_text(&pick_at(tree, x, y)?)).map(|node| node.label())
                                        })
                                    },
                                ));
                                if let Some(send) = send {
                                    annotation_pins(p.on_send(move |notes| {
                                        send.call(BlockPrompt {
                                            text: format_annotation_message(&notes),
                                            model: None,
                                            reasoning_effort: None,
                                            attachments: Vec::new(),
                                        });
                                    }))
                                    .into_element()
                                } else {
                                    annotation_pins(p.disabled(true)).into_element()
                                }
                            } else {
                                let screen = screen.clone();
                                let picking = *active == Some(PreviewTool::Select);
                                element_picker(move || {
                                    ElementPickerProps::default()
                                        .screen_slot(screen.clone())
                                        .tree(
                                            selected.with(|v| v.as_ref().map_or_else(Vec::new, |v| v.elements.clone())),
                                        )
                                        .disabled(!picking)
                                        .breadcrumb(picking)
                                        .on_pick(move |target| marked.set(target))
                                        .on_add_to_chat(move |node| attached.set(Some(node)))
                                })
                                .into_element()
                            }
                        },
                    ))
            };
            let building_props = props.visual_edit.clone();
            let preview_error = props.preview_error.clone();
            let mut shell = web_preview(draw_page)
                .url(url)
                .device(device_model)
                .on_device_change(move |next| {
                    device.set(next);
                    device_model.set(device.get_untracked().unwrap_or_default());
                })
                .loading(move || Some(building.get()))
                .error(move || read(&preview_error))
                .logs(move || selected.with(|v| v.as_ref().map_or_else(Vec::new, |v| v.logs.clone())))
                .actions(move || {
                    show(
                        {
                            let v = building_props.clone();
                            move || read(&v) && !building.get()
                        },
                        move || {
                            preview_toolbar(
                                PreviewToolbarProps::default().tools(vec![PreviewTool::Select, PreviewTool::Comment]),
                            )
                            .tool(tool)
                        },
                    )
                });
            if let Some(f) = props.on_reload {
                shell = shell.on_retry(move || {
                    f.call(());
                });
            }
            if let Some(f) = props.on_open_url {
                shell = shell.on_open(move |url| {
                    f.call(url);
                });
            }
            shell.into_element()
        };
        let right = move || {
            let view_preview = preview.clone();
            shadcn::tabs(
                Bind::value(move || view.get().unwrap_or_default()).on_change(move |next| {
                    manual.set(true);
                    view.set(next);
                    tool.set(None);
                }),
                move |cx| {
                    vec![
                        cx.list(|r| {
                            vec![
                                r.trigger(AppBuilderView::Preview, "Preview".to_owned()),
                                r.trigger(AppBuilderView::Code, "Code".to_owned()),
                            ]
                        }),
                        cx.content(AppBuilderView::Preview).child(view_preview()).finish(),
                        cx.content(AppBuilderView::Code)
                            .child(
                                row(8.0)
                                    .named("app-builder-code")
                                    .height(pct(100.0))
                                    .align_items(Align::Stretch)
                                    .child(
                                        div().width(180.0).flex_shrink(0.0).child(
                                            file_tree(move || FileTreeProps::new(tree.get()))
                                                .default_expanded_all()
                                                .selected(selected_path)
                                                .on_open(move |path| selected_path.set(Some(path))),
                                        ),
                                    )
                                    .child(
                                        column(6.0)
                                            .flex_grow(1.0)
                                            .child(show(
                                                move || file.with(Option::is_some),
                                                move || {
                                                    code_block(
                                                        CodeBlockProps::default()
                                                            .filename(move || {
                                                                file.with(|v| v.as_ref().map(|f| f.path.clone()))
                                                            })
                                                            .language(move || {
                                                                file.with(|v| {
                                                                    v.as_ref().map_or_else(String::new, |f| {
                                                                        language_of(&f.path)
                                                                    })
                                                                })
                                                            })
                                                            .code(move || {
                                                                file.with(|v| {
                                                                    v.as_ref()
                                                                        .map_or_else(String::new, |f| f.code.clone())
                                                                })
                                                            })
                                                            .streaming(move || building.get())
                                                            .show_line_numbers(true)
                                                            .collapse_after(None),
                                                    )
                                                },
                                            ))
                                            .child(show(
                                                move || file.with(Option::is_none),
                                                || text("Generated files appear here."),
                                            )),
                                    ),
                            )
                            .finish(),
                    ]
                },
            )
            .keep_mounted(true)
            .height(pct(100.0))
            .into_element()
        };
        let full = p.full_height.clone();
        column(0.0)
            .named("app-builder")
            .width(pct(100.0))
            .height(pct(100.0))
            .overflow(Overflow::Hidden)
            .min_height(move || if read(&full) { 480.0 } else { 0.0 })
            .on_measured(move |gui::Placed { bounds: b, .. }| width.set(b.width))
            .child(
                row(8.0)
                    .min_height(48.0)
                    .padding_x(12.0)
                    .border_bottom(1.0)
                    .border_color(move || c.get().border)
                    .child(text_bound(move || read(&caption.title)).font_weight(600).flex_grow(1.0))
                    .child(show(
                        move || all.with(|v| !v.is_empty()),
                        move || {
                            artifact_versions(move || {
                                all.with(|v| {
                                    v.iter()
                                        .map(|v| {
                                            ArtifactVersion::new(v.id.clone())
                                                .label(v.label.clone())
                                                .summary(v.summary.clone())
                                                .content(v.src_doc.clone())
                                        })
                                        .collect::<Vec<_>>()
                                })
                            })
                            .value_of(move || selected.with(|v| v.as_ref().map(|v| v.id.clone()).unwrap_or_default()))
                            .on_value_change(move |id| version.set(Some(id)))
                            .dense(move || !wide())
                        },
                    ))
                    .child(show(
                        move || building.get(),
                        move || {
                            text_bound(move || format!("Building v{}", all.with(Vec::len) + 1))
                                .named("app-builder-building")
                                .aria_live(gui::Live::Polite)
                                .text_size(12.0)
                        },
                    ))
                    .child(show(
                        move || older() && !building.get() && restore_available,
                        move || {
                            let f = restore_policy.on_restore_version.clone();
                            control("app-builder-restore", "Restore", move || {
                                guard.run(|| {
                                    if let (Some(f), Some(id)) =
                                        (&f, selected.with_untracked(|v| v.as_ref().map(|v| v.id.clone())))
                                    {
                                        f.call(id);
                                    }
                                })
                            })
                        },
                    ))
                    .children(p.header_actions.as_ref().map(|f| f()))
                    .child(show(
                        move || publish_available && selected.with(Option::is_some) && !building.get(),
                        move || {
                            let (f, words) = (publish.clone(), publish_label.clone());
                            button(ButtonVariant::Default, ButtonSize::Sm)
                                .named("app-builder-publish")
                                .child(text_bound(move || read(&words)))
                                .on_click(move |_| {
                                    guard.run(|| {
                                        if let Some(f) = &f {
                                            f.call(());
                                        }
                                    })
                                })
                        },
                    )),
            )
            .child(show(
                move || !wide(),
                move || {
                    row(6.0)
                        .padding(6.0)
                        .child(control("app-builder-show-chat", "Chat", move || focus_pane.set(false)))
                        .child(control("app-builder-show-workspace", "Workspace", move || {
                            focus_pane.set(true)
                        }))
                },
            ))
            .child(
                div().height(pct(100.0)).flex_grow(1.0).min_height(0.0).child(
                    resizable_group()
                        .panel(
                            resizable_panel(chat)
                                .default_size(44.0)
                                .min_size(24.0)
                                .shown(move || wide() || !focus_pane.get()),
                        )
                        .handle(resizable_handle())
                        .panel(
                            resizable_panel(right)
                                .default_size(56.0)
                                .min_size(24.0)
                                .shown(move || wide() || focus_pane.get()),
                        ),
                ),
            )
    })
    .into_element()
}
