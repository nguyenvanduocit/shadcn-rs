//! Prompt versions: every saved version of a prompt with its author, note and environment labels, a word diff
//! against the version before, an environment or any version, and promotion with undo.
//!
//! The list is a list box with one tab stop; selection follows the arrow keys and the selected version is heard with
//! its labels. Environments carry their names as text, not only colour. Promote runs the app's promote function; on
//! success the label moves and a notice says what it replaced, with Undo; on failure its message is shown with Retry,
//! so write it as a fix. Progress, success and failure are a status region. Without a promote function the list is
//! read only.

use std::rc::Rc;
use std::time::UNIX_EPOCH;

use gui::component::{each, once, show};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Callback, Computed, Div, Element, Icon, NamedKey, Role, Signal, div, icon, text, text_bound};
use shadcn::{ButtonSize, ButtonVariant, button, native_select, native_select_option};

use super::prompt_diff::{PromptDiffProps, prompt_diff};
use crate::data::parts::now;
use crate::theme::{ChatcnHandle, use_chatcn};

/// One saved version.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct PromptVersionEntry {
    /// Stable id.
    pub id: String,
    /// Its short name, such as `v15`.
    pub label: String,
    /// The note saved with it.
    pub message: Option<String>,
    /// Who saved it.
    pub author: String,
    /// When, in milliseconds since the Unix epoch.
    pub created_at: i64,
    /// The prompt.
    pub content: String,
    /// The model it was written for.
    pub model: Option<String>,
}

impl PromptVersionEntry {
    /// Version `label` under `id` by `author` at `created_at`.
    #[must_use]
    pub fn new(
        id: impl Into<String>,
        label: impl Into<String>,
        author: impl Into<String>,
        created_at: i64,
        content: impl Into<String>,
    ) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            author: author.into(),
            created_at,
            content: content.into(),
            ..Self::default()
        }
    }
    setters!(message: Option<String>, model: Option<String>);
}

/// Promote a version to an environment: `Ok` moves the label, `Err` says how to fix it.
pub type Promote = Rc<dyn Fn(&str, &str) -> Result<(), String>>;

/// A prompt versions view's props.
#[derive(Clone)]
#[non_exhaustive]
pub struct PromptVersionsProps {
    /// Newest first.
    pub versions: Vec<PromptVersionEntry>,
    /// Environment to version id, controlled.
    pub deployments: Option<Vec<(String, String)>>,
    /// The first deployments when the element keeps them.
    pub default_deployments: Vec<(String, String)>,
    /// Told each change of the deployments.
    pub on_deployments_change: Option<Callback<Vec<(String, String)>>>,
    /// Default production and staging.
    pub environments: Vec<String>,
    /// Without it the list is read only.
    pub on_promote: Option<Promote>,
    /// The selected version, controlled.
    pub selected_id: Option<String>,
    /// The first selected; default the newest.
    pub default_selected_id: Option<String>,
    /// Told each selection.
    pub on_selected_change: Option<Callback<String>>,
    /// Fixes relative times (milliseconds since the Unix epoch).
    pub now: Option<i64>,
}

impl std::fmt::Debug for PromptVersionsProps {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PromptVersionsProps")
            .field("versions", &self.versions.len())
            .finish_non_exhaustive()
    }
}

impl PartialEq for PromptVersionsProps {
    fn eq(&self, o: &Self) -> bool {
        self.versions == o.versions
            && self.deployments == o.deployments
            && self.default_deployments == o.default_deployments
            && self.on_deployments_change == o.on_deployments_change
            && self.environments == o.environments
            && match (&self.on_promote, &o.on_promote) {
                (Some(a), Some(b)) => Rc::ptr_eq(a, b),
                (None, None) => true,
                _ => false,
            }
            && self.selected_id == o.selected_id
            && self.default_selected_id == o.default_selected_id
            && self.on_selected_change == o.on_selected_change
            && self.now == o.now
    }
}

