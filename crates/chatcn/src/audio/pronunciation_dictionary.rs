//! Edit and audition pronunciation rules.

use gui::component::once;
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Computed, Element};

use super::chapter_waveform::{action, field as bound_field, panel, quiet, row, use_chatcn, window};
use gui::component::show;
use gui::{Callback, Role, div, text_bound};

/// The interpretation of a replacement.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PronunciationKind {
    /// Read a replacement spelling.
    #[default]
    Alias,
    /// Read IPA enclosed in slashes.
    Phoneme,
}

/// One word and its replacement.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PronunciationRule {
    /// Stable row identity.
    pub id: String,
    /// Word to replace.
    pub word: String,
    /// Replacement format.
    pub kind: PronunciationKind,
    /// Replacement spelling or IPA.
    pub value: String,
}

/// Inputs to [pronunciation_dictionary].
#[derive(Clone, PartialEq)]
#[non_exhaustive]
pub struct PronunciationDictionaryProps {
    /// rules.
    pub rules: Vec<PronunciationRule>,
    /// on rules change.
    pub on_rules_change: Option<Callback<Vec<PronunciationRule>>>,
    /// on test.
    pub on_test: Option<Callback<PronunciationRule>>,
    /// on stop.
    pub on_stop: Option<Callback<()>>,
    /// playing.
    pub playing: Option<String>,
    /// error.
    pub error: Option<String>,
}

impl Default for PronunciationDictionaryProps {
    fn default() -> Self {
        Self {
            rules: Default::default(),
            on_rules_change: Default::default(),
            on_test: Default::default(),
            on_stop: Default::default(),
            playing: Default::default(),
            error: Default::default(),
        }
    }
}

impl PronunciationDictionaryProps {
    /// Sets rules.
    #[must_use]
    pub fn rules(mut self, value: Vec<PronunciationRule>) -> Self {
        self.rules = value;
        self
    }

    /// Installs the on rules change handler.
    #[must_use]
    pub fn on_rules_change(mut self, handler: impl Fn(Vec<PronunciationRule>) + 'static) -> Self {
        self.on_rules_change = Some(Callback::new(handler));
        self
    }

    /// Installs the on test handler.
    #[must_use]
    pub fn on_test(mut self, handler: impl Fn(PronunciationRule) + 'static) -> Self {
        self.on_test = Some(Callback::new(handler));
        self
    }

    /// Installs the on stop handler.
    #[must_use]
    pub fn on_stop(mut self, handler: impl Fn(()) + 'static) -> Self {
        self.on_stop = Some(Callback::new(handler));
        self
    }

    /// Sets playing.
    #[must_use]
    pub fn playing(mut self, value: Option<String>) -> Self {
        self.playing = value;
        self
    }

    /// Sets error.
    #[must_use]
    pub fn error(mut self, value: Option<String>) -> Self {
        self.error = value;
        self
    }
}

/// Edit and audition pronunciation rules.
pub fn pronunciation_dictionary<M>(props: impl IntoValue<PronunciationDictionaryProps, M>) -> Element {
    let props: Value<PronunciationDictionaryProps> = props.into_value();
    once::component(move || {
        let props = props.clone();
        let source = crate::agents::parts::Latest::new(props.clone());
        let data = Computed::new(move || crate::read(&props));
        let c = use_chatcn();
        let rules = Computed::new(move || data.with(|p| p.rules.clone()));
        panel(c, "pronunciation-dictionary")
            .padding(12.0)
            .gap(8.0)
            .child(quiet(c, move || {
                format!("{} pronunciation rules", rules.with(Vec::len))
            }))
            .child(window(
                rules,
                |r| r.id.clone(),
                280.0,
                move |item| {
                    let edit = move |change: fn(&mut PronunciationRule, String), value| {
                        source.now(|p| {
                            let id = item.with_untracked(|r| r.id.clone());
                            let mut rules = p.rules.clone();
                            if let (Some(row), Some(notify)) =
                                (rules.iter_mut().find(|r| r.id == id), &p.on_rules_change)
                            {
                                change(row, value);
                                notify.call(rules);
                            }
                        })
                    };
                    let field = move |name, label: &str, value: fn(&PronunciationRule) -> String, change| {
                        let label = label.to_owned();
                        bound_field(
                            shadcn::input()
                                .named(name)
                                .width(120.0)
                                .read_only(move || data.with(|p| p.on_rules_change.is_none()))
                                .map(move |el| {
                                    let label = label.clone();
                                    el.aria_label(move || Some(item.with(|r| format!("{label}, {}", r.word))))
                                }),
                            move || item.with(value),
                            move |next| edit(change, next),
                        )
                    };
                    let active = move || data.with(|p| p.playing.as_ref() == Some(&item.with(|r| r.id.clone())));
                    let issue = move || {
                        item.with(|r| {
                            if !r.word.trim().is_empty() {
                                let first = rules.with(|rules| {
                                    rules.iter().position(|other| other.word.eq_ignore_ascii_case(&r.word))
                                });
                                if let Some(index) = first
                                    .filter(|i| rules.with(|rules| rules.get(*i).is_some_and(|other| other.id != r.id)))
                                {
                                    return format!("Duplicate of rule {}", index.saturating_add(1));
                                }
                            }
                            if r.kind == PronunciationKind::Phoneme
                                && !(r.value.starts_with('/') && r.value.ends_with('/') && r.value.len() > 2)
                            {
                                return "Wrap IPA in slashes".into();
                            }
                            String::new()
                        })
                    };
                    row(8.0)
                        .child(field(
                            "pronunciation-dictionary-word",
                            "Word",
                            |r| r.word.clone(),
                            |r, v| r.word = v,
                        ))
                        .child(action(
                            "pronunciation-dictionary-kind",
                            move || {
                                item.with(|r| {
                                    if r.kind == PronunciationKind::Alias {
                                        "Say as"
                                    } else {
                                        "IPA"
                                    }
                                    .into()
                                })
                            },
                            move || data.with(|p| p.on_rules_change.is_none()),
                            move || {
                                edit(
                                    |r, _| {
                                        r.kind = if r.kind == PronunciationKind::Alias {
                                            PronunciationKind::Phoneme
                                        } else {
                                            PronunciationKind::Alias
                                        }
                                    },
                                    String::new(),
                                )
                            },
                        ))
                        .child(field(
                            "pronunciation-dictionary-value",
                            "Replacement",
                            |r| r.value.clone(),
                            |r, v| r.value = v,
                        ))
                        .child(action(
                            "pronunciation-dictionary-play",
                            move || item.with(|r| format!("{} {}", if active() { "Stop" } else { "Play" }, r.word)),
                            move || {
                                data.with(|p| {
                                    if active() {
                                        p.on_stop.is_none()
                                    } else {
                                        p.on_test.is_none()
                                    }
                                })
                            },
                            move || {
                                source.now(|p| {
                                    let r = item.get_untracked();
                                    if p.playing.as_ref() == Some(&r.id) {
                                        if let Some(stop) = &p.on_stop {
                                            stop.call(());
                                        }
                                    } else if let Some(play) = &p.on_test {
                                        play.call(r);
                                    }
                                })
                            },
                        ))
                        .child(text_bound(issue).text_color(move || c.get().status.amber.fg))
                },
            ))
            .child(show(
                move || data.with(|p| p.error.is_some()),
                move || {
                    div()
                        .role(Role::Alert)
                        .child(text_bound(move || data.with(|p| p.error.clone().unwrap_or_default())))
                },
            ))
    })
    .into_element()
}
