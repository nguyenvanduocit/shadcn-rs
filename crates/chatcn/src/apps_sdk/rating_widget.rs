//! Rating widget for an app response.

use super::widget_skeletons::{action, card, column, heading, line, row, toggle};
use crate::agents::parts::Latest;
use gui::Role;
use gui::component::once;
use gui::component::{each, show};
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Callback, Key, NamedKey, Signal};
use gui::{Computed, Element};

/// Data for the widget.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RatingWidgetAnswer {
    /// value value.
    pub value: u8,
    /// tags value.
    pub tags: Vec<String>,
    /// comment value.
    pub comment: String,
}
impl RatingWidgetAnswer {
    setters!(value: u8, tags: Vec<String>, comment: String);
}
/// Options for this widget.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct RatingWidgetProps {
    /// kind setting.
    pub kind: RatingWidgetKind,
    /// title setting.
    pub title: String,
    /// meta setting.
    pub meta: Vec<String>,
    /// question setting.
    pub question: String,
    /// tags setting.
    pub tags: Vec<String>,
    /// tags by value setting.
    pub tags_by_value: std::collections::BTreeMap<u8, Vec<String>>,
    /// comment setting.
    pub comment: bool,
    /// default value setting.
    pub default_value: Option<u8>,
    /// default submitted setting.
    pub default_submitted: bool,
    /// on submit setting.
    pub on_submit: Option<Callback<RatingWidgetAnswer, ()>>,
    /// submit label setting.
    pub submit_label: String,
    /// change label setting.
    pub change_label: String,
    /// thanks label setting.
    pub thanks_label: String,
    /// star labels setting.
    pub star_labels: [String; 5],
}
impl Default for RatingWidgetProps {
    fn default() -> Self {
        Self {
            kind: Default::default(),
            title: "Feedback".to_owned(),
            meta: Default::default(),
            question: "How was it?".to_owned(),
            tags: Default::default(),
            tags_by_value: Default::default(),
            comment: true,
            default_value: Default::default(),
            default_submitted: Default::default(),
            on_submit: None,
            submit_label: "Send rating".to_owned(),
            change_label: "Change rating".to_owned(),
            thanks_label: "Thanks for your feedback".to_owned(),
            star_labels: [
                "Poor".into(),
                "Fair".into(),
                "Good".into(),
                "Very good".into(),
                "Excellent".into(),
            ],
        }
    }
}
impl RatingWidgetProps {
    setters!(kind: RatingWidgetKind, title: String, meta: Vec<String>, question: String, tags: Vec<String>, tags_by_value: std::collections::BTreeMap<u8, Vec<String>>, comment: bool, default_value: Option<u8>, default_submitted: bool, submit_label: String, change_label: String, thanks_label: String, star_labels: [String; 5]);
    /// Install the on submit handler.
    #[must_use]
    pub fn on_submit(mut self, f: impl Fn(RatingWidgetAnswer) + 'static) -> Self {
        self.on_submit = Some(Callback::new(f));
        self
    }
}

/// The rating scale.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RatingWidgetKind {
    /// Five stars.
    #[default]
    Stars,
    /// Zero to ten.
    Scale,
}

