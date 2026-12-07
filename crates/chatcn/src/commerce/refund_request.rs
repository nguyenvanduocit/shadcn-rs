//! Refund request: tick what goes back (a stepper for how many when there is more than one), a locked item stays
//! greyed with its reason in full, a reason in one tap (some open a note, some take the return postage off, said on
//! its own line), refund to the original payment or store credit with its bonus, and a total that rolls as the sums
//! change. With `steps`, the tracker shows instead: requested, approved, on its way back, received, refunded, or
//! declined with what to do next.

use std::collections::BTreeMap;

use gui::component::{dynamic_view, once, show};
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{AriaCurrent, Callback, Computed, Div, Element, Role, Signal, TextField, div, text_bound, text_input};
use primitives::{Keymap, Roving};
use shadcn::{ButtonSize, ButtonVariant, CheckedState, button, checkbox};

use super::parts::{
    ActionReply, Latest, OnePress, Pending, col, done_line, error_line, format_price, radio, radio_dot, rise, rolling,
    row, short_day, stepper, windowed,
};
use crate::theme::{ChatcnHandle, use_chatcn};

/// One item of the order.
#[derive(Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub struct RefundItem {
    /// Its id.
    pub id: String,
    /// What it is.
    pub title: String,
    /// Size, colour.
    pub detail: Option<String>,
    /// The unit price.
    pub price: f64,
    /// How many were bought.
    pub quantity: u32,
    /// Why it cannot go back.
    pub locked: Option<String>,
}

impl RefundItem {
    /// `quantity` of `title` at `price` each.
    #[must_use]
    pub fn new(id: impl Into<String>, title: impl Into<String>, price: f64, quantity: u32) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            price,
            quantity,
            ..Self::default()
        }
    }

    setters!(detail: Option<String>, locked: Option<String>);
}

/// A reason to send something back.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct RefundReason {
    /// Its value.
    pub value: String,
    /// Its words.
    pub label: String,
    /// The buyer pays the return postage.
    pub buyer_pays: bool,
    /// It asks for a note.
    pub note: bool,
}

impl RefundReason {
    /// A reason `value` said as `label`.
    #[must_use]
    pub fn new(value: impl Into<String>, label: impl Into<String>) -> Self {
        Self {
            value: value.into(),
            label: label.into(),
            ..Self::default()
        }
    }

    setters!(buyer_pays: bool, note: bool);

    /// The six defaults.
    #[must_use]
    pub fn defaults() -> Vec<Self> {
        vec![
            Self::new("too-small", "Too small").buyer_pays(true),
            Self::new("too-big", "Too big").buyer_pays(true),
            Self::new("changed-mind", "Changed my mind").buyer_pays(true),
            Self::new("damaged", "Arrived damaged").note(true),
            Self::new("not-as-described", "Not as described").note(true),
            Self::new("wrong-item", "Wrong item sent"),
        ]
    }
}

/// Where the refund goes.
#[derive(Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub struct RefundMethod {
    /// Its value.
    pub value: String,
    /// Its words.
    pub label: String,
    /// A line under it.
    pub detail: Option<String>,
    /// What it adds to the refund.
    pub bonus: Option<f64>,
}

impl RefundMethod {
    /// A method `value` said as `label`.
    #[must_use]
    pub fn new(value: impl Into<String>, label: impl Into<String>) -> Self {
        Self {
            value: value.into(),
            label: label.into(),
            ..Self::default()
        }
    }

    setters!(detail: Option<String>, bonus: Option<f64>);

    /// The original payment and store credit.
    #[must_use]
    pub fn defaults() -> Vec<Self> {
        vec![
            Self::new("original", "Original payment").detail(Some("3 to 5 days after we receive it".to_owned())),
            Self::new("credit", "Store credit").detail(Some("As soon as we receive it".to_owned())),
        ]
    }
}

/// Where a refund stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum RefundStatus {
    /// Asked for.
    #[default]
    Requested,
    /// Approved.
    Approved,
    /// On its way back.
    InTransit,
    /// Received.
    Received,
    /// Refunded.
    Refunded,
    /// Declined.
    Declined,
}