impl Default for PromptVersionsProps {
    fn default() -> Self {
        Self {
            versions: Vec::new(),
            deployments: None,
            default_deployments: Vec::new(),
            on_deployments_change: None,
            environments: vec!["production".into(), "staging".into()],
            on_promote: None,
            selected_id: None,
            default_selected_id: None,
            on_selected_change: None,
            now: None,
        }
    }
}

impl PromptVersionsProps {
    /// A view of `versions`, newest first.
    #[must_use]
    pub fn new(versions: Vec<PromptVersionEntry>) -> Self {
        Self {
            versions,
            ..Self::default()
        }
    }
    setters!(
        deployments: Option<Vec<(String, String)>>,
        default_deployments: Vec<(String, String)>,
        environments: Vec<String>,
        selected_id: Option<String>,
        default_selected_id: Option<String>,
        now: Option<i64>,
    );

    /// Tell `f` each change of the deployments.
    #[must_use]
    pub fn on_deployments_change(mut self, f: impl Fn(Vec<(String, String)>) + 'static) -> Self {
        self.on_deployments_change = Some(Callback::new(f));
        self
    }

    /// Promote with `f`.
    #[must_use]
    pub fn on_promote(mut self, f: impl Fn(&str, &str) -> Result<(), String> + 'static) -> Self {
        self.on_promote = Some(Rc::new(f));
        self
    }

    /// Tell `f` each selection.
    #[must_use]
    pub fn on_selected_change(mut self, f: impl Fn(String) + 'static) -> Self {
        self.on_selected_change = Some(Callback::new(f));
        self
    }
}

/// `at` relative to `now`, both in milliseconds.
fn ago(now: i64, at: i64) -> String {
    let s = now.saturating_sub(at).max(0) / 1000;
    match s {
        0..=59 => "just now".to_owned(),
        60..=3_599 => format!("{} min ago", s / 60),
        3_600..=86_399 => {
            let h = s / 3_600;
            if h == 1 {
                "1 hour ago".to_owned()
            } else {
                format!("{h} hours ago")
            }
        }
        _ => {
            let d = s / 86_400;
            if d == 1 {
                "yesterday".to_owned()
            } else {
                format!("{d} days ago")
            }
        }
    }
}

fn wall_ms() -> i64 {
    gui::clock::wall_time()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_millis()).unwrap_or(i64::MAX))
}

fn capital(s: &str) -> String {
    let mut c = s.chars();
    c.next()
        .map_or_else(String::new, |f| f.to_uppercase().chain(c).collect())
}

fn served_by(deps: &[(String, String)], version: &str) -> Vec<String> {
    deps.iter()
        .filter(|(_, v)| v == version)
        .map(|(e, _)| e.clone())
        .collect()
}

/// A notice after a promotion.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Notice {
    Promoted {
        env: String,
        version: String,
        was: Option<String>,
    },
    Undone {
        env: String,
    },
    Failed {
        env: String,
        version: String,
        message: String,
    },
}

