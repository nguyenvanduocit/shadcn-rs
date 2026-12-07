//! Payment method picker: the saved methods as one radio group (a small drawn card with the last four, never a network
//! logo), a card that expires soon says so in amber, an expired card stays greyed with how to fix it, an unavailable
//! method keeps its reason. Add a card opens one field shaped like a card: the number groups itself as typed and
//! ticks once it passes the checksum, the expiry writes its own separator, errors show once a field is left. Pay
//! names the amount and the method.

use gui::component::{dynamic_view, once, show};
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Callback, Computed, Div, Element, Icon, Role, Signal, TextField, div, icon, text_bound, text_input};
use primitives::{Keymap, Roving};
use shadcn::{ButtonSize, ButtonVariant, CheckedState, button, checkbox};

use super::glyphs;
use super::parts::{
    ActionReply, Answer, Latest, OnePress, Pending, civil_days, col, done_line, error_line, format_price, loading,
    radio, radio_dot, rise, row,
};
use crate::theme::{ChatcnHandle, use_chatcn};

/// What a method is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum MethodKind {
    /// A card.
    #[default]
    Card,
    /// A wallet.
    Wallet,
    /// A bank account.
    Bank,
}

/// One saved method.
#[derive(Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub struct PaymentMethod {
    /// Its id.
    pub id: String,
    /// What it is.
    pub kind: MethodKind,
    /// Its name: "Visa", "Everyday account".
    pub label: String,
    /// The card network, in words.
    pub network: Option<String>,
    /// The last four digits.
    pub last4: Option<String>,
    /// Expiry as `MM/YY`.
    pub expiry: Option<String>,
    /// A note under it.
    pub note: Option<String>,
    /// Why it cannot be used now.
    pub unavailable: Option<String>,
}

impl PaymentMethod {
    /// A `kind` method `id` named `label`.
    #[must_use]
    pub fn new(id: impl Into<String>, kind: MethodKind, label: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            kind,
            label: label.into(),
            ..Self::default()
        }
    }

    setters!(
        network: Option<String>,
        last4: Option<String>,
        expiry: Option<String>,
        note: Option<String>,
        unavailable: Option<String>,
    );

    /// Its name and last four: "Visa ending 4242".
    #[must_use]
    pub fn name(&self) -> String {
        match &self.last4 {
            Some(l) => format!("{} ending {l}", self.label),
            None => self.label.clone(),
        }
    }
}

/// A new card as typed.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct NewCard {
    /// The digits.
    pub number: String,
    /// `MM/YY`.
    pub expiry: String,
    /// The security code.
    pub cvc: String,
    /// Save it for next time.
    pub save: bool,
}

/// How a card's expiry stands this month.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Expiry {
    /// Fine.
    Fine,
    /// Expires within the soon window: months left (0 = this month).
    Soon(i64),
    /// Expired.
    Expired,
}

/// `MM/YY` as a month count (year × 12 + month − 1).
#[must_use]
pub fn expiry_month(mm_yy: &str) -> Option<i64> {
    let (m, y) = mm_yy.trim().split_once('/')?;
    let m: i64 = m.trim().parse().ok()?;
    let y: i64 = y.trim().parse().ok()?;
    if !(1..=12).contains(&m) || !(0..100).contains(&y) {
        return None;
    }
    y.checked_add(2000)?.checked_mul(12)?.checked_add(m.checked_sub(1)?)
}

/// An ISO date's month count (year × 12 + month − 1).
#[must_use]
pub fn iso_month(iso: &str) -> Option<i64> {
    let y: i64 = iso.get(..4)?.parse().ok()?;
    let m: i64 = iso.get(5..7)?.parse().ok()?;
    y.checked_mul(12)?.checked_add(m.checked_sub(1)?)
}

