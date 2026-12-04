//! Environment variables: the keys an app needs, their values masked, and the required ones still missing.
//!
//! A mask is a fixed eight dots, so it never tells a secret's length; `peek` adds the last four characters. A key
//! with a public prefix (`NEXT_PUBLIC_`, `VITE_`, `PUBLIC_` and the like) shows in the clear unless it is marked
//! secret. Reveal buttons name their key and are toggle buttons; a masked value is heard as Hidden value. Missing
//! required keys raise one alert with a triangle and words, and each such row says Missing. A clicked reveal
//! swaps the value with the 150 ms crossfade, a key press swaps it at once.

use std::collections::BTreeSet;

use gui::component::{Row, dynamic_view, each, once, show};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Bind, Callback, Computed, Div, Element, Icon, Model, NamedKey, Role, Signal, div, icon, text, text_bound};

use crate::code::glyphs;
use crate::code::parts::{card, copy_button, ghost, pressed};
use crate::hooks::use_copy;
use crate::motion;
use crate::theme::{ChatcnHandle, use_chatcn};

/// Prefixes whose values ship to the browser, so they are public.
pub const PUBLIC_PREFIXES: &[&str] = &[
    "NEXT_PUBLIC_",
    "VITE_",
    "PUBLIC_",
    "EXPO_PUBLIC_",
    "REACT_APP_",
    "NUXT_PUBLIC_",
    "GATSBY_",
    "SVELTEKIT_PUBLIC_",
];

/// The mask: always eight dots.
pub const MASK: &str = "••••••••";

/// One variable.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct EnvironmentVariable {
    /// Its key.
    pub key: String,
    /// Its value, when set.
    pub value: Option<String>,
    /// The app does not run without it.
    pub required: bool,
    /// Where it comes from or what it is for.
    pub description: Option<String>,
    /// `Some(true)` masks a public key; `Some(false)` shows a secret one. Read from the key when `None`.
    pub secret: Option<bool>,
}

impl EnvironmentVariable {
    setters!(key: String, value: Option<String>, required: bool, description: Option<String>, secret: Option<bool>);

    /// `key` set to `value`.
    #[must_use]
    pub fn new(key: impl Into<String>, value: Option<&str>) -> Self {
        Self {
            key: key.into(),
            value: value.map(str::to_owned),
            ..Self::default()
        }
    }

    /// Whether its value is masked.
    #[must_use]
    pub fn is_secret(&self) -> bool {
        self.secret
            .unwrap_or_else(|| !PUBLIC_PREFIXES.iter().any(|p| self.key.starts_with(p)))
    }

    /// Whether it has a value.
    #[must_use]
    pub fn is_set(&self) -> bool {
        self.value.as_deref().is_some_and(|v| !v.is_empty())
    }

    /// Whether it is required and not set.
    #[must_use]
    pub fn is_missing(&self) -> bool {
        self.required && !self.is_set()
    }

    /// Its value as shown: masked (with the last four when `peek`) unless `revealed` or public.
    #[must_use]
    pub fn shown(&self, revealed: bool, peek: bool) -> String {
        let v = self.value.clone().unwrap_or_default();
        if revealed || !self.is_secret() {
            return v;
        }
        if peek && v.chars().count() > 8 {
            let tail: String = v.chars().rev().take(4).collect::<Vec<_>>().into_iter().rev().collect();
            return format!("{MASK}{tail}");
        }
        MASK.to_owned()
    }
}

/// What an environment variables list shows.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct EnvironmentVariablesProps {
    /// The variables, in order.
    pub variables: Vec<EnvironmentVariable>,
    /// Environment variables by default.
    pub title: String,
    /// Where the values live (`.env.local`), named in the warning.
    pub source: Option<String>,
    /// Show the last four characters of masked values.
    pub peek: bool,
    /// Words that replace the missing-keys warning.
    pub warning: Option<String>,
    /// No missing-keys warning.
    pub hide_warning: bool,
}

