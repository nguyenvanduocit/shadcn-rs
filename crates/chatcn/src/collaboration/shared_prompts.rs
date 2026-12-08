//! A searchable shared prompt library with literal variable substitution.

use super::presence_stack::{CollabMember, action, avatar, column, muted, panel, row, windowed_with};
use crate::{motion, read};
use gui::component::once::{component, use_model};
use gui::component::{dynamic_view, each, show};
use gui::list::ListState;
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Bind, Callback, Computed, Element, FocusHandle, NamedKey, Role, Signal, TextField, text_bound};
use std::collections::{BTreeMap, BTreeSet};

/// Text for a prompt variable field.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SharedPromptVariable {
    /// Field label.
    pub label: Option<String>,
    /// Field hint.
    pub placeholder: Option<String>,
}
/// A prompt shared with a team.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SharedPrompt {
    /// Prompt id.
    pub id: String,
    /// Prompt title.
    pub title: String,
    /// Literal body containing optional double-braced variables.
    pub body: String,
    /// Who owns it.
    pub owner: CollabMember,
    /// Number of uses.
    pub uses: Option<u64>,
    /// Formatted last update date.
    pub updated: Option<String>,
    /// Team or audience.
    pub shared_with: Option<String>,
    /// Editing is restricted to the owner.
    pub locked: bool,
    /// Field metadata by variable name.
    pub variables: BTreeMap<String, SharedPromptVariable>,
}
/// A prompt ready to insert into a composer.
pub type SharedPromptUse = (SharedPrompt, String, BTreeMap<String, String>);
/// Translatable wording.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SharedPromptsLabels {
    /// Text for title.
    pub title: String,
    /// Text for search.
    pub search: String,
    /// Text for no match.
    pub no_match: String,
    /// Text for empty.
    pub empty: String,
    /// Text for owner.
    pub owner: String,
    /// Text for uses.
    pub uses: String,
    /// Text for shared with.
    pub shared_with: String,
    /// Text for locked.
    pub locked: String,
    /// Text for edit.
    pub edit: String,
    /// Text for use prompt.
    pub use_prompt: String,
    /// Text for remaining.
    pub remaining: String,
    /// Text for copy.
    pub copy: String,
    /// Text for variables.
    pub variables: String,
    /// Text for agent.
    pub agent: String,
}
impl Default for SharedPromptsLabels {
    fn default() -> Self {
        Self {
            title: "Team prompts".into(),
            search: "Search prompts".into(),
            no_match: "No prompts match".into(),
            empty: "No shared prompts yet".into(),
            owner: "Owner".into(),
            uses: "uses".into(),
            shared_with: "Shared with".into(),
            locked: "Only the owner can edit".into(),
            edit: "Edit".into(),
            use_prompt: "Use prompt".into(),
            remaining: "left to fill".into(),
            copy: "Copy".into(),
            variables: "Variables".into(),
            agent: "agent".into(),
        }
    }
}
/// Configures SharedPrompts.
#[derive(Clone, PartialEq, Default)]
#[non_exhaustive]
pub struct SharedPromptsProps {
    /// The prompts setting.
    pub prompts: Vec<SharedPrompt>,
    /// The value setting.
    pub value: Bind<Option<String>>,
    /// The current user id setting.
    pub current_user_id: String,
    /// The on use setting.
    pub on_use: Option<Callback<SharedPromptUse>>,
    /// The on edit setting.
    pub on_edit: Option<Callback<SharedPrompt>>,
    /// The loading setting.
    pub loading: bool,
    /// Localized wording.
    pub labels: SharedPromptsLabels,
}
impl SharedPromptsProps {
    setters!(prompts: Vec<SharedPrompt>, value: Bind<Option<String>>, current_user_id: String, on_use: Option<Callback<SharedPromptUse>>, on_edit: Option<Callback<SharedPrompt>>, loading: bool, labels: SharedPromptsLabels);
}