/// A prompt versions view.
#[must_use]
pub fn prompt_versions<M>(props: impl IntoValue<PromptVersionsProps, M>) -> Element {
    let source: Value<PromptVersionsProps> = props.into_value();
    once::component(move || {
        let c = use_chatcn();
        let data = Computed::new({
            let source = source.clone();
            move || crate::read(&source)
        });
        let local_deps = Signal::new(gui::untracked(|| data.with(|p| p.default_deployments.clone())));
        let deps = Computed::new(move || data.with(|p| p.deployments.clone()).unwrap_or_else(|| local_deps.get()));
        let local_sel: Signal<Option<String>> =
            Signal::new(gui::untracked(|| data.with(|p| p.default_selected_id.clone())));
        let selected = Computed::new(move || {
            data.with(|p| {
                p.selected_id
                    .clone()
                    .or_else(|| local_sel.get())
                    .filter(|s| p.versions.iter().any(|v| v.id == *s))
                    .or_else(|| p.versions.first().map(|v| v.id.clone()))
            })
        });
        let notice: Signal<Option<Notice>> = Signal::new(None);
        // "" compares with the version before; "env:<name>" with what it serves; "v:<id>" with that version.
        let against = Signal::new(String::new());
        let s1 = source.clone();
        let select = move |id: String| {
            let p = now(&s1);
            if p.selected_id.is_none() {
                local_sel.set(Some(id.clone()));
            }
            if let Some(f) = p.on_selected_change {
                let _ = f.call(id);
            }
        };
        let s2 = source.clone();
        let set_deps = move |d: Vec<(String, String)>| {
            let p = now(&s2);
            if p.deployments.is_none() {
                local_deps.set(d.clone());
            }
            if let Some(f) = p.on_deployments_change {
                let _ = f.call(d);
            }
        };
        let s3 = source.clone();
        let set_deps_undo = set_deps.clone();
        let promote: Rc<dyn Fn(String, String)> = Rc::new(move |version: String, env: String| {
            let Some(f) = now(&s3).on_promote else {
                return;
            };
            let was = deps.with_untracked(|d| d.iter().find(|(e, _)| *e == env).map(|(_, v)| v.clone()));
            match f(&version, &env) {
                Ok(()) => {
                    let mut d = deps.get_untracked();
                    d.retain(|(e, _)| *e != env);
                    d.push((env.clone(), version.clone()));
                    set_deps(d);
                    notice.set(Some(Notice::Promoted { env, version, was }));
                }
                Err(message) => notice.set(Some(Notice::Failed { env, version, message })),
            }
        });
        let undo = {
            let s4 = source;
            let set_deps = set_deps_undo;
            move || {
                let Some(Notice::Promoted {
                    env,
                    version,
                    was: Some(was),
                }) = notice.get_untracked()
                else {
                    return;
                };
                let Some(f) = now(&s4).on_promote else {
                    return;
                };
                // Undo only what this promotion did: if the environment has moved on since, leave it.
                let serving = deps.with_untracked(|d| d.iter().find(|(e, _)| *e == env).map(|(_, v)| v.clone()));
                if serving.as_deref() != Some(version.as_str()) {
                    notice.set(Some(Notice::Failed {
                        env,
                        version: was,
                        message: "It no longer serves the promoted version, so nothing was undone.".to_owned(),
                    }));
                    return;
                }
                let mut d = deps.get_untracked();
                d.retain(|(e, _)| *e != env);
                let back = f(&was, &env).map(|()| d.push((env.clone(), was.clone())));
                match back {
                    Ok(()) => {
                        set_deps(d);
                        notice.set(Some(Notice::Undone { env }));
                    }
                    Err(message) => notice.set(Some(Notice::Failed {
                        env,
                        version: was,
                        message,
                    })),
                }
            }
        };
        let label_of = move |id: &str| {
            data.with(|p| p.versions.iter().find(|v| v.id == id).map(|v| v.label.clone()))
                .unwrap_or_default()
        };
        let notice_text = Computed::new(move || match notice.get() {
            None => String::new(),
            Some(Notice::Promoted { env, version, was }) => match was {
                Some(w) => format!(
                    "{} now serves {}, replacing {}.",
                    capital(&env),
                    label_of(&version),
                    label_of(&w)
                ),
                None => format!("{} now serves {}.", capital(&env), label_of(&version)),
            },
            Some(Notice::Undone { env }) => format!("Undone: {} is back as it was.", capital(&env)),
            Some(Notice::Failed { env, version, message }) => {
                format!("Could not promote {} to {env}. {message}", label_of(&version))
            }
        });
        let retry = promote.clone();
        div()
            .named("prompt-versions")
            .display(Display::Flex)
            .gap(12.0)
            .padding(12.0)
            .radius(move || c.get().radius.lg)
            .border(1.0)
            .border_color(move || c.get().border)
            .background(move || c.get().card)
            .child(
                show(
                    move || data.with(|p| p.versions.is_empty()),
                    move || {
                        text("No versions yet. Save the prompt to start its history.")
                            .named("prompt-versions-empty")
                            .padding(12.0)
                            .text_size(13.0)
                            .text_color(move || c.get().fg_muted)
                    },
                )
                .or_else(move || {
                    let promote = promote.clone();
                    let retry = retry.clone();
                    let undo = undo.clone();
                    let select = select.clone();
                    div()
                        .display(Display::Flex)
                        .gap(12.0)
                        .flex_grow(1.0)
                        .child(list(c, data, deps, selected, select))
                        .child(
                            div()
                                .flex_grow(1.0)
                                .min_width(0.0)
                                .display(Display::Flex)
                                .flex_direction(FlexDirection::Column)
                                .gap(10.0)
                                .child(detail(c, data, deps, selected, promote))
                                .child(
                                    div()
                                        .display(Display::Flex)
                                        .align_items(Align::Center)
                                        .gap(8.0)
                                        .child(
                                            text_bound(move || notice_text.get())
                                                .named("prompt-versions-notice")
                                                .role(Role::Status)
                                                .aria_live(gui::Live::Polite)
                                                .flex_grow(1.0)
                                                .text_size(12.5)
                                                .text_color(move || {
                                                    if matches!(notice.get(), Some(Notice::Failed { .. })) {
                                                        c.get().status.red.fg
                                                    } else {
                                                        c.get().fg_muted
                                                    }
                                                }),
                                        )
                                        // Undo puts the old version back through `on_promote`; a first promotion
                                        // has no old version, and there is no way to take one back, so it offers none.
                                        .child(show(
                                            move || matches!(notice.get(), Some(Notice::Promoted { was: Some(_), .. })),
                                            move || {
                                                let undo = undo.clone();
                                                button(ButtonVariant::Outline, ButtonSize::Sm)
                                                    .named("prompt-versions-undo")
                                                    .child(text("Undo"))
                                                    .on_click(move |_| undo())
                                            },
                                        ))
                                        .child(show(
                                            move || matches!(notice.get(), Some(Notice::Failed { .. })),
                                            move || {
                                                let retry = retry.clone();
                                                button(ButtonVariant::Outline, ButtonSize::Sm)
                                                    .named("prompt-versions-retry")
                                                    .child(icon(Icon::RotateCcw).aria_hidden(true))
                                                    .child(text("Retry"))
                                                    .on_click(move |_| {
                                                        if let Some(Notice::Failed { env, version, .. }) =
                                                            notice.get_untracked()
                                                        {
                                                            retry(version, env);
                                                        }
                                                    })
                                            },
                                        )),
                                )
                                .child(compare(c, data, deps, selected, against)),
                        )
                })
                .into_element(),
            )
            .into_element()
    })
    .into_element()
}