/// The month the wall clock is in, as a month count.
fn wall_month() -> Option<i64> {
    let days = i64::try_from(
        gui::clock::wall_time()
            .duration_since(std::time::UNIX_EPOCH)
            .ok()?
            .as_secs()
            .checked_div(86_400)?,
    )
    .ok()?;
    let guess = days.checked_div(365)?.checked_add(1970)?;
    let mut best = None;
    for y in [guess.checked_sub(1)?, guess, guess.checked_add(1)?] {
        for m in 1..=12_i64 {
            let first = civil_days(&format!("{y:04}-{m:02}-01"))?;
            if first <= days {
                best = Some(y.checked_mul(12)?.checked_add(m.checked_sub(1)?)?);
            }
        }
    }
    best
}

/// How `expiry` stands in month `now`, with `soon` months of warning.
#[must_use]
pub fn expiry_of(expiry: &str, now: i64, soon: i64) -> Option<Expiry> {
    let left = expiry_month(expiry)?.checked_sub(now)?;
    Some(if left < 0 {
        Expiry::Expired
    } else if left < soon {
        Expiry::Soon(left)
    } else {
        Expiry::Fine
    })
}

/// The digits of `s`, at most `max`.
fn digits(s: &str, max: usize) -> String {
    s.chars().filter(char::is_ascii_digit).take(max).collect()
}

/// A card number grouped as it is printed: 4-6-5 for American Express (34, 37), otherwise fours.
#[must_use]
pub fn group_number(raw: &str) -> String {
    let amex = raw.starts_with("34") || raw.starts_with("37");
    let d = digits(raw, if amex { 15 } else { 19 });
    let cuts: &[usize] = if amex { &[4, 10] } else { &[4, 8, 12, 16] };
    let mut out = String::new();
    for (i, ch) in d.chars().enumerate() {
        if cuts.contains(&i) {
            out.push(' ');
        }
        out.push(ch);
    }
    out
}

/// Whether a card number passes the Luhn checksum (12 to 19 digits).
#[must_use]
pub fn luhn(raw: &str) -> bool {
    let d: Vec<u32> = raw.chars().filter_map(|c| c.to_digit(10)).collect();
    if !(12..=19).contains(&d.len()) {
        return false;
    }
    let sum = d.iter().rev().enumerate().fold(0_u32, |acc, (i, &x)| {
        let v = if i.checked_rem(2) == Some(1) {
            let twice = x.saturating_mul(2);
            if twice > 9 { twice.saturating_sub(9) } else { twice }
        } else {
            x
        };
        acc.saturating_add(v)
    });
    sum.checked_rem(10) == Some(0)
}

/// An expiry as typed: the digits with their own slash once the month is in.
#[must_use]
pub fn format_expiry(raw: &str) -> String {
    let d = digits(raw, 4);
    match (d.get(..2), d.get(2..)) {
        (Some(m), Some(y)) if !y.is_empty() => format!("{m}/{y}"),
        (Some(m), _) if raw.contains('/') || d.len() == 2 => format!("{m}/"),
        _ => d,
    }
}

/// Every string the picker writes or announces.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct PaymentMethodPickerLabels {
    /// "Pay with".
    pub title: String,
    /// "Pay".
    pub pay: String,
    /// "with".
    pub with: String,
    /// "Paying…".
    pub paying: String,
    /// "Paid".
    pub paid: String,
    /// "Nothing was charged."
    pub nothing_charged: String,
    /// "Expires".
    pub expires: String,
    /// "Expires this month".
    pub expires_this_month: String,
    /// "Expired".
    pub expired: String,
    /// "Update it in your wallet to use it again."
    pub fix_expired: String,
    /// "Add a card".
    pub add_card: String,
    /// "Card number".
    pub number: String,
    /// "Expiry (MM/YY)".
    pub expiry: String,
    /// "Security code".
    pub cvc: String,
    /// "Save this card".
    pub save: String,
    /// "Add card".
    pub add: String,
    /// "Cancel".
    pub cancel: String,
    /// "Check the card number".
    pub bad_number: String,
    /// "Check the expiry date".
    pub bad_expiry: String,
    /// "Check the security code".
    pub bad_cvc: String,
    /// "No saved methods yet".
    pub empty: String,
}

