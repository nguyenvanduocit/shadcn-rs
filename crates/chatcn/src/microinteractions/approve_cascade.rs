//! Approve cascade interaction.

use super::run_check::{button, column, note, row, timed_phase, toggled};
use gui::component::once;
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Computed, Element};
use gui::{Role, Signal, div, text_bound};
use std::{collections::HashSet, time::Duration};

#[derive(Clone, Debug, Default, PartialEq, Eq)]
/// One selectable batch step.
pub struct ApproveCascadeItem {
    /// Stable step id.
    pub id: String,
    /// What will change.
    pub label: String,
    /// Secondary information.
    pub detail: Option<String>,
}
impl ApproveCascadeItem {
    /// Build a step.
    pub fn new(id: impl Into<String>, label: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            detail: None,
        }
    }
}

/// Configuration and current data.
#[non_exhaustive]
#[derive(Clone, Debug, PartialEq)]
pub struct ApproveCascadeProps {
    /// items setting.
    pub items: Vec<ApproveCascadeItem>,
    /// selected setting.
    pub selected: Option<Vec<String>>,
    /// default selected setting.
    pub default_selected: Option<Vec<String>>,
    /// on selected change setting.
    pub on_selected_change: Option<gui::Callback<Vec<String>>>,
    /// approved setting.
    pub approved: Option<bool>,
    /// on approve setting.
    pub on_approve: Option<gui::Callback<()>>,
    /// verb setting.
    pub verb: String,
    /// done label setting.
    pub done_label: String,
}
impl Default for ApproveCascadeProps {
    fn default() -> Self {
        Self {
            items: Default::default(),
            selected: Default::default(),
            default_selected: Default::default(),
            on_selected_change: None,
            approved: Default::default(),
            on_approve: None,
            verb: "Approve".into(),
            done_label: "approved".into(),
        }
    }
}
impl ApproveCascadeProps {
    setters!(items: Vec<ApproveCascadeItem>, selected: Option<Vec<String>>, default_selected: Option<Vec<String>>, approved: Option<bool>, verb: String, done_label: String);
    /// Install the on selected change callback.
    #[must_use]
    pub fn on_selected_change(mut self, f: impl Fn(Vec<String>) + 'static) -> Self {
        self.on_selected_change = Some(gui::Callback::new(f));
        self
    }
    /// Install the on approve callback.
    #[must_use]
    pub fn on_approve(mut self, f: impl Fn() + 'static) -> Self {
        self.on_approve = Some(gui::Callback::new(move |()| f()));
        self
    }
}

