//! Translation card for an app response.

use super::widget_skeletons::status;
use super::widget_skeletons::{action, card, column, heading, move_index, row, toggle};
use crate::agents::parts::Latest;
use gui::component::once;
use gui::component::{each, show};
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Callback, Key, NamedKey, Signal};
use gui::{Computed, Element};

/// Data for the widget.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TranslationCardSide {
    /// lang value.
    pub lang: String,
    /// name value.
    pub name: Option<String>,
}
impl TranslationCardSide {
    setters!(lang: String, name: Option<String>);
}

/// Data for the widget.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TranslationCardPair {
    /// source value.
    pub source: String,
    /// target value.
    pub target: String,
}
impl TranslationCardPair {
    setters!(source: String, target: String);
}
/// Options for this widget.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct TranslationCardProps {
    /// from setting.
    pub from: TranslationCardSide,
    /// to setting.
    pub to: TranslationCardSide,
    /// pairs setting.
    pub pairs: Vec<TranslationCardPair>,
    /// variants setting.
    pub variants: std::collections::BTreeMap<String, Vec<TranslationCardPair>>,
    /// tone setting.
    pub tone: Option<String>,
    /// default tone setting.
    pub default_tone: String,
    /// on tone change setting.
    pub on_tone_change: Option<Callback<String, ()>>,
    /// on swap setting.
    pub on_swap: Option<Callback<(), ()>>,
    /// on listen setting.
    pub on_listen: Option<Callback<(TranslationCardSide, String), ()>>,
    /// loading setting.
    pub loading: bool,
    /// swap label setting.
    pub swap_label: String,
    /// copy label setting.
    pub copy_label: String,
    /// loading label setting.
    pub loading_label: String,
}
impl Default for TranslationCardProps {
    fn default() -> Self {
        Self {
            from: Default::default(),
            to: Default::default(),
            pairs: Default::default(),
            variants: Default::default(),
            tone: Default::default(),
            default_tone: Default::default(),
            on_tone_change: None,
            on_swap: None,
            on_listen: None,
            loading: Default::default(),
            swap_label: "Swap languages".to_owned(),
            copy_label: "Copy translation".to_owned(),
            loading_label: "Translating".to_owned(),
        }
    }
}
impl TranslationCardProps {
    setters!(from: TranslationCardSide, to: TranslationCardSide, pairs: Vec<TranslationCardPair>, variants: std::collections::BTreeMap<String, Vec<TranslationCardPair>>, tone: Option<String>, default_tone: String, loading: bool, swap_label: String, copy_label: String, loading_label: String);
    /// Install the on tone change handler.
    #[must_use]
    pub fn on_tone_change(mut self, f: impl Fn(String) + 'static) -> Self {
        self.on_tone_change = Some(Callback::new(f));
        self
    }
    /// Install the on swap handler.
    #[must_use]
    pub fn on_swap(mut self, f: impl Fn() + 'static) -> Self {
        self.on_swap = Some(Callback::new(move |()| f()));
        self
    }
    /// Install the on listen handler.
    #[must_use]
    pub fn on_listen(mut self, f: impl Fn((TranslationCardSide, String)) + 'static) -> Self {
        self.on_listen = Some(Callback::new(f));
        self
    }
}

