//! Rate pairs and undo a choice without rating the same pair twice.

use super::studio_parts::{action, card, character, col, finite, picture, row};
use super::studio_parts::{handler, reactive};
use crate::read;
use gui::component::once::component;
use gui::component::show;
use gui::prelude::*;
use gui::value::Value;
use gui::{Callback, Element};
use gui::{Computed, Key, NamedKey, Role, Signal, text_bound};

/// A comparison image.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PreferenceImage {
    /// Decoded image if it loaded.
    pub image: Option<gui::ImageSource>,
    /// Image description.
    pub alt: String,
}
/// A pair in the rating session.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PreferencePairItem {
    /// Stable id.
    pub id: String,
    /// First image.
    pub a: PreferenceImage,
    /// Second image.
    pub b: PreferenceImage,
    /// Optional generation prompt.
    pub prompt: Option<String>,
}
/// Response to a pair.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PreferenceChoice {
    /// First image.
    A,
    /// Second image.
    B,
    /// Images are equally good.
    Tie,
    /// No rating.
    Skip,
}
/// Where shortcuts are dispatched.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PreferenceHotkeys {
    /// Only from this surface.
    #[default]
    Scoped,
    /// At window level.
    Global,
    /// Disable shortcuts.
    Off,
}
/// Configuration for preference pair.
#[non_exhaustive]
#[derive(Clone)]
pub struct PreferencePairProps {
    /// Pairs in session order.
    pub pairs: Value<Vec<PreferencePairItem>>,
    /// Report each choice.
    pub on_choose: Option<Callback<(PreferenceChoice, PreferencePairItem)>>,
    /// Report the choice taken back.
    pub on_undo: Option<Callback<(PreferenceChoice, PreferencePairItem)>>,
    /// Ratings preceding this session.
    pub rated: Value<usize>,
    /// Ratings required for a profile.
    pub goal: Value<usize>,
    /// Awaiting more pairs.
    pub loading: Value<bool>,
    /// Fetch more pairs.
    pub on_load_more: Option<Callback<()>>,
    /// Open the preference profile.
    pub on_profile_open: Option<Callback<()>>,
    /// Image width over height.
    pub aspect: Value<f32>,
    /// Session heading.
    pub question: Value<String>,
    /// Shortcut scope.
    pub hotkeys: Value<PreferenceHotkeys>,
    /// Disable choices.
    pub disabled: Value<bool>,
}

impl Default for PreferencePairProps {
    fn default() -> Self {
        Self {
            pairs: Value::Fixed(Vec::new()),
            on_choose: None,
            on_undo: None,
            rated: Value::Fixed(0),
            goal: Value::Fixed(40),
            loading: Value::Fixed(false),
            on_load_more: None,
            on_profile_open: None,
            aspect: Value::Fixed(0.8),
            question: Value::Fixed("Which image do you prefer?".into()),
            hotkeys: Value::Fixed(PreferenceHotkeys::Scoped),
            disabled: Value::Fixed(false),
        }
    }
}

impl PreferencePairProps {
    reactive!(pairs: Vec<PreferencePairItem>, rated: usize, goal: usize, loading: bool, aspect: f32, question: String, hotkeys: PreferenceHotkeys, disabled: bool);
    handler!(on_choose: (PreferenceChoice, PreferencePairItem), on_undo: (PreferenceChoice, PreferencePairItem), on_load_more: (), on_profile_open: ());
}

