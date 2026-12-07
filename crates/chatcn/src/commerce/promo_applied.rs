//! Promo applied: before a code is in, a field plus the codes the agent found, each with what it saves and one
//! Apply. Applied, a ticket: the code on a stub with a perforated edge and two notches, the description and terms,
//! the saving, and You pay with the new total rolling in against the struck old one. A code whose minimum spend is
//! above the subtotal stays pending and says exactly how much more to add.

use gui::component::{dynamic_view, once, show};
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{
    Callback, Computed, Div, Element, Icon, NamedKey, Role, Signal, TextField, div, icon, text_bound, text_input,
};
use shadcn::{ButtonSize, ButtonVariant, button};

use super::parts::{
    Answer, Latest, Mark, OnePress, Pending, Sketch, col, error_line, format_price, meter, rise, rolling, row, sketch,
};
use crate::theme::{ChatcnHandle, use_chatcn};

/// A promo code and what it does.
#[derive(Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub struct Promo {
    /// The code.
    pub code: String,
    /// What it does: "15% off outdoor gear".
    pub description: String,
    /// What it saves on this order.
    pub savings: f64,
    /// When it ends, as written.
    pub ends: Option<String>,
    /// What it covers: "Full-price items only".
    pub scope: Option<String>,
    /// The order total it needs.
    pub min_spend: Option<f64>,
}

impl Promo {
    /// `code`, `description`, saving `savings`.
    #[must_use]
    pub fn new(code: impl Into<String>, description: impl Into<String>, savings: f64) -> Self {
        Self {
            code: code.into(),
            description: description.into(),
            savings,
            ..Self::default()
        }
    }

    setters!(ends: Option<String>, scope: Option<String>, min_spend: Option<f64>);

    /// What is left to spend before it applies, on `subtotal`.
    #[must_use]
    pub fn short_by(&self, subtotal: f64) -> Option<f64> {
        self.min_spend.map(|m| m - subtotal).filter(|left| *left > 0.005)
    }
}

/// Every string the card writes or announces.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct PromoAppliedLabels {
    /// "Promo code".
    pub field: String,
    /// "Apply".
    pub apply: String,
    /// "Found for this order".
    pub found: String,
    /// "Saves".
    pub saves: String,
    /// "Applied".
    pub applied: String,
    /// "Pending".
    pub pending: String,
    /// "Remove".
    pub remove: String,
    /// "You pay".
    pub you_pay: String,
    /// "Was".
    pub was: String,
    /// "Ends".
    pub ends: String,
    /// "Add" (… $12.00 more to use this code).
    pub add: String,
    /// "more to use this code".
    pub more_to_use: String,
    /// "Type a code".
    pub empty: String,
    /// "That code didn't work."
    pub failed: String,
}

impl Default for PromoAppliedLabels {
    fn default() -> Self {
        let s = |x: &str| x.to_owned();
        Self {
            field: s("Promo code"),
            apply: s("Apply"),
            found: s("Found for this order"),
            saves: s("Saves"),
            applied: s("Applied"),
            pending: s("Pending"),
            remove: s("Remove"),
            you_pay: s("You pay"),
            was: s("Was"),
            ends: s("Ends"),
            add: s("Add"),
            more_to_use: s("more to use this code"),
            empty: s("Type a code"),
            failed: s("That code didn't work."),
        }
    }
}

/// A promo card.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct PromoAppliedProps {
    /// The order total before any code.
    pub subtotal: f64,
    /// The applied code; controlled when `on_promo_change` is set.
    pub promo: Option<Promo>,
    /// The code applied to start with, uncontrolled.
    pub default_promo: Option<Promo>,
    /// The applied code changed.
    pub on_promo_change: Option<Callback<Option<Promo>>>,
    /// Codes found for this order.
    pub suggestions: Vec<Promo>,
    /// Check a typed or found code: answer with the promo, or fail with what is wrong.
    pub on_apply: Option<Callback<(String, Answer<Promo>)>>,
    /// The stub's remove button.
    pub on_remove: Option<Callback<String>>,
    /// The field's first text.
    pub default_code: String,
    /// An error from the app's side.
    pub error: Option<String>,
    /// ISO currency code. Default USD.
    pub currency: String,
    /// Locks the field and buttons.
    pub disabled: bool,
    /// Every string.
    pub labels: PromoAppliedLabels,
}