impl Default for PaymentMethodPickerLabels {
    fn default() -> Self {
        let s = |x: &str| x.to_owned();
        Self {
            title: s("Pay with"),
            pay: s("Pay"),
            with: s("with"),
            paying: s("Paying…"),
            paid: s("Paid"),
            nothing_charged: s("Nothing was charged."),
            expires: s("Expires"),
            expires_this_month: s("Expires this month"),
            expired: s("Expired"),
            fix_expired: s("Update it in your wallet to use it again."),
            add_card: s("Add a card"),
            number: s("Card number"),
            expiry: s("Expiry (MM/YY)"),
            cvc: s("Security code"),
            save: s("Save this card"),
            add: s("Add card"),
            cancel: s("Cancel"),
            bad_number: s("Check the card number"),
            bad_expiry: s("Check the expiry date"),
            bad_cvc: s("Check the security code"),
            empty: s("No saved methods yet"),
        }
    }
}

/// A payment method picker.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct PaymentMethodPickerProps {
    /// The saved methods.
    pub methods: Vec<PaymentMethod>,
    /// The chosen id, controlled.
    pub value: Option<String>,
    /// The chosen id to start with.
    pub default_value: Option<String>,
    /// The choice changed.
    pub on_value_change: Option<Callback<String>>,
    /// The amount, named in the header and on Pay.
    pub amount: f64,
    /// ISO currency code. Default USD.
    pub currency: String,
    /// Pay with the chosen method.
    pub on_pay: Option<Callback<(String, ActionReply)>>,
    /// Add a card: answer with the saved method to select it.
    pub on_add_card: Option<Callback<(NewCard, Answer<PaymentMethod>)>>,
    /// Today as an ISO date for the expiry checks; default the wall clock.
    pub today: Option<String>,
    /// Months of warning before a card expires. Default 2.
    pub soon_months: u32,
    /// A skeleton.
    pub loading: bool,
    /// Locks the picker.
    pub disabled: bool,
    /// Every string.
    pub labels: PaymentMethodPickerLabels,
}

impl Default for PaymentMethodPickerProps {
    fn default() -> Self {
        Self {
            methods: Vec::new(),
            value: None,
            default_value: None,
            on_value_change: None,
            amount: 0.0,
            currency: "USD".to_owned(),
            on_pay: None,
            on_add_card: None,
            today: None,
            soon_months: 2,
            loading: false,
            disabled: false,
            labels: PaymentMethodPickerLabels::default(),
        }
    }
}

impl PaymentMethodPickerProps {
    /// A picker over `methods` paying `amount`.
    #[must_use]
    pub fn new(methods: Vec<PaymentMethod>, amount: f64) -> Self {
        Self {
            methods,
            amount,
            ..Self::default()
        }
    }

    setters!(
        methods: Vec<PaymentMethod>,
        value: Option<String>,
        default_value: Option<String>,
        amount: f64,
        currency: String,
        today: Option<String>,
        soon_months: u32,
        loading: bool,
        disabled: bool,
        labels: PaymentMethodPickerLabels,
    );

    /// The choice calls `f`.
    #[must_use]
    pub fn on_value_change(mut self, f: impl Fn(String) + 'static) -> Self {
        self.on_value_change = Some(Callback::new(f));
        self
    }

    /// Pay calls `f` with the method id and the reply.
    #[must_use]
    pub fn on_pay(mut self, f: impl Fn(String, ActionReply) + 'static) -> Self {
        self.on_pay = Some(Callback::new(move |(id, r)| f(id, r)));
        self
    }

    /// Add card calls `f` with the card and the answer.
    #[must_use]
    pub fn on_add_card(mut self, f: impl Fn(NewCard, Answer<PaymentMethod>) + 'static) -> Self {
        self.on_add_card = Some(Callback::new(move |(card, a)| f(card, a)));
        self
    }

    /// How `m` stands this month.
    #[must_use]
    pub fn expiry_state(&self, m: &PaymentMethod) -> Expiry {
        let now = self.today.as_deref().and_then(iso_month).or_else(wall_month);
        match (m.expiry.as_deref(), now) {
            (Some(e), Some(now)) => expiry_of(e, now, i64::from(self.soon_months)).unwrap_or(Expiry::Fine),
            _ => Expiry::Fine,
        }
    }