/// Build the rating widget.
pub fn rating_widget<M>(props: impl IntoValue<RatingWidgetProps, M>) -> Element {
    let props = props.into_value();
    once::component(move || {
        let source = Latest::new(props.clone());
        let p = Computed::new(move || crate::read(&props));

        let value = Signal::new(gui::untrack(|| p.with(|p| p.default_value)));
        let sent = Signal::new(gui::untrack(|| p.with(|p| p.default_submitted)));
        let reasons = Signal::new(Vec::<String>::new());
        let comment = Signal::new(String::new());
        let hover = Signal::new(None::<u8>);
        let limits = move || {
            if p.with(|p| p.kind == RatingWidgetKind::Scale) {
                (0, 10)
            } else {
                (1, 5)
            }
        };
        let selected = move || {
            value.get().filter(|v| {
                let (min, max) = limits();
                (min..=max).contains(v)
            })
        };
        let available = move || {
            p.with(|p| selected().map_or_else(Vec::new, |v| p.tags_by_value.get(&v).unwrap_or(&p.tags).clone()))
        };
        let pick = move |v| {
            if sent.get_untracked() {
                return;
            }
            value.set(Some(v));
            let tags = available();
            reasons.set(
                reasons
                    .get_untracked()
                    .into_iter()
                    .filter(|s| tags.contains(s))
                    .collect(),
            );
        };
        let words = move |v: u8| {
            p.with(|p| {
                if p.kind == RatingWidgetKind::Stars {
                    p.star_labels
                        .get(usize::from(v.saturating_sub(1)))
                        .map_or_else(|| v.to_string(), |s| format!("{v} ★ {s}"))
                } else {
                    v.to_string()
                }
            })
        };
        let submit = move || {
            if sent.get_untracked() {
                return;
            }
            if let Some(value) = selected() {
                let tags = available();
                let answer = RatingWidgetAnswer {
                    value,
                    tags: reasons
                        .get_untracked()
                        .into_iter()
                        .filter(|t| tags.contains(t))
                        .collect(),
                    comment: if p.with(|p| p.comment) {
                        comment.get_untracked()
                    } else {
                        String::new()
                    },
                };
                sent.set(true);
                if let Some(f) = source.now(|p| p.on_submit.clone()) {
                    let _ = f.call(answer);
                }
            }
        };
        card("rating-widget")
            .child(heading(move || p.with(|p| p.title.clone())))
            .child(line(move || p.with(|p| p.meta.join(" · "))))
            .child(
                show(
                    move || sent.get(),
                    move || {
                        column()
                            .child(crate::agents::parts::announcer("rating-widget-sent", move || {
                                Some(p.with(|p| p.thanks_label.clone()))
                            }))
                            .child(line(move || selected().map_or_else(String::new, words)))
                            .child(line(move || reasons.get().join(" · ")))
                            .child(action(
                                "rating-widget-change",
                                move || p.with(|p| p.change_label.clone()),
                                move || sent.set(false),
                            ))
                    },
                )
                .or_else(move || {
                    column()
                        .child(line(move || p.with(|p| p.question.clone())))
                        .child(
                            row()
                                .role(Role::RadioGroup)
                                .on_key_down(move |event| {
                                    let (min, max) = limits();
                                    let current = selected().unwrap_or(min);
                                    let next =
                                        match event.key {
                                            Key::Named(NamedKey::ArrowRight | NamedKey::ArrowDown) => {
                                                if current >= max { min } else { current.saturating_add(1) }
                                            }
                                            Key::Named(NamedKey::ArrowLeft | NamedKey::ArrowUp) => {
                                                if current <= min {
                                                    max
                                                } else {
                                                    current.saturating_sub(1)
                                                }
                                            }
                                            _ => return false,
                                        };
                                    pick(next);
                                    true
                                })
                                .child(each(
                                    move || {
                                        let (min, max) = limits();
                                        (min..=max).collect::<Vec<_>>()
                                    },
                                    |v| *v,
                                    move |item| {
                                        let v = item.key();
                                        let picked = move || selected().unwrap_or_else(|| limits().0) == v;
                                        let focus = gui::FocusHandle::new();
                                        let _watch = gui::watch(
                                            move || selected() == Some(v),
                                            move |on, _| {
                                                if *on {
                                                    focus.focus();
                                                }
                                            },
                                        );
                                        toggle(
                                            "rating-widget-value",
                                            move || words(v),
                                            move || selected() == Some(v),
                                            move || pick(v),
                                        )
                                        .role(Role::RadioButton)
                                        .track_focus(focus)
                                        .tab_stop(picked)
                                        .aria_checked(move || {
                                            Some(if selected() == Some(v) {
                                                gui::Toggled::True
                                            } else {
                                                gui::Toggled::False
                                            })
                                        })
                                        .on_hover(move |inside| hover.set(inside.then_some(v)))
                                    },
                                )),
                        )
                        .child(line(move || {
                            hover.get().or_else(selected).map_or_else(String::new, words)
                        }))
                        .child(row().child(each(available, String::clone, move |item| {
                            let key = item.key();
                            let active = Signal::new(key.clone());
                            toggle(
                                "rating-widget-reason",
                                move || item.item(),
                                move || reasons.with(|r| r.contains(&active.get())),
                                move || {
                                    let mut current = reasons.get_untracked();
                                    if !current.contains(&key) {
                                        current.push(key.clone());
                                    } else {
                                        current.retain(|t| t != &key);
                                    }
                                    reasons.set(current);
                                },
                            )
                        })))
                        .child(show(
                            move || selected().is_some() && p.with(|p| p.comment),
                            move || shadcn::textarea().named("rating-widget-comment").model(comment),
                        ))
                        .child(
                            action(
                                "rating-widget-submit",
                                move || p.with(|p| p.submit_label.clone()),
                                submit,
                            )
                            .disabled(move || selected().is_none()),
                        )
                }),
            )
            .into_element()
    })
    .into_element()
}