/// One step of the tracker.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct RefundStep {
    /// Which.
    pub status: RefundStatus,
    /// When, an ISO date.
    pub date: Option<String>,
    /// A note: what to do next for a decline.
    pub note: Option<String>,
}

impl RefundStep {
    /// A step at `status`.
    #[must_use]
    pub fn new(status: RefundStatus) -> Self {
        Self {
            status,
            ..Self::default()
        }
    }

    setters!(date: Option<String>, note: Option<String>);
}

/// What the request sends.
#[derive(Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub struct RefundSubmission {
    /// Item id and how many.
    pub items: Vec<(String, u32)>,
    /// The reason's value.
    pub reason: String,
    /// The note, when the reason asks for one.
    pub note: String,
    /// The method's value.
    pub method: String,
    /// The refund.
    pub amount: f64,
}

/// Every string the card writes or announces.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct RefundRequestLabels {
    /// "Return".
    pub title: String,
    /// "Return by".
    pub deadline: String,
    /// "What's going back?"
    pub what: String,
    /// "Why?"
    pub why: String,
    /// "Refund to".
    pub refund_to: String,
    /// "Tell us what happened".
    pub note: String,
    /// "Return postage".
    pub postage: String,
    /// "Refund".
    pub refund: String,
    /// "Request refund of".
    pub submit: String,
    /// "Sending…".
    pub sending: String,
    /// "Requested. We'll email a label."
    pub sent: String,
    /// "Requested", "Approved", "On its way back", "Received", "Refunded", "Declined".
    pub steps: [String; 6],
}

impl Default for RefundRequestLabels {
    fn default() -> Self {
        let s = |x: &str| x.to_owned();
        Self {
            title: s("Return"),
            deadline: s("Return by"),
            what: s("What's going back?"),
            why: s("Why?"),
            refund_to: s("Refund to"),
            note: s("Tell us what happened"),
            postage: s("Return postage"),
            refund: s("Refund"),
            submit: s("Request refund of"),
            sending: s("Sending…"),
            sent: s("Requested. We'll email a label."),
            steps: [
                s("Requested"),
                s("Approved"),
                s("On its way back"),
                s("Received"),
                s("Refunded"),
                s("Declined"),
            ],
        }
    }
}

/// A refund request.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct RefundRequestProps {
    /// The order.
    pub order_id: String,
    /// The last day to return, as written.
    pub deadline: Option<String>,
    /// The items.
    pub items: Vec<RefundItem>,
    /// The reasons.
    pub reasons: Vec<RefundReason>,
    /// Where the refund can go.
    pub methods: Vec<RefundMethod>,
    /// The agent's guess of what goes back.
    pub default_quantities: BTreeMap<String, u32>,
    /// The agent's guess of why.
    pub default_reason: Option<String>,
    /// Taken off for reasons the buyer pays for.
    pub return_postage: f64,
    /// ISO currency code. Default USD.
    pub currency: String,
    /// Send the request.
    pub on_submit: Option<Callback<(RefundSubmission, ActionReply)>>,
    /// Shows the tracker.
    pub steps: Vec<RefundStep>,
    /// The tracked refund.
    pub amount: Option<f64>,
    /// Locks the form.
    pub disabled: bool,
    /// Every string.
    pub labels: RefundRequestLabels,
}

impl Default for RefundRequestProps {
    fn default() -> Self {
        Self {
            order_id: String::new(),
            deadline: None,
            items: Vec::new(),
            reasons: RefundReason::defaults(),
            methods: RefundMethod::defaults(),
            default_quantities: BTreeMap::new(),
            default_reason: None,
            return_postage: 0.0,
            currency: "USD".to_owned(),
            on_submit: None,
            steps: Vec::new(),
            amount: None,
            disabled: false,
            labels: RefundRequestLabels::default(),
        }
    }
}

impl RefundRequestProps {
    /// A request for `order_id` over `items`.
    #[must_use]
    pub fn new(order_id: impl Into<String>, items: Vec<RefundItem>) -> Self {
        Self {
            order_id: order_id.into(),
            items,
            ..Self::default()
        }
    }