impl Default for PromoAppliedProps {
    fn default() -> Self {
        Self {
            subtotal: 0.0,
            promo: None,
            default_promo: None,
            on_promo_change: None,
            suggestions: Vec::new(),
            on_apply: None,
            on_remove: None,
            default_code: String::new(),
            error: None,
            currency: "USD".to_owned(),
            disabled: false,
            labels: PromoAppliedLabels::default(),
        }
    }
}

impl PromoAppliedProps {
    /// A card for an order of `subtotal`.
    #[must_use]
    pub fn new(subtotal: f64) -> Self {
        Self {
            subtotal,
            ..Self::default()
        }
    }

    setters!(
        subtotal: f64,
        promo: Option<Promo>,
        default_promo: Option<Promo>,
        suggestions: Vec<Promo>,
        default_code: String,
        error: Option<String>,
        currency: String,
        disabled: bool,
        labels: PromoAppliedLabels,
    );

    /// The applied code changes through `f` (the card is then controlled by `promo`).
    #[must_use]
    pub fn on_promo_change(mut self, f: impl Fn(Option<Promo>) + 'static) -> Self {
        self.on_promo_change = Some(Callback::new(f));
        self
    }

    /// Checking a code calls `f` with it and the answer.
    #[must_use]
    pub fn on_apply(mut self, f: impl Fn(String, Answer<Promo>) + 'static) -> Self {
        self.on_apply = Some(Callback::new(move |(c, a)| f(c, a)));
        self
    }

    /// Removing the code calls `f` with it.
    #[must_use]
    pub fn on_remove(mut self, f: impl Fn(String) + 'static) -> Self {
        self.on_remove = Some(Callback::new(f));
        self
    }

    /// What the order costs with `promo`: the saving comes off only once the minimum is met.
    #[must_use]
    pub fn pays(&self, promo: Option<&Promo>) -> f64 {
        match promo {
            Some(p) if p.short_by(self.subtotal).is_none() => (self.subtotal - p.savings).max(0.0),
            _ => self.subtotal,
        }
    }
}

#[derive(Clone, Copy)]
struct Card {
    c: ChatcnHandle,
    data: Computed<PromoAppliedProps>,
    latest: Latest<PromoAppliedProps>,
    local: Signal<Option<Promo>>,
    answer: Signal<Option<Promo>>,
    pending: Signal<Pending>,
    attempts: Signal<u64>,
    press: OnePress,
    field: TextField,
}

impl Card {
    fn promo(self) -> Option<Promo> {
        if self.data.with(|p| p.on_promo_change.is_some()) {
            self.data.with(|p| p.promo.clone())
        } else {
            self.local.get()
        }
    }

    fn set(self, promo: Option<Promo>) {
        if self.latest.now(|p| p.on_promo_change.is_none()) {
            self.local.set(promo.clone());
        }
        if let Some(cb) = self.latest.now(|p| p.on_promo_change.clone()) {
            let _ = cb.call(promo);
        }
    }

    fn busy(self) -> bool {
        matches!(self.pending.get(), Pending::Busy(_))
    }

    fn apply(self, code: String) {
        let code = code.trim().to_owned();
        if code.is_empty() || self.latest.now(|p| p.disabled) || gui::untrack(|| self.busy()) {
            return;
        }
        match self.latest.now(|p| p.on_apply.clone()) {
            Some(cb) => self.press.run(|| {
                let answer = Answer::start(self.pending, self.attempts, self.answer);
                let _ = cb.call((code, answer));
            }),
            None => {
                let found = self.latest.now(|p| {
                    p.suggestions
                        .iter()
                        .find(|s| s.code.eq_ignore_ascii_case(&code))
                        .cloned()
                });
                if found.is_some() {
                    self.set(found);
                }
            }
        }
    }

    fn remove(self) {
        if self.latest.now(|p| p.disabled) {
            return;
        }
        let code = gui::untrack(|| self.promo().map(|p| p.code));
        self.pending.set(Pending::Idle);
        self.set(None);
        if let (Some(code), Some(cb)) = (code, self.latest.now(|p| p.on_remove.clone())) {
            let _ = cb.call(code);
        }
    }

    fn error(self) -> Option<String> {
        match self.pending.get() {
            Pending::Failed(m) => Some(if m.is_empty() {
                self.data.with(|p| p.labels.failed.clone())
            } else {
                m
            }),
            _ => self.data.with(|p| p.error.clone()),
        }
    }
}