impl Default for EnvironmentVariablesProps {
    fn default() -> Self {
        Self {
            variables: Vec::new(),
            title: "Environment variables".to_owned(),
            source: None,
            peek: false,
            warning: None,
            hide_warning: false,
        }
    }
}

impl EnvironmentVariablesProps {
    setters!(
        variables: Vec<EnvironmentVariable>,
        title: String,
        source: Option<String>,
        peek: bool,
        warning: Option<String>,
        hide_warning: bool,
    );

    /// A list of `variables`.
    #[must_use]
    pub fn new(variables: Vec<EnvironmentVariable>) -> Self {
        Self {
            variables,
            ..Self::default()
        }
    }

    /// The required keys that have no value.
    #[must_use]
    pub fn missing(&self) -> Vec<String> {
        self.variables
            .iter()
            .filter(|v| v.is_missing())
            .map(|v| v.key.clone())
            .collect()
    }

    /// The warning's words, or `None` when nothing is missing or it is hidden.
    #[must_use]
    pub fn warning_text(&self) -> Option<String> {
        let missing = self.missing();
        if self.hide_warning || missing.is_empty() {
            return None;
        }
        if let Some(w) = &self.warning {
            return Some(w.clone());
        }
        let n = missing.len();
        let what = if n == 1 {
            "1 required variable is missing".to_owned()
        } else {
            format!("{n} required variables are missing")
        };
        Some(match &self.source {
            Some(src) => format!("{what}. Add {} to {src}.", if n == 1 { "it" } else { "them" }),
            None => format!("{what}."),
        })
    }

    /// The set variables as `.env` lines. A secret that `revealed(key)` does not say is shown leaves its value
    /// empty (`KEY=`), so copying never carries a value the screen hides.
    #[must_use]
    pub fn dotenv(&self, revealed: impl Fn(&str) -> bool) -> String {
        self.variables
            .iter()
            .filter(|v| v.is_set())
            .map(|v| {
                let value = if v.is_secret() && !revealed(&v.key) {
                    String::new()
                } else {
                    v.value.clone().unwrap_or_default()
                };
                format!("{}={value}\n", v.key)
            })
            .collect()
    }

    /// Whether some set secret is hidden under `revealed`.
    fn hides_some(&self, revealed: impl Fn(&str) -> bool) -> bool {
        self.variables
            .iter()
            .any(|v| v.is_set() && v.is_secret() && !revealed(&v.key))
    }
}

/// An environment variables list being built.
#[must_use]
pub struct EnvironmentVariables {
    props: Value<EnvironmentVariablesProps>,
    revealed: Bind<bool>,
}

/// An environment variables list showing `props`.
pub fn environment_variables<M>(props: impl IntoValue<EnvironmentVariablesProps, M>) -> EnvironmentVariables {
    EnvironmentVariables {
        props: props.into_value(),
        revealed: Bind::default_value(false),
    }
}

impl EnvironmentVariables {
    /// Reveal all is the caller's, both ways.
    pub fn revealed(mut self, model: impl Into<Model<bool>>) -> Self {
        self.revealed = self.revealed.with_model(model);
        self
    }

    /// Everything starts revealed.
    pub fn default_revealed(mut self, on: bool) -> Self {
        self.revealed = self.revealed.with_default(on);
        self
    }

    /// Hears Reveal all change.
    pub fn on_revealed_change(mut self, f: impl Into<Callback<bool>>) -> Self {
        self.revealed = self.revealed.on_change(f);
        self
    }
}

/// The list's shared state, `Copy`.
#[derive(Clone, Copy)]
struct List {
    c: ChatcnHandle,
    data: Computed<EnvironmentVariablesProps>,
    /// Keys revealed one by one.
    one: Signal<BTreeSet<String>>,
    all: Computed<bool>,
    by_key: Signal<bool>,
}

impl List {
    /// Whether `key`'s value shows: all revealed, or this one.
    fn is_revealed(self, key: &str) -> bool {
        self.all.get() || self.one.with(|s| s.contains(key))
    }
}

