//! Search local or remote conversation history.

use super::command_palette::delayed;
use super::shell_parts::{
    action, adjacent, col, control, field, marked_spans, match_ranges, modal, reveal_row, row, shortcut, window_rows,
};
use super::shell_parts::{binding, handler, reactive};
use crate::read;
use gui::component::once::{component, use_model};
use gui::component::show;
use gui::list::ListState;
use gui::prelude::*;
use gui::value::Value;
use gui::{Bind, Callback, Element, IntoElement};
use gui::{Computed, Key, NamedKey, Role, Signal, Toggled, text, text_bound};

/// Restrict results by author.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ChatSearchRole {
    /// Both speakers.
    #[default]
    All,
    /// User's messages.
    User,
    /// Assistant's replies.
    Assistant,
}

/// One indexed message within a chat.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ChatSearchMessage {
    /// Stable message id.
    pub id: String,
    /// Author.
    pub role: ChatSearchRole,
    /// Searchable content.
    pub text: String,
}

/// A chat in the local index.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ChatSearchChat {
    /// Stable chat id.
    pub id: String,
    /// Searchable chat title.
    pub title: String,
    /// Last update in Unix seconds.
    pub updated_at: u64,
    /// Messages in chronological order.
    pub messages: Vec<ChatSearchMessage>,
}

/// A result with its exact destination.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ChatSearchResult {
    /// Stable result id.
    pub id: String,
    /// Destination chat.
    pub chat_id: String,
    /// Destination message if available.
    pub message_id: Option<String>,
    /// Chat title.
    pub title: String,
    /// Matching excerpt or latest message.
    pub snippet: String,
    /// Author of the excerpt.
    pub role: ChatSearchRole,
    /// Number of messages that matched.
    pub match_count: usize,
    /// Last chat update, in Unix seconds, when known.
    pub updated_at: Option<u64>,
}

/// Search each title or message for every query word, keeping one result per chat.
pub fn search_chats(
    mut chats: Vec<ChatSearchChat>,
    query: &str,
    role: ChatSearchRole,
    limit: usize,
) -> Vec<ChatSearchResult> {
    chats.sort_by(|a, b| b.updated_at.cmp(&a.updated_at).then_with(|| a.id.cmp(&b.id)));
    let query = query.to_lowercase();
    let terms: Vec<_> = query.split_whitespace().collect();
    let matches = |words: &str| {
        let words = words.to_lowercase();
        terms.iter().all(|term| words.contains(*term))
    };
    let mut results: Vec<_> = chats
        .into_iter()
        .filter_map(|chat| {
            let mut matching = chat
                .messages
                .iter()
                .rev()
                .filter(|m| (role == ChatSearchRole::All || m.role == role) && matches(&m.text));
            let best = matching.next();
            if best.is_none() && (role != ChatSearchRole::All || !matches(&chat.title)) {
                return None;
            }
            Some(ChatSearchResult {
                id: chat.id.clone(),
                chat_id: chat.id,
                title: chat.title,
                message_id: best.map(|m| m.id.clone()),
                snippet: best.map(|m| m.text.clone()).unwrap_or_default(),
                role: best.map_or(ChatSearchRole::All, |m| m.role),
                match_count: usize::from(best.is_some()).saturating_add(matching.count()),
                updated_at: Some(chat.updated_at),
            })
        })
        .collect();
    if terms.is_empty() {
        results.truncate(limit);
    }
    results
}
/// Configuration for chat search.
#[non_exhaustive]
#[derive(Clone)]
pub struct ChatSearchProps {
    /// Chats for local search.
    pub chats: Value<Vec<ChatSearchChat>>,
    /// Server results, when supplied.
    pub results: Value<Option<Vec<ChatSearchResult>>>,
    /// Search query.
    pub query: Bind<String>,
    /// A request is pending.
    pub loading: Value<bool>,
    /// Request failure.
    pub error: Value<Option<String>>,
    /// Retry the search.
    pub on_retry: Option<Callback<()>>,
    /// Open a result, with the new-tab flag.
    pub on_open: Option<Callback<(ChatSearchResult, bool)>>,
    /// Label for assistant messages.
    pub assistant_name: Value<String>,
    /// Show role filters.
    pub role_filter: Value<bool>,
    /// Role restriction.
    pub role: Bind<ChatSearchRole>,
    /// Recent results shown for an empty query.
    pub recent_limit: Value<usize>,
    /// Delay local filtering in milliseconds.
    pub debounce_ms: Value<u64>,
    /// Clear the search before dismissing.
    pub clear_on_escape: Value<bool>,
}