    /// Whether `m` can pay.
    #[must_use]
    pub fn usable(&self, m: &PaymentMethod) -> bool {
        m.unavailable.is_none() && self.expiry_state(m) != Expiry::Expired
    }

    /// Why `m` cannot pay, or when it expires: the words linked to its radio.
    #[must_use]
    pub fn reason(&self, m: &PaymentMethod) -> Option<String> {
        let l = &self.labels;
        if let Some(why) = &m.unavailable {
            return Some(why.clone());
        }
        let e = m.expiry.clone().unwrap_or_default();
        match self.expiry_state(m) {
            Expiry::Expired => Some(format!("{} {e}. {}", l.expired, l.fix_expired)),
            Expiry::Soon(0) => Some(l.expires_this_month.clone()),
            Expiry::Soon(_) => Some(format!("{} {e}", l.expires)),
            Expiry::Fine => m.note.clone(),
        }
    }

    fn ids(&self) -> Vec<String> {
        self.methods.iter().map(|m| m.id.clone()).collect()
    }
}

#[derive(Clone, Copy)]
struct Picker {
    c: ChatcnHandle,
    data: Computed<PaymentMethodPickerProps>,
    latest: Latest<PaymentMethodPickerProps>,
    local: Signal<Option<String>>,
    pending: Signal<Pending>,
    attempts: Signal<u64>,
    press: OnePress,
    paid_with: Signal<Option<String>>,
    adding: Signal<bool>,
    card: Signal<Pending>,
    card_attempts: Signal<u64>,
    saved: Signal<Option<PaymentMethod>>,
}

impl Picker {
    /// The chosen id: as given, else picked, else the first usable method.
    fn chosen(self) -> Option<String> {
        self.data.with(|p| {
            let wanted = p
                .value
                .clone()
                .or_else(|| self.local.get())
                .or_else(|| p.default_value.clone());
            wanted
                .filter(|id| p.methods.iter().any(|m| &m.id == id && p.usable(m)))
                .or_else(|| p.methods.iter().find(|m| p.usable(m)).map(|m| m.id.clone()))
        })
    }

    fn method(self, id: &str) -> Option<PaymentMethod> {
        self.data.with(|p| p.methods.iter().find(|m| m.id == id).cloned())
    }

    fn pick(self, id: String) {
        if self.latest.now(|p| p.disabled) {
            return;
        }
        if self.latest.now(|p| p.value.is_none()) {
            self.local.set(Some(id.clone()));
        }
        if let Some(cb) = self.latest.now(|p| p.on_value_change.clone()) {
            let _ = cb.call(id);
        }
    }

    fn busy(self) -> bool {
        matches!(self.pending.get(), Pending::Busy(_))
    }

    fn pay(self) {
        if self.latest.now(|p| p.disabled) || gui::untrack(|| self.busy()) {
            return;
        }
        let Some(id) = gui::untrack(|| self.chosen()) else {
            return;
        };
        let Some(cb) = self.latest.now(|p| p.on_pay.clone()) else {
            return;
        };
        self.paid_with.set(gui::untrack(|| self.method(&id)).map(|m| m.name()));
        self.press.run(|| {
            let reply = ActionReply::start(self.pending, self.attempts);
            let _ = cb.call((id, reply));
        });
    }
}