    setters!(
        order_id: String,
        deadline: Option<String>,
        items: Vec<RefundItem>,
        reasons: Vec<RefundReason>,
        methods: Vec<RefundMethod>,
        default_quantities: BTreeMap<String, u32>,
        default_reason: Option<String>,
        return_postage: f64,
        currency: String,
        steps: Vec<RefundStep>,
        amount: Option<f64>,
        disabled: bool,
        labels: RefundRequestLabels,
    );

    /// Sending calls `f` with the request and the reply.
    #[must_use]
    pub fn on_submit(mut self, f: impl Fn(RefundSubmission, ActionReply) + 'static) -> Self {
        self.on_submit = Some(Callback::new(move |(s, r)| f(s, r)));
        self
    }

    /// The items' worth for `qty`, the postage taken off, and the bonus of `method`: (items, postage, bonus).
    #[must_use]
    pub fn sums(&self, qty: &BTreeMap<String, u32>, reason: Option<&str>, method: &str) -> (f64, f64, f64) {
        let items: f64 = self
            .items
            .iter()
            .filter(|i| i.locked.is_none())
            .map(|i| i.price * f64::from(qty.get(&i.id).copied().unwrap_or(0).min(i.quantity)))
            .sum();
        let pays = reason.is_some_and(|r| self.reasons.iter().any(|x| x.value == r && x.buyer_pays));
        let postage = if pays && items > 0.0 { self.return_postage } else { 0.0 };
        let bonus = if items > 0.0 {
            self.methods
                .iter()
                .find(|m| m.value == method)
                .and_then(|m| m.bonus)
                .unwrap_or(0.0)
        } else {
            0.0
        };
        (items, postage, bonus)
    }

    /// The refund for `qty`, `reason` and `method`.
    #[must_use]
    pub fn total(&self, qty: &BTreeMap<String, u32>, reason: Option<&str>, method: &str) -> f64 {
        let (items, postage, bonus) = self.sums(qty, reason, method);
        (items - postage + bonus).max(0.0)
    }
}

#[derive(Clone, Copy)]
struct Form {
    c: ChatcnHandle,
    data: Computed<RefundRequestProps>,
    latest: Latest<RefundRequestProps>,
    qty: Signal<BTreeMap<String, u32>>,
    reason: Signal<Option<String>>,
    method: Signal<Option<String>>,
    note: TextField,
    pending: Signal<Pending>,
    attempts: Signal<u64>,
    press: OnePress,
}

impl Form {
    fn method_now(self) -> String {
        self.method
            .get()
            .or_else(|| self.data.with(|p| p.methods.first().map(|m| m.value.clone())))
            .unwrap_or_default()
    }

    fn total(self) -> f64 {
        let m = self.method_now();
        let r = self.reason.get();
        self.qty.with(|q| self.data.with(|p| p.total(q, r.as_deref(), &m)))
    }

    fn count(self, id: &str) -> u32 {
        self.qty.with(|q| q.get(id).copied().unwrap_or(0))
    }

    fn set_count(self, id: &str, n: u32) {
        if self.latest.now(|p| p.disabled) {
            return;
        }
        self.qty.update(|q| {
            if n == 0 {
                q.remove(id);
            } else {
                q.insert(id.to_owned(), n);
            }
        });
    }

    fn needs_note(self) -> bool {
        let r = self.reason.get();
        self.data
            .with(|p| p.reasons.iter().any(|x| Some(&x.value) == r.as_ref() && x.note))
    }

    fn ready(self) -> bool {
        self.qty.with(|q| q.values().any(|n| *n > 0)) && self.reason.get().is_some()
    }

    fn busy(self) -> bool {
        matches!(self.pending.get(), Pending::Busy(_))
    }

    fn submit(self) {
        if self.latest.now(|p| p.disabled) || gui::untrack(|| self.busy() || !self.ready()) {
            return;
        }
        let Some(cb) = self.latest.now(|p| p.on_submit.clone()) else {
            return;
        };
        let request = gui::untrack(|| RefundSubmission {
            items: self.qty.with(|q| {
                q.iter()
                    .filter(|(_, n)| **n > 0)
                    .map(|(k, n)| (k.clone(), *n))
                    .collect()
            }),
            reason: self.reason.get().unwrap_or_default(),
            note: if self.needs_note() {
                self.note.text()
            } else {
                String::new()
            },
            method: self.method_now(),
            amount: self.total(),
        });
        self.press.run(|| {
            let reply = ActionReply::start(self.pending, self.attempts);
            let _ = cb.call((request, reply));
        });
    }
}