fn env_badge(c: ChatcnHandle, env: String) -> Div {
    let prod = env == "production";
    div()
        .named("prompt-versions-env")
        .padding_x(6.0)
        .height(18.0)
        .display(Display::Flex)
        .align_items(Align::Center)
        .radius(move || c.get().radius.sm)
        .border(1.0)
        .border_color(move || {
            if prod {
                c.get().status.green.border
            } else {
                c.get().status.blue.border
            }
        })
        .background(move || {
            if prod {
                c.get().status.green.bg
            } else {
                c.get().status.blue.bg
            }
        })
        .child(text(env).text_size(11.0).text_color(move || {
            if prod {
                c.get().status.green.fg
            } else {
                c.get().status.blue.fg
            }
        }))
}

fn list(
    c: ChatcnHandle,
    data: Computed<PromptVersionsProps>,
    deps: Computed<Vec<(String, String)>>,
    selected: Computed<Option<String>>,
    select: impl Fn(String) + Clone + 'static,
) -> Div {
    let pick = select.clone();
    div()
        .named("prompt-versions-list")
        .role(Role::ListBox)
        .aria_label("Versions")
        .focusable()
        .width(240.0)
        .flex_shrink(0.0)
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(2.0)
        .on_key_down(move |ev| {
            let ids: Vec<String> = data.with_untracked(|p| p.versions.iter().map(|v| v.id.clone()).collect());
            let Some(last) = ids.len().checked_sub(1) else {
                return false;
            };
            let at = selected
                .get_untracked()
                .and_then(|s| ids.iter().position(|i| *i == s))
                .unwrap_or(0);
            let to = if ev.is(NamedKey::ArrowDown) {
                at.saturating_add(1).min(last)
            } else if ev.is(NamedKey::ArrowUp) {
                at.saturating_sub(1)
            } else if ev.is(NamedKey::Home) {
                0
            } else if ev.is(NamedKey::End) {
                last
            } else {
                return false;
            };
            if let Some(id) = ids.get(to) {
                pick(id.clone());
            }
            true
        })
        .child(each(
            move || data.with(|p| p.versions.iter().map(|v| v.id.clone()).collect::<Vec<_>>()),
            Clone::clone,
            move |row| {
                let id = row.key();
                let select = select.clone();
                let v = {
                    let id = id.clone();
                    Computed::new(move || {
                        data.with(|p| p.versions.iter().find(|v| v.id == id).cloned())
                            .unwrap_or_default()
                    })
                };
                let envs = {
                    let id = id.clone();
                    Computed::new(move || deps.with(|d| served_by(d, &id)))
                };
                let on = {
                    let id = id.clone();
                    move || selected.get().as_deref() == Some(id.as_str())
                };
                let on2 = on.clone();
                let when = move || {
                    let n = data.with(|p| p.now).unwrap_or_else(wall_ms);
                    ago(n, v.with(|v| v.created_at))
                };
                let when2 = when;
                div()
                    .named("prompt-versions-item")
                    .role(Role::ListBoxOption)
                    .aria_selected(move || Some(on()))
                    .aria_label(move || {
                        let e = envs.get();
                        let serves = if e.is_empty() {
                            String::new()
                        } else {
                            format!(", {}", e.join(", "))
                        };
                        Some(v.with(|v| format!("{}{serves}, by {}, {}", v.label, v.author, when2())))
                    })
                    .display(Display::Flex)
                    .flex_direction(FlexDirection::Column)
                    .gap(2.0)
                    .padding_x(8.0)
                    .padding_y(6.0)
                    .radius(move || c.get().radius.md)
                    .background(move || {
                        if on2() {
                            c.get().fill_active
                        } else {
                            gui::Color::TRANSPARENT
                        }
                    })
                    .on_click(move |_| select(id.clone()))
                    .child(
                        div()
                            .display(Display::Flex)
                            .align_items(Align::Center)
                            .gap(6.0)
                            .child(
                                text_bound(move || v.with(|v| v.label.clone()))
                                    .text_size(13.0)
                                    .font_weight(500)
                                    .text_color(move || c.get().fg),
                            )
                            .child(each(move || envs.get(), Clone::clone, move |r| env_badge(c, r.key()))),
                    )
                    .child(
                        text_bound(move || v.with(|v| v.message.clone().unwrap_or_default()))
                            .line_clamp(1)
                            .text_size(12.0)
                            .text_color(move || c.get().fg_muted),
                    )
                    .child(
                        text_bound(move || format!("{} · {}", v.with(|v| v.author.clone()), when()))
                            .text_size(11.5)
                            .text_color(move || c.get().fg_subtle),
                    )
            },
        ))
}