impl SharedPromptsProps {
    /// Initial prompt selection.
    pub fn default_value(self, id: Option<String>) -> Self {
        self.value(Bind::default_value(id))
    }
}

#[derive(Clone, Copy)]
enum Segment<'a> {
    Text(&'a str),
    Variable(&'a str, &'a str),
}

fn segments(mut body: &str) -> Vec<Segment<'_>> {
    let mut out = Vec::new();
    while let Some((before, tail)) = body.split_once("{{") {
        if !before.is_empty() {
            out.push(Segment::Text(before));
        }
        let Some((name, after)) = tail.split_once("}}") else {
            out.push(Segment::Text(body.get(before.len()..).unwrap_or(body)));
            return out;
        };
        let original = body
            .get(before.len()..body.len().saturating_sub(after.len()))
            .unwrap_or_default();
        let name = name.trim();
        out.push(if name.is_empty() || name.contains(['{', '}']) {
            Segment::Text(original)
        } else {
            Segment::Variable(name, original)
        });
        body = after;
    }
    if !body.is_empty() {
        out.push(Segment::Text(body));
    }
    out
}

fn variables(prompt: &SharedPrompt) -> Vec<String> {
    let mut seen = BTreeSet::new();
    segments(&prompt.body)
        .into_iter()
        .filter_map(|s| match s {
            Segment::Variable(name, _) if seen.insert(name) => Some(name.to_owned()),
            _ => None,
        })
        .collect()
}

fn fill(prompt: &SharedPrompt, values: &BTreeMap<String, String>) -> String {
    let mut out = String::new();
    for segment in segments(&prompt.body) {
        out.push_str(match segment {
            Segment::Text(t) => t,
            Segment::Variable(name, original) => values
                .get(name)
                .filter(|s| !s.trim().is_empty())
                .map_or(original, String::as_str),
        });
    }
    out
}

fn preview(prompt: &SharedPrompt, values: &BTreeMap<String, String>, c: crate::ChatcnHandle) -> Vec<gui::Span> {
    segments(&prompt.body)
        .into_iter()
        .map(|part| match part {
            Segment::Text(text) => gui::span(text),
            Segment::Variable(name, _) => {
                if let Some(value) = values.get(name).filter(|value| !value.trim().is_empty()) {
                    gui::span(value)
                        .underline(true)
                        .underline_offset(3.0)
                        .text_color(c.get().fg)
                } else {
                    gui::span(name)
                        .font_family(c.mono())
                        .background(c.get().fill)
                        .text_color(c.get().fg_muted)
                        .radius(c.get().radius.xs)
                }
            }
        })
        .collect()
}

