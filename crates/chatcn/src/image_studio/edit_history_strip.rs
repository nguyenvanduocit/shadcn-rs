//! Select, restore, or compare versions in an edit history.

use super::studio_parts::{StudioStatus, action, button, card, character, col, picture, row, step_index};
use super::studio_parts::{binding, handler, reactive};
use crate::read;
use gui::component::once::{component, use_model};
use gui::component::{each, show};
use gui::prelude::*;
use gui::value::Value;
use gui::{Bind, Callback, Element};
use gui::{Computed, FocusHandle, Key, NamedKey, Role, Signal, text};

/// One generated or edited version.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct EditHistoryStep {
    /// Stable id.
    pub id: String,
    /// Previous step on the same branch.
    pub parent_id: Option<String>,
    /// Operation category.
    pub kind: String,
    /// Visible name.
    pub label: String,
    /// Thumbnail.
    pub src: Option<gui::ImageSource>,
    /// Image description.
    pub alt: String,
    /// Unix creation time.
    pub created_at: Option<u64>,
    /// Render state.
    pub status: StudioStatus,
}
/// Configuration for edit history strip.
#[non_exhaustive]
#[derive(Clone)]
pub struct EditHistoryStripProps {
    /// Steps in creation order.
    pub steps: Value<Vec<EditHistoryStep>>,
    /// Currently displayed version.
    pub current_id: Value<Option<String>>,
    /// Restore a selected version.
    pub on_restore: Option<Callback<String>>,
    /// Compare a selected version.
    pub on_compare: Option<Callback<String>>,
    /// Version used for comparison.
    pub comparing_id: Value<Option<String>>,
    /// Roving selection id.
    pub selected_id: Bind<String>,
    /// List name.
    pub label: Value<String>,
    /// Mirror horizontal movement.
    pub rtl: Value<bool>,
}

impl Default for EditHistoryStripProps {
    fn default() -> Self {
        Self {
            steps: Value::Fixed(Vec::new()),
            current_id: Value::Fixed(None),
            on_restore: None,
            on_compare: None,
            comparing_id: Value::Fixed(None),
            selected_id: Bind::default_value(String::new()),
            label: Value::Fixed("Edit history".into()),
            rtl: Value::Fixed(false),
        }
    }
}

impl EditHistoryStripProps {
    reactive!(steps: Vec<EditHistoryStep>, current_id: Option<String>, comparing_id: Option<String>, label: String, rtl: bool);
    handler!(on_restore: String, on_compare: String);
    binding!(
        selected_id,
        String,
        selected_id_model,
        default_selected_id,
        on_selected_change
    );
}