/// A promo card showing `props` (a value, or a closure).
pub fn promo_applied<M>(props: impl IntoValue<PromoAppliedProps, M>) -> Element {
    let props = props.into_value();
    once::component(move || {
        let c = use_chatcn();
        let latest = Latest::new(props.clone());
        let data = Computed::new(move || crate::read(&props));
        let pending = Signal::new(Pending::Idle);
        let k = Card {
            c,
            data,
            latest,
            local: Signal::new(gui::untrack(|| data.with(|p| p.default_promo.clone()))),
            answer: Signal::new(None),
            pending,
            attempts: Signal::new(0),
            press: OnePress::new(move || pending.get()),
            field: TextField::new(gui::untrack(|| data.with(|p| p.default_code.clone()))),
        };
        // The app answered with the promo: it is applied, and the field empties.
        gui::watch(
            move || k.pending.get(),
            move |p: &Pending, _| {
                if matches!(p, Pending::Done(_))
                    && let Some(promo) = k.answer.get_untracked()
                {
                    k.answer.set(None);
                    k.field.set_text("");
                    k.set(Some(promo));
                }
            },
        );
        col(12.0)
            .named("promo-applied")
            .role(Role::Region)
            .aria_label(move || Some(data.with(|p| p.labels.field.clone())))
            .width(pct(100.0))
            .max_width(420.0)
            .padding(16.0)
            .radius(move || c.get().radius.xl)
            .border(1.0)
            .border_color(move || c.get().border)
            .background(move || c.get().card)
            .text_color(move || c.get().fg)
            .text_size(13.0)
            .child(dynamic_view(
                move || k.promo().is_some(),
                move |applied: &bool| {
                    if *applied {
                        col(12.0).child(ticket(k)).child(total(k)).into_element()
                    } else {
                        col(12.0).child(entry(k)).child(found(k)).into_element()
                    }
                },
            ))
    })
    .into_element()
}

fn entry(k: Card) -> Div {
    let Card { c, data, field, .. } = k;
    let apply = move || k.apply(field.edit.with_untracked(|e| e.text().to_owned()));
    let invalid = move || k.error().is_some();
    col(6.0)
        .child(
            text_bound(move || data.with(|p| p.labels.field.clone()))
                .text_size(12.0)
                .font_weight(500),
        )
        .child(
            row(8.0)
                .child(
                    div()
                        .flex_grow(1.0)
                        .padding_x(10.0)
                        .height(32.0)
                        .display(Display::Flex)
                        .align_items(Align::Center)
                        .radius(move || c.get().radius.md)
                        .border(1.0)
                        .border_color(move || {
                            if invalid() {
                                c.get().status.red.fg
                            } else {
                                c.get().border
                            }
                        })
                        .child(
                            text_input(&field)
                                .named("promo-applied-field")
                                .aria_label(move || Some(data.with(|p| p.labels.field.clone())))
                                .aria_invalid(invalid)
                                .aria_description(move || k.error().unwrap_or_default())
                                .placeholder(move || data.with(|p| p.labels.empty.clone()))
                                .placeholder_color(move || Some(c.get().fg_subtle))
                                .disabled(move || data.with(|p| p.disabled))
                                .width(pct(100.0))
                                .font_family(move || c.mono())
                                .text_size(13.0)
                                .on_key_down(move |ev| {
                                    if ev.is(NamedKey::Enter) && field.edit.with_untracked(|e| e.preedit().is_none()) {
                                        apply();
                                        true
                                    } else {
                                        false
                                    }
                                }),
                        ),
                )
                .child(
                    button(ButtonVariant::Outline, ButtonSize::Sm)
                        .named("promo-applied-apply")
                        .disabled(move || data.with(|p| p.disabled) || k.busy() || field.text().trim().is_empty())
                        .on_click(move |_| apply())
                        .child(show(move || k.busy(), || shadcn::spinner().size(13.0)))
                        .child(text_bound(move || data.with(|p| p.labels.apply.clone())))
                        .into_div(),
                ),
        )
        .child(show(invalid, move || {
            error_line(c, "promo-applied-error", move || k.error().unwrap_or_default())
        }))
}