impl Default for ChatSearchProps {
    fn default() -> Self {
        Self {
            chats: Value::Fixed(Vec::new()),
            results: Value::Fixed(None),
            query: Bind::default_value(String::new()),
            loading: Value::Fixed(false),
            error: Value::Fixed(None),
            on_retry: None,
            on_open: None,
            assistant_name: Value::Fixed("Assistant".into()),
            role_filter: Value::Fixed(true),
            role: Bind::default_value(ChatSearchRole::All),
            recent_limit: Value::Fixed(6),
            debounce_ms: Value::Fixed(150),
            clear_on_escape: Value::Fixed(true),
        }
    }
}

impl ChatSearchProps {
    reactive!(chats: Vec<ChatSearchChat>, results: Option<Vec<ChatSearchResult>>, loading: bool, error: Option<String>, assistant_name: String, role_filter: bool, recent_limit: usize, debounce_ms: u64, clear_on_escape: bool);
    handler!(on_retry: (), on_open: (ChatSearchResult, bool));
    binding!(query, String, query_model, default_query, on_query_change);
    binding!(role, ChatSearchRole, role_model, default_role, on_role_change);
}

/// Search local or remote conversation history.
pub fn chat_search(props: ChatSearchProps) -> Element {
    component(move || {
        let query = use_model(props.query);
        let field = field(query);
        let settled = Signal::new(gui::untrack(|| field.text()));
        let timer = Signal::new(None);
        let _query = gui::watch(
            move || field.text(),
            move |value, _| {
                if let Some(id) = timer.get_untracked() {
                    gui::clock::cancel(id);
                }
                let value = value.clone();
                timer.set(Some(gui::clock::after(
                    std::time::Duration::from_millis(read(&props.debounce_ms)),
                    move || {
                        settled.set(value.clone());
                        timer.set(None);
                    },
                )));
            },
        );
        let role = use_model(props.role);
        let results = props.results;
        let chats = props.chats;
        let rows = Computed::new(move || {
            read(&results).unwrap_or_else(|| {
                let term = settled.get().trim().to_lowercase();
                search_chats(
                    read(&chats),
                    &term,
                    role.get().unwrap_or_default(),
                    read(&props.recent_limit),
                )
            })
        });
        let loading = props.loading.clone();
        let spinner = delayed({
            let loading = props.loading.clone();
            move || read(&loading)
        });
        let focus = Signal::new(String::new());
        let list = ListState::new(44.0);
        list.fit_rows(Some(360.0));
        let on_open = props.on_open;
        let key_open = on_open.clone();
        let c = crate::use_chatcn();
        let error = props.error;
        let has_error = error.clone();
        let assistant = props.assistant_name;
        col(8.0)
            .named("chat-search")
            .padding(12.0)
            .on_key_down(move |e| {
                if field.edit.with_untracked(|e| e.preedit().is_some()) {
                    return false;
                }
                if e.key == Key::Named(NamedKey::Escape) && read(&props.clear_on_escape) && !field.text().is_empty() {
                    field.set_text("");
                    query.set(String::new());
                    return true;
                }
                let selected = focus.get_untracked();
                rows.with_untracked(|rows| {
                    if e.key == Key::Named(NamedKey::Enter)
                        && let Some(f) = &key_open
                        && let Some(r) = rows.iter().find(|r| r.id == selected).or_else(|| rows.first())
                    {
                        f.call((r.clone(), e.modifiers.primary()));
                        return true;
                    }
                    if let Some(next) = adjacent(rows, |r| r.id == selected, &e.key) {
                        focus.set(next.id.clone());
                        reveal_row(list, rows, |row| row.id == next.id);
                        true
                    } else {
                        false
                    }
                })
            })
            .child(
                shadcn::input()
                    .field(field)
                    .map(|node| node.role(Role::ComboBox).aria_label("Search chats"))
                    .placeholder("Search chats".to_owned())
                    .named("chat-search-query"),
            )
            .child(show(
                move || read(&props.role_filter),
                move || {
                    row(4.0).role(Role::RadioGroup).aria_label("Message authors").children(
                        [
                            (ChatSearchRole::All, "All"),
                            (ChatSearchRole::User, "Your messages"),
                            (ChatSearchRole::Assistant, "Replies"),
                        ]
                        .into_iter()
                        .map(|(r, label)| {
                            action("chat-search-filter", label, move || role.set(r))
                                .role(Role::RadioButton)
                                .aria_checked(move || {
                                    Some(if role.get() == Some(r) {
                                        Toggled::True
                                    } else {
                                        Toggled::False
                                    })
                                })
                        }),
                    )
                },
            ))
            .child(show(move || spinner.get(), || text("Searching…").role(Role::Status)))
            .child(crate::conversation::parts::announcer("chat-search-count", move || {
                rows.with(|rows| match rows.len() {
                    1 => "1 chat found".into(),
                    n => format!("{n} chats found"),
                })
            }))
            .child(show(
                move || read(&has_error).is_some(),
                move || {
                    let error = error.clone();
                    col(4.0)
                        .role(Role::Alert)
                        .child(text_bound(move || read(&error).unwrap_or_default()))
                        .children(props.on_retry.clone().into_iter().map(|f| {
                            action("chat-search-retry", "Retry search", move || {
                                f.call(());
                            })
                        }))
                },
            ))
            .child(show(
                move || rows.with(Vec::is_empty),
                move || {
                    col(4.0)
                        .child(text_bound(move || format!("No chats found for {}", field.text())))
                        .child(show(
                            move || role.get() != Some(ChatSearchRole::All),
                            move || {
                                action("chat-search-all", "Search all messages", move || {
                                    role.set(ChatSearchRole::All)
                                })
                            },
                        ))
                },
            ))
            .child(
                col(2.0)
                    .max_height(360.0)
                    .overflow(Overflow::Scroll)
                    .role(Role::ListBox)
                    .aria_busy({
                        let loading = loading.clone();
                        move || read(&loading)
                    })
                    .opacity(move || if read(&loading) { 0.65 } else { 1.0 })
                    .child(window_rows(
                        &list,
                        rows,
                        |r| &r.id,
                        move |item| {
                            let on_open = on_open.clone();
                            let assistant = assistant.clone();
                            let active = move || item.with(|r| r.id == focus.get());
                            control("chat-search-result", String::new)
                                .child(gui::text_spans(move || {
                                    item.with(|r| {
                                        marked_spans(
                                            r.title.clone(),
                                            match_ranges(&r.title, settled.get().trim()),
                                            c.get().fill_active,
                                        )
                                    })
                                }))
                                .role(Role::ListBoxOption)
                                .tab_stop(false)
                                .aria_selected(move || Some(active()))
                                .background(move || active().then(|| c.get().inset))
                                .child(
                                    gui::text_spans(move || {
                                        item.with(|r| {
                                            let by = if r.role == ChatSearchRole::Assistant {
                                                read(&assistant)
                                            } else {
                                                "You".into()
                                            };
                                            let mut spans = vec![gui::span(format!("{by}: "))];
                                            spans.extend(marked_spans(
                                                r.snippet.clone(),
                                                match_ranges(&r.snippet, settled.get().trim()),
                                                c.get().fill_active,
                                            ));
                                            spans
                                        })
                                    })
                                    .text_color(move || c.get().fg_muted)
                                    .text_size(12.0),
                                )
                                .on_click(move |event| {
                                    let result = item.get();
                                    if let Some(f) = &on_open {
                                        f.call((result, event.modifiers.primary()));
                                    }
                                })
                        },
                    )),
            )
    })
    .into_element()
}