/// A refund request showing `props` (a value, or a closure).
pub fn refund_request<M>(props: impl IntoValue<RefundRequestProps, M>) -> Element {
    let props = props.into_value();
    once::component(move || {
        let c = use_chatcn();
        let latest = Latest::new(props.clone());
        let data = Computed::new(move || crate::read(&props));
        let pending = Signal::new(Pending::Idle);
        let k = Form {
            c,
            data,
            latest,
            qty: Signal::new(gui::untrack(|| data.with(|p| p.default_quantities.clone()))),
            reason: Signal::new(gui::untrack(|| data.with(|p| p.default_reason.clone()))),
            method: Signal::new(None),
            note: TextField::new(""),
            pending,
            attempts: Signal::new(0),
            press: OnePress::new(move || pending.get()),
        };
        col(14.0)
            .named("refund-request")
            .role(Role::Region)
            .aria_label(move || Some(data.with(|p| format!("{} {}", p.labels.title, p.order_id))))
            .width(pct(100.0))
            .max_width(460.0)
            .padding(16.0)
            .radius(move || c.get().radius.xl)
            .border(1.0)
            .border_color(move || c.get().border)
            .background(move || c.get().card)
            .text_color(move || c.get().fg)
            .text_size(13.0)
            .child(
                row(8.0)
                    .justify_content(Justify::Between)
                    .child(
                        text_bound(move || data.with(|p| format!("{} {}", p.labels.title, p.order_id)))
                            .role(Role::Heading)
                            .aria_level(3_usize)
                            .font_weight(600),
                    )
                    .child(
                        text_bound(move || {
                            data.with(|p| {
                                p.deadline
                                    .as_ref()
                                    .map(|d| format!("{} {d}", p.labels.deadline))
                                    .unwrap_or_default()
                            })
                        })
                        .text_size(12.0)
                        .text_color(move || c.get().fg_muted),
                    ),
            )
            .child(dynamic_view(
                move || data.with(|p| p.steps.is_empty()),
                move |form: &bool| {
                    if *form {
                        col(14.0)
                            .child(items(k))
                            .child(reasons(k))
                            .child(methods(k))
                            .child(summary(k))
                            .into_element()
                    } else {
                        tracker(c, data).into_element()
                    }
                },
            ))
    })
    .into_element()
}

fn heading(c: ChatcnHandle, words: impl Fn() -> String + 'static) -> gui::Text {
    text_bound(words)
        .text_size(12.0)
        .font_weight(500)
        .text_color(move || c.get().fg_muted)
}

fn items(k: Form) -> Div {
    let Form { c, data, .. } = k;
    let rows = Computed::new(move || data.with(|p| p.items.clone()));
    col(6.0)
        .child(heading(c, move || data.with(|p| p.labels.what.clone())))
        .child(windowed(
            56.0,
            320.0,
            rows,
            |i: &RefundItem| i.id.clone(),
            move |item| item_row(k, item),
        ))
}

