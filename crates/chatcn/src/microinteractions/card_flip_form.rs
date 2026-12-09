//! Card flip form interaction.

use super::run_check::{button, column, note, pointer_motion, row};
use gui::component::once;
use gui::component::show;
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Computed, Element};
use gui::{InputType, Key, NamedKey, Signal, TextField, div, text_bound, text_input};
use std::time::Duration;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
/// Focus or presentation face of the payment card.
pub enum CardFlipField {
    /// Number on the front.
    Number,
    /// Expiry on the front.
    Expiry,
    /// Security code on the back.
    Cvc,
}
#[derive(Clone, Default, PartialEq, Eq)]
/// Card fields for a local payment tokenizer.
pub struct CardFlipValue {
    /// Digits from the card number field.
    pub number: String,
    /// Month and year, formatted as MM/YY.
    pub expiry: String,
    /// Security code.
    pub cvc: String,
}
fn normal_card(kind: CardFlipField, value: &str) -> String {
    let max = match kind {
        CardFlipField::Number => 19,
        CardFlipField::Expiry | CardFlipField::Cvc => 4,
    };
    let mut digits = super::matrix_code::digits(value, max);
    if kind == CardFlipField::Expiry && digits.len() > 2 {
        digits.insert(2, '/');
    }
    digits
}
fn valid_card(value: &CardFlipValue) -> bool {
    let digits = value.number.bytes();
    if !(12..=19).contains(&digits.len()) || !(3..=4).contains(&value.cvc.len()) {
        return false;
    }
    let sum = digits
        .rev()
        .enumerate()
        .map(|(i, d)| {
            let n = u32::from(d.saturating_sub(b'0'));
            if i % 2 == 0 {
                n
            } else if n >= 5 {
                n * 2 - 9
            } else {
                n * 2
            }
        })
        .sum::<u32>();
    value
        .expiry
        .split_once('/')
        .is_some_and(|(m, y)| m.parse::<u8>().is_ok_and(|m| (1..=12).contains(&m)) && y.len() == 2)
        && sum != 0
        && sum.is_multiple_of(10)
}

/// Configuration and current data.
#[non_exhaustive]
#[derive(Clone, PartialEq)]
pub struct CardFlipFormProps {
    /// value setting.
    pub value: Option<CardFlipValue>,
    /// on value change setting.
    pub on_value_change: Option<gui::Callback<CardFlipValue>>,
    /// field setting.
    pub field: Option<Option<CardFlipField>>,
    /// on field change setting.
    pub on_field_change: Option<gui::Callback<Option<CardFlipField>>>,
    /// submit label setting.
    pub submit_label: String,
    /// on submit setting.
    pub on_submit: Option<gui::Callback<CardFlipValue>>,
    /// issuer setting.
    pub issuer: String,
}
impl Default for CardFlipFormProps {
    fn default() -> Self {
        Self {
            value: Default::default(),
            on_value_change: None,
            field: Default::default(),
            on_field_change: None,
            submit_label: "Pay".into(),
            on_submit: None,
            issuer: "Card details".into(),
        }
    }
}
impl CardFlipFormProps {
    setters!(value: Option<CardFlipValue>, field: Option<Option<CardFlipField>>, submit_label: String, issuer: String);
    /// Install the on value change callback.
    #[must_use]
    pub fn on_value_change(mut self, f: impl Fn(CardFlipValue) + 'static) -> Self {
        self.on_value_change = Some(gui::Callback::new(f));
        self
    }
    /// Install the on field change callback.
    #[must_use]
    pub fn on_field_change(mut self, f: impl Fn(Option<CardFlipField>) + 'static) -> Self {
        self.on_field_change = Some(gui::Callback::new(f));
        self
    }
    /// Install the on submit callback.
    #[must_use]
    pub fn on_submit(mut self, f: impl Fn(CardFlipValue) + 'static) -> Self {
        self.on_submit = Some(gui::Callback::new(f));
        self
    }
}