/// Settings for the modal chat search.
#[derive(Clone)]
#[non_exhaustive]
pub struct ChatSearchDialogProps {
    /// The search panel.
    pub search: ChatSearchProps,
    /// Dialog visibility.
    pub open: Bind<bool>,
    /// Primary-modifier and Shift shortcut.
    pub hotkey: Value<Option<char>>,
    /// Dialog heading.
    pub title: Value<String>,
}
impl Default for ChatSearchDialogProps {
    fn default() -> Self {
        Self {
            search: ChatSearchProps::default(),
            open: Bind::default_value(false),
            hotkey: Value::Fixed(Some('f')),
            title: Value::Fixed("Search chats".into()),
        }
    }
}
impl ChatSearchDialogProps {
    setters!(search: ChatSearchProps);
    reactive!(hotkey: Option<char>, title: String);
    binding!(open, bool, open_model, default_open, on_open_change);
}

/// Show the history search in a modal with focus return.
pub fn chat_search_dialog(props: ChatSearchDialogProps) -> Element {
    component(move || {
        let open = use_model(props.open);
        let mut search = props.search.clear_on_escape(false);
        let selected = search.on_open.take();
        search.on_open = Some(Callback::from(move |result| {
            if let Some(f) = &selected {
                f.call(result);
            }
            open.set(false);
        }));
        let dialog = shadcn::dialog(text_bound(move || read(&props.title)), move |p| {
            p.named("chat-search-dialog").child(chat_search(search))
        })
        .trigger(control("chat-search-trigger", || "Search chats".into()));
        col(0.0)
            .on_window_key(move |e| {
                if read(&props.hotkey).is_some_and(|key| shortcut(e, key, true)) {
                    open.set(!open.get_untracked().unwrap_or_default());
                    true
                } else {
                    false
                }
            })
            .child(modal(dialog, open))
    })
    .into_element()
}
