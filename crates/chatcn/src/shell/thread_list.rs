//! A single thread row and deterministic date grouping.

use super::shell_parts::{binding, handler, reactive};
use super::shell_parts::{col, control, marked_spans, row};
use crate::primitives::menu::{menu, menu_content, menu_item, menu_trigger};
use crate::read;
use gui::component::once::{component, use_model};
use gui::prelude::*;
use gui::value::Value;
use gui::{AriaCurrent, FocusHandle, Key, NamedKey, Role, Signal, TextField, text_bound, text_spans};
use gui::{Bind, Callback, Element, IntoElement};
use shadcn::{MenuItem, MenuItemVariant};

/// Current thread activity.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ThreadStatus {
    /// No work or unread replies.
    #[default]
    Idle,
    /// Reply is arriving.
    Streaming,
    /// A decision is required.
    NeedsInput,
    /// A run failed.
    Failed,
    /// New content is unread.
    Unread,
}
impl ThreadStatus {
    fn label(self) -> &'static str {
        match self {
            Self::Idle => "",
            Self::Streaming => "Generating",
            Self::NeedsInput => "Needs your input",
            Self::Failed => "Failed",
            Self::Unread => "Unread",
        }
    }
}

/// A UTF-8 range in the row title.
pub type MatchRange = std::ops::Range<usize>;

/// Thread data for the sidebar.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ChatThread {
    /// Stable id.
    pub id: String,
    /// Human-readable title.
    pub title: String,
    /// Last update, Unix seconds.
    pub updated_at: u64,
    /// Whether to group this in the pinned section.
    pub pinned: bool,
    /// Current activity.
    pub status: ThreadStatus,
}

/// Labels and reference date for thread grouping.
#[derive(Clone, Debug)]
pub struct GroupThreadsOptions {
    /// Reference Unix second, or the GUI wall clock at call time.
    pub now: Option<u64>,
    /// Show pinned threads first.
    pub pinned_first: bool,
    /// Labels in order: pinned, today, yesterday, past week, older.
    pub labels: [String; 5],
}
impl Default for GroupThreadsOptions {
    fn default() -> Self {
        Self {
            now: None,
            pinned_first: true,
            labels: ["Pinned", "Today", "Yesterday", "Previous 7 days", "Older"].map(str::to_owned),
        }
    }
}

/// Group and sort threads newest first with stable ties.
pub fn group_threads_by_date(
    mut threads: Vec<ChatThread>,
    options: &GroupThreadsOptions,
) -> Vec<(String, Vec<ChatThread>)> {
    let now = options.now.unwrap_or_else(|| {
        gui::clock::wall_time()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs()
    });
    let day = now / 86_400;
    threads.sort_by(|a, b| b.updated_at.cmp(&a.updated_at).then_with(|| a.id.cmp(&b.id)));
    let mut groups = options.labels.clone().map(|label| (label, Vec::new()));
    for thread in threads {
        let index = if options.pinned_first && thread.pinned {
            0
        } else {
            match day.saturating_sub(thread.updated_at / 86_400) {
                0 => 1,
                1 => 2,
                2..=7 => 3,
                _ => 4,
            }
        };
        if let Some((_, rows)) = groups.get_mut(index) {
            rows.push(thread);
        }
    }
    groups.into_iter().filter(|(_, threads)| !threads.is_empty()).collect()
}
/// Configuration for thread list.
#[non_exhaustive]
#[derive(Clone)]
pub struct ThreadListProps {
    /// Stable row id.
    pub thread_id: Value<String>,
    /// Focus target for the thread selection control.
    pub focus: Option<FocusHandle>,
    /// Whether the selection control takes a Tab stop.
    pub tab_stop: Value<bool>,
    /// Thread title.
    pub title: Value<String>,
    /// Label for an untitled chat.
    pub placeholder: Value<String>,
    /// Activity status.
    pub status: Value<ThreadStatus>,
    /// Current thread.
    pub active: Value<bool>,
    /// Optional link destination.
    pub href: Value<Option<String>>,
    /// Select the thread.
    pub on_select: Option<Callback<()>>,
    /// UTF-8 byte ranges for title emphasis.
    pub highlight: Value<Vec<MatchRange>>,
    /// Commit an inline rename.
    pub on_rename: Option<Callback<String>>,
    /// Delete this thread.
    pub on_delete: Option<Callback<()>>,
    /// Request toggling the pin.
    pub on_pin_change: Option<Callback<bool>>,
    /// Share this thread.
    pub on_share: Option<Callback<()>>,
    /// Current pin state.
    pub pinned: Value<bool>,
    /// Additional row actions.
    pub menu_items: Option<Element>,
    /// Inline rename state.
    pub renaming: Bind<bool>,
}

impl Default for ThreadListProps {
    fn default() -> Self {
        Self {
            thread_id: Value::Fixed(String::new()),
            focus: None,
            tab_stop: Value::Fixed(true),
            title: Value::Fixed(String::new()),
            placeholder: Value::Fixed("New chat".into()),
            status: Value::Fixed(ThreadStatus::Idle),
            active: Value::Fixed(false),
            href: Value::Fixed(None),
            on_select: None,
            highlight: Value::Fixed(Vec::new()),
            on_rename: None,
            on_delete: None,
            on_pin_change: None,
            on_share: None,
            pinned: Value::Fixed(false),
            menu_items: None,
            renaming: Bind::default_value(false),
        }
    }
}