/// A payment method picker showing `props` (a value, or a closure).
pub fn payment_method_picker<M>(props: impl IntoValue<PaymentMethodPickerProps, M>) -> Element {
    let props = props.into_value();
    once::component(move || {
        let c = use_chatcn();
        let latest = Latest::new(props.clone());
        let data = Computed::new(move || crate::read(&props));
        let pending = Signal::new(Pending::Idle);
        let k = Picker {
            c,
            data,
            latest,
            local: Signal::new(None),
            pending,
            attempts: Signal::new(0),
            press: OnePress::new(move || pending.get()),
            paid_with: Signal::new(None),
            adding: Signal::new(false),
            card: Signal::new(Pending::Idle),
            card_attempts: Signal::new(0),
            saved: Signal::new(None),
        };
        // A saved card is selected and the form closes.
        gui::watch(
            move || k.card.get(),
            move |s: &Pending, _| {
                if matches!(s, Pending::Done(_)) {
                    k.adding.set(false);
                    if let Some(m) = k.saved.get_untracked() {
                        k.saved.set(None);
                        k.pick(m.id);
                    }
                }
            },
        );
        col(12.0)
            .named("payment-method-picker")
            .width(pct(100.0))
            .max_width(420.0)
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
                    .child(text_bound(move || data.with(|p| p.labels.title.clone())).font_weight(500))
                    .child(
                        text_bound(move || data.with(|p| format_price(p.amount, &p.currency)))
                            .named("payment-method-picker-amount")
                            .tabular_nums(true)
                            .font_weight(600),
                    ),
            )
            .child(dynamic_view(
                move || data.with(|p| p.loading),
                move |l: &bool| {
                    if *l {
                        loading(
                            c,
                            "payment-method-picker-loading",
                            &[(None, 44.0), (None, 44.0), (None, 32.0)],
                        )
                        .into_element()
                    } else {
                        col(10.0)
                            .child(methods(k))
                            .child(add_card(k))
                            .child(pay_row(k))
                            .into_element()
                    }
                },
            ))
    })
    .into_element()
}

/// A small drawn card: the last four on a dark rounded rectangle; a wallet or bank shows its glyph.
fn mark(c: ChatcnHandle, m: &PaymentMethod) -> Div {
    let tile = div()
        .aria_hidden(true)
        .flex_shrink(0.0)
        .width(36.0)
        .height(24.0)
        .radius(4.0)
        .display(Display::Flex)
        .align_items(Align::End)
        .justify_content(Justify::End)
        .padding(3.0);
    match m.kind {
        MethodKind::Card => {
            let last = m.last4.clone().unwrap_or_default();
            tile.background(move || c.get().fg).child(
                text_bound(move || last.clone())
                    .text_size(8.0)
                    .tabular_nums(true)
                    .text_color(move || c.get().card),
            )
        }
        MethodKind::Wallet => tile
            .justify_content(Justify::Center)
            .align_items(Align::Center)
            .border(1.0)
            .border_color(move || c.get().border)
            .child(icon(glyphs::wallet()).size(14.0)),
        MethodKind::Bank => tile
            .justify_content(Justify::Center)
            .align_items(Align::Center)
            .border(1.0)
            .border_color(move || c.get().border)
            .child(icon(glyphs::landmark()).size(14.0)),
    }
}

fn methods(k: Picker) -> impl IntoElement {
    let Picker { c, data, .. } = k;
    dynamic_view(
        move || data.with(PaymentMethodPickerProps::ids),
        move |ids: &Vec<String>| {
            if ids.is_empty() {
                return text_bound(move || data.with(|p| p.labels.empty.clone()))
                    .named("payment-method-picker-empty")
                    .text_color(move || c.get().fg_muted)
                    .into_element();
            }
            let roving: Roving<String> = Roving::new(Keymap::RADIO_GROUP, primitives::use_direction(None));
            let mut group = col(6.0)
                .named("payment-method-picker-methods")
                .role(Role::RadioGroup)
                .aria_label(move || Some(data.with(|p| p.labels.title.clone())));
            for id in ids {
                let first = gui::untrack(|| k.method(id)).unwrap_or_default();
                let (i1, i2, i3, i4, i5) = (id.clone(), id.clone(), id.clone(), id.clone(), id.clone());
                let usable = move || data.with(|p| p.methods.iter().any(|m| m.id == i1 && p.usable(m)));
                let u2 = usable.clone();
                let on = move || k.chosen().as_deref() == Some(i2.as_str());
                let (on2, on3) = (on.clone(), on.clone());
                let reason = move || data.with(|p| p.methods.iter().find(|m| m.id == i3).and_then(|m| p.reason(m)));
                let (r1, r2, r3) = (reason.clone(), reason.clone(), reason);
                let tone = move || {
                    data.with(
                        |p| match p.methods.iter().find(|m| m.id == i4).map(|m| p.expiry_state(m)) {
                            Some(Expiry::Soon(_)) => c.get().status.amber.fg,
                            Some(Expiry::Expired) => c.get().status.red.fg,
                            _ => c.get().fg_muted,
                        },
                    )
                };
                let name = move || k.method(&i5).map(|m| m.name()).unwrap_or_default();
                let n2 = name.clone();
                group = group.child(
                    radio(
                        c,
                        roving,
                        id.clone(),
                        on,
                        move || usable() && !data.with(|p| p.disabled),
                        name,
                        move |v| {
                            k.pick(v);
                        },
                    )
                    .named("payment-method-picker-method")
                    .aria_description(move || r1().unwrap_or_default())
                    .display(Display::Flex)
                    .align_items(Align::Center)
                    .gap(10.0)
                    .padding(10.0)
                    .radius(move || c.get().radius.lg)
                    .border(1.0)
                    .border_color(move || if on2() { c.get().fg } else { c.get().border })
                    .opacity(move || if u2() { 1.0 } else { 0.55 })
                    .child(radio_dot(c, on3))
                    .child(mark(c, &first))
                    .child(
                        col(1.0)
                            .flex_grow(1.0)
                            .min_width(0.0)
                            .child(text_bound(n2).font_weight(500))
                            .child(show(
                                move || r2().is_some(),
                                move || {
                                    let r3 = r3.clone();
                                    text_bound(move || r3().unwrap_or_default())
                                        .text_size(12.0)
                                        .text_color(tone.clone())
                                },
                            )),
                    ),
                );
            }
            group.into_element()
        },
    )
}