/// Select, restore, or compare versions in an edit history.
pub fn edit_history_strip(props: EditHistoryStripProps) -> Element {
    component(move || {
        let steps = Computed::new(move || read(&props.steps));
        let selected = use_model(props.selected_id);
        let current =
            Computed::new(move || read(&props.current_id).or_else(|| steps.with(|s| s.last().map(|s| s.id.clone()))));
        let picked = Computed::new(move || {
            steps.with(|steps| {
                let id = selected.get().filter(|id| !id.is_empty()).or_else(|| current.get());
                steps.iter().find(|s| Some(&s.id) == id.as_ref()).cloned()
            })
        });
        let loading = Signal::new(None::<String>);
        let _updated = gui::watch(move || current.get(), move |_, _| loading.set(None));
        let restore = props.on_restore;
        let compare = props.on_compare;
        let do_restore = move || {
            if let Some(step) = picked
                .get_untracked()
                .filter(|s| s.status == StudioStatus::Ready && Some(&s.id) != current.get_untracked().as_ref())
            {
                if loading.get_untracked().as_ref() != Some(&step.id) {
                    if let Some(f) = &restore {
                        loading.set(Some(step.id.clone()));
                        f.call(step.id);
                    }
                }
            }
        };
        let do_compare = move || {
            if let Some(step) = picked
                .get_untracked()
                .filter(|s| s.status == StudioStatus::Ready && Some(&s.id) != current.get_untracked().as_ref())
            {
                if let Some(f) = &compare {
                    f.call(step.id);
                }
            }
        };
        let restore_key = do_restore.clone();
        let compare_key = do_compare.clone();
        let focus = Signal::new(String::new());
        let comparing = Computed::new(move || read(&props.comparing_id));
        let c = crate::use_chatcn();
        card()
            .named("edit-history-strip")
            .child(
                row(6.0)
                    .role(Role::ListBox)
                    .aria_label(move || Some(read(&props.label)))
                    .overflow(Overflow::Scroll)
                    .on_key_down(move |e| {
                        if e.key == Key::Named(NamedKey::Enter) {
                            restore_key();
                            return true;
                        }
                        if character(e, "c") {
                            compare_key();
                            return true;
                        }
                        let all = steps.get_untracked();
                        let at = all
                            .iter()
                            .position(|s| picked.with(|p| p.as_ref().is_some_and(|p| p.id == s.id)))
                            .unwrap_or(0);
                        let next = match e.key {
                            Key::Named(NamedKey::ArrowUp) => all.get(..at).and_then(|before| {
                                before
                                    .iter()
                                    .rev()
                                    .find(|s| all.get(at).is_some_and(|a| s.parent_id == a.parent_id))
                            }),
                            Key::Named(NamedKey::ArrowDown) => all.get(at.saturating_add(1)..).and_then(|after| {
                                after
                                    .iter()
                                    .find(|s| all.get(at).is_some_and(|a| s.parent_id == a.parent_id))
                            }),
                            Key::Named(NamedKey::ArrowLeft) if read(&props.rtl) => all.get(at.saturating_add(1)),
                            Key::Named(NamedKey::ArrowRight) if read(&props.rtl) => {
                                at.checked_sub(1).and_then(|i| all.get(i))
                            }
                            _ => step_index(at, all.len(), e).and_then(|i| all.get(i)),
                        };
                        if let Some(next) = next {
                            selected.set(next.id.clone());
                            focus.set(next.id.clone());
                            true
                        } else {
                            false
                        }
                    })
                    .child(each(
                        move || steps.with(|all| all.iter().map(|s| s.id.clone()).collect()),
                        Clone::clone,
                        move |item| {
                            let id = item.key();
                            let click = id.clone();
                            let expected = id.clone();
                            let detail = Computed::new(move || {
                                steps
                                    .with(|s| s.iter().find(|s| s.id == id).cloned())
                                    .unwrap_or_default()
                            });
                            let focus_target = FocusHandle::new();
                            let _focus = gui::watch(
                                move || focus.with(|id| id == &expected),
                                move |on, _| {
                                    if *on {
                                        focus_target.focus();
                                    }
                                },
                            );
                            let active =
                                move || picked.with(|p| p.as_ref().is_some_and(|p| detail.with(|d| p.id == d.id)));
                            let is_current = move || current.with(|id| detail.with(|d| id.as_ref() == Some(&d.id)));
                            button("edit-history-strip-step", move || {
                                detail.with(|d| {
                                    format!(
                                        "{}. {} · {}",
                                        item.index().saturating_add(1),
                                        d.label,
                                        if is_current() { "Current" } else { d.status.label() }
                                    )
                                })
                            })
                            .role(Role::ListBoxOption)
                            .track_focus(focus_target)
                            .tab_stop(active)
                            .aria_selected(move || Some(active()))
                            .aria_current(move || is_current().then_some(gui::AriaCurrent::Step))
                            .aria_description(move || {
                                if comparing.with(|id| detail.with(|d| id.as_ref() == Some(&d.id))) {
                                    "Comparing".into()
                                } else {
                                    String::new()
                                }
                            })
                            .background(move || active().then(|| c.get().fill_active))
                            .flex_direction(FlexDirection::Column)
                            .on_click(move |_| selected.set(click.clone()))
                            .child(col(0.0).width(88.0).child(picture(
                                move || detail.with(|d| d.src.clone()),
                                move || detail.with(|d| d.alt.clone()),
                                62.0,
                            )))
                        },
                    )),
            )
            .child(show(move || steps.with(Vec::is_empty), || text("No edit history yet")))
            .child(
                row(4.0)
                    .child(
                        action("edit-history-strip-restore", "Restore this version", do_restore).disabled(move || {
                            picked.with(|p| {
                                p.as_ref().is_none_or(|p| {
                                    p.status != StudioStatus::Ready
                                        || current.get().as_ref() == Some(&p.id)
                                        || loading.get().as_ref() == Some(&p.id)
                                })
                            })
                        }),
                    )
                    .child(
                        action("edit-history-strip-compare", "Compare", do_compare).disabled(move || {
                            picked.with(|p| {
                                p.as_ref().is_none_or(|p| {
                                    p.status != StudioStatus::Ready || current.get().as_ref() == Some(&p.id)
                                })
                            })
                        }),
                    ),
            )
    })
    .into_element()
}