fn item_row(k: Form, item: Computed<RefundItem>) -> Div {
    let Form { c, data, .. } = k;
    let id = move || item.with(|i| i.id.clone());
    let locked = move || item.with(|i| i.locked.is_some());
    let ticked = move || k.count(&id()) > 0;
    let off = move || locked() || data.with(|p| p.disabled);
    row(10.0)
        .named("refund-request-item")
        .align_items(Align::Start)
        .padding_y(6.0)
        .opacity(move || if locked() { 0.55 } else { 1.0 })
        .child(
            checkbox()
                .checked(move || {
                    if ticked() {
                        CheckedState::Checked
                    } else {
                        CheckedState::Unchecked
                    }
                })
                .disabled(off)
                .on_change(move |on: bool| {
                    let i = item.get_untracked();
                    let n = if on {
                        k.count(&i.id).max(1).min(i.quantity.max(1))
                    } else {
                        0
                    };
                    k.set_count(&i.id, n);
                })
                .class(move |d| {
                    d.named("refund-request-item-box")
                        .aria_label(move || Some(item.with(|i| i.title.clone())))
                        .aria_description(move || item.with(|i| i.locked.clone().unwrap_or_default()))
                }),
        )
        .child(
            col(2.0)
                .flex_grow(1.0)
                .min_width(0.0)
                .child(text_bound(move || item.with(|i| i.title.clone())).font_weight(500))
                .child(
                    text_bound(move || {
                        item.with(|i| {
                            let each = data.with(|p| format_price(i.price, &p.currency));
                            match &i.detail {
                                Some(d) => format!("{d} · {each}"),
                                None => each,
                            }
                        })
                    })
                    .text_size(12.0)
                    .tabular_nums(true)
                    .text_color(move || c.get().fg_muted),
                )
                .child(show(
                    move || item.with(|i| i.locked.is_some()),
                    move || {
                        text_bound(move || item.with(|i| i.locked.clone().unwrap_or_default()))
                            .named("refund-request-locked")
                            .text_size(12.0)
                            .text_color(move || c.get().status.amber.fg)
                    },
                )),
        )
        .child(show(
            move || ticked() && item.with(|i| i.quantity > 1),
            move || {
                stepper(
                    c,
                    "refund-request-stepper",
                    move || item.with(|i| i.title.clone()),
                    move || k.count(&item.with(|i| i.id.clone())),
                    1,
                    move || Some(item.with(|i| i.quantity)),
                    false,
                    move || data.with(|p| p.disabled),
                    move |n| k.set_count(&item.with_untracked(|i| i.id.clone()), n),
                )
            },
        ))
}

/// A group of options as radios with one tab stop: (value, label, detail) read live.
fn choices(
    k: Form,
    name: &'static str,
    label: impl Fn() -> String + 'static,
    options: impl Fn() -> Vec<(String, String, Option<String>)> + 'static,
    chosen: impl Fn() -> Option<String> + Copy + 'static,
    pick: impl Fn(String) + Copy + 'static,
) -> Div {
    let Form { c, data, .. } = k;
    col(6.0).child(heading(c, label)).child(dynamic_view(
        options,
        move |opts: &Vec<(String, String, Option<String>)>| {
            let roving: Roving<String> = Roving::new(Keymap::RADIO_GROUP, primitives::use_direction(None));
            let mut group = row(6.0).named(name).role(Role::RadioGroup).flex_wrap(true);
            for (value, words, detail) in opts.iter().cloned() {
                let v1 = value.clone();
                let on = move || chosen().as_deref() == Some(v1.as_str());
                let on2 = on.clone();
                let w2 = words.clone();
                let chip = radio(
                    c,
                    roving,
                    value,
                    on.clone(),
                    move || !data.with(|p| p.disabled),
                    move || w2.clone(),
                    pick,
                )
                .named("refund-request-choice")
                .display(Display::Flex)
                .align_items(Align::Center)
                .gap(6.0)
                .padding_x(10.0)
                .padding_y(6.0)
                .radius(move || c.get().radius.md)
                .border(1.0)
                .border_color(move || if on2() { c.get().fg } else { c.get().border })
                .child(radio_dot(c, on))
                .child(
                    col(0.0).child(gui::text(words)).child(
                        gui::text(detail.unwrap_or_default())
                            .text_size(11.0)
                            .text_color(move || c.get().fg_muted),
                    ),
                );
                group = group.child(chip);
            }
            group.into_element()
        },
    ))
}

fn reasons(k: Form) -> Div {
    let Form {
        c, data, reason, note, ..
    } = k;
    choices(
        k,
        "refund-request-reasons",
        move || data.with(|p| p.labels.why.clone()),
        move || {
            data.with(|p| {
                p.reasons
                    .iter()
                    .map(|r| (r.value.clone(), r.label.clone(), None))
                    .collect()
            })
        },
        move || reason.get(),
        move |v| {
            if !k.latest.now(|p| p.disabled) {
                reason.set(Some(v));
            }
        },
    )
    .child(show(
        move || k.needs_note(),
        move || {
            div()
                .named("refund-request-note-box")
                .padding(8.0)
                .radius(move || c.get().radius.md)
                .border(1.0)
                .border_color(move || c.get().border)
                .animation(rise())
                .child(
                    text_input(&note)
                        .named("refund-request-note")
                        .multiline()
                        .aria_label(move || Some(data.with(|p| p.labels.note.clone())))
                        .placeholder(move || data.with(|p| p.labels.note.clone()))
                        .placeholder_color(move || Some(c.get().fg_subtle))
                        .width(pct(100.0))
                        .text_size(13.0),
                )
        },
    ))
}