fn found(k: Card) -> impl IntoElement {
    let Card { c, data, .. } = k;
    show(
        move || data.with(|p| !p.suggestions.is_empty()),
        move || {
            col(6.0)
                .named("promo-applied-found")
                .role(Role::List)
                .aria_label(move || Some(data.with(|p| p.labels.found.clone())))
                .child(
                    text_bound(move || data.with(|p| p.labels.found.clone()))
                        .text_size(11.0)
                        .text_color(move || c.get().fg_muted),
                )
                .child(gui::component::each(
                    move || data.with(|p| p.suggestions.iter().map(|s| s.code.clone()).collect::<Vec<_>>()),
                    |code: &String| code.clone(),
                    move |r: gui::component::Row<String, String>| {
                        let code = r.key();
                        let read = {
                            let code = code.clone();
                            move || {
                                data.with(|p| {
                                    p.suggestions
                                        .iter()
                                        .find(|s| s.code == code)
                                        .cloned()
                                        .unwrap_or_default()
                                })
                            }
                        };
                        let (r1, r2) = (read.clone(), read);
                        let tap = code.clone();
                        row(10.0)
                            .named("promo-applied-suggestion")
                            .role(Role::ListItem)
                            .padding(8.0)
                            .radius(move || c.get().radius.md)
                            .background(move || c.get().fill)
                            .child(
                                text_bound({
                                    let code = code.clone();
                                    move || code.clone()
                                })
                                .font_family(move || c.mono())
                                .font_weight(600)
                                .text_size(12.0),
                            )
                            .child(
                                col(1.0)
                                    .flex_grow(1.0)
                                    .min_width(0.0)
                                    .child(text_bound(move || r1().description).text_size(12.0))
                                    .child(
                                        text_bound(move || {
                                            let s = r2();
                                            data.with(|p| {
                                                format!("{} {}", p.labels.saves, format_price(s.savings, &p.currency))
                                            })
                                        })
                                        .text_size(11.0)
                                        .tabular_nums(true)
                                        .text_color(move || c.get().status.green.fg),
                                    ),
                            )
                            .child(
                                button(ButtonVariant::Ghost, ButtonSize::Xs)
                                    .named("promo-applied-use")
                                    .aria_label(Some(format!("Apply {code}")))
                                    .disabled(move || data.with(|p| p.disabled) || k.busy())
                                    .on_click(move |_| k.apply(tap.clone()))
                                    .child(text_bound(move || data.with(|p| p.labels.apply.clone())))
                                    .into_div(),
                            )
                            .into_element()
                    },
                ))
        },
    )
}

/// The dashed edge between the stub and the body.
fn perforation(c: ChatcnHandle) -> gui::Drawn {
    sketch(move || Sketch {
        marks: vec![Mark::Line {
            pts: vec![(0.5, 0.0), (0.5, 1.0)],
            color: c.get().border_strong,
            width: 1.0,
            dash: Some((4.0, 3.0)),
        }],
        relative: true,
    })
}

fn notch(c: ChatcnHandle, top: bool) -> Div {
    let d = div()
        .aria_hidden(true)
        .position(Position::Absolute)
        .left(-6.0)
        .width(12.0)
        .height(12.0)
        .radius(999.0)
        .background(move || c.get().card)
        .border(1.0)
        .border_color(move || c.get().border);
    if top { d.top(-6.0) } else { d.bottom(-6.0) }
}