/// Add a card: a link that opens one card-shaped form.
fn add_card(k: Picker) -> impl IntoElement {
    let Picker { c, data, adding, .. } = k;
    show(
        move || data.with(|p| p.on_add_card.is_some()),
        move || {
            dynamic_view(
                move || adding.get(),
                move |open: &bool| {
                    if *open {
                        card_form(k).into_element()
                    } else {
                        button(ButtonVariant::Ghost, ButtonSize::Sm)
                            .named("payment-method-picker-add")
                            .disabled(move || data.with(|p| p.disabled))
                            .on_click(move |_| adding.set(true))
                            .child(icon(Icon::Plus).size(14.0))
                            .child(text_bound(move || data.with(|p| p.labels.add_card.clone())))
                            .into_div()
                            .text_color(move || c.get().fg_muted)
                            .into_element()
                    }
                },
            )
        },
    )
}

/// One field of the card form: its label, the box, and its error once it has been left.
fn card_field(
    c: ChatcnHandle,
    name: &'static str,
    field: TextField,
    label: impl Fn() -> String + Clone + 'static,
    error: impl Fn() -> Option<String> + Clone + 'static,
    width: f32,
    tick: impl Fn() -> bool + 'static,
) -> Div {
    let left = Signal::new(false);
    gui::watch(
        move || field.focus.is_focused(),
        move |on: &bool, _| {
            if !*on {
                left.set(true);
            }
        },
    );
    let (e1, e2, e3, e4, e5) = (error.clone(), error.clone(), error.clone(), error.clone(), error);
    let shown = move || left.get() && e1().is_some();
    let l2 = label.clone();
    col(4.0)
        .width(width)
        .child(text_bound(label).text_size(11.0).text_color(move || c.get().fg_muted))
        .child(
            row(6.0)
                .height(32.0)
                .padding_x(8.0)
                .radius(move || c.get().radius.md)
                .border(1.0)
                .border_color(move || {
                    if left.get() && e2().is_some() {
                        c.get().status.red.fg
                    } else {
                        c.get().border
                    }
                })
                .child(
                    text_input(&field)
                        .named(name)
                        .aria_label(move || Some(l2()))
                        .aria_invalid(move || left.get() && e3().is_some())
                        .aria_description(move || {
                            if left.get() {
                                e4().unwrap_or_default()
                            } else {
                                String::new()
                            }
                        })
                        .flex_grow(1.0)
                        .tabular_nums(true)
                        .text_size(13.0)
                        .text_color(move || c.get().fg),
                )
                .child(show(tick, move || {
                    icon(Icon::Check)
                        .size(14.0)
                        .aria_hidden(true)
                        .text_color(move || c.get().status.green.fg)
                        .animation(crate::motion::fade_in(crate::motion::FAST))
                })),
        )
        .child(show(shown, move || {
            let e5 = e5.clone();
            text_bound(move || e5().unwrap_or_default())
                .named("payment-method-picker-field-error")
                .text_size(11.0)
                .text_color(move || c.get().status.red.fg)
        }))
}

