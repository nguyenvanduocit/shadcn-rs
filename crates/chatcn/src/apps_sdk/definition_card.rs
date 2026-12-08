//! Definition card for an app response.

use super::widget_skeletons::{action, card, column, heading, line, move_index, row, toggle};
use crate::agents::parts::Latest;
use gui::component::once;
use gui::component::{each, show};
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Callback, Key, NamedKey, Signal};
use gui::{Computed, Element};

/// Data for the widget.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DefinitionCardEntry {
    /// pos value.
    pub pos: String,
    /// senses value.
    pub senses: Vec<DefinitionCardSense>,
    /// synonyms value.
    pub synonyms: Vec<String>,
    /// antonyms value.
    pub antonyms: Vec<String>,
}
impl DefinitionCardEntry {
    setters!(pos: String, senses: Vec<DefinitionCardSense>, synonyms: Vec<String>, antonyms: Vec<String>);
}

/// Data for the widget.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DefinitionCardSense {
    /// meaning value.
    pub meaning: String,
    /// example value.
    pub example: Option<String>,
    /// tag value.
    pub tag: Option<String>,
}
impl DefinitionCardSense {
    setters!(meaning: String, example: Option<String>, tag: Option<String>);
}

/// Data for the widget.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DefinitionCardUsage {
    /// values value.
    pub values: Vec<f64>,
    /// from value.
    pub from: i32,
    /// to value.
    pub to: i32,
}
impl DefinitionCardUsage {
    setters!(values: Vec<f64>, from: i32, to: i32);
}
/// Options for this widget.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct DefinitionCardProps {
    /// word setting.
    pub word: String,
    /// syllables setting.
    pub syllables: Vec<String>,
    /// ipa setting.
    pub ipa: String,
    /// lang setting.
    pub lang: String,
    /// entries setting.
    pub entries: Vec<DefinitionCardEntry>,
    /// origin setting.
    pub origin: Option<String>,
    /// usage setting.
    pub usage: Option<DefinitionCardUsage>,
    /// on lookup setting.
    pub on_lookup: Option<Callback<String, ()>>,
    /// on listen setting.
    pub on_listen: Option<Callback<(String, String), ()>>,
    /// loading setting.
    pub loading: bool,
    /// suggestions setting.
    pub suggestions: Vec<String>,
    /// loading label setting.
    pub loading_label: String,
    /// not found label setting.
    pub not_found_label: String,
    /// listen label setting.
    pub listen_label: String,
}
impl Default for DefinitionCardProps {
    fn default() -> Self {
        Self {
            word: "".to_owned(),
            syllables: Default::default(),
            ipa: "".to_owned(),
            lang: "en".to_owned(),
            entries: Default::default(),
            origin: Default::default(),
            usage: Default::default(),
            on_lookup: None,
            on_listen: None,
            loading: Default::default(),
            suggestions: Default::default(),
            loading_label: "Looking up word".to_owned(),
            not_found_label: "No definition found".to_owned(),
            listen_label: "Listen".to_owned(),
        }
    }
}
impl DefinitionCardProps {
    setters!(word: String, syllables: Vec<String>, ipa: String, lang: String, entries: Vec<DefinitionCardEntry>, origin: Option<String>, usage: Option<DefinitionCardUsage>, loading: bool, suggestions: Vec<String>, loading_label: String, not_found_label: String, listen_label: String);
    /// Install the on lookup handler.
    #[must_use]
    pub fn on_lookup(mut self, f: impl Fn(String) + 'static) -> Self {
        self.on_lookup = Some(Callback::new(f));
        self
    }
    /// Install the on listen handler.
    #[must_use]
    pub fn on_listen(mut self, f: impl Fn((String, String)) + 'static) -> Self {
        self.on_listen = Some(Callback::new(f));
        self
    }
}

