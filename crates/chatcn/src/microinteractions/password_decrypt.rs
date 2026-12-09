//! Password decrypt interaction.

use super::run_check::{button, column, note, pointer_motion, row, toggled};
use gui::component::once;
use gui::component::{each, show};
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Computed, Element};
use gui::{InputType, Role, Signal, TextField, div, text_bound, text_input};
use std::time::Duration;

fn password_score(value: &str) -> u8 {
    let mut classes = [false; 4];
    for ch in value.chars() {
        let [lower, upper, digit, other] = &mut classes;
        if ch.is_lowercase() {
            *lower = true;
        } else if ch.is_uppercase() {
            *upper = true;
        } else if ch.is_numeric() {
            *digit = true;
        } else {
            *other = true;
        }
    }
    let variety = classes.into_iter().filter(|x| *x).count();
    match (value.chars().count(), variety) {
        (12.., 3..) | (18.., 2..) => 2,
        (8.., 2..) | (12.., _) => 1,
        _ => 0,
    }
}
/// Provide observe field handling for this component.
pub(super) fn observe_field(
    field: TextField,
    value: impl Fn() -> Option<String> + Copy + 'static,
    normalize: impl Fn(&str) -> String + Copy + 'static,
    changed: impl Fn(String) + 'static,
) {
    let applied = Signal::new(None::<String>);
    let _model = gui::watch(value, move |next, _| {
        if let Some(next) = next {
            let next = normalize(next);
            if field.with_value(|s| s != next) {
                applied.set(Some(next.clone()));
                field.set_text(next);
            }
        }
    });
    let _edits = gui::watch(
        move || field.text(),
        move |next, _| {
            let canonical = normalize(next);
            if canonical != *next {
                field.set_text(canonical);
                return;
            }
            if applied.get_untracked().as_ref() == Some(&canonical) {
                applied.set(None);
            } else {
                applied.set(None);
                changed(canonical.clone());
                if field.is_alive()
                    && let Some(controlled) = value().map(|v| normalize(&v))
                    && controlled != canonical
                {
                    applied.set(Some(controlled.clone()));
                    field.set_text(controlled);
                }
            }
        },
    );
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
/// Password autofill hint for host adapters.
pub enum PasswordAutocomplete {
    /// Current password.
    Current,
    /// A new password.
    New,
}

/// Configuration and current data.
#[non_exhaustive]
#[derive(Clone, PartialEq)]
pub struct PasswordDecryptProps {
    /// value setting.
    pub value: Option<String>,
    /// default value setting.
    pub default_value: String,
    /// on value change setting.
    pub on_value_change: Option<gui::Callback<String>>,
    /// label setting.
    pub label: String,
    /// strength setting.
    pub strength: bool,
    /// revealed setting.
    pub revealed: Option<bool>,
    /// on revealed change setting.
    pub on_revealed_change: Option<gui::Callback<bool>>,
    /// input name setting.
    pub input_name: String,
    /// required setting.
    pub required: bool,
    /// auto complete setting.
    pub auto_complete: Option<PasswordAutocomplete>,
}
impl Default for PasswordDecryptProps {
    fn default() -> Self {
        Self {
            value: Default::default(),
            default_value: "".into(),
            on_value_change: None,
            label: "Password".into(),
            strength: true,
            revealed: Default::default(),
            on_revealed_change: None,
            input_name: "".into(),
            required: Default::default(),
            auto_complete: Default::default(),
        }
    }
}
impl PasswordDecryptProps {
    setters!(value: Option<String>, default_value: String, label: String, strength: bool, revealed: Option<bool>, input_name: String, required: bool, auto_complete: Option<PasswordAutocomplete>);
    /// Install the on value change callback.
    #[must_use]
    pub fn on_value_change(mut self, f: impl Fn(String) + 'static) -> Self {
        self.on_value_change = Some(gui::Callback::new(f));
        self
    }
    /// Install the on revealed change callback.
    #[must_use]
    pub fn on_revealed_change(mut self, f: impl Fn(bool) + 'static) -> Self {
        self.on_revealed_change = Some(gui::Callback::new(f));
        self
    }
}

/// Build the password decrypt.
pub fn password_decrypt<M>(props: impl IntoValue<PasswordDecryptProps, M>) -> Element {
    let props = props.into_value();
    once::component(move || {
        let source = crate::agents::parts::Latest::new(props.clone());
        let p = Computed::new(move || crate::read(&props));

        let c = crate::use_chatcn();
        let field = TextField::new(gui::untrack(move || {
            p.with(|x| x.value.clone().unwrap_or_else(|| x.default_value.clone()))
        }));
        observe_field(
            field,
            move || p.with(|x| x.value.clone()),
            str::to_owned,
            move |value| {
                if let Some(f) = source.now(|x| x.on_value_change.clone()) {
                    let _ = f.call(value);
                }
            },
        );
        let own = Signal::new(false);
        let reveal = move || p.with(|x| x.revealed).unwrap_or_else(|| own.get());
        let (at, tick) = super::run_check::phase(reveal, Duration::from_millis(420), |_, _| true);
        let wave = move || {
            at.get().filter(|_| !crate::motion::reduced()).map_or(1.0, |t| {
                (tick.get().saturating_sub(t).as_secs_f32() / 0.42).clamp(0.0, 1.0)
            })
        };
        let rating = Computed::new(move || field.with_value(password_score));
        let status = move || {
            match rating.get() {
                0 => "Weak",
                1 => "Good",
                _ => "Strong",
            }
            .to_owned()
        };
        let region = gui::NodeRef::new();
        let guard = crate::evals::scores_parts::OnePress::new(reveal);
        column()
            .named("password-decrypt")
            .child(text_bound(move || p.with(|x| x.label.clone())).font_weight(650))
            .child(
                row()
                    .child(
                        div()
                            .position(Position::Relative)
                            .flex_grow(1.0)
                            .child(
                                text_input(&field)
                                    .named("password-decrypt-input")
                                    .aria_label(move || p.with(|x| x.label.clone()))
                                    .aria_required(move || p.with(|x| x.required))
                                    .described_by(region)
                                    .aria_description(move || {
                                        p.with(|p| match p.auto_complete {
                                            Some(PasswordAutocomplete::Current) => "Current password".to_owned(),
                                            Some(PasswordAutocomplete::New) => "New password".to_owned(),
                                            None => p.input_name.clone(),
                                        })
                                    })
                                    .input_type(move || if reveal() { InputType::Text } else { InputType::Password })
                                    .font_family(c.mono())
                                    .flex_grow(1.0)
                                    .height(38.0)
                                    .padding_x(8.0)
                                    .border(1.0)
                                    .border_color(move || {
                                        if field.focus.is_focused() {
                                            c.get().accent
                                        } else {
                                            c.get().border
                                        }
                                    })
                                    .radius(move || c.get().radius.md)
                                    .background(move || c.get().card)
                                    .text_color(move || {
                                        if reveal() && wave() < 1.0 && pointer_motion() {
                                            c.get().fg.opacity(0.0)
                                        } else {
                                            c.get().fg
                                        }
                                    }),
                            )
                            .child(show(
                                move || reveal() && wave() < 1.0 && pointer_motion(),
                                move || {
                                    text_bound(move || {
                                        let t = wave();
                                        field.with_value(|secret| {
                                            secret
                                                .chars()
                                                .enumerate()
                                                .map(|(i, ch)| {
                                                    let ratio = crate::generative_ui::parts::fcount(i)
                                                        / crate::generative_ui::parts::fcount(
                                                            secret.chars().count().max(1),
                                                        );
                                                    if ratio < t {
                                                        ch
                                                    } else if ch.is_whitespace() {
                                                        ch
                                                    } else {
                                                        '·'
                                                    }
                                                })
                                                .collect()
                                        })
                                    })
                                    .font_family(c.mono())
                                    .aria_hidden(true)
                                    .inert(true)
                                    .position(Position::Absolute)
                                    .left(8.0)
                                    .top(8.0)
                                },
                            )),
                    )
                    .child(
                        button(
                            "password-decrypt-toggle",
                            move || if reveal() { "Hide".into() } else { "Show".into() },
                            move || {
                                let next = !reveal();
                                let (controlled, callback) =
                                    source.now(|x| (x.revealed.is_some(), x.on_revealed_change.clone()));
                                guard.run(|| {
                                    if !controlled {
                                        own.set(next);
                                    }
                                    if let Some(f) = callback {
                                        let _ = f.call(next);
                                    }
                                });
                            },
                        )
                        .aria_pressed(move || toggled(reveal()))
                        .unavailable(move || p.with(|x| x.revealed.is_some() && x.on_revealed_change.is_none())),
                    ),
            )
            .child(show(
                move || p.with(|x| x.strength),
                move || {
                    column()
                        .node_ref(region)
                        .gap(4.0)
                        .child(row().aria_hidden(true).child(each(
                            || vec![0_u8, 1, 2],
                            |x| *x,
                            move |seg| {
                                let rank = seg.key();
                                div()
                                    .height(5.0)
                                    .flex_grow(1.0)
                                    .radius(2.0)
                                    .background(move || {
                                        if rank > rating.get() {
                                            c.get().inset
                                        } else {
                                            match rating.get() {
                                                0 => c.get().status.red.fg,
                                                1 => c.get().status.amber.fg,
                                                _ => c.get().status.green.fg,
                                            }
                                        }
                                    })
                                    .transition(move || {
                                        if pointer_motion() {
                                            Properties::COLORS
                                        } else {
                                            Properties::NONE
                                        }
                                    })
                                    .duration_ms(240.0)
                            },
                        )))
                        .child(
                            note(status)
                                .named("password-decrypt-strength")
                                .role(Role::Status)
                                .aria_live(gui::Live::Polite),
                        )
                },
            ))
            .into_element()
    })
    .into_element()
}