fn methods(k: Form) -> Div {
    let Form { data, method, .. } = k;
    choices(
        k,
        "refund-request-methods",
        move || data.with(|p| p.labels.refund_to.clone()),
        move || {
            data.with(|p| {
                p.methods
                    .iter()
                    .map(|m| {
                        let detail = match (m.bonus, &m.detail) {
                            (Some(b), Some(d)) => Some(format!("{d} · +{}", format_price(b, &p.currency))),
                            (Some(b), None) => Some(format!("+{}", format_price(b, &p.currency))),
                            (None, d) => d.clone(),
                        };
                        (m.value.clone(), m.label.clone(), detail)
                    })
                    .collect()
            })
        },
        move || Some(k.method_now()),
        move |v| {
            if !k.latest.now(|p| p.disabled) {
                method.set(Some(v));
            }
        },
    )
}

fn summary(k: Form) -> Div {
    let Form { c, data, .. } = k;
    let postage = move || {
        let m = k.method_now();
        let r = k.reason.get();
        k.qty.with(|q| data.with(|p| p.sums(q, r.as_deref(), &m).1))
    };
    col(8.0)
        .child(show(
            move || postage() > 0.0,
            move || {
                row(8.0)
                    .named("refund-request-postage")
                    .justify_content(Justify::Between)
                    .text_size(12.0)
                    .text_color(move || c.get().fg_muted)
                    .animation(rise())
                    .child(text_bound(move || data.with(|p| p.labels.postage.clone())))
                    .child(
                        text_bound(move || data.with(|p| format!("−{}", format_price(postage(), &p.currency))))
                            .tabular_nums(true),
                    )
            },
        ))
        .child(
            row(8.0)
                .named("refund-request-total")
                .role(Role::Status)
                .aria_label(move || {
                    Some(data.with(|p| format!("{} {}", p.labels.refund, format_price(k.total(), &p.currency))))
                })
                .justify_content(Justify::Between)
                .align_items(Align::Baseline)
                .child(text_bound(move || data.with(|p| p.labels.refund.clone())).font_weight(500))
                .child(
                    rolling("refund-request-amount", move || {
                        data.with(|p| format_price(k.total(), &p.currency))
                    })
                    .font_weight(600)
                    .text_size(16.0),
                ),
        )
        .child(show(
            move || data.with(|p| p.on_submit.is_some()),
            move || {
                let busy = move || k.busy();
                button(ButtonVariant::Default, ButtonSize::Default)
                    .named("refund-request-submit")
                    .disabled(move || {
                        busy() || !k.ready() || data.with(|p| p.disabled) || matches!(k.pending.get(), Pending::Done(_))
                    })
                    .on_click(move |_| k.submit())
                    .child(show(busy, || shadcn::spinner().size(14.0)))
                    .child(text_bound(move || {
                        data.with(|p| {
                            if k.busy() {
                                p.labels.sending.clone()
                            } else {
                                format!("{} {}", p.labels.submit, format_price(k.total(), &p.currency))
                            }
                        })
                    }))
                    .into_div()
                    .width(pct(100.0))
            },
        ))
        .child(show(
            move || matches!(k.pending.get(), Pending::Done(_)),
            move || done_line(c, "refund-request-sent", move || data.with(|p| p.labels.sent.clone())),
        ))
        .child(show(
            move || matches!(k.pending.get(), Pending::Failed(_)),
            move || {
                error_line(c, "refund-request-error", move || match k.pending.get() {
                    Pending::Failed(m) => m,
                    _ => String::new(),
                })
            },
        ))
}

fn status_index(s: RefundStatus) -> usize {
    match s {
        RefundStatus::Requested => 0,
        RefundStatus::Approved => 1,
        RefundStatus::InTransit => 2,
        RefundStatus::Received => 3,
        RefundStatus::Refunded => 4,
        RefundStatus::Declined => 5,
    }
}