fn card_form(k: Picker) -> Div {
    let Picker { c, data, .. } = k;
    let number = TextField::new("");
    let expiry = TextField::new("");
    let cvc = TextField::new("");
    let save = Signal::new(true);
    // The number groups itself and the expiry writes its slash as they are typed.
    gui::watch(
        move || number.text(),
        move |t: &String, _| {
            let g = group_number(t);
            if &g != t {
                number.set_text(g);
            }
        },
    );
    gui::watch(
        move || expiry.text(),
        move |t: &String, was: &String| {
            // A deleted slash deletes the month's last digit with it.
            let f = if was.ends_with('/') && t.len() < was.len() {
                digits(t, 1)
            } else {
                format_expiry(t)
            };
            if &f != t {
                expiry.set_text(f);
            }
        },
    );
    let num_err = move || (!luhn(&number.text())).then(|| data.with(|p| p.labels.bad_number.clone()));
    let exp_err = move || {
        let now = data
            .with(|p| p.today.as_deref().and_then(iso_month))
            .or_else(wall_month);
        let ok = match (expiry_month(&expiry.text()), now) {
            (Some(e), Some(n)) => e >= n,
            (Some(_), None) => true,
            _ => false,
        };
        (!ok).then(|| data.with(|p| p.labels.bad_expiry.clone()))
    };
    let cvc_err = move || {
        let d = digits(&cvc.text(), 5);
        (!(3..=4).contains(&d.len())).then(|| data.with(|p| p.labels.bad_cvc.clone()))
    };
    let busy = move || matches!(k.card.get(), Pending::Busy(_));
    let submit = move || {
        let bad = gui::untrack(|| num_err().is_some() || exp_err().is_some() || cvc_err().is_some());
        if bad || gui::untrack(busy) || k.latest.now(|p| p.disabled) {
            return;
        }
        let Some(cb) = k.latest.now(|p| p.on_add_card.clone()) else {
            return;
        };
        let card = NewCard {
            number: digits(&number.text(), 19),
            expiry: expiry.text(),
            cvc: digits(&cvc.text(), 4),
            save: save.get_untracked(),
        };
        let answer = Answer::start(k.card, k.card_attempts, k.saved);
        let _ = cb.call((card, answer));
    };
    col(10.0)
        .named("payment-method-picker-form")
        .role(Role::Group)
        .aria_label(move || Some(data.with(|p| p.labels.add_card.clone())))
        .padding(12.0)
        .radius(move || c.get().radius.lg)
        .border(1.0)
        .border_color(move || c.get().border)
        .background(move || c.get().fill)
        .animation(rise())
        .on_key_down(move |ev| {
            if ev.is(gui::NamedKey::Enter) {
                submit();
                true
            } else {
                false
            }
        })
        .child(card_field(
            c,
            "payment-method-picker-number",
            number,
            move || data.with(|p| p.labels.number.clone()),
            num_err,
            300.0,
            move || luhn(&number.text()),
        ))
        .child(
            row(10.0)
                .child(card_field(
                    c,
                    "payment-method-picker-expiry",
                    expiry,
                    move || data.with(|p| p.labels.expiry.clone()),
                    exp_err,
                    120.0,
                    || false,
                ))
                .child(card_field(
                    c,
                    "payment-method-picker-cvc",
                    cvc,
                    move || data.with(|p| p.labels.cvc.clone()),
                    cvc_err,
                    100.0,
                    || false,
                )),
        )
        .child(
            row(8.0)
                .child(
                    checkbox()
                        .checked(move || {
                            if save.get() {
                                CheckedState::Checked
                            } else {
                                CheckedState::Unchecked
                            }
                        })
                        .on_change(move |on: bool| save.set(on))
                        .class(move |d| {
                            d.named("payment-method-picker-save")
                                .aria_label(move || Some(data.with(|p| p.labels.save.clone())))
                        }),
                )
                .child(text_bound(move || data.with(|p| p.labels.save.clone())).text_size(12.0)),
        )
        .child(show(
            move || matches!(k.card.get(), Pending::Failed(_)),
            move || {
                error_line(c, "payment-method-picker-card-error", move || match k.card.get() {
                    Pending::Failed(m) => m,
                    _ => String::new(),
                })
            },
        ))
        .child(
            row(8.0)
                .justify_content(Justify::End)
                .child(
                    button(ButtonVariant::Ghost, ButtonSize::Sm)
                        .named("payment-method-picker-cancel")
                        .on_click(move |_| k.adding.set(false))
                        .child(text_bound(move || data.with(|p| p.labels.cancel.clone())))
                        .into_div(),
                )
                .child(
                    button(ButtonVariant::Default, ButtonSize::Sm)
                        .named("payment-method-picker-add-card")
                        .disabled(move || busy() || data.with(|p| p.disabled))
                        .on_click(move |_| submit())
                        .child(show(busy, || shadcn::spinner().size(13.0)))
                        .child(text_bound(move || data.with(|p| p.labels.add.clone())))
                        .into_div(),
                ),
        )
}