fn ticket(k: Card) -> Div {
    let Card { c, data, .. } = k;
    let promo = move || k.promo().unwrap_or_default();
    let short = move || data.with(|p| promo().short_by(p.subtotal));
    let state_words = move || {
        data.with(|p| {
            if short().is_some() {
                p.labels.pending.clone()
            } else {
                p.labels.applied.clone()
            }
        })
    };
    let stub = col(4.0)
        .named("promo-applied-stub")
        .padding(12.0)
        .min_width(96.0)
        .justify_content(Justify::Center)
        .align_items(Align::Center)
        .background(move || {
            if short().is_some() {
                c.get().fill
            } else {
                c.get().status.green.bg
            }
        })
        .text_color(move || {
            if short().is_some() {
                c.get().fg_muted
            } else {
                c.get().status.green.fg
            }
        })
        .child(
            text_bound(move || promo().code)
                .named("promo-applied-code")
                .font_family(move || c.mono())
                .font_weight(600)
                .text_size(13.0),
        )
        .child(text_bound(state_words).named("promo-applied-state").text_size(11.0));
    let body = col(3.0)
        .flex_grow(1.0)
        .min_width(0.0)
        .padding(12.0)
        .position(Position::Relative)
        .child(
            div()
                .position(Position::Absolute)
                .left(-0.5)
                .top(0.0)
                .bottom(0.0)
                .width(1.0)
                .child(perforation(c)),
        )
        .child(notch(c, true))
        .child(notch(c, false))
        .child(
            row(8.0)
                .justify_content(Justify::Between)
                .align_items(Align::Start)
                .child(
                    text_bound(move || promo().description)
                        .font_weight(500)
                        .flex_shrink(1.0),
                )
                .child(
                    button(ButtonVariant::Ghost, ButtonSize::IconXs)
                        .named("promo-applied-remove")
                        .aria_label(move || Some(data.with(|p| format!("{} {}", p.labels.remove, promo().code))))
                        .disabled(move || data.with(|p| p.disabled))
                        .on_click(move |_| k.remove())
                        .child(icon(Icon::X).size(12.0))
                        .into_div(),
                ),
        )
        .child(
            text_bound(move || {
                let p = promo();
                let ends = data.with(|d| p.ends.as_ref().map(|e| format!("{} {e}", d.labels.ends)));
                [ends, p.scope].into_iter().flatten().collect::<Vec<_>>().join(" · ")
            })
            .text_size(11.0)
            .text_color(move || c.get().fg_muted),
        )
        .child(
            text_bound(move || data.with(|p| format!("−{}", format_price(promo().savings, &p.currency))))
                .named("promo-applied-saving")
                .aria_label(move || {
                    Some(data.with(|p| format!("{} {}", p.labels.saves, format_price(promo().savings, &p.currency))))
                })
                .tabular_nums(true)
                .font_weight(600)
                .text_color(move || {
                    if short().is_some() {
                        c.get().fg_muted
                    } else {
                        c.get().status.green.fg
                    }
                }),
        );
    col(8.0)
        .child(
            row(0.0)
                .named("promo-applied-ticket")
                .role(Role::Group)
                .aria_label(move || Some(format!("{}, {}", promo().code, state_words())))
                .align_items(Align::Stretch)
                .radius(move || c.get().radius.lg)
                .border(1.0)
                .border_color(move || c.get().border)
                .overflow(Overflow::Hidden)
                .animation(rise())
                .child(stub)
                .child(body),
        )
        .child(show(
            move || short().is_some(),
            move || {
                col(6.0)
                    .named("promo-applied-short")
                    .animation(rise())
                    .child(
                        text_bound(move || {
                            data.with(|p| {
                                format!(
                                    "{} {} {}",
                                    p.labels.add,
                                    format_price(short().unwrap_or_default(), &p.currency),
                                    p.labels.more_to_use
                                )
                            })
                        })
                        .role(Role::Status)
                        .text_size(12.0)
                        .text_color(move || c.get().status.amber.fg),
                    )
                    .child(meter(
                        c,
                        "promo-applied-progress",
                        move || {
                            data.with(|p| match promo().min_spend {
                                Some(m) if m > 0.0 => p.subtotal / m,
                                _ => 1.0,
                            })
                        },
                        move || c.get().status.amber.fg,
                    ))
            },
        ))
}

fn total(k: Card) -> Div {
    let Card { c, data, .. } = k;
    let pays = move || data.with(|p| p.pays(k.promo().as_ref()));
    let cut = move || data.with(|p| (p.subtotal - pays()).abs() > 0.005);
    row(8.0)
        .named("promo-applied-total")
        .role(Role::Status)
        .aria_live(gui::Live::Polite)
        .aria_label(move || {
            Some(data.with(|p| {
                let now = format!("{} {}", p.labels.you_pay, format_price(pays(), &p.currency));
                if cut() {
                    format!("{now}, {} {}", p.labels.was, format_price(p.subtotal, &p.currency))
                } else {
                    now
                }
            }))
        })
        .justify_content(Justify::Between)
        .align_items(Align::Baseline)
        .child(text_bound(move || data.with(|p| p.labels.you_pay.clone())).text_color(move || c.get().fg_muted))
        .child(
            row(8.0)
                .align_items(Align::Baseline)
                .child(show(cut, move || {
                    text_bound(move || data.with(|p| format_price(p.subtotal, &p.currency)))
                        .named("promo-applied-was")
                        .line_through(true)
                        .tabular_nums(true)
                        .text_size(12.0)
                        .text_color(move || c.get().fg_subtle)
                        .animation(rise())
                }))
                .child(
                    rolling("promo-applied-pays", move || {
                        data.with(|p| format_price(pays(), &p.currency))
                    })
                    .font_weight(600)
                    .text_size(16.0),
                ),
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_short_order_pays_full_until_the_minimum() {
        let p = PromoAppliedProps::new(138.0);
        let promo = Promo::new("TRAIL15", "15% off", 20.7).min_spend(Some(150.0));
        assert_eq!(promo.short_by(138.0), Some(12.0));
        assert!((p.pays(Some(&promo)) - 138.0).abs() < 1e-9);
        let open = Promo::new("TRAIL15", "15% off", 20.7);
        assert!((p.pays(Some(&open)) - 117.3).abs() < 1e-9);
        assert!((p.pays(None) - 138.0).abs() < 1e-9);
    }
}