/// Build the definition card.
pub fn definition_card<M>(props: impl IntoValue<DefinitionCardProps, M>) -> Element {
    let props = props.into_value();
    once::component(move || {
        let source = Latest::new(props.clone());
        let p = Computed::new(move || crate::read(&props));

        let index = Signal::new(0_usize);
        let speaking = Signal::new(None::<std::time::Duration>);
        let tick =
            crate::agents::parts::use_now(std::time::Duration::from_millis(35), move || speaking.get().is_some());
        let syllable = move || {
            speaking
                .get()
                .map(|start| usize::try_from(tick.get().saturating_sub(start).as_millis() / 210).unwrap_or(usize::MAX))
        };
        let _finish = gui::watch(
            move || syllable().is_some_and(|i| i >= p.with(|p| p.syllables.len().max(1))),
            move |done, _| {
                if *done {
                    speaking.set(None);
                }
            },
        );
        let c = crate::use_chatcn();
        let entry = move || {
            p.with(|p| {
                p.entries
                    .get(index.get().min(p.entries.len().saturating_sub(1)))
                    .cloned()
                    .unwrap_or_default()
            })
        };
        let lookup = move |word: String| {
            if let Some(handler) = source.now(|p| p.on_lookup.clone()) {
                let _ = handler.call(word);
            }
        };
        let related = move |synonym: bool| {
            row().child(each(
                move || {
                    let e = entry();
                    if synonym { e.synonyms } else { e.antonyms }
                },
                String::clone,
                move |item| {
                    let key = item.key();
                    let word = item;
                    column().child(
                        show(
                            move || p.with(|p| p.on_lookup.is_some()),
                            move || {
                                let answer = key.clone();
                                let label = answer.clone();
                                action(
                                    "definition-card-related",
                                    move || label.clone(),
                                    move || lookup(answer.clone()),
                                )
                            },
                        )
                        .or_else(move || line(move || word.item())),
                    )
                },
            ))
        };

        card("definition-card")
            .on_key_down(move |e| {
                let previous = match e.key {
                    Key::Named(NamedKey::ArrowLeft) => true,
                    Key::Named(NamedKey::ArrowRight) => false,
                    _ => return false,
                };
                index.set(move_index(index.get_untracked(), p.with(|p| p.entries.len()), previous));
                true
            })
            .child(heading(move || p.with(|p| p.word.clone())))
            .child(row().aria_hidden(true).child(each(
                move || (0..p.with(|p| p.syllables.len())).collect::<Vec<_>>(),
                |i| *i,
                move |item| {
                    let i = item.key();
                    gui::text_bound(move || p.with(|p| p.syllables.get(i).cloned().unwrap_or_default())).text_color(
                        move || {
                            if syllable() == Some(i) {
                                c.get().accent
                            } else {
                                c.get().fg_muted
                            }
                        },
                    )
                },
            )))
            .child(line(move || p.with(|p| p.ipa.clone())))
            .child(show(
                move || p.with(|p| p.on_listen.is_some()),
                move || {
                    action(
                        "definition-card-listen",
                        move || p.with(|p| p.listen_label.clone()),
                        move || {
                            let (f, word, lang) = source.now(|p| (p.on_listen.clone(), p.word.clone(), p.lang.clone()));
                            if let Some(f) = f {
                                speaking.set(Some(gui::clock::current_time()));
                                let _ = f.call((word, lang));
                            }
                        },
                    )
                },
            ))
            .child(
                show(
                    move || p.with(|p| p.loading),
                    move || {
                        super::widget_skeletons::status("definition-card-loading", move || {
                            Some(p.with(|p| p.loading_label.clone()))
                        })
                    },
                )
                .or_else(move || {
                    column().child(
                        show(
                            move || p.with(|p| p.entries.is_empty()),
                            move || {
                                column()
                                    .child(line(move || p.with(|p| p.not_found_label.clone())))
                                    .child(row().child(each(
                                        move || p.with(|p| p.suggestions.clone()),
                                        String::clone,
                                        move |item| {
                                            let word = item.key();
                                            action(
                                                "definition-card-suggestion",
                                                move || item.item(),
                                                move || lookup(word.clone()),
                                            )
                                            .disabled(move || p.with(|p| p.on_lookup.is_none()))
                                        },
                                    )))
                            },
                        )
                        .or_else(move || {
                            column()
                                .child(row().role(gui::Role::TabList).child(each(
                                    move || (0..p.with(|p| p.entries.len())).collect::<Vec<_>>(),
                                    |i| *i,
                                    move |item| {
                                        let i = item.key();
                                        toggle(
                                            "definition-card-part",
                                            move || {
                                                p.with(|p| p.entries.get(i).map_or_else(String::new, |e| e.pos.clone()))
                                            },
                                            move || index.get() == i,
                                            move || index.set(i),
                                        )
                                        .role(gui::Role::Tab)
                                        .aria_selected(move || Some(index.get() == i))
                                    },
                                )))
                                .child(column().child(each(
                                    move || entry().senses,
                                    |sense| sense.meaning.clone(),
                                    |item| {
                                        let example = item;
                                        let tag = item;
                                        column()
                                            .child(gui::text_bound(move || item.with_item(|s| s.meaning.clone())))
                                            .child(line(move || tag.with_item(|s| s.tag.clone().unwrap_or_default())))
                                            .child(line(move || {
                                                example.with_item(|s| s.example.clone().unwrap_or_default())
                                            }))
                                    },
                                )))
                                .child(related(true))
                                .child(related(false))
                                .child(line(move || p.with(|p| p.origin.clone().unwrap_or_default())))
                                .child(line(move || {
                                    p.with(|p| {
                                        p.usage.as_ref().map_or_else(String::new, |u| {
                                            format!("Usage · {}–{} · {} observations", u.from, u.to, u.values.len())
                                        })
                                    })
                                }))
                        }),
                    )
                }),
            )
            .into_element()
    })
    .into_element()
}