fn pay_row(k: Picker) -> Div {
    let Picker { c, data, .. } = k;
    let busy = move || k.busy();
    let pay_words = move || {
        data.with(|p| {
            if k.busy() {
                return p.labels.paying.clone();
            }
            let amount = format_price(p.amount, &p.currency);
            match k.chosen().and_then(|id| k.method(&id)) {
                Some(m) => format!("{} {amount} {} {}", p.labels.pay, p.labels.with, m.name()),
                None => format!("{} {amount}", p.labels.pay),
            }
        })
    };
    col(8.0)
        .child(show(
            move || data.with(|p| p.on_pay.is_some()),
            move || {
                button(ButtonVariant::Default, ButtonSize::Default)
                    .named("payment-method-picker-pay")
                    .disabled(move || {
                        busy()
                            || data.with(|p| p.disabled)
                            || k.chosen().is_none()
                            || matches!(k.pending.get(), Pending::Done(_))
                    })
                    .on_click(move |_| k.pay())
                    .child(show(busy, || shadcn::spinner().size(14.0)))
                    .child(text_bound(pay_words))
                    .into_div()
                    .width(pct(100.0))
            },
        ))
        .child(show(
            move || matches!(k.pending.get(), Pending::Done(_)),
            move || {
                done_line(c, "payment-method-picker-paid", move || {
                    data.with(|p| {
                        format!(
                            "{} {} {} {}",
                            p.labels.paid,
                            format_price(p.amount, &p.currency),
                            p.labels.with,
                            k.paid_with.get().unwrap_or_default()
                        )
                    })
                })
            },
        ))
        .child(show(
            move || matches!(k.pending.get(), Pending::Failed(_)),
            move || {
                error_line(c, "payment-method-picker-declined", move || {
                    let why = match k.pending.get() {
                        Pending::Failed(m) => m,
                        _ => String::new(),
                    };
                    data.with(|p| format!("{why} {}", p.labels.nothing_charged).trim().to_owned())
                })
            },
        ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_group_check_and_expiries_judge_the_month() {
        assert_eq!(group_number("4242424242424242"), "4242 4242 4242 4242");
        assert_eq!(group_number("378282246310005"), "3782 822463 10005");
        assert!(luhn("4242 4242 4242 4242"));
        assert!(!luhn("4242 4242 4242 4241"));
        assert_eq!(format_expiry("1228"), "12/28");
        assert_eq!(format_expiry("12"), "12/");
        let now = iso_month("2026-11-19").unwrap_or_default();
        assert_eq!(expiry_of("10/26", now, 2), Some(Expiry::Expired));
        assert_eq!(expiry_of("11/26", now, 2), Some(Expiry::Soon(0)));
        assert_eq!(expiry_of("12/26", now, 2), Some(Expiry::Soon(1)));
        assert_eq!(expiry_of("01/27", now, 2), Some(Expiry::Fine));
    }
}
