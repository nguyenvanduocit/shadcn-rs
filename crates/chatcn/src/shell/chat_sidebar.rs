//! A filterable, resizable sidebar with grouped chat history.

use super::shell_parts::{action, adjacent, col, match_ranges, reveal_row, row, shortcut, window_rows};
use super::shell_parts::{binding, handler, reactive};
use super::thread_list::{ChatThread, GroupThreadsOptions, ThreadListProps, group_threads_by_date, thread_list};
use crate::read;
use gui::clock::TimerId;
use gui::component::once::{component, use_model};
use gui::component::show;
use gui::list::ListState;
use gui::prelude::*;
use gui::value::Value;
use gui::{Bind, Callback, Element, IntoElement};
use gui::{Computed, DragPhase, FocusHandle, Key, NamedKey, Role, Signal, TextField, text, text_bound};
use std::time::Duration;

/// Configuration for chat sidebar.
#[non_exhaustive]
#[derive(Clone)]
pub struct ChatSidebarProps {
    /// Thread history.
    pub threads: Value<Vec<ChatThread>>,
    /// Selected thread.
    pub active_id: Value<Option<String>>,
    /// Open a thread.
    pub on_select: Option<Callback<String>>,
    /// Start a new chat.
    pub on_new_chat: Option<Callback<()>>,
    /// Commit a new title.
    pub on_rename: Option<Callback<(String, String)>>,
    /// Change thread pin state.
    pub on_pin_change: Option<Callback<(String, bool)>>,
    /// Delete after the undo window.
    pub on_delete: Option<Callback<String>>,
    /// Share a thread.
    pub on_share: Option<Callback<String>>,
    /// Delete undo window in milliseconds.
    pub undo_ms: Value<u64>,
    /// History is loading.
    pub loading: Value<bool>,
    /// History failure message.
    pub error: Value<Option<String>>,
    /// Retry loading history.
    pub on_retry: Option<Callback<()>>,
    /// Brand slot.
    pub brand: Option<Element>,
    /// Header slot.
    pub header: Option<Element>,
    /// Footer slot.
    pub footer: Option<Element>,
    /// Collapsed header.
    pub rail_header: Option<Element>,
    /// Collapsed footer.
    pub rail_footer: Option<Element>,
    /// Show the filter field.
    pub search: Value<bool>,
    /// Filter placeholder.
    pub search_placeholder: Value<String>,
    /// Search action from the collapsed rail.
    pub on_search_click: Option<Callback<()>>,
    /// Rail state.
    pub collapsed: Bind<bool>,
    /// Width in logical pixels.
    pub width: Bind<f32>,
    /// Minimum expanded width.
    pub min_width: Value<f32>,
    /// Maximum expanded width.
    pub max_width: Value<f32>,
    /// Show a resize grip.
    pub resizable: Value<bool>,
    /// Date grouping.
    pub grouping: GroupThreadsOptions,
    /// Enable sidebar shortcuts.
    pub hotkeys: Value<bool>,
    /// New chat shortcut key.
    pub new_chat_hotkey: Value<char>,
    /// Rail shortcut key.
    pub sidebar_hotkey: Value<char>,
}

impl Default for ChatSidebarProps {
    fn default() -> Self {
        Self {
            threads: Value::Fixed(Vec::new()),
            active_id: Value::Fixed(None),
            on_select: None,
            on_new_chat: None,
            on_rename: None,
            on_pin_change: None,
            on_delete: None,
            on_share: None,
            undo_ms: Value::Fixed(5000),
            loading: Value::Fixed(false),
            error: Value::Fixed(None),
            on_retry: None,
            brand: None,
            header: None,
            footer: None,
            rail_header: None,
            rail_footer: None,
            search: Value::Fixed(true),
            search_placeholder: Value::Fixed("Search chats".into()),
            on_search_click: None,
            collapsed: Bind::default_value(false),
            width: Bind::default_value(260.0),
            min_width: Value::Fixed(240.0),
            max_width: Value::Fixed(288.0),
            resizable: Value::Fixed(false),
            grouping: GroupThreadsOptions::default(),
            hotkeys: Value::Fixed(true),
            new_chat_hotkey: Value::Fixed('o'),
            sidebar_hotkey: Value::Fixed('b'),
        }
    }
}