fn detail(
    c: ChatcnHandle,
    data: Computed<PromptVersionsProps>,
    deps: Computed<Vec<(String, String)>>,
    selected: Computed<Option<String>>,
    promote: Rc<dyn Fn(String, String)>,
) -> Div {
    let v = Computed::new(move || {
        let s = selected.get();
        data.with(|p| p.versions.iter().find(|v| Some(&v.id) == s.as_ref()).cloned())
            .unwrap_or_default()
    });
    div()
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(6.0)
        .child(
            text_bound(move || {
                v.with(|v| match &v.model {
                    Some(m) => format!("{} · {}", v.label, m),
                    None => v.label.clone(),
                })
            })
            .named("prompt-versions-title")
            .text_size(15.0)
            .font_weight(600)
            .text_color(move || c.get().fg),
        )
        .child(show(
            move || data.with(|p| p.on_promote.is_some()),
            move || {
                let promote = promote.clone();
                div().display(Display::Flex).gap(6.0).child(each(
                    move || data.with(|p| p.environments.clone()),
                    Clone::clone,
                    move |row| {
                        let env = row.key();
                        let promote = promote.clone();
                        let serves = {
                            let env = env.clone();
                            move || {
                                let id = v.with(|v| v.id.clone());
                                deps.with(|d| d.iter().any(|(e, x)| *e == env && *x == id))
                            }
                        };
                        let e2 = env.clone();
                        button(ButtonVariant::Outline, ButtonSize::Sm)
                            .named("prompt-versions-promote")
                            .child(text(format!("Promote to {env}")))
                            .disabled(serves)
                            .on_click(move |_| promote(v.with_untracked(|v| v.id.clone()), e2.clone()))
                    },
                ))
            },
        ))
}