/// Build the translation card.
pub fn translation_card<M>(props: impl IntoValue<TranslationCardProps, M>) -> Element {
    let props = props.into_value();
    once::component(move || {
        let source = Latest::new(props.clone());
        let p = Computed::new(move || crate::read(&props));

        let tone = Signal::new(gui::untrack(|| p.with(|p| p.default_tone.clone())));
        let active = Signal::new(0_usize);
        let copy = crate::hooks::use_copy();
        let pairs = move || {
            p.with(|p| {
                p.variants
                    .get(p.tone.as_ref().unwrap_or(&tone.get()))
                    .unwrap_or(&p.pairs)
                    .clone()
            })
        };
        let phrases = move |target: bool| {
            row().child(each(
                move || (0..pairs().len()).collect::<Vec<_>>(),
                |i| *i,
                move |item| {
                    let i = item.key();
                    let focus = gui::FocusHandle::new();
                    let _focus = gui::watch(
                        move || focus.is_focused(),
                        move |focused, _| {
                            if *focused {
                                active.set(i);
                            }
                        },
                    );
                    toggle(
                        "translation-card-phrase",
                        move || {
                            pairs().get(i).map_or_else(String::new, |phrase| {
                                if target {
                                    phrase.target.clone()
                                } else {
                                    phrase.source.clone()
                                }
                            })
                        },
                        move || active.get() == i,
                        move || active.set(i),
                    )
                    .track_focus(focus)
                    .tab_stop(move || target && active.get().min(pairs().len().saturating_sub(1)) == i)
                    .aria_description(move || {
                        if target {
                            pairs().get(i).map_or_else(String::new, |p| p.source.clone())
                        } else {
                            String::new()
                        }
                    })
                    .on_hover(move |inside| {
                        if inside {
                            active.set(i);
                        }
                    })
                },
            ))
        };
        let listen = move |target: bool| {
            action(
                "translation-card-listen",
                move || {
                    p.with(|p| {
                        let side = if target { &p.to } else { &p.from };
                        format!("Listen in {}", side.name.as_ref().unwrap_or(&side.lang))
                    })
                },
                move || {
                    let (handler, side) =
                        source.now(|p| (p.on_listen.clone(), if target { p.to.clone() } else { p.from.clone() }));
                    if let Some(handler) = handler {
                        let words = pairs()
                            .into_iter()
                            .map(|pair| if target { pair.target } else { pair.source })
                            .collect::<String>();
                        let _ = handler.call((side, words));
                    }
                },
            )
        };

        card("translation-card")
            .on_key_down(move |event| {
                let previous = match event.key {
                    Key::Named(NamedKey::ArrowLeft) => true,
                    Key::Named(NamedKey::ArrowRight) => false,
                    _ => return false,
                };
                active.set(move_index(active.get_untracked(), pairs().len(), previous));
                true
            })
            .child(heading(move || {
                p.with(|p| p.from.name.as_ref().unwrap_or(&p.from.lang).clone())
            }))
            .child(phrases(false))
            .child(
                show(
                    move || p.with(|p| p.loading),
                    move || {
                        status("translation-card-loading", move || {
                            Some(p.with(|p| p.loading_label.clone()))
                        })
                    },
                )
                .or_else(move || {
                    column()
                        .child(heading(move || {
                            p.with(|p| p.to.name.as_ref().unwrap_or(&p.to.lang).clone())
                        }))
                        .child(phrases(true))
                        .child(
                            row()
                                .child(action(
                                    "translation-card-copy",
                                    move || {
                                        if copy.copied() {
                                            "Copied".into()
                                        } else {
                                            p.with(|p| p.copy_label.clone())
                                        }
                                    },
                                    move || {
                                        copy.copy(pairs().into_iter().map(|pair| pair.target).collect());
                                    },
                                ))
                                .child(show(move || p.with(|p| p.on_listen.is_some()), move || listen(true))),
                        )
                }),
            )
            .child(
                row()
                    .child(show(move || p.with(|p| p.on_listen.is_some()), move || listen(false)))
                    .child(show(
                        move || p.with(|p| p.on_swap.is_some()),
                        move || {
                            action(
                                "translation-card-swap",
                                move || p.with(|p| p.swap_label.clone()),
                                move || {
                                    if let Some(f) = source.now(|p| p.on_swap.clone()) {
                                        let _ = f.call(());
                                    }
                                },
                            )
                        },
                    ))
                    .child(each(
                        move || {
                            p.with(|p| {
                                if p.variants.len() > 1 {
                                    p.variants.keys().cloned().collect()
                                } else {
                                    vec![]
                                }
                            })
                        },
                        String::clone,
                        move |item| {
                            let key = item.key();
                            let selected = Signal::new(key.clone());
                            toggle(
                                "translation-card-tone",
                                move || item.item(),
                                move || p.with(|p| p.tone.clone()).unwrap_or_else(|| tone.get()) == selected.get(),
                                move || {
                                    if source.now(|p| p.tone.is_none()) {
                                        tone.set(key.clone());
                                    }
                                    if let Some(f) = source.now(|p| p.on_tone_change.clone()) {
                                        let _ = f.call(key.clone());
                                    }
                                },
                            )
                        },
                    )),
            )
            .into_element()
    })
    .into_element()
}