/// Build the card flip form.
pub fn card_flip_form<M>(props: impl IntoValue<CardFlipFormProps, M>) -> Element {
    let props = props.into_value();
    once::component(move || {
        let source = crate::agents::parts::Latest::new(props.clone());
        let p = Computed::new(move || crate::read(&props));

        let c = crate::use_chatcn();
        let initial = gui::untrack(move || p.with(|p| p.value.clone().unwrap_or_default()));
        let number = TextField::new(normal_card(CardFlipField::Number, &initial.number));
        let expiry = TextField::new(normal_card(CardFlipField::Expiry, &initial.expiry));
        let cvc = TextField::new(normal_card(CardFlipField::Cvc, &initial.cvc));
        let selected = Signal::new(None::<CardFlipField>);
        let display = move || p.with(|p| p.field).unwrap_or_else(|| selected.get());
        let read = move || CardFlipValue {
            number: number.with_value(|v| normal_card(CardFlipField::Number, v)),
            expiry: expiry.with_value(|v| normal_card(CardFlipField::Expiry, v)),
            cvc: cvc.with_value(|v| normal_card(CardFlipField::Cvc, v)),
        };
        for (kind, field) in [
            (CardFlipField::Number, number),
            (CardFlipField::Expiry, expiry),
            (CardFlipField::Cvc, cvc),
        ] {
            let model = move || {
                p.with(|p| {
                    p.value.as_ref().map(|x| match kind {
                        CardFlipField::Number => x.number.clone(),
                        CardFlipField::Expiry => x.expiry.clone(),
                        CardFlipField::Cvc => x.cvc.clone(),
                    })
                })
            };
            super::password_decrypt::observe_field(
                field,
                model,
                move |text| normal_card(kind, text),
                move |_| {
                    if let Some(f) = source.now(|x| x.on_value_change.clone()) {
                        let _ = f.call(read());
                    }
                },
            );
            let _focus = gui::watch(
                move || field.focus.is_focused(),
                move |on, _| {
                    let next = if *on {
                        Some(kind)
                    } else if selected.get_untracked() == Some(kind) {
                        None
                    } else {
                        return;
                    };
                    selected.set(next);
                    if let Some(f) = source.now(|x| x.on_field_change.clone()) {
                        let _ = f.call(next);
                    }
                },
            );
        }
        let network = move || {
            number.with_value(|number| match number.as_bytes().first() {
                Some(b'4') => 1,
                Some(b'5') => 2,
                Some(b'3') => 3,
                _ => 0,
            })
        };
        let back = move || display() == Some(CardFlipField::Cvc);
        let (at, tick) = super::run_check::phase(back, Duration::from_millis(820), |_, _| true);
        let turn = move || {
            at.get().filter(|_| !crate::motion::reduced()).map_or(1.0, |at| {
                (tick.get().saturating_sub(at).as_secs_f32() / 0.82).clamp(0.0, 1.0)
            })
        };
        let face = move || if turn() < 0.5 { !back() } else { back() };
        let complete = move || valid_card(&read());
        let guard = crate::evals::scores_parts::OnePress::new(read);
        let submit = move || {
            let value = read();
            if valid_card(&value)
                && let Some(f) = source.now(|p| p.on_submit.clone())
                && guard.take()
            {
                let _ = f.call(value);
            }
        };
        let field = move |name, label, editor: TextField, mode| {
            text_input(&editor)
                .named(name)
                .aria_label(label)
                .input_type(mode)
                .height(36.0)
                .padding_x(8.0)
                .border(1.0)
                .border_color(move || {
                    if editor.focus.is_focused() {
                        c.get().accent
                    } else {
                        c.get().border
                    }
                })
                .background(move || c.get().card)
                .radius(move || c.get().radius.md)
                .on_key_down(move |e| {
                    if e.key == Key::Named(NamedKey::Enter)
                        && !e.repeat
                        && editor.edit.with_untracked(|edit| edit.preedit().is_none())
                    {
                        submit();
                        true
                    } else {
                        false
                    }
                })
        };
        column()
            .named("card-flip-form")
            .child(
                div()
                    .height(142.0)
                    .aria_hidden(true)
                    .inert(true)
                    .display(Display::Flex)
                    .justify_content(Justify::Center)
                    .child(
                        column()
                            .width(move || pct((std::f32::consts::PI * turn()).cos().abs().max(0.06) * 100.0))
                            .height(142.0)
                            .radius(move || c.get().radius.lg)
                            .padding(12.0)
                            .overflow(Overflow::Hidden)
                            .background(move || match network() {
                                1 => c.get().status.blue.bg,
                                2 => c.get().status.green.bg,
                                3 => c.get().status.amber.bg,
                                _ => c.get().inset,
                            })
                            .transition(move || {
                                if pointer_motion() {
                                    Properties::COLORS
                                } else {
                                    Properties::NONE
                                }
                            })
                            .duration_ms(760.0)
                            .child(text_bound(move || p.with(|p| p.issuer.clone())).font_weight(650))
                            .child(show(face, move || {
                                column()
                                    .gap(3.0)
                                    .child(div().height(20.0).background(move || c.get().fill_active))
                                    .child(note(move || {
                                        if cvc.with_value(str::is_empty) {
                                            "Security code".into()
                                        } else {
                                            "Security code · •••".into()
                                        }
                                    }))
                            }))
                            .child(show(
                                move || !face(),
                                move || {
                                    column()
                                        .gap(5.0)
                                        .child(
                                            text_bound(move || {
                                                number.with_value(|text| {
                                                    let tail = text
                                                        .chars()
                                                        .rev()
                                                        .take(4)
                                                        .collect::<Vec<_>>()
                                                        .into_iter()
                                                        .rev()
                                                        .collect::<String>();
                                                    if tail.is_empty() {
                                                        "••••  ••••  ••••  ••••".into()
                                                    } else {
                                                        format!("••••  ••••  ••••  {tail}")
                                                    }
                                                })
                                            })
                                            .font_family(c.mono()),
                                        )
                                        .child(note(move || {
                                            expiry.with_value(|s| {
                                                if s.is_empty() { "Expires".into() } else { s.to_owned() }
                                            })
                                        }))
                                },
                            )),
                    ),
            )
            .child(note(|| "Card number".into()))
            .child(field("card-flip-number", "Card number", number, InputType::Text))
            .child(
                row()
                    .child(
                        column().flex_grow(1.0).gap(4.0).child(note(|| "Expiry".into())).child(
                            field("card-flip-expiry", "Expiry month and year", expiry, InputType::Text)
                                .placeholder("MM/YY".to_owned()),
                        ),
                    )
                    .child(
                        column()
                            .flex_grow(1.0)
                            .gap(4.0)
                            .child(note(|| "Security code".into()))
                            .child(field("card-flip-cvc", "Security code", cvc, InputType::Password)),
                    ),
            )
            .child(
                button("card-flip-submit", move || p.with(|p| p.submit_label.clone()), submit)
                    .unavailable(move || !complete() || guard.held() || p.with(|p| p.on_submit.is_none())),
            )
            .into_element()
    })
    .into_element()
}