fn compare(
    c: ChatcnHandle,
    data: Computed<PromptVersionsProps>,
    deps: Computed<Vec<(String, String)>>,
    selected: Computed<Option<String>>,
    against: Signal<String>,
) -> Div {
    let pair = Computed::new(move || {
        let s = selected.get();
        let how = against.get();
        data.with(|p| {
            let at = p.versions.iter().position(|v| Some(&v.id) == s.as_ref());
            let after = at.and_then(|i| p.versions.get(i)).cloned().unwrap_or_default();
            let before = if let Some(env) = how.strip_prefix("env:") {
                deps.with(|d| d.iter().find(|(e, _)| e == env).map(|(_, v)| v.clone()))
                    .and_then(|id| p.versions.iter().find(|v| v.id == id).cloned())
            } else if let Some(id) = how.strip_prefix("v:") {
                p.versions.iter().find(|v| v.id == id).cloned()
            } else {
                at.and_then(|i| p.versions.get(i.saturating_add(1))).cloned()
            };
            (before, after)
        })
    });
    div()
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(8.0)
        .child(
            div()
                .display(Display::Flex)
                .align_items(Align::Center)
                .gap(8.0)
                .child(
                    text("Changes against")
                        .text_size(12.5)
                        .text_color(move || c.get().fg_muted),
                )
                .child(
                    native_select(move || {
                        let mut o = vec![native_select_option("", "The version before")];
                        data.with(|p| {
                            for e in &p.environments {
                                o.push(native_select_option(&format!("env:{e}"), &format!("What {e} serves")));
                            }
                            for v in &p.versions {
                                o.push(native_select_option(&format!("v:{}", v.id), &v.label));
                            }
                        });
                        o
                    })
                    .value(move || against.get())
                    .on_change(move |v: String| against.set(v))
                    .class(|d, chevron| {
                        (
                            d.named("prompt-versions-against")
                                .aria_label("Compare with")
                                .width(200.0),
                            chevron,
                        )
                    }),
                ),
        )
        .child(
            show(
                move || pair.with(|(b, _)| b.is_none()),
                move || {
                    text("Nothing to compare with: this is the first version.")
                        .named("prompt-versions-first")
                        .text_size(12.5)
                        .text_color(move || c.get().fg_subtle)
                },
            )
            .or_else(move || {
                prompt_diff(move || {
                    pair.with(|(b, a)| {
                        let b = b.clone().unwrap_or_default();
                        PromptDiffProps::new(b.content, a.content.clone())
                            .before_label(b.label)
                            .after_label(a.label.clone())
                            .max_height(320.0)
                    })
                })
            })
            .into_element(),
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn relative_times_read_in_words() {
        assert_eq!(ago(10_000, 5_000), "just now");
        assert_eq!(ago(7_200_000, 0), "2 hours ago");
        assert_eq!(ago(86_400_000 + 5, 0), "yesterday");
    }
}
