//! Memory-manager.
use super::parts::{action, card, col, heading, meter, quiet, row, windowed};
use crate::agents::parts::Latest;
use gui::component::once::component;
use gui::component::show;
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Computed, Element};
use gui::{Role, Signal};
/// Data supplied by the settings owner.
#[derive(Clone, Default, Debug, PartialEq)]
#[non_exhaustive]
pub struct Memory {
    /// Its stable id.
    pub id: String,
    /// What is remembered.
    pub text: String,
    /// The topic it is grouped under.
    pub topic: Option<String>,
    /// Where it came from (a chat's title).
    pub source: Option<String>,
    /// When it last changed, as the app writes it.
    pub updated_at: Option<String>,
}

impl Memory {
    setters!(id: String, text: String, topic: Option<String>, source: Option<String>, updated_at: Option<String>);
}
/// Options and live data for memory-manager.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct MemoryManagerProps {
    /// The saved memories.
    pub memories: Vec<Memory>,
    /// Whether the memories are still loading.
    pub loading: bool,
    /// Whether memory is on.
    pub enabled: bool,
    /// How full memory is, 0 to 1.
    pub usage: Option<f64>,
    /// Why memory cannot be changed (a workspace policy), when it cannot.
    pub locked_reason: Option<String>,
    /// The search text, when the app owns it.
    pub query: Option<String>,
    /// The search text first shown, when the manager owns it.
    pub default_query: String,
    /// Whether memories are grouped under their topics.
    pub group_by_topic: bool,
    /// What the list says with no memories.
    pub empty_state: String,
    /// Called with a memory's id and its edited text.
    pub on_update: Option<gui::Callback<(String, String)>>,
    /// Called with the id of a memory to delete.
    pub on_delete: Option<gui::Callback<String>>,
    /// Delete every memory.
    pub on_delete_all: Option<gui::Callback<()>>,
    /// Turn memory on.
    pub on_enable: Option<gui::Callback<()>>,
    /// Called with the search text as it changes.
    pub on_query_change: Option<gui::Callback<String>>,
}
impl Default for MemoryManagerProps {
    fn default() -> Self {
        Self {
            memories: Default::default(),
            loading: Default::default(),
            enabled: true,
            usage: Default::default(),
            locked_reason: Default::default(),
            query: Default::default(),
            default_query: Default::default(),
            group_by_topic: true,
            empty_state: "No memories yet".into(),
            on_update: Default::default(),
            on_delete: Default::default(),
            on_delete_all: Default::default(),
            on_enable: Default::default(),
            on_query_change: Default::default(),
        }
    }
}
impl MemoryManagerProps {
    setters!(memories: Vec<Memory>, loading: bool, enabled: bool, usage: Option<f64>, locked_reason: Option<String>, query: Option<String>, default_query: String, group_by_topic: bool, empty_state: String);
    /// Install the handler for this action.
    #[must_use]
    pub fn on_update(mut self, f: impl Fn((String, String)) + 'static) -> Self {
        self.on_update = Some(gui::Callback::new(f));
        self
    }
    /// Install the handler for this action.
    #[must_use]
    pub fn on_delete(mut self, f: impl Fn(String) + 'static) -> Self {
        self.on_delete = Some(gui::Callback::new(f));
        self
    }
    /// Install the handler for this action.
    #[must_use]
    pub fn on_delete_all(mut self, f: impl Fn() + 'static) -> Self {
        self.on_delete_all = Some(gui::Callback::new(move |()| f()));
        self
    }
    /// Install the handler for this action.
    #[must_use]
    pub fn on_enable(mut self, f: impl Fn() + 'static) -> Self {
        self.on_enable = Some(gui::Callback::new(move |()| f()));
        self
    }
    /// Install the handler for this action.
    #[must_use]
    pub fn on_query_change(mut self, f: impl Fn(String) + 'static) -> Self {
        self.on_query_change = Some(gui::Callback::new(f));
        self
    }
}
/// Build the memory-manager.
pub fn memory_manager<M>(props: impl IntoValue<MemoryManagerProps, M>) -> Element {
    let props: Value<MemoryManagerProps> = props.into_value();
    component(move || {
        let latest = Latest::new(props.clone());
        let data = Computed::new(move || crate::read(&props));

        let c = crate::use_chatcn();
        let search = Signal::new(data.with_untracked(|p| p.query.clone().unwrap_or_else(|| p.default_query.clone())));
        let _search_sync = gui::watch(
            move || data.with(|p| p.query.clone()),
            move |query, _| {
                if let Some(query) = query {
                    search.set(query.clone());
                }
            },
        );
        let pending = Signal::new(None::<Memory>);
        let timer = crate::generative_ui::parts::Timer::scoped();
        let confirm = Signal::new(false);
        let commit = move || {
            if let Some(m) = pending.get_untracked() {
                pending.set(None);
                if let Some(f) = latest.now(|p| p.on_delete.clone()) {
                    f.call(m.id);
                }
            }
        };
        let editable = move || data.with(|p| p.enabled && p.locked_reason.is_none());
        let rows = Computed::new(move || {
            data.with(|p| {
                let q = p.query.clone().unwrap_or_else(|| search.get()).to_lowercase();
                let mut rows = p
                    .memories
                    .iter()
                    .filter(|m| {
                        m.text.to_lowercase().contains(&q)
                            && !pending.with(|v| v.as_ref().is_some_and(|v| v.id == m.id))
                    })
                    .cloned()
                    .collect::<Vec<_>>();
                if p.group_by_topic {
                    rows.sort_by(|a, b| a.topic.cmp(&b.topic));
                }
                rows
            })
        });
        let update_query = move |q: String| {
            if latest.now(|p| p.query.is_none()) {
                search.set(q.clone());
            }
            if let Some(f) = latest.now(|p| p.on_query_change.clone()) {
                f.call(q);
            }
            if let Some(value) = latest.now(|p| p.query.clone()) {
                search.set(value);
            }
        };
        card("memory-manager")
            .child(heading(|| "Manage memories".into()))
            .child(quiet(c, move || {
                data.with(|p| p.locked_reason.clone().unwrap_or_default())
            }))
            .child(show(
                move || !data.with(|p| p.enabled),
                move || {
                    col(6.0).child(quiet(c, || "Memory is off".into())).child(show(
                        move || data.with(|p| p.on_enable.is_some()),
                        move || {
                            action("memory-manager-enable", "Turn on", move || {
                                if let Some(f) = latest.now(|p| p.on_enable.clone()) {
                                    f.call(());
                                }
                            })
                        },
                    ))
                },
            ))
            .child(show(
                move || data.with(|p| p.usage.is_some()),
                move || {
                    col(4.0)
                        .child(meter(|| "Memory capacity".into(), move || data.with(|p| p.usage)))
                        .child(quiet(c, move || {
                            data.with(|p| {
                                if p.usage.is_some_and(|v| v >= 0.9) {
                                    "Memory nearly full".into()
                                } else {
                                    String::new()
                                }
                            })
                        }))
                },
            ))
            .child(
                shadcn::input()
                    .model(gui::Model::bind(search).on_change(update_query))
                    .placeholder("Search memories")
                    .named("memory-manager-search")
                    .map(move |i| {
                        i.on_key_down(move |e| {
                            if e.key == gui::Key::Named(gui::NamedKey::Escape) {
                                update_query(String::new());
                                true
                            } else {
                                false
                            }
                        })
                    }),
            )
            .child(show(
                move || data.with(|p| p.loading),
                move || quiet(c, || "Loading memories".into()),
            ))
            .child(show(
                move || !data.with(|p| p.loading) && rows.with(Vec::is_empty),
                move || {
                    quiet(c, move || {
                        data.with(|p| {
                            if p.memories.is_empty() {
                                p.empty_state.clone()
                            } else {
                                "No matching memories".into()
                            }
                        })
                    })
                },
            ))
            .child(show(
                move || editable() && data.with(|p| p.on_delete_all.is_some()),
                move || {
                    col(6.0)
                        .child(show(
                            move || !confirm.get(),
                            move || action("memory-manager-delete-all", "Delete all", move || confirm.set(true)),
                        ))
                        .child(show(
                            move || confirm.get(),
                            move || {
                                row(6.0)
                                    .child(action("memory-manager-delete-all-cancel", "Cancel", move || {
                                        confirm.set(false)
                                    }))
                                    .child(action(
                                        "memory-manager-delete-all-confirm",
                                        "Delete all memories",
                                        move || {
                                            confirm.set(false);
                                            if let Some(f) = latest.now(|p| p.on_delete_all.clone()) {
                                                f.call(());
                                            }
                                        },
                                    ))
                            },
                        ))
                },
            ))
            .child(show(move || pending.with(Option::is_some), {
                let timer = timer.clone();
                move || {
                    col(5.0)
                        .role(Role::Status)
                        .child(quiet(c, || "Memory deleted".into()))
                        .child(action("memory-manager-undo", "Undo", {
                            let timer = timer.clone();
                            move || {
                                timer.stop();
                                pending.set(None);
                            }
                        }))
                }
            }))
            .child(show(
                move || !data.with(|p| p.loading),
                move || {
                    let timer = timer.clone();
                    windowed(
                        70.0,
                        360.0,
                        rows,
                        |m| m.id.clone(),
                        move |m| {
                            let editing = Signal::new(false);
                            let draft = Signal::new(String::new());
                            let save = move || {
                                editing.set(false);
                                let content = draft.get_untracked();
                                if let Some(f) = latest.now(|p| p.on_update.clone()) {
                                    f.call((m.with_untracked(|m| m.id.clone()), content));
                                }
                            };
                            let timer = timer.clone();
                            col(4.0)
                                .child(heading(move || m.with(|m| m.text.clone())))
                                .child(quiet(c, move || {
                                    m.with(|m| {
                                        [m.topic.clone(), m.source.clone(), m.updated_at.clone()]
                                            .into_iter()
                                            .flatten()
                                            .collect::<Vec<_>>()
                                            .join(" · ")
                                    })
                                }))
                                .child(show(
                                    move || editable() && !editing.get() && data.with(|p| p.on_update.is_some()),
                                    move || {
                                        action("memory-manager-edit", "Edit", move || {
                                            draft.set(m.with_untracked(|m| m.text.clone()));
                                            editing.set(true);
                                        })
                                    },
                                ))
                                .child(show(
                                    move || editable() && editing.get(),
                                    move || {
                                        let edit = gui::TextField::new(draft.get_untracked());
                                        gui::component::after_layout(move || edit.focus.focus());
                                        col(4.0)
                                            .child(shadcn::textarea().field(edit).model(draft).map(move |i| {
                                                i.on_key_down(move |e| match e.key {
                                                    gui::Key::Named(gui::NamedKey::Escape) => {
                                                        editing.set(false);
                                                        true
                                                    }
                                                    gui::Key::Named(gui::NamedKey::Enter)
                                                        if !e.modifiers.shift
                                                            && !e.repeat
                                                            && !edit
                                                                .edit
                                                                .with_untracked(|state| state.preedit().is_some()) =>
                                                    {
                                                        save();
                                                        true
                                                    }
                                                    _ => false,
                                                })
                                            }))
                                            .child(row(6.0).child(action("memory-manager-save", "Save", save)).child(
                                                action("memory-manager-cancel", "Cancel", move || editing.set(false)),
                                            ))
                                    },
                                ))
                                .child(show(
                                    move || editable() && data.with(|p| p.on_delete.is_some()),
                                    move || {
                                        action("memory-manager-delete", "Delete", {
                                            let timer = timer.clone();
                                            move || {
                                                commit();
                                                pending.set(Some(m.get_untracked()));
                                                timer.start(std::time::Duration::from_secs(5), commit);
                                            }
                                        })
                                    },
                                ))
                        },
                    )
                },
            ))
    })
    .into_element()
}
