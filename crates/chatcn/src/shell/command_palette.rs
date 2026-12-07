//! A command dialog with ranked results and keyboard shortcuts.

use super::shell_parts::{adjacent, col, control, field, modal, reveal_row, shortcut, window_rows};
use super::shell_parts::{binding, handler, reactive};
use crate::read;
use gui::component::once::{component, use_model};
use gui::component::show;
use gui::list::ListState;
use gui::prelude::*;
use gui::value::Value;
use gui::{Bind, Callback, Element, IntoElement};
use gui::{Computed, Key, NamedKey, Role, Signal, text, text_bound};

/// A command from the app.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CommandPaletteItem {
    /// Stable command id.
    pub id: String,
    /// Command label.
    pub label: String,
    /// Group id.
    pub group: String,
    /// Optional icon.
    pub icon: Option<String>,
    /// Visual shortcut.
    pub shortcut: Option<String>,
    /// Secondary text.
    pub hint: Option<String>,
    /// Search aliases.
    pub keywords: Vec<String>,
    /// Skip this item during selection.
    pub disabled: bool,
    /// Keep the palette visible after selection.
    pub keep_open: bool,
    /// Run this command.
    pub on_select: Option<Callback<()>>,
}

/// A result group.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CommandPaletteGroup {
    /// Id referenced by commands.
    pub id: String,
    /// Display label.
    pub label: String,
    /// Maximum results before typing.
    pub empty_limit: Option<usize>,
    /// Hide until a query is entered.
    pub search_only: bool,
}

fn match_rank(item: &CommandPaletteItem, query: &str) -> Option<u8> {
    let label = item.label.to_lowercase();
    if label.starts_with(query) {
        return Some(0);
    }
    if label.contains(query) {
        return Some(1);
    }
    if item.keywords.iter().any(|word| word.to_lowercase().contains(query)) {
        return Some(2);
    }
    let mut chars = label.chars();
    query.chars().all(|ch| chars.any(|c| c == ch)).then_some(3)
}

pub(super) fn delayed(loading: impl Fn() -> bool + 'static) -> Signal<bool> {
    let showing = Signal::new(false);
    let timer = Signal::new(None);
    let update = move |on: bool| {
        if let Some(id) = timer.get_untracked() {
            gui::clock::cancel(id);
            timer.set(None);
        }
        showing.set(false);
        if on {
            timer.set(Some(gui::clock::after(
                std::time::Duration::from_millis(200),
                move || {
                    timer.set(None);
                    showing.set(true);
                },
            )));
        }
    };
    let initial = gui::untrack(&loading);
    if initial {
        gui::component::on_mounted(move || update(true));
    }
    let _watch = gui::watch(loading, move |on, _| update(*on));
    showing
}
/// Configuration for command palette.
#[non_exhaustive]
#[derive(Clone)]
pub struct CommandPaletteProps {
    /// Commands from the app.
    pub items: Value<Vec<CommandPaletteItem>>,
    /// Group order and visibility policy.
    pub groups: Value<Vec<CommandPaletteGroup>>,
    /// Palette visibility.
    pub open: Bind<bool>,
    /// Search query.
    pub query: Bind<String>,
    /// Rank and filter locally.
    pub filter: Value<bool>,
    /// Server results are pending.
    pub loading: Value<bool>,
    /// Primary-modifier shortcut.
    pub hotkey: Value<Option<char>>,
    /// Called after the selected command.
    pub on_select: Option<Callback<CommandPaletteItem>>,
    /// Field placeholder.
    pub placeholder: Value<String>,
    /// Content under the empty state.
    pub empty_hint: Option<Element>,
    /// Custom keyboard hints.
    pub footer: Option<Element>,
    /// Show the footer.
    pub show_footer: Value<bool>,
    /// Render Apple modifier labels.
    pub apple: Value<bool>,
}

impl Default for CommandPaletteProps {
    fn default() -> Self {
        Self {
            items: Value::Fixed(Vec::new()),
            groups: Value::Fixed(Vec::new()),
            open: Bind::default_value(false),
            query: Bind::default_value(String::new()),
            filter: Value::Fixed(true),
            loading: Value::Fixed(false),
            hotkey: Value::Fixed(Some('k')),
            on_select: None,
            placeholder: Value::Fixed("Search chats, actions and models…".into()),
            empty_hint: None,
            footer: None,
            show_footer: Value::Fixed(true),
            apple: Value::Fixed(cfg!(target_os = "macos")),
        }
    }
}

impl CommandPaletteProps {
    setters!(empty_hint: Option<Element>, footer: Option<Element>);
    reactive!(items: Vec<CommandPaletteItem>, groups: Vec<CommandPaletteGroup>, filter: bool, loading: bool, hotkey: Option<char>, placeholder: String, show_footer: bool, apple: bool);
    handler!(on_select: CommandPaletteItem);
    binding!(open, bool, open_model, default_open, on_open_change);
    binding!(query, String, query_model, default_query, on_query_change);
}