/// The tracker: an ordered list of the steps reached, the last one current.
fn tracker(c: ChatcnHandle, data: Computed<RefundRequestProps>) -> Div {
    let declined = move || data.with(|p| p.steps.iter().any(|s| s.status == RefundStatus::Declined));
    col(10.0)
        .animation(rise())
        .child(show(
            move || data.with(|p| p.amount.is_some()),
            move || {
                row(8.0)
                    .justify_content(Justify::Between)
                    .child(text_bound(move || data.with(|p| p.labels.refund.clone())).font_weight(500))
                    .child(
                        text_bound(move || data.with(|p| format_price(p.amount.unwrap_or_default(), &p.currency)))
                            .named("refund-request-tracked-amount")
                            .tabular_nums(true)
                            .font_weight(600)
                            .line_through(declined),
                    )
            },
        ))
        .child(
            col(0.0)
                .named("refund-request-tracker")
                .role(Role::List)
                .child(gui::component::each(
                    move || data.with(|p| p.steps.clone()),
                    |s: &RefundStep| status_index(s.status),
                    move |r: gui::component::Row<RefundStep, usize>| {
                        let last =
                            move || data.with(|p| p.steps.last().map(|s| s.status)) == Some(r.with_item(|s| s.status));
                        let bad = move || r.with_item(|s| s.status == RefundStatus::Declined);
                        row(10.0)
                            .named("refund-request-step")
                            .role(Role::ListItem)
                            .aria_current(move || last().then_some(AriaCurrent::Step))
                            .align_items(Align::Start)
                            .padding_y(4.0)
                            .child(
                                div()
                                    .aria_hidden(true)
                                    .margin_top(Length::Px(4.0))
                                    .size(10.0)
                                    .radius(999.0)
                                    .background(move || {
                                        if bad() {
                                            c.get().status.red.fg
                                        } else if last() {
                                            c.get().fg
                                        } else {
                                            c.get().status.green.fg
                                        }
                                    }),
                            )
                            .child(
                                col(1.0)
                                    .child(
                                        text_bound(move || {
                                            let i = r.with_item(|s| status_index(s.status));
                                            data.with(|p| p.labels.steps.get(i).cloned().unwrap_or_default())
                                        })
                                        .font_weight(move || if last() { 600 } else { 400 }),
                                    )
                                    .child(
                                        text_bound(move || {
                                            r.with_item(|s| {
                                                [s.date.as_deref().map(short_day), s.note.clone()]
                                                    .into_iter()
                                                    .flatten()
                                                    .collect::<Vec<_>>()
                                                    .join(" · ")
                                            })
                                        })
                                        .text_size(12.0)
                                        .text_color(move || {
                                            if bad() { c.get().status.red.fg } else { c.get().fg_muted }
                                        }),
                                    ),
                            )
                    },
                )),
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_refund_takes_postage_for_buyer_reasons_and_adds_the_credit_bonus() {
        let p = RefundRequestProps::new(
            "NF-20418",
            vec![
                RefundItem::new("a", "Tarn 22 L", 138.0, 1),
                RefundItem::new("b", "Socks", 12.0, 3),
                RefundItem::new("c", "Gift card", 50.0, 1).locked(Some("Gift cards can't be returned".to_owned())),
            ],
        )
        .return_postage(6.95)
        .methods(vec![
            RefundMethod::new("original", "Original"),
            RefundMethod::new("credit", "Credit").bonus(Some(10.0)),
        ]);
        let q: BTreeMap<String, u32> = [("a".to_owned(), 1), ("b".to_owned(), 2), ("c".to_owned(), 1)]
            .into_iter()
            .collect();
        assert!((p.total(&q, Some("damaged"), "original") - 162.0).abs() < 1e-9);
        assert!((p.total(&q, Some("too-small"), "original") - 155.05).abs() < 1e-9);
        assert!((p.total(&q, Some("too-small"), "credit") - 165.05).abs() < 1e-9);
        assert!((p.total(&BTreeMap::new(), Some("too-small"), "credit")).abs() < 1e-9);
    }
}