/// Rate pairs and undo a choice without rating the same pair twice.
pub fn preference_pair(props: PreferencePairProps) -> Element {
    component(move || {
        let history = Signal::new(Vec::<(PreferenceChoice, PreferencePairItem)>::new());
        let pairs = props.pairs;
        let next = Computed::new(move || {
            let rated = history.get();
            read(&pairs)
                .into_iter()
                .find(|p| !rated.iter().any(|(_, past)| past.id == p.id))
        });
        let disabled = props.disabled;
        let available = disabled.clone();
        let undo_available = disabled.clone();
        let choose = Callback::new(move |choice| {
            if read(&disabled) {
                return;
            }
            if let Some(pair) = next.get_untracked() {
                if (choice == PreferenceChoice::A && pair.a.image.is_none())
                    || (choice == PreferenceChoice::B && pair.b.image.is_none())
                    || (choice == PreferenceChoice::Tie && (pair.a.image.is_none() || pair.b.image.is_none()))
                {
                    return;
                }
                history.update(|h| h.push((choice, pair.clone())));
                if let Some(f) = &props.on_choose {
                    f.call((choice, pair));
                }
            }
        });
        let undo = move || {
            if read(&undo_available) {
                return;
            }
            let last = history.with_untracked(|h| h.last().cloned());
            if let Some(last) = last {
                history.update(|h| {
                    h.pop();
                });
                if let Some(f) = &props.on_undo {
                    f.call(last);
                }
            }
        };
        let undo_key = undo.clone();
        let keys = choose.clone();
        let scope = props.hotkeys;
        let global = scope.clone();
        let run_key = move |e: &gui::KeyEvent| {
            if e.repeat || e.modifiers.primary() || e.modifiers.alt {
                return false;
            }
            let choice = if character(e, "1") {
                PreferenceChoice::A
            } else if character(e, "2") {
                PreferenceChoice::B
            } else if character(e, "t") {
                PreferenceChoice::Tie
            } else if character(e, "s") {
                PreferenceChoice::Skip
            } else if character(e, "z") || e.key == Key::Named(NamedKey::Backspace) {
                undo_key();
                return true;
            } else {
                return false;
            };
            keys.call(choice);
            true
        };
        let window_key = run_key.clone();
        card()
            .named("preference-pair")
            .focusable()
            .on_key_down(move |e| read(&scope) == PreferenceHotkeys::Scoped && run_key(e))
            .on_window_key(move |e| read(&global) == PreferenceHotkeys::Global && window_key(e))
            .child(text_bound(move || read(&props.question)).font_weight(600))
            .child(
                text_bound(move || {
                    let rated = history.with(|h| h.iter().filter(|(c, _)| *c != PreferenceChoice::Skip).count());
                    format!(
                        "{} of {} ratings",
                        read(&props.rated).saturating_add(rated),
                        read(&props.goal)
                    )
                })
                .role(Role::ProgressIndicator),
            )
            .child(show(
                move || next.with(Option::is_some),
                move || {
                    let options = choose.clone();
                    let art = available.clone();
                    let aspect = props.aspect.clone();
                    let tiles = [PreferenceChoice::A, PreferenceChoice::B].map(move |choice| {
                        let choose = options.clone();
                        let disabled = art.clone();
                        let aspect = aspect.clone();
                        let image = move || {
                            next.with(|p| {
                                p.as_ref().and_then(|p| {
                                    if choice == PreferenceChoice::A {
                                        p.a.image.clone()
                                    } else {
                                        p.b.image.clone()
                                    }
                                })
                            })
                        };
                        let label = move || {
                            next.with(|p| {
                                p.as_ref().map_or_else(String::new, |p| {
                                    if choice == PreferenceChoice::A {
                                        p.a.alt.clone()
                                    } else {
                                        p.b.alt.clone()
                                    }
                                })
                            })
                        };
                        let (name, caption) = if choice == PreferenceChoice::A {
                            ("preference-pair-a", "1, prefer this image")
                        } else {
                            ("preference-pair-b", "2, prefer this image")
                        };
                        action(name, caption, move || {
                            choose.call(choice);
                        })
                        .flex_grow(1.0)
                        .flex_direction(FlexDirection::Column)
                        .aria_description(label)
                        .disabled(move || read(&disabled) || image().is_none())
                        .child(
                            col(0.0)
                                .width(move || finite(read(&aspect), 0.35, 2.0, 0.8) * 148.0)
                                .child(picture(image, label, 148.0)),
                        )
                    });
                    let tie = choose.clone();
                    let skip = choose.clone();
                    col(8.0)
                        .child(row(8.0).children(tiles))
                        .child(text_bound(move || {
                            next.with(|p| p.as_ref().and_then(|p| p.prompt.clone()).unwrap_or_default())
                        }))
                        .child(
                            row(6.0)
                                .child(action("preference-pair-tie", "Tie", move || {
                                    tie.call(PreferenceChoice::Tie);
                                }))
                                .child(action("preference-pair-skip", "Skip", move || {
                                    skip.call(PreferenceChoice::Skip);
                                })),
                        )
                },
            ))
            .child(show(
                move || next.with(Option::is_none),
                move || {
                    let loading = props.loading.clone();
                    col(6.0)
                        .child(
                            text_bound(move || {
                                if read(&loading) {
                                    "Loading pairs…".into()
                                } else {
                                    "No pairs left".into()
                                }
                            })
                            .role(Role::Status),
                        )
                        .children(props.on_load_more.clone().into_iter().map(|f| {
                            action("preference-pair-load", "Load more", move || {
                                f.call(());
                            })
                        }))
                        .children(props.on_profile_open.clone().into_iter().map(|f| {
                            action("preference-pair-profile", "View profile", move || {
                                f.call(());
                            })
                        }))
                },
            ))
            .child(action("preference-pair-undo", "Undo", undo).disabled(move || history.with(Vec::is_empty)))
    })
    .into_element()
}