/// A command dialog with ranked results and keyboard shortcuts.
pub fn command_palette(props: CommandPaletteProps) -> Element {
    component(move || {
        let open = use_model(props.open);
        let query = use_model(props.query);
        let field = field(query);
        let active = Signal::new(String::new());
        let list = ListState::new(36.0);
        list.fit_rows(Some(360.0));
        let items = props.items;
        let groups = props.groups;
        let filter = props.filter;
        let rows = Computed::new(move || {
            let query = field.text().to_lowercase();
            let groups = read(&groups);
            let mut counts = std::collections::HashMap::new();
            let mut rows: Vec<_> = read(&items)
                .into_iter()
                .filter_map(|item| {
                    let index = groups.iter().position(|g| g.id == item.group);
                    if query.is_empty()
                        && let Some(group) = index.and_then(|i| groups.get(i))
                    {
                        let count = counts.entry(group.id.clone()).or_insert(0_usize);
                        if group.search_only || group.empty_limit.is_some_and(|n| *count >= n) {
                            return None;
                        }
                        *count = count.saturating_add(1);
                    }
                    let rank = if read(&filter) { match_rank(&item, &query)? } else { 0 };
                    Some((index.unwrap_or(usize::MAX), rank, item))
                })
                .collect();
            rows.sort_by_key(|(group, rank, _)| (*group, *rank));
            rows.into_iter().map(|(_, _, item)| item).collect::<Vec<_>>()
        });
        let on_select = props.on_select;
        let run = Callback::from(move |id: String| {
            let Some(item) = rows.with_untracked(|r| r.iter().find(|i| i.id == id && !i.disabled).cloned()) else {
                return;
            };
            if let Some(f) = &item.on_select {
                f.call(());
            }
            if let Some(f) = &on_select {
                f.call(item.clone());
            }
            if !item.keep_open {
                open.set(false);
            }
        });
        let choose = run.clone();
        let c = crate::use_chatcn();
        let loading = props.loading;
        let spinner = delayed(move || read(&loading));
        let panel = shadcn::dialog("Command palette", move |p| {
            p.named("command-palette-dialog").child(
                col(8.0)
                    .padding(12.0)
                    .on_key_down(move |event| {
                        if field.edit.with_untracked(|e| e.preedit().is_some()) {
                            return false;
                        }
                        let rows_source = rows;
                        let rows =
                            rows.with_untracked(|r| r.iter().filter(|i| !i.disabled).cloned().collect::<Vec<_>>());
                        if event.key == Key::Named(NamedKey::Enter)
                            && let Some(item) = rows
                                .iter()
                                .find(|i| i.id == active.get_untracked())
                                .or_else(|| rows.first())
                        {
                            choose.call(item.id.clone());
                            return true;
                        }
                        let key = if event.modifiers.control {
                            match &event.key {
                                Key::Character(s) if s.eq_ignore_ascii_case("n") => Key::Named(NamedKey::ArrowDown),
                                Key::Character(s) if s.eq_ignore_ascii_case("p") => Key::Named(NamedKey::ArrowUp),
                                key => key.clone(),
                            }
                        } else {
                            event.key.clone()
                        };
                        if let Some(next) = adjacent(&rows, |i| i.id == active.get_untracked(), &key) {
                            active.set(next.id.clone());
                            rows_source.with_untracked(|all| reveal_row(list, all, |row| row.id == next.id));
                            true
                        } else {
                            false
                        }
                    })
                    .child(
                        shadcn::input()
                            .field(field)
                            .map(|node| node.role(Role::ComboBox).aria_label("Search commands"))
                            .placeholder(move || read(&props.placeholder))
                            .named("command-palette-query"),
                    )
                    .child(show(move || spinner.get(), || text("Searching…").role(Role::Status)))
                    .child(show(
                        move || rows.with(Vec::is_empty),
                        move || {
                            col(4.0)
                                .child(text_bound(move || format!("No results for {}", field.text())))
                                .children(props.empty_hint.clone())
                        },
                    ))
                    .child(
                        col(2.0)
                            .max_height(360.0)
                            .overflow(Overflow::Scroll)
                            .role(Role::ListBox)
                            .child(window_rows(
                                &list,
                                rows,
                                |i| &i.id,
                                move |item| {
                                    let run = run.clone();
                                    let apple = props.apple.clone();
                                    let selected = move || item.with(|i| i.id == active.get());
                                    control("command-palette-result", move || item.with(|i| i.label.clone()))
                                        .role(Role::ListBoxOption)
                                        .tab_stop(false)
                                        .aria_selected(move || Some(selected()))
                                        .background(move || selected().then(|| c.get().inset))
                                        .disabled(move || item.with(|i| i.disabled))
                                        .child(
                                            text_bound(move || {
                                                item.with(|i| {
                                                    i.shortcut
                                                        .as_deref()
                                                        .or(i.hint.as_deref())
                                                        .unwrap_or_default()
                                                        .replace("Mod", if read(&apple) { "⌘" } else { "Ctrl" })
                                                })
                                            })
                                            .text_size(12.0)
                                            .text_color(move || c.get().fg_muted),
                                        )
                                        .on_click(move |_| {
                                            run.call(item.with(|i| i.id.clone()));
                                        })
                                },
                            )),
                    )
                    .child(show(
                        move || read(&props.show_footer),
                        move || {
                            col(0.0).child(
                                props
                                    .footer
                                    .clone()
                                    .unwrap_or_else(|| text("↑ ↓ Navigate   Enter Select   Esc Close").into_element()),
                            )
                        },
                    )),
            )
        })
        .trigger(control("command-palette-trigger", || "Search chats and actions".into()));
        col(0.0)
            .named("command-palette")
            .on_window_key(move |e| {
                if read(&props.hotkey).is_some_and(|key| shortcut(e, key, false)) {
                    open.set(!open.get_untracked().unwrap_or_default());
                    true
                } else {
                    false
                }
            })
            .child(modal(panel, open))
    })
    .into_element()
}
