//! Search past prompts, inspect their images, and reuse one in the composer.

use super::studio_parts::{
    action, button, card, checked, col, double_press, input_field, picture, row, step_index, window,
};
use super::studio_parts::{binding, handler, reactive};
use crate::read;
use gui::component::once::{component, use_model};
use gui::component::show;
use gui::prelude::*;
use gui::value::Value;
use gui::{Bind, Callback, Element};
use gui::{Computed, Key, ListState, NamedKey, Role, text, text_bound};

/// One recorded generation prompt.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PromptHistoryEntry {
    /// Stable entry id.
    pub id: String,
    /// Full prompt text.
    pub prompt: String,
    /// Unix seconds when recorded.
    pub created_at: u64,
    /// Model display name.
    pub model: String,
    /// Output thumbnails.
    pub images: Vec<gui::ImageSource>,
    /// Whether this prompt is saved as a favorite.
    pub starred: bool,
}
/// Configuration for prompt history.
#[non_exhaustive]
#[derive(Clone)]
pub struct PromptHistoryProps {
    /// Prompt history.
    pub entries: Value<Vec<PromptHistoryEntry>>,
    /// Current composer text.
    pub current: Value<String>,
    /// Reuse a recorded prompt.
    pub on_reuse: Option<Callback<PromptHistoryEntry>>,
    /// Change a prompt's starred state.
    pub on_starred_change: Option<Callback<(String, bool)>>,
    /// Search term.
    pub query: Bind<String>,
    /// Selected entry id.
    pub selected_id: Bind<String>,
    /// Limit results to starred entries.
    pub starred_only: Bind<bool>,
    /// History is loading.
    pub loading: Value<bool>,
    /// Result viewport height.
    pub list_height: Value<f32>,
    /// Results accessibility label.
    pub label: Value<String>,
}

impl Default for PromptHistoryProps {
    fn default() -> Self {
        Self {
            entries: Value::Fixed(Vec::new()),
            current: Value::Fixed(String::new()),
            on_reuse: None,
            on_starred_change: None,
            query: Bind::default_value(String::new()),
            selected_id: Bind::default_value(String::new()),
            starred_only: Bind::default_value(false),
            loading: Value::Fixed(false),
            list_height: Value::Fixed(420.0),
            label: Value::Fixed("Prompt history".into()),
        }
    }
}

impl PromptHistoryProps {
    reactive!(entries: Vec<PromptHistoryEntry>, current: String, loading: bool, list_height: f32, label: String);
    handler!(on_reuse: PromptHistoryEntry, on_starred_change: (String, bool));
    binding!(query, String, query_model, default_query, on_query_change);
    binding!(
        selected_id,
        String,
        selected_id_model,
        default_selected_id,
        on_selected_change
    );
    binding!(
        starred_only,
        bool,
        starred_only_model,
        default_starred_only,
        on_starred_only_change
    );
}