impl ThreadListProps {
    setters!(menu_items: Option<Element>, focus: Option<FocusHandle>);
    reactive!(thread_id: String, tab_stop: bool, title: String, placeholder: String, status: ThreadStatus, active: bool, href: Option<String>, highlight: Vec<MatchRange>, pinned: bool);
    handler!(on_select: (), on_rename: String, on_delete: (), on_pin_change: bool, on_share: ());
    binding!(renaming, bool, renaming_model, default_renaming, on_renaming_change);
}

/// A single thread row and deterministic date grouping.
pub fn thread_list(props: ThreadListProps) -> Element {
    component(move || {
        let rename = use_model(props.renaming);
        let row_focus = props.focus.unwrap_or_default();
        let tabbable = props.tab_stop;
        let _editing = gui::watch(
            move || rename.get().unwrap_or_default(),
            move |editing, _| {
                if !editing {
                    row_focus.focus();
                }
            },
        );
        let title = props.title;
        let seed = title.clone();
        let draft = TextField::new("");
        let start = move || {
            draft.set_text(read(&seed));
            rename.set(true);
            draft.focus.focus();
        };
        let select = props.on_select;
        let deleting = props.on_delete;
        let delete_key = deleting.clone();
        let commit = props.on_rename;
        let can_rename = commit.is_some();
        let c = crate::use_chatcn();
        let menu_open = Signal::new(false);
        let active = props.active;
        let href = props.href;
        let mut entries = menu_content();
        if can_rename {
            let begin = start.clone();
            entries = entries.child(
                menu_item("Rename", MenuItem::default())
                    .on_select(move |_| begin())
                    .child("Rename"),
            );
        }
        if let Some(f) = props.on_pin_change {
            let pin = props.pinned;
            entries = entries.child(
                menu_item("Toggle pin", MenuItem::default())
                    .on_select(move |_| {
                        f.call(!read(&pin));
                    })
                    .child("Toggle pin"),
            );
        }
        if let Some(f) = props.on_share {
            entries = entries.child(
                menu_item("Share", MenuItem::default())
                    .on_select(move |_| {
                        f.call(());
                    })
                    .child("Share"),
            );
        }
        if let Some(f) = deleting {
            entries = entries.child(
                menu_item("Delete", MenuItem::default().variant(MenuItemVariant::Destructive))
                    .on_select(move |_| {
                        f.call(());
                    })
                    .child("Delete"),
            );
        }
        let status = props.status;
        let highlight = props.highlight;
        let edit_key = start;
        row(4.0)
            .named("thread-list-item")
            .aria_label(move || Some(read(&props.thread_id)))
            .on_key_down(move |e| match e.key {
                Key::Named(NamedKey::F2) if can_rename => {
                    edit_key();
                    true
                }
                Key::Named(NamedKey::Delete) => {
                    if let Some(f) = &delete_key {
                        f.call(());
                        true
                    } else {
                        false
                    }
                }
                Key::Named(NamedKey::ContextMenu) => {
                    menu_open.set(true);
                    true
                }
                Key::Named(NamedKey::F10) if e.modifiers.shift => {
                    menu_open.set(true);
                    true
                }
                _ => false,
            })
            .child(gui::component::show(
                move || !rename.get().unwrap_or_default(),
                move || {
                    let title = title.clone();
                    let placeholder = props.placeholder.clone();
                    let active = active.clone();
                    let href = href.clone();
                    let status = status.clone();
                    let select = select.clone();
                    let highlight = highlight.clone();
                    control("thread-list-select", String::new)
                        .child(text_spans(move || {
                            let title = read(&title);
                            if title.is_empty() {
                                vec![gui::span(read(&placeholder))]
                            } else {
                                marked_spans(title, read(&highlight), c.get().fill_active)
                            }
                        }))
                        .flex_grow(1.0)
                        .track_focus(row_focus)
                        .tab_stop({
                            let tab = tabbable.clone();
                            move || read(&tab)
                        })
                        .role(move || {
                            if read(&href).is_some() {
                                Role::Link
                            } else {
                                Role::Button
                            }
                        })
                        .aria_current({
                            let active = active.clone();
                            move || read(&active).then_some(AriaCurrent::Page)
                        })
                        .background(move || read(&active).then(|| c.get().inset))
                        .child(text_bound(move || read(&status).label().to_owned()).text_size(11.0))
                        .on_click(move |_| {
                            if let Some(f) = &select {
                                f.call(());
                            }
                        })
                },
            ))
            .child(gui::component::show(
                move || rename.get().unwrap_or_default(),
                move || {
                    let commit = commit.clone();
                    col(0.0)
                        .flex_grow(1.0)
                        .on_key_down(move |e| match e.key {
                            Key::Named(NamedKey::Escape) => {
                                rename.set(false);
                                true
                            }
                            Key::Named(NamedKey::Enter) if draft.edit.with_untracked(|e| e.preedit().is_none()) => {
                                if let Some(f) = &commit {
                                    f.call(draft.text());
                                }
                                rename.set(false);
                                true
                            }
                            _ => false,
                        })
                        .child(shadcn::input().field(draft).named("thread-list-rename"))
                },
            ))
            .children(props.menu_items)
            .child(
                menu()
                    .open(menu_open)
                    .child(menu_trigger(control("thread-list-menu", || "More actions".into())))
                    .child(entries),
            )
    })
    .into_element()
}