impl ChatSidebarProps {
    setters!(brand: Option<Element>, header: Option<Element>, footer: Option<Element>, rail_header: Option<Element>, rail_footer: Option<Element>, grouping: GroupThreadsOptions);
    reactive!(threads: Vec<ChatThread>, active_id: Option<String>, undo_ms: u64, loading: bool, error: Option<String>, search: bool, search_placeholder: String, min_width: f32, max_width: f32, resizable: bool, hotkeys: bool, new_chat_hotkey: char, sidebar_hotkey: char);
    handler!(on_select: String, on_new_chat: (), on_rename: (String, String), on_pin_change: (String, bool), on_delete: String, on_share: String, on_retry: (), on_search_click: ());
    binding!(collapsed, bool, collapsed_model, default_collapsed, on_collapsed_change);
    binding!(width, f32, width_model, default_width, on_width_change);
}

/// A filterable, resizable sidebar with grouped chat history.
pub fn chat_sidebar(props: ChatSidebarProps) -> Element {
    component(move || {
        let rail = use_model(props.collapsed);
        let width = use_model(props.width);
        let query = TextField::new("");
        let dragging = Signal::new(None::<(f32, f32)>);
        let pending = Signal::new(Vec::<(String, TimerId)>::new());
        let (min_width, max_width) = (props.min_width.clone(), props.max_width.clone());
        let bounds = Computed::new(move || {
            // A NaN bound would make `clamp` panic; a bound that is not a number is no bound.
            let min = read(&min_width);
            let min = if min.is_nan() { 0.0 } else { min };
            (min, read(&max_width).max(min))
        });
        let cap = move |w: f32| {
            let (min, max) = bounds.get();
            w.clamp(min, max)
        };
        let c = crate::use_chatcn();
        let on_delete = props.on_delete;
        let can_delete = on_delete.is_some();
        let data = props.threads;
        let current = data.clone();
        let undo = move || {
            if let Some((_, timer)) = pending.get_untracked().last() {
                gui::clock::cancel(*timer);
                pending.update(|p| {
                    p.pop();
                });
            }
        };
        let remove = Callback::from(move |id: String| {
            let Some(callback) = on_delete.clone() else {
                return;
            };
            if pending.with_untracked(|p| p.iter().any(|(other, _)| other == &id)) {
                return;
            }
            let delay = read(&props.undo_ms);
            if delay == 0 {
                callback.call(id);
                return;
            }
            let key = id.clone();
            let current = current.clone();
            let timer = gui::clock::after(Duration::from_millis(delay), move || {
                pending.update(|p| p.retain(|(id, _)| id != &key));
                if read(&current).iter().any(|thread| thread.id == key) {
                    callback.call(key.clone());
                }
            });
            pending.update(|p| p.push((id, timer)));
        });
        let options = props.grouping;
        let rows = Computed::new(move || {
            let term = query.text().to_lowercase();
            let threads = read(&data)
                .into_iter()
                .filter(|t| {
                    t.title.to_lowercase().contains(&term) && !pending.with(|p| p.iter().any(|(id, _)| id == &t.id))
                })
                .collect();
            group_threads_by_date(threads, &options)
                .into_iter()
                .flat_map(|(label, threads)| {
                    threads
                        .into_iter()
                        .enumerate()
                        .map(move |(i, t)| (t, (i == 0).then(|| label.clone())))
                })
                .collect::<Vec<_>>()
        });
        let list = ListState::new(38.0);
        list.keep_around_focus(1);
        let cursor = Signal::new(String::new());
        let focus_request = Signal::new(String::new());
        let move_focus = move |event: &gui::KeyEvent| {
            let key = match event.key {
                Key::Named(NamedKey::ArrowDown | NamedKey::ArrowUp | NamedKey::Home | NamedKey::End) => &event.key,
                _ => return false,
            };
            let current = cursor.get_untracked();
            let next = rows.with_untracked(|threads| {
                adjacent(threads, |(thread, _)| thread.id == current, key).map(|(thread, _)| thread.id.clone())
            });
            if let Some(id) = next {
                rows.with_untracked(|threads| reveal_row(list, threads, |(thread, _)| thread.id == id));
                cursor.set(id.clone());
                focus_request.set(id);
                true
            } else {
                false
            }
        };
        list.fit_rows(Some(360.0));
        let select = props.on_select;
        let new_chat = props.on_new_chat;
        let key_new = new_chat.clone();
        let expanded = move || !rail.get().unwrap_or_default();
        let error = props.error;
        let has_error = error.clone();
        let shown_error = error.clone();
        let loading = props.loading;
        let is_loading = loading.clone();
        let show_list = move || expanded() && !read(&is_loading) && read(&has_error).is_none();
        let active = props.active_id;
        let open_rail = move || rail.set(!rail.get_untracked().unwrap_or_default());
        row(4.0)
            .named("chat-sidebar")
            .role(Role::Navigation)
            .aria_label("Chats")
            .width(move || {
                if expanded() {
                    cap(width.get().unwrap_or(260.0))
                } else {
                    52.0
                }
            })
            .background(move || c.get().surface)
            .text_color(move || c.get().fg)
            .on_window_key(move |e| {
                if !read(&props.hotkeys) {
                    return false;
                }
                if shortcut(e, read(&props.sidebar_hotkey), false) {
                    open_rail();
                    return true;
                }
                if shortcut(e, read(&props.new_chat_hotkey), true)
                    && let Some(f) = &key_new
                {
                    f.call(());
                    return true;
                }
                if shortcut(e, 'z', false) && !pending.with_untracked(Vec::is_empty) {
                    undo();
                    return true;
                }
                false
            })
            .child(
                col(6.0)
                    .padding(8.0)
                    .min_width(0.0)
                    .flex_grow(1.0)
                    .children(props.brand)
                    .child(action("chat-sidebar-toggle", "Sidebar", open_rail))
                    .children(new_chat.into_iter().map(|f| {
                        action("chat-sidebar-new", "New chat", move || {
                            f.call(());
                        })
                    }))
                    .child(show(
                        move || expanded() && read(&props.search),
                        move || {
                            let placeholder = props.search_placeholder.clone();
                            col(0.0)
                                .on_key_down(move |e| {
                                    if e.key != Key::Named(NamedKey::ArrowDown) {
                                        return false;
                                    }
                                    cursor.set(String::new());
                                    move_focus(e)
                                })
                                .child(
                                    shadcn::input()
                                        .field(query)
                                        .placeholder(move || read(&placeholder))
                                        .named("chat-sidebar-filter"),
                                )
                        },
                    ))
                    .child(show(expanded, move || col(0.0).children(props.header.clone())))
                    .child(show(
                        move || !expanded(),
                        move || {
                            col(4.0)
                                .children(props.rail_header.clone())
                                .children(props.rail_footer.clone())
                                .children(props.on_search_click.clone().into_iter().map(|f| {
                                    action("chat-sidebar-search", "Search", move || {
                                        f.call(());
                                    })
                                }))
                        },
                    ))
                    .child(show(
                        move || expanded() && read(&loading),
                        || text("Loading chats…").role(Role::Status),
                    ))
                    .child(show(move || expanded() && read(&error).is_some(), {
                        let error = shown_error;
                        move || {
                            let error = error.clone();
                            col(4.0)
                                .role(Role::Alert)
                                .child(text_bound(move || read(&error).unwrap_or_default()))
                                .children(props.on_retry.clone().into_iter().map(|f| {
                                    action("chat-sidebar-retry", "Retry", move || {
                                        f.call(());
                                    })
                                }))
                        }
                    }))
                    .child(show(show_list, move || {
                        let select = select.clone();
                        let active = active.clone();
                        let rename = props.on_rename.clone();
                        let pin = props.on_pin_change.clone();
                        let share = props.on_share.clone();
                        let remove = remove.clone();
                        col(0.0).height(360.0).on_key_down(move_focus).child(window_rows(
                            &list,
                            rows,
                            |(t, _)| &t.id,
                            move |item| {
                                let id = item.with_untracked(|(t, _)| t.id.clone());
                                let info = move || item.get();
                                let focus = FocusHandle::new();
                                let should_focus = {
                                    let id = id.clone();
                                    move || focus_request.with(|request| request == &id)
                                };
                                let _focus = gui::watch(should_focus.clone(), move |requested, _| {
                                    if *requested {
                                        focus.focus();
                                    }
                                });
                                gui::on_mounted(move || {
                                    if gui::untrack(should_focus) {
                                        focus.focus();
                                    }
                                });
                                let tab_id = id.clone();
                                let mut p = ThreadListProps::default()
                                    .thread_id(id.clone())
                                    .focus(Some(focus))
                                    .tab_stop(move || {
                                        cursor.with(|cursor| {
                                            if cursor.is_empty() {
                                                rows.with(|rows| {
                                                    rows.first().is_some_and(|(thread, _)| thread.id == tab_id)
                                                })
                                            } else {
                                                cursor == &tab_id
                                            }
                                        })
                                    })
                                    .title(move || info().0.title)
                                    .highlight(move || {
                                        item.with(|(thread, _)| match_ranges(&thread.title, query.text().trim()))
                                    })
                                    .status(move || info().0.status)
                                    .pinned(move || info().0.pinned)
                                    .active({
                                        let id = id.clone();
                                        let active = active.clone();
                                        move || read(&active).as_ref() == Some(&id)
                                    });
                                if let Some(f) = select.clone() {
                                    let id = id.clone();
                                    p = p.on_select(move |_| {
                                        f.call(id.clone());
                                    });
                                }
                                if let Some(f) = rename.clone() {
                                    let id = id.clone();
                                    p = p.on_rename(move |title| {
                                        f.call((id.clone(), title));
                                    });
                                }
                                if let Some(f) = pin.clone() {
                                    let id = id.clone();
                                    p = p.on_pin_change(move |pin| {
                                        f.call((id.clone(), pin));
                                    });
                                }
                                if let Some(f) = share.clone() {
                                    let id = id.clone();
                                    p = p.on_share(move |_| {
                                        f.call(id.clone());
                                    });
                                }
                                if can_delete {
                                    let f = remove.clone();
                                    p = p.on_delete(move |_| {
                                        f.call(id.clone());
                                    });
                                }
                                let has_group = info;
                                col(2.0)
                                    .child(
                                        text_bound(move || info().1.unwrap_or_default())
                                            .display(move || {
                                                if has_group().1.is_some() {
                                                    Display::Flex
                                                } else {
                                                    Display::None
                                                }
                                            })
                                            .text_color(move || c.get().fg_muted)
                                            .text_size(12.0),
                                    )
                                    .child(thread_list(p))
                            },
                        ))
                    }))
                    .child(show(
                        move || !pending.with(Vec::is_empty),
                        move || {
                            row(4.0).child(text("Chat removed").role(Role::Status)).child(action(
                                "chat-sidebar-undo",
                                "Undo",
                                undo,
                            ))
                        },
                    ))
                    .child(show(expanded, move || col(0.0).children(props.footer.clone()))),
            )
            .child(show(
                move || expanded() && read(&props.resizable),
                move || {
                    action("chat-sidebar-resize", "Resize sidebar", open_rail)
                        .role(Role::Splitter)
                        .width(10.0)
                        .on_key_down(move |e| {
                            let step = if e.modifiers.shift { 24.0 } else { 8.0 };
                            let w = width.get_untracked().unwrap_or(260.0);
                            match e.key {
                                Key::Named(NamedKey::ArrowLeft) => {
                                    width.set(cap(w - step));
                                    true
                                }
                                Key::Named(NamedKey::ArrowRight) => {
                                    width.set(cap(w + step));
                                    true
                                }
                                _ => false,
                            }
                        })
                        .on_drag(move |e| match e.phase {
                            DragPhase::Start => dragging.set(Some((e.x, width.get_untracked().unwrap_or(260.0)))),
                            DragPhase::Move => {
                                if let Some((x, w)) = dragging.get_untracked() {
                                    width.set(cap(w + e.x - x));
                                }
                            }
                            DragPhase::End | DragPhase::Cancel => dragging.set(None),
                        })
                },
            ))
    })
    .into_element()
}