/// Search past prompts, inspect their images, and reuse one in the composer.
pub fn prompt_history(props: PromptHistoryProps) -> Element {
    component(move || {
        let selected = use_model(props.selected_id);
        let query = use_model(props.query);
        let starred = use_model(props.starred_only);
        let field = input_field(query);
        let entries = props.entries;
        let rows = Computed::new(move || {
            let query = field.text().to_lowercase();
            let only = starred.get().unwrap_or_default();
            let mut rows: Vec<_> = read(&entries)
                .into_iter()
                .filter(|e| {
                    (!only || e.starred)
                        && (e.prompt.to_lowercase().contains(&query) || e.model.to_lowercase().contains(&query))
                })
                .collect();
            rows.sort_by(|a, b| b.created_at.cmp(&a.created_at).then_with(|| a.id.cmp(&b.id)));
            rows
        });
        let active = Computed::new(move || {
            let id = selected.get().unwrap_or_default();
            rows.with(|r| r.iter().find(|e| e.id == id).or_else(|| r.first()).cloned())
        });
        let reuse = props.on_reuse;
        let click_reuse = reuse.clone();
        let current = props.current;
        let enabled = move || active.with(Option::is_some);
        let reuse = move || {
            if let (Some(reuse), Some(entry)) = (&reuse, active.get_untracked()) {
                reuse.call(entry);
            }
        };
        let keys = reuse.clone();
        let last_click = gui::Signal::new(None);
        let list = ListState::new(52.0);
        let h = props.list_height.clone();
        let _height = gui::watch(
            move || read(&h).to_bits(),
            move |size, _| list.fit_rows(Some(f32::from_bits(*size).max(60.0))),
        );
        list.fit_rows(Some(gui::untrack(|| read(&props.list_height)).max(60.0)));
        let c = crate::use_chatcn();
        let loading = props.loading;
        let waiting = loading.clone();
        let star = props.on_starred_change;
        card()
            .named("prompt-history")
            .child(
                row(8.0)
                    .on_key_down(move |e| {
                        if field.edit.with_untracked(|e| e.preedit().is_some()) {
                            return false;
                        }
                        if e.key == Key::Named(NamedKey::Escape) {
                            field.set_text("");
                            return true;
                        }
                        if e.key == Key::Named(NamedKey::Enter) {
                            keys();
                            return true;
                        }
                        let id = active.with_untracked(|e| e.as_ref().map(|e| e.id.clone()));
                        let picked = rows.with_untracked(|results| {
                            let i = results.iter().position(|p| Some(&p.id) == id.as_ref()).unwrap_or(0);
                            let i = step_index(i, results.len(), e)?;
                            Some((i, results.get(i)?.id.clone()))
                        });
                        if let Some((i, id)) = picked {
                            selected.set(id);
                            if let Ok(i) = u64::try_from(i) {
                                list.scroll_to_row(i);
                            }
                            true
                        } else {
                            false
                        }
                    })
                    .child(
                        shadcn::input()
                            .field(field)
                            .named("prompt-history-search")
                            .placeholder("Search prompts".to_owned())
                            .flex_grow(1.0),
                    )
                    .child(
                        action("prompt-history-starred", "Starred", move || {
                            starred.set(!starred.get_untracked().unwrap_or_default())
                        })
                        .aria_pressed(move || checked(starred.get().unwrap_or_default())),
                    ),
            )
            .child(show(
                move || read(&loading),
                || text("Loading prompt history…").role(Role::Status),
            ))
            .child(show(
                move || !read(&waiting) && rows.with(Vec::is_empty),
                || text("No matching prompts"),
            ))
            .child(
                row(12.0)
                    .child(
                        col(4.0)
                            .role(Role::ListBox)
                            .aria_label(move || Some(read(&props.label)))
                            .flex_grow(1.0)
                            .child(window(
                                &list,
                                rows,
                                |r| &r.id,
                                move |entry| {
                                    let reuse = click_reuse.clone();
                                    let chosen = move || {
                                        active.with(|a| a.as_ref().is_some_and(|a| entry.with(|e| a.id == e.id)))
                                    };
                                    button("prompt-history-entry", move || entry.with(|e| e.prompt.clone()))
                                        .role(Role::ListBoxOption)
                                        .aria_selected(move || Some(chosen()))
                                        .background(move || chosen().then(|| c.get().fill_active))
                                        .on_click(move |_| {
                                            let id = entry.with_untracked(|e| e.id.clone());
                                            selected.set(id.clone());
                                            if double_press(last_click, &id) {
                                                if let Some(f) = &reuse {
                                                    f.call(entry.get_untracked());
                                                }
                                            }
                                        })
                                },
                            )),
                    )
                    .child(show(enabled, move || {
                        let reuse = reuse.clone();
                        let star = star.clone();
                        let current = current.clone();
                        col(6.0)
                            .width(230.0)
                            .child(picture(
                                move || active.with(|e| e.as_ref().and_then(|e| e.images.first().cloned())),
                                || "Prompt output".into(),
                                122.0,
                            ))
                            .child(
                                text_bound(move || {
                                    active.with(|e| e.as_ref().map(|e| e.model.clone()).unwrap_or_default())
                                })
                                .text_color(move || c.get().fg_muted),
                            )
                            .child(text_bound(move || {
                                active.with(|e| e.as_ref().map(|e| e.prompt.clone()).unwrap_or_default())
                            }))
                            .child(
                                row(4.0)
                                    .child(action("prompt-history-reuse", "Reuse prompt", reuse).disabled(move || {
                                        active.with(|e| e.as_ref().is_some_and(|e| e.prompt == read(&current)))
                                    }))
                                    .children(star.into_iter().map(|f| {
                                        button("prompt-history-star", move || {
                                            if active.with(|e| e.as_ref().is_some_and(|e| e.starred)) {
                                                "Unstar".into()
                                            } else {
                                                "Star".into()
                                            }
                                        })
                                        .aria_pressed(move || {
                                            checked(active.with(|e| e.as_ref().is_some_and(|e| e.starred)))
                                        })
                                        .on_click(move |_| {
                                            if let Some(entry) = active.get_untracked() {
                                                f.call((entry.id, !entry.starred));
                                            }
                                        })
                                    })),
                            )
                    })),
            )
    })
    .into_element()
}