/// Show a searchable prompt library and validate its variables before inserting.
pub fn shared_prompts<M>(props: impl IntoValue<SharedPromptsProps, M>) -> Element {
    let props = props.into_value();
    component(move || {
        let initial = gui::untrack(|| read(&props));
        let latest = crate::agents::parts::Latest::new(props.clone());
        let data = Computed::new(move || read(&props));
        let chosen = use_model(initial.value);
        let drafts = Signal::new(BTreeMap::<String, BTreeMap<String, String>>::new());
        let search = TextField::new("");
        let list = ListState::new(42.0);
        let focus_list = FocusHandle::new();
        let cursor = Signal::new(None::<String>);
        let matches = Computed::new(move || {
            let words = search.with_value(|s| s.trim().to_lowercase());
            data.with(|p| {
                p.prompts
                    .iter()
                    .filter(|prompt| {
                        [&prompt.title, &prompt.body, &prompt.owner.name]
                            .into_iter()
                            .any(|f| f.to_lowercase().contains(&words))
                            || prompt.variables.keys().any(|f| f.to_lowercase().contains(&words))
                    })
                    .cloned()
                    .collect::<Vec<_>>()
            })
        });
        let _prune = gui::watch(
            move || data.with(|p| p.prompts.iter().map(|p| p.id.clone()).collect::<BTreeSet<_>>()),
            move |ids, _| {
                drafts.update(|all| all.retain(|id, _| ids.contains(id)));
            },
        );
        let navigate = move |ev: &gui::KeyEvent| {
            let current = cursor.get_untracked().or_else(|| chosen.get_untracked().flatten());
            let at = matches.with_untracked(|p| p.iter().position(|p| Some(&p.id) == current.as_ref()));
            let next = if ev.is(NamedKey::ArrowDown) {
                at.map_or(0, |i| i.saturating_add(1))
            } else if ev.is(NamedKey::ArrowUp) {
                at.map_or(0, |i| i.saturating_sub(1))
            } else if ev.is(NamedKey::Home) {
                0
            } else if ev.is(NamedKey::End) {
                matches.with_untracked(|v| v.len().saturating_sub(1))
            } else if ev.is(NamedKey::Enter) {
                if let Some(id) = current.filter(|id| matches.with_untracked(|v| v.iter().any(|p| &p.id == id))) {
                    chosen.set(Some(id));
                }
                return true;
            } else {
                return false;
            };
            if let Some(id) = matches.with_untracked(|v| v.get(next).map(|p| p.id.clone())) {
                cursor.set(Some(id));
                list.scroll_into_view(u64::try_from(next).unwrap_or(u64::MAX));
            }
            true
        };
        let selected = Computed::new(move || {
            let id = chosen.get().flatten();
            data.with(|p| p.prompts.iter().find(|p| Some(&p.id) == id.as_ref()).cloned())
        });
        let values = move || {
            selected.with(|p| {
                p.as_ref()
                    .and_then(|p| drafts.with(|d| d.get(&p.id).cloned()))
                    .unwrap_or_default()
            })
        };
        let remaining = move || {
            let values = values();
            selected.with(|p| {
                p.as_ref().map_or(0, |p| {
                    variables(p)
                        .iter()
                        .filter(|name| values.get(*name).is_none_or(|s| s.trim().is_empty()))
                        .count()
                })
            })
        };
        let copy = crate::hooks::use_copy();
        let c = crate::use_chatcn();
        panel()
            .named("shared-prompts")
            .child(text_bound(move || data.with(|p| p.labels.title.clone())).font_weight(600))
            .child(show(move || data.with(|p| p.loading), || shadcn::spinner().size(18.0)))
            .child(show(
                move || !data.with(|p| p.loading),
                move || {
                    column(8.0)
                        .child(
                            shadcn::input()
                                .field(search)
                                .named("shared-prompts-search")
                                .map(move |input| {
                                    input
                                        .aria_label(move || Some(data.with(|p| p.labels.search.clone())))
                                        .on_key_down(move |ev| {
                                            if ev.is(NamedKey::ArrowDown) {
                                                let first = matches.with_untracked(|v| v.first().map(|p| p.id.clone()));
                                                if first.is_some() {
                                                    cursor.set(first);
                                                    list.scroll_to_row(0);
                                                    focus_list.focus();
                                                }
                                                true
                                            } else {
                                                false
                                            }
                                        })
                                }),
                        )
                        .child(show(
                            move || matches.with(Vec::is_empty),
                            move || {
                                muted(move || {
                                    data.with(|p| {
                                        if p.prompts.is_empty() {
                                            p.labels.empty.clone()
                                        } else {
                                            p.labels.no_match.clone()
                                        }
                                    })
                                })
                            },
                        ))
                        .child(
                            column(0.0)
                                .named("shared-prompts-list")
                                .role(Role::List)
                                .focusable()
                                .track_focus(focus_list)
                                .on_key_down(navigate)
                                .child(windowed_with(
                                    &list,
                                    matches,
                                    |p| &p.id,
                                    210.0,
                                    move |p| {
                                        let selected = move || {
                                            p.with(|p| chosen.with(|id| id.as_ref() == Some(&p.id)).unwrap_or_default())
                                        };
                                        let focused = move || p.with(|p| cursor.with(|id| id.as_ref() == Some(&p.id)));
                                        row(8.0)
                                            .named("shared-prompts-option")
                                            .role(Role::Button)
                                            .focusable()
                                            .padding(6.0)
                                            .radius(move || c.get().radius.sm)
                                            .background(move || (selected() || focused()).then(|| c.get().fill_active))
                                            .aria_current(move || selected().then_some(gui::AriaCurrent::True))
                                            .on_click(move |_| {
                                                let id = Some(p.with(|p| p.id.clone()));
                                                cursor.set(id.clone());
                                                chosen.set(id);
                                            })
                                            .child(avatar(move || p.with(|p| p.owner.clone()), 22.0))
                                            .child(
                                                column(2.0)
                                                    .child(text_bound(move || p.with(|p| p.title.clone())))
                                                    .child(muted(move || {
                                                        p.with(|p| {
                                                            format!(
                                                                "{}{}",
                                                                p.owner.name,
                                                                p.uses.map_or(String::new(), |n| format!(" · {n}"))
                                                            )
                                                        })
                                                    })),
                                            )
                                    },
                                )),
                        )
                        .child(dynamic_view(
                            move || selected.with(|p| p.as_ref().map(|p| p.id.clone())),
                            move |id| {
                                id.as_ref().map(|_| {
                                    column(8.0)
                                        .named("shared-prompts-detail")
                                        .animation(motion::fade_in(0.15))
                                        .child(
                                            text_bound(move || {
                                                selected
                                                    .with(|p| p.as_ref().map(|p| p.title.clone()).unwrap_or_default())
                                            })
                                            .font_weight(600),
                                        )
                                        .child(muted(move || {
                                            selected.with(|p| {
                                                p.as_ref().map_or(String::new(), |p| {
                                                    data.with(|cfg| {
                                                        let mut info = format!("{} {}", cfg.labels.owner, p.owner.name);
                                                        if p.owner.agent {
                                                            info.push_str(&format!(" · {}", cfg.labels.agent));
                                                        }
                                                        if let Some(team) = &p.shared_with {
                                                            info.push_str(&format!(
                                                                " · {} {team}",
                                                                cfg.labels.shared_with
                                                            ));
                                                        }
                                                        if let Some(uses) = p.uses {
                                                            info.push_str(&format!(" · {uses} {}", cfg.labels.uses));
                                                        }
                                                        if let Some(updated) = &p.updated {
                                                            info.push_str(&format!(" · {updated}"));
                                                        }
                                                        info
                                                    })
                                                })
                                            })
                                        }))
                                        .child(
                                            gui::text_spans(move || {
                                                selected.with(|p| {
                                                    p.as_ref().map_or_else(Vec::new, |p| preview(p, &values(), c))
                                                })
                                            })
                                            .named("shared-prompts-preview"),
                                        )
                                        .child(show(
                                            move || {
                                                selected.with(|p| p.as_ref().is_some_and(|p| !variables(p).is_empty()))
                                            },
                                            move || {
                                                column(4.0)
                                                    .role(Role::Group)
                                                    .aria_label(move || {
                                                        Some(data.with(|cfg| cfg.labels.variables.clone()))
                                                    })
                                                    .child(each(
                                                        move || {
                                                            selected.with(|p| {
                                                                p.as_ref().map_or_else(Vec::new, |p| {
                                                                    variables(p)
                                                                        .into_iter()
                                                                        .map(|name| (p.id.clone(), name))
                                                                        .collect()
                                                                })
                                                            })
                                                        },
                                                        Clone::clone,
                                                        move |item| {
                                                            let (id, name) = item.key();
                                                            let field = TextField::new(
                                                                drafts
                                                                    .with_untracked(|d| {
                                                                        d.get(&id).and_then(|v| v.get(&name)).cloned()
                                                                    })
                                                                    .unwrap_or_default(),
                                                            );
                                                            let read_name = name.clone();
                                                            let hint_name = name.clone();
                                                            let title = move || {
                                                                selected.with(|p| {
                                                                    p.as_ref()
                                                                        .and_then(|p| p.variables.get(&read_name))
                                                                        .and_then(|v| v.label.clone())
                                                                        .unwrap_or_else(|| read_name.clone())
                                                                })
                                                            };
                                                            let _save = gui::watch(
                                                                move || field.text(),
                                                                move |s, _| {
                                                                    drafts.update(|d| {
                                                                        d.entry(id.clone())
                                                                            .or_default()
                                                                            .insert(name.clone(), s.clone());
                                                                    });
                                                                },
                                                            );
                                                            column(3.0).child(muted(title.clone())).child(
                                                                shadcn::input()
                                                                    .field(field)
                                                                    .named("shared-prompts-variable")
                                                                    .placeholder(move || {
                                                                        selected.with(|p| {
                                                                            p.as_ref()
                                                                                .and_then(|p| {
                                                                                    p.variables.get(&hint_name)
                                                                                })
                                                                                .and_then(|v| v.placeholder.clone())
                                                                                .unwrap_or_default()
                                                                        })
                                                                    })
                                                                    .map(move |input| {
                                                                        let title = title.clone();
                                                                        input.aria_label(move || Some(title()))
                                                                    }),
                                                            )
                                                        },
                                                    ))
                                            },
                                        ))
                                        .child(
                                            row(6.0)
                                                .child(show(
                                                    move || {
                                                        selected.with(|p| {
                                                            p.as_ref().is_some_and(|p| {
                                                                p.locked
                                                                    && data.with(|c| p.owner.id != c.current_user_id)
                                                            })
                                                        })
                                                    },
                                                    move || muted(move || data.with(|p| p.labels.locked.clone())),
                                                ))
                                                .child(show(
                                                    move || {
                                                        selected.with(|p| {
                                                            p.as_ref().is_some_and(|p| {
                                                                data.with(|c| {
                                                                    c.on_edit.is_some()
                                                                        && (!p.locked
                                                                            || p.owner.id == c.current_user_id)
                                                                })
                                                            })
                                                        })
                                                    },
                                                    move || {
                                                        action(
                                                            "shared-prompts-edit",
                                                            move || data.with(|p| p.labels.edit.clone()),
                                                            || false,
                                                            move || {
                                                                if let (Some(p), Some(edit)) = (
                                                                    selected.get_untracked(),
                                                                    latest.now(|p| p.on_edit.clone()),
                                                                ) && (!p.locked
                                                                    || data.with_untracked(|cfg| {
                                                                        cfg.current_user_id == p.owner.id
                                                                    }))
                                                                {
                                                                    edit.call(p);
                                                                }
                                                            },
                                                        )
                                                    },
                                                ))
                                                .child(action(
                                                    "shared-prompts-copy",
                                                    move || data.with(|p| p.labels.copy.clone()),
                                                    move || remaining() != 0,
                                                    move || {
                                                        if remaining() == 0
                                                            && let Some(p) = selected.get_untracked()
                                                        {
                                                            copy.copy(fill(&p, &values()));
                                                        }
                                                    },
                                                ))
                                                .child(action(
                                                    "shared-prompts-use",
                                                    move || {
                                                        let n = remaining();
                                                        data.with(|p| {
                                                            if n == 0 {
                                                                p.labels.use_prompt.clone()
                                                            } else {
                                                                format!("{n} {}", p.labels.remaining)
                                                            }
                                                        })
                                                    },
                                                    move || remaining() != 0 || data.with(|p| p.on_use.is_none()),
                                                    move || {
                                                        if remaining() == 0
                                                            && let (Some(p), Some(use_it)) = (
                                                                selected.get_untracked(),
                                                                latest.now(|p| p.on_use.clone()),
                                                            )
                                                        {
                                                            let mut values = values();
                                                            let keys = variables(&p);
                                                            values.retain(|key, _| keys.contains(key));
                                                            use_it.call((p.clone(), fill(&p, &values), values));
                                                        }
                                                    },
                                                )),
                                        )
                                })
                            },
                        ))
                },
            ))
    })
    .into_element()
}