impl IntoElement for EnvironmentVariables {
    fn into_element(self) -> Element {
        let Self { props, revealed } = self;
        once::component(move || {
            let c = use_chatcn();
            let data = Computed::new(move || crate::read(&props));
            let all_model = once::use_model(revealed);
            let all = Computed::new(move || all_model.get().unwrap_or(false));
            let one = Signal::new(BTreeSet::new());
            // Reveal all and Hide all reset the rows' own choices.
            let _w = gui::watch(move || all.get(), move |_, _| one.set(BTreeSet::new()));
            // A key revealed one by one is forgotten when it leaves the data.
            let _prune = gui::watch(
                move || data.with(|p| p.variables.iter().map(|v| v.key.clone()).collect::<BTreeSet<_>>()),
                move |keys, _| {
                    if !one.with_untracked(|s| s.is_subset(keys)) {
                        one.set(one.get_untracked().intersection(keys).cloned().collect());
                    }
                },
            );
            let list = List {
                c,
                data,
                one,
                all,
                by_key: Signal::new(false),
            };
            let copier = use_copy();
            let any_secret = move || data.with(|p| p.variables.iter().any(|v| v.is_secret() && v.is_set()));
            card(c, "environment-variables")
                .child(
                    div()
                        .named("environment-variables-header")
                        .display(Display::Flex)
                        .align_items(Align::Center)
                        .gap(8.0)
                        .min_height(44.0)
                        .padding_x(12.0)
                        .child(
                            icon(glyphs::key_round())
                                .size(14.0)
                                .aria_hidden(true)
                                .text_color(move || c.get().fg_subtle),
                        )
                        .child(
                            text_bound(move || data.with(|p| p.title.clone()))
                                .role(Role::Heading)
                                .text_size(13.0)
                                .font_weight(600),
                        )
                        .child(show(
                            move || data.with(|p| p.source.is_some()),
                            move || {
                                text_bound(move || data.with(|p| p.source.clone().unwrap_or_default()))
                                    .font_family(move || c.mono())
                                    .text_size(12.0)
                                    .text_color(move || c.get().fg_subtle)
                            },
                        ))
                        .child(div().flex_grow(1.0))
                        .child(show(any_secret, move || {
                            ghost("environment-variables-reveal-all")
                                .aria_pressed(move || pressed(all.get()))
                                .on_click(move |_| {
                                    list.by_key.set(false);
                                    all_model.set(!all.get_untracked());
                                })
                                .on_key_down(move |ev| {
                                    if ev.is(NamedKey::Enter) || ev.is(NamedKey::Space) {
                                        list.by_key.set(true);
                                        all_model.set(!all.get_untracked());
                                        return true;
                                    }
                                    false
                                })
                                .child(dynamic_view(move || all.get(), |o| icon(if_eye(*o)).size(14.0)))
                                .child(text_bound(move || {
                                    if all.get() { "Hide all" } else { "Reveal all" }.to_owned()
                                }))
                        }))
                        .child(show(
                            move || data.with(|p| p.variables.iter().any(EnvironmentVariable::is_set)),
                            move || {
                                ghost("environment-variables-copy-all")
                                    .aria_label(move || {
                                        Some(if copier.copied() {
                                            "Copied".to_owned()
                                        } else if data.with(|p| p.hides_some(|k| list.is_revealed(k))) {
                                            "Copy as .env, hidden values left empty".to_owned()
                                        } else {
                                            "Copy as .env".to_owned()
                                        })
                                    })
                                    .on_click(move |_| {
                                        // What is copied is what is shown: a hidden secret goes as `KEY=`.
                                        copier.copy(
                                            data.with_untracked(|p| p.dotenv(|k| gui::untrack(|| list.is_revealed(k)))),
                                        );
                                    })
                                    .child(icon(Icon::Copy).size(14.0))
                                    .child(text_bound(move || {
                                        if copier.copied() { "Copied" } else { "Copy .env" }.to_owned()
                                    }))
                            },
                        )),
                )
                .child(show(
                    move || data.with(EnvironmentVariablesProps::warning_text).is_some(),
                    move || {
                        div()
                            .named("environment-variables-warning")
                            .role(Role::Alert)
                            .display(Display::Flex)
                            .gap(8.0)
                            .margin_x(12.0)
                            .margin_bottom(10.0)
                            .padding(10.0)
                            .radius(move || c.get().radius.md)
                            .border(1.0)
                            .border_color(move || c.get().status.amber.border)
                            .background(move || c.get().status.amber.bg)
                            .text_size(12.0)
                            .child(
                                icon(Icon::TriangleAlert)
                                    .size(14.0)
                                    .flex_shrink(0.0)
                                    .text_color(move || c.get().status.amber.fg),
                            )
                            .child(text_bound(move || {
                                data.with(EnvironmentVariablesProps::warning_text).unwrap_or_default()
                            }))
                    },
                ))
                .child(
                    show(
                        move || data.with(|p| p.variables.is_empty()),
                        move || {
                            div()
                                .named("environment-variables-empty")
                                .padding(16.0)
                                .border_top(1.0)
                                .border_color(move || c.get().border)
                                .text_size(13.0)
                                .text_color(move || c.get().fg_muted)
                                .child(text(
                                    "No variables yet. Add them to your environment and they show here.",
                                ))
                        },
                    )
                    .or_else(move || {
                        div()
                            .named("environment-variables-list")
                            .role(Role::List)
                            .aria_label(move || Some(data.with(|p| p.title.clone())))
                            .display(Display::Flex)
                            .flex_direction(FlexDirection::Column)
                            .border_top(1.0)
                            .border_color(move || c.get().border)
                            .child(each(
                                move || data.with(|p| p.variables.clone()),
                                |v| v.key.clone(),
                                move |row| variable_row(list, row),
                            ))
                    }),
                )
        })
        .into_element()
    }
}

