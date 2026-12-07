//! A searchable reference for keyboard shortcuts.

use super::shell_parts::{binding, reactive};
use super::shell_parts::{col, control, modal, row, shortcut};
use crate::read;
use gui::component::once::{component, use_model};
use gui::component::{each, show};
use gui::prelude::*;
use gui::value::Value;
use gui::{Bind, Element, IntoElement};
use gui::{TextField, text_bound};

/// A shortcut in a named area.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Shortcut {
    /// Stable shortcut id.
    pub id: String,
    /// Action label.
    pub label: String,
    /// Key sequence; use Mod for the platform modifier.
    pub keys: String,
    /// Area in the app.
    pub group: String,
    /// Optional condition under which the shortcut applies.
    pub when: Option<String>,
}

/// Standard chat shell shortcuts.
pub fn default_shortcuts() -> Vec<Shortcut> {
    [
        ("new", "New chat", "Mod+Shift+O", "Chat"),
        ("sidebar", "Toggle sidebar", "Mod+B", "Navigation"),
        ("search", "Command palette", "Mod+K", "Navigation"),
        ("send", "Send message", "Mod+Enter", "Composer"),
    ]
    .into_iter()
    .map(|(id, label, keys, group)| Shortcut {
        id: id.into(),
        label: label.into(),
        keys: keys.into(),
        group: group.into(),
        when: None,
    })
    .collect()
}
/// Configuration for keyboard shortcuts.
#[non_exhaustive]
#[derive(Clone)]
pub struct KeyboardShortcutsProps {
    /// Shortcuts to display.
    pub shortcuts: Value<Vec<Shortcut>>,
    /// Preferred group ordering.
    pub groups: Value<Vec<String>>,
    /// Whether the reference is visible.
    pub open: Bind<bool>,
    /// Primary-modifier shortcut.
    pub hotkey: Value<Option<char>>,
    /// Show the search field.
    pub filter: Value<bool>,
    /// Dialog title.
    pub title: Value<String>,
    /// Dialog description.
    pub description: Value<String>,
    /// Use Apple key names.
    pub apple: Value<bool>,
}

impl Default for KeyboardShortcutsProps {
    fn default() -> Self {
        Self {
            shortcuts: Value::Fixed(default_shortcuts()),
            groups: Value::Fixed(Vec::new()),
            open: Bind::default_value(false),
            hotkey: Value::Fixed(Some('/')),
            filter: Value::Fixed(true),
            title: Value::Fixed("Keyboard shortcuts".into()),
            description: Value::Fixed("Find a shortcut by action or area.".into()),
            apple: Value::Fixed(cfg!(target_os = "macos")),
        }
    }
}

impl KeyboardShortcutsProps {
    reactive!(shortcuts: Vec<Shortcut>, groups: Vec<String>, hotkey: Option<char>, filter: bool, title: String, description: String, apple: bool);
    binding!(open, bool, open_model, default_open, on_open_change);
}

/// A searchable reference for keyboard shortcuts.
pub fn keyboard_shortcuts(props: KeyboardShortcutsProps) -> Element {
    component(move || {
        let open = use_model(props.open);
        let query = TextField::new("");
        let c = crate::use_chatcn();
        let filter = props.filter;
        let shortcuts = props.shortcuts;
        let apple = props.apple;
        let dialog = shadcn::dialog(text_bound(move || read(&props.title)), move |p| {
            p.named("keyboard-shortcuts-dialog")
                .description(text_bound(move || read(&props.description)))
                .child(show(
                    move || read(&filter),
                    move || {
                        shadcn::input()
                            .field(query)
                            .named("keyboard-shortcuts-filter")
                            .placeholder("Filter shortcuts".to_owned())
                    },
                ))
                .child(
                    col(4.0)
                        .padding(12.0)
                        .max_height(340.0)
                        .overflow(Overflow::Scroll)
                        .child(each(
                            move || {
                                let term = query.text().to_lowercase();
                                let groups = read(&props.groups);
                                let mut rows: Vec<_> = read(&shortcuts)
                                    .into_iter()
                                    .filter(|s| {
                                        s.label.to_lowercase().contains(&term) || s.group.to_lowercase().contains(&term)
                                    })
                                    .collect();
                                rows.sort_by_key(|s| groups.iter().position(|g| g == &s.group).unwrap_or(usize::MAX));
                                rows
                            },
                            |s| s.id.clone(),
                            move |item| {
                                let apple = apple.clone();
                                row(12.0)
                                    .padding(6.0)
                                    .child(
                                        text_bound(move || item.with_item(|s| format!("{} · {}", s.group, s.label)))
                                            .flex_grow(1.0),
                                    )
                                    .child(
                                        text_bound(move || {
                                            item.with_item(|s| {
                                                s.keys.replace("Mod", if read(&apple) { "⌘" } else { "Ctrl" })
                                            })
                                        })
                                        .text_color(move || c.get().fg_muted),
                                    )
                            },
                        )),
                )
        })
        .trigger(control("keyboard-shortcuts-trigger", || "Keyboard shortcuts".into()));
        col(0.0)
            .named("keyboard-shortcuts")
            .on_window_key(move |event| {
                if read(&props.hotkey).is_some_and(|key| shortcut(event, key, false)) {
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