/// Build the approve cascade.
pub fn approve_cascade<M>(props: impl IntoValue<ApproveCascadeProps, M>) -> Element {
    let props = props.into_value();
    once::component(move || {
        let source = crate::agents::parts::Latest::new(props.clone());
        let p = Computed::new(move || crate::read(&props));

        let c = crate::use_chatcn();
        let own_selected = once::use_model(gui::Bind::default_value(gui::untrack(move || {
            p.with(|x| x.default_selected.clone())
        })));
        let own_approved = Signal::new(false);
        let approved = move || p.with(|x| x.approved).unwrap_or_else(|| own_approved.get());
        let items = Computed::new(move || {
            p.with(|x| {
                let mut seen = HashSet::new();
                let live = x
                    .items
                    .iter()
                    .rev()
                    .filter(|i| seen.insert(i.id.as_str()))
                    .cloned()
                    .collect::<Vec<_>>();
                live.into_iter().rev().enumerate().collect::<Vec<_>>()
            })
        });
        let choice = Computed::new(move || {
            p.with(|x| x.selected.clone())
                .or_else(|| own_selected.get().flatten())
                .map(|ids| ids.into_iter().collect::<HashSet<_>>())
        });
        let ordered = Computed::new(move || {
            items.with(|all| {
                choice.with(|pick| {
                    all.iter()
                        .filter(|(_, item)| pick.as_ref().is_none_or(|set| set.contains(&item.id)))
                        .map(|(_, item)| item.id.clone())
                        .collect::<Vec<_>>()
                })
            })
        });
        let guard = crate::evals::scores_parts::OnePress::new(approved);
        let selecting = crate::evals::scores_parts::OnePress::new(move || choice.get());
        let (at, tick) = timed_phase(approved, move |_, next| {
            next.then(|| {
                Duration::from_millis(
                    u64::try_from(items.with(Vec::len).saturating_sub(1))
                        .unwrap_or(u64::MAX)
                        .saturating_mul(130)
                        .saturating_add(340),
                )
            })
        });
        let passed = move || {
            at.get()
                .filter(|_| !crate::motion::reduced())
                .map(|start| tick.get().saturating_sub(start).as_secs_f32())
        };
        let toggle_source = source;
        column()
            .named("approve-cascade")
            .gap(10.0)
            .child(crate::commerce::parts::windowed(
                48.0,
                336.0,
                items,
                |(_, item)| item.id.clone(),
                move |item| {
                    let id = move || item.with(|(_, x)| x.id.clone());
                    let checked = move || choice.with(|x| x.as_ref().is_none_or(|picked| picked.contains(&id())));
                    let done = move || {
                        approved()
                            && passed().is_none_or(|elapsed| {
                                elapsed >= item.with(|(i, _)| crate::generative_ui::parts::fcount(*i)) * 0.13
                            })
                    };
                    let owner = toggle_source;
                    let can_change =
                        move || !approved() && p.with(|x| x.selected.is_none() || x.on_selected_change.is_some());
                    row()
                        .height(48.0)
                        .gap(0.0)
                        .child(div().width(3.0).height(48.0).aria_hidden(true).background(move || {
                            if done() {
                                c.get().status.green.fg
                            } else {
                                c.get().border
                            }
                        }))
                        .child(
                            button(
                                "approve-cascade-item",
                                move || item.with(|(_, x)| x.label.clone()),
                                move || {
                                    if !can_change() || !items.with(|all| all.iter().any(|(_, x)| x.id == id())) {
                                        return;
                                    }
                                    let mut next = ordered.get();
                                    if checked() {
                                        next.retain(|x| x != &id());
                                    } else {
                                        next.push(id());
                                    }
                                    let next = items.with(|all| {
                                        all.iter()
                                            .filter(|(_, x)| next.contains(&x.id))
                                            .map(|(_, x)| x.id.clone())
                                            .collect::<Vec<_>>()
                                    });
                                    selecting.run(|| {
                                        if owner.now(|x| x.selected.is_none()) {
                                            own_selected.set(Some(next.clone()));
                                        }
                                        if let Some(f) = owner.now(|x| x.on_selected_change.clone()) {
                                            let _ = f.call(next);
                                        }
                                    });
                                },
                            )
                            .role(Role::Checkbox)
                            .aria_checked(move || toggled(checked()))
                            .unavailable(move || !can_change())
                            .aria_description(move || item.with(|(_, x)| x.detail.clone().unwrap_or_default()))
                            .justify_content(Justify::Start)
                            .flex_grow(1.0)
                            .margin_left(8.0)
                            .child(
                                note(move || {
                                    if done() {
                                        if checked() { "✓".into() } else { "Skipped".into() }
                                    } else if checked() {
                                        "☑".into()
                                    } else {
                                        "□".into()
                                    }
                                })
                                .text_color(move || {
                                    if done() && checked() {
                                        c.get().status.green.fg
                                    } else {
                                        c.get().fg_muted
                                    }
                                }),
                            )
                            .child(note(move || item.with(|(_, x)| x.detail.clone().unwrap_or_default()))),
                        )
                },
            ))
            .child(
                button(
                    "approve-cascade-approve",
                    move || {
                        let count = ordered.with(Vec::len);
                        p.with(|x| {
                            if approved() {
                                format!("{count} {}", x.done_label)
                            } else {
                                format!("{} {count}", x.verb)
                            }
                        })
                    },
                    move || {
                        if approved() || ordered.with(Vec::is_empty) {
                            return;
                        }
                        let (controlled, action) = source.now(|x| (x.approved.is_some(), x.on_approve.clone()));
                        if controlled && action.is_none() {
                            return;
                        }
                        if guard.take() {
                            if !controlled {
                                own_approved.set(true);
                            }
                            if let Some(action) = action {
                                let _ = action.call(());
                            }
                        }
                    },
                )
                .unavailable(move || {
                    approved()
                        || guard.held()
                        || ordered.with(Vec::is_empty)
                        || p.with(|x| x.approved.is_some() && x.on_approve.is_none())
                }),
            )
            .child(
                text_bound(move || {
                    if approved() {
                        p.with(|x| format!("{} {}", ordered.with(Vec::len), x.done_label))
                    } else {
                        String::new()
                    }
                })
                .role(Role::Status)
                .aria_live(gui::Live::Polite),
            )
            .into_element()
    })
    .into_element()
}