fn if_eye(open: bool) -> Icon {
    if open { Icon::EyeOff } else { Icon::Eye }
}

/// One variable: its key and description, its value (or Missing), reveal and copy.
fn variable_row(list: List, row: Row<EnvironmentVariable, String>) -> Div {
    let List {
        c,
        data,
        one,
        all,
        by_key,
    } = list;
    let key = row.key();
    let v = Computed::new(move || row.with_item(Clone::clone));
    let k2 = key.clone();
    let open = Computed::new(move || all.get() || one.with(|s| s.contains(&k2)));
    let missing = move || v.with(EnvironmentVariable::is_missing);
    let maskable = move || v.with(|v| v.is_secret() && v.is_set());
    let copier = use_copy();
    let flip = {
        let key = key.clone();
        move |keyed: bool| {
            by_key.set(keyed);
            let key = key.clone();
            one.update(move |s| {
                if !s.remove(&key) {
                    s.insert(key);
                }
            });
        }
    };
    let flip_key = flip.clone();
    div()
        .named("environment-variable")
        .role(Role::ListItem)
        .display(Display::Flex)
        .align_items(Align::Center)
        .gap(10.0)
        .min_height(40.0)
        .padding_x(12.0)
        .padding_y(6.0)
        .border_top(1.0)
        .border_color(move || c.get().border)
        .child(
            div()
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .gap(2.0)
                .min_width(0.0)
                .flex_basis(0.0)
                .flex_grow(1.0)
                .child(
                    div()
                        .display(Display::Flex)
                        .align_items(Align::Center)
                        .gap(6.0)
                        .child(
                            text(key.clone())
                                .named("environment-variable-key")
                                .font_family(move || c.mono())
                                .text_size(12.0)
                                .font_weight(500)
                                .truncate(true)
                                .nowrap(true)
                                .min_width(0.0),
                        )
                        .child(show(missing, move || {
                            text("Missing")
                                .named("environment-variable-missing")
                                .text_size(11.0)
                                .padding_x(6.0)
                                .radius(999.0)
                                .border(1.0)
                                .border_color(move || c.get().status.amber.border)
                                .background(move || c.get().status.amber.bg)
                                .text_color(move || c.get().status.amber.fg)
                        }))
                        .child(show(
                            move || v.with(|v| v.required && v.is_set()),
                            move || text("Required").text_size(11.0).text_color(move || c.get().fg_subtle),
                        )),
                )
                .child(show(
                    move || v.with(|v| v.description.is_some()),
                    move || {
                        text_bound(move || v.with(|v| v.description.clone().unwrap_or_default()))
                            .text_size(12.0)
                            .text_color(move || c.get().fg_subtle)
                    },
                )),
        )
        .child(show(
            move || v.with(EnvironmentVariable::is_set),
            move || {
                div()
                    .named("environment-variable-value")
                    .flex_basis(0.0)
                    .flex_grow(1.0)
                    .min_width(0.0)
                    .child(dynamic_view(
                        move || open.get(),
                        move |shown| {
                            let shown = *shown;
                            let hidden = maskable() && !shown;
                            text_bound(move || data.with(|p| v.with(|v| v.shown(shown, p.peek))))
                                .aria_label(hidden.then(|| "Hidden value".to_owned()))
                                .font_family(move || c.mono())
                                .text_size(12.0)
                                .truncate(true)
                                .nowrap(true)
                                .text_color(move || if hidden { c.get().fg_subtle } else { c.get().fg })
                                .when(!by_key.get_untracked() && !motion::reduced(), |t| {
                                    t.animation(motion::swap_in(0.98))
                                })
                        },
                    ))
            },
        ))
        .child(show(maskable, {
            let key = key.clone();
            move || {
                let (f1, f2) = (flip.clone(), flip_key.clone());
                ghost("environment-variable-reveal")
                    .aria_label(Some(format!("Reveal {key}")))
                    .aria_pressed(move || pressed(open.get()))
                    .padding_x(6.0)
                    .on_click(move |_| f1(false))
                    .on_key_down(move |ev| {
                        if ev.is(NamedKey::Enter) || ev.is(NamedKey::Space) {
                            f2(true);
                            return true;
                        }
                        false
                    })
                    .child(dynamic_view(move || open.get(), |o| icon(if_eye(*o)).size(14.0)))
            }
        }))
        .child(show(move || v.with(EnvironmentVariable::is_set), {
            move || {
                let key = key.clone();
                copy_button(
                    c,
                    "environment-variable-copy",
                    copier,
                    move || format!("Copy {key}"),
                    move || v.with(|v| v.value.clone().unwrap_or_default()),
                )
            }
        }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn masks_never_tell_the_length_and_public_keys_show() {
        let short = EnvironmentVariable::new("API_KEY", Some("abc"));
        let long = EnvironmentVariable::new("STRIPE_SECRET_KEY", Some("sk_live_51HxQ2k9z"));
        assert_eq!(short.shown(false, false), MASK);
        assert_eq!(long.shown(false, false), MASK);
        assert_eq!(long.shown(false, true), format!("{MASK}2k9z"));
        assert_eq!(long.shown(true, false), "sk_live_51HxQ2k9z");
        let public = EnvironmentVariable::new("NEXT_PUBLIC_SITE_URL", Some("http://localhost:3000"));
        assert_eq!(public.shown(false, false), "http://localhost:3000");
        assert_eq!(public.secret(Some(true)).shown(false, false), MASK);
    }

    #[test]
    fn the_warning_counts_missing_keys_and_names_the_source() {
        let p = EnvironmentVariablesProps::new(vec![
            EnvironmentVariable::new("A", None).required(true),
            EnvironmentVariable::new("B", Some("")).required(true),
            EnvironmentVariable::new("C", Some("x")),
        ])
        .source(Some(".env.local".to_owned()));
        assert_eq!(p.missing(), vec!["A".to_owned(), "B".to_owned()]);
        assert_eq!(
            p.warning_text().as_deref(),
            Some("2 required variables are missing. Add them to .env.local.")
        );
        assert_eq!(p.dotenv(|_| true), "C=x\n");
        assert_eq!(p.dotenv(|_| false), "C=\n");
        assert_eq!(p.hide_warning(true).warning_text(), None);
    }
}
