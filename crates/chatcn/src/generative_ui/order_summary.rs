//! Order summary: the last step of agentic checkout. Every line, charge and address in tabular figures, then a
//! purchase that cannot happen by accident: hold to pay (a linear fill over `hold_ms`; letting go early snaps it
//! back), or press once to arm and once to confirm (the step disarms after 8 s). Processing, placed and failed say
//! so in words.
//!
//! The engine has no key-up event, so a held Space or Enter cannot be timed: from the keyboard, hold mode arms on
//! the first press and pays on the second, as step mode does.

use std::time::Duration;

use gui::component::{dynamic_view, once, show};
use gui::events::DragPhase;
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{
    Callback, Computed, Div, Element, Icon, ImageSource, Interaction, NamedKey, Role, Signal, div, icon, image,
    text_bound,
};
use shadcn::{ButtonSize, ButtonVariant, button};

use super::glyphs;
use super::parts::{ActionReply, Pending, Timer, block, format_money_exact, release_on_change};
use crate::agents::parts::{Latest, Pic, announcer};
use crate::motion;
use crate::theme::{ChatcnHandle, use_chatcn};

/// How long an armed step waits for its confirm.
const ARMED: Duration = Duration::from_secs(8);

/// A line of the order.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct OrderItem {
    /// Its id.
    pub id: String,
    /// What it is.
    pub title: String,
    /// How many.
    pub quantity: u32,
    /// The price of one, in major units.
    pub unit_price: f64,
    /// Size, colour: "EU 42, Moss".
    pub detail: Option<String>,
    /// A thumbnail.
    pub image: Option<ImageSource>,
}

impl OrderItem {
    /// `quantity` of `title` at `unit_price`.
    #[must_use]
    pub fn new(id: impl Into<String>, title: impl Into<String>, quantity: u32, unit_price: f64) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            quantity,
            unit_price,
            ..Self::default()
        }
    }

    setters!(detail: Option<String>, image: Option<ImageSource>);

    fn amount(&self) -> f64 {
        f64::from(self.quantity) * self.unit_price
    }
}

/// A discount line.
#[derive(Clone, Debug, PartialEq)]
pub struct OrderDiscount {
    /// "Welcome code".
    pub label: String,
    /// How much comes off, positive.
    pub amount: f64,
}

/// The card paying.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PaymentMethod {
    /// Visa, as text.
    pub brand: String,
    /// The last four digits.
    pub last4: String,
    /// "08/28".
    pub expiry: Option<String>,
}

/// Where it goes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShippingAddress {
    /// Who.
    pub name: String,
    /// The address, a line each.
    pub lines: Vec<String>,
}

/// Hold to pay, or arm then confirm.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum ConfirmMode {
    /// Press and hold until the bar fills.
    #[default]
    Hold,
    /// Place order arms Confirm and pay.
    Step,
}

/// Where the order stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum OrderStatus {
    /// Being reviewed.
    #[default]
    Review,
    /// Being placed.
    Processing,
    /// Placed.
    Success,
    /// Not placed.
    Failed,
}

/// The whole summary, or the items folded behind a count.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum OrderLayout {
    /// Every line shown.
    #[default]
    Full,
    /// Items fold behind a count.
    Compact,
}

/// Every string the summary shows or announces.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct OrderSummaryLabels {
    /// "Review your order".
    pub title: String,
    /// "With" (With Fieldhouse Running).
    pub with: String,
    /// "item", "items".
    pub items: [String; 2],
    /// "Qty".
    pub qty: String,
    /// "Subtotal".
    pub subtotal: String,
    /// "Shipping".
    pub shipping: String,
    /// "Free".
    pub free: String,
    /// "Tax".
    pub tax: String,
    /// "Total".
    pub total: String,
    /// "Payment".
    pub payment: String,
    /// "Expires".
    pub expires: String,
    /// "Ship to".
    pub ship_to: String,
    /// "Change".
    pub change: String,
    /// "Hold to pay".
    pub hold: String,
    /// "Nothing is charged until the bar fills."
    pub hold_hint: String,
    /// "Press and hold for {s} seconds to pay".
    pub hold_how: String,
    /// "Place order".
    pub place: String,
    /// "Confirm and pay".
    pub confirm: String,
    /// "Press Confirm and pay to place the order."
    pub armed: String,
    /// "Placing your order".
    pub processing: String,
    /// "Order placed".
    pub placed: String,
    /// "Order" (Order #A-1042).
    pub order: String,
    /// "Payment failed".
    pub failed: String,
    /// "Nothing was charged. Try again or use another card."
    pub failed_default: String,
    /// "Cancel order".
    pub cancel: String,
    /// "Your cart is empty".
    pub empty: String,
    /// "Still adding items".
    pub assembling: String,
    /// "Show items", "Hide items".
    pub fold: [String; 2],
}

impl Default for OrderSummaryLabels {
    fn default() -> Self {
        let s = |x: &str| x.to_owned();
        Self {
            title: s("Review your order"),
            with: s("With"),
            items: [s("item"), s("items")],
            qty: s("Qty"),
            subtotal: s("Subtotal"),
            shipping: s("Shipping"),
            free: s("Free"),
            tax: s("Tax"),
            total: s("Total"),
            payment: s("Payment"),
            expires: s("Expires"),
            ship_to: s("Ship to"),
            change: s("Change"),
            hold: s("Hold to pay"),
            hold_hint: s("Nothing is charged until the bar fills."),
            hold_how: s("Press and hold to pay"),
            place: s("Place order"),
            confirm: s("Confirm and pay"),
            armed: s("Press Confirm and pay to place the order."),
            processing: s("Placing your order"),
            placed: s("Order placed"),
            order: s("Order"),
            failed: s("Payment failed"),
            failed_default: s("Nothing was charged. Try again or use another card."),
            cancel: s("Cancel order"),
            empty: s("Your cart is empty"),
            assembling: s("Still adding items"),
            fold: [s("Show items"), s("Hide items")],
        }
    }
}

/// An order to confirm.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct OrderSummaryProps {
    /// The store.
    pub merchant: Option<String>,
    /// The lines; none shows Your cart is empty.
    pub items: Vec<OrderItem>,
    /// Worked out from the items when not given.
    pub subtotal: Option<f64>,
    /// Worked out when not given.
    pub total: Option<f64>,
    /// Shipping; 0 reads Free.
    pub shipping: Option<f64>,
    /// "Arrives Thu, Oct 29".
    pub shipping_label: Option<String>,
    /// Tax.
    pub tax: Option<f64>,
    /// A discount.
    pub discount: Option<OrderDiscount>,
    /// ISO currency code. Default USD.
    pub currency: String,
    /// The card.
    pub payment: Option<PaymentMethod>,
    /// The address.
    pub shipping_address: Option<ShippingAddress>,
    /// Shows Change by the payment.
    pub on_change_payment: Option<Callback<()>>,
    /// Shows Change by the address.
    pub on_change_address: Option<Callback<()>>,
    /// Hold or step.
    pub confirm_mode: ConfirmMode,
    /// How long to hold, in ms. Default 1200.
    pub hold_ms: u32,
    /// Pay: answer the reply with `done(order number)` or `failed(what to do)`.
    pub on_confirm: Option<Callback<ActionReply>>,
    /// Shows Cancel order.
    pub on_cancel: Option<Callback<()>>,
    /// Where the order stands, controlled.
    pub status: Option<OrderStatus>,
    /// The order number, controlled.
    pub order_number: Option<String>,
    /// The failure, controlled.
    pub error: Option<String>,
    /// A note after success.
    pub receipt_note: Option<String>,
    /// Full or compact.
    pub layout: OrderLayout,
    /// A skeleton in the final shape.
    pub loading: bool,
    /// Still being assembled: nothing can be paid.
    pub streaming: bool,
    /// Every string.
    pub labels: OrderSummaryLabels,
}

impl Default for OrderSummaryProps {
    fn default() -> Self {
        Self {
            merchant: None,
            items: Vec::new(),
            subtotal: None,
            total: None,
            shipping: None,
            shipping_label: None,
            tax: None,
            discount: None,
            currency: "USD".to_owned(),
            payment: None,
            shipping_address: None,
            on_change_payment: None,
            on_change_address: None,
            confirm_mode: ConfirmMode::Hold,
            hold_ms: 1200,
            on_confirm: None,
            on_cancel: None,
            status: None,
            order_number: None,
            error: None,
            receipt_note: None,
            layout: OrderLayout::Full,
            loading: false,
            streaming: false,
            labels: OrderSummaryLabels::default(),
        }
    }
}

impl OrderSummaryProps {
    /// An order of `items`.
    #[must_use]
    pub fn new(items: Vec<OrderItem>) -> Self {
        Self {
            items,
            ..Self::default()
        }
    }

    setters!(
        merchant: Option<String>,
        items: Vec<OrderItem>,
        subtotal: Option<f64>,
        total: Option<f64>,
        shipping: Option<f64>,
        shipping_label: Option<String>,
        tax: Option<f64>,
        discount: Option<OrderDiscount>,
        currency: String,
        payment: Option<PaymentMethod>,
        shipping_address: Option<ShippingAddress>,
        confirm_mode: ConfirmMode,
        hold_ms: u32,
        status: Option<OrderStatus>,
        order_number: Option<String>,
        error: Option<String>,
        receipt_note: Option<String>,
        layout: OrderLayout,
        loading: bool,
        streaming: bool,
        labels: OrderSummaryLabels,
    );

    /// Paying calls `f` with the reply to answer.
    #[must_use]
    pub fn on_confirm(mut self, f: impl Fn(ActionReply) + 'static) -> Self {
        self.on_confirm = Some(Callback::new(f));
        self
    }

    /// Cancel order calls `f`.
    #[must_use]
    pub fn on_cancel(mut self, f: impl Fn() + 'static) -> Self {
        self.on_cancel = Some(Callback::new(move |()| f()));
        self
    }

    /// Change by the payment calls `f`.
    #[must_use]
    pub fn on_change_payment(mut self, f: impl Fn() + 'static) -> Self {
        self.on_change_payment = Some(Callback::new(move |()| f()));
        self
    }

    /// Change by the address calls `f`.
    #[must_use]
    pub fn on_change_address(mut self, f: impl Fn() + 'static) -> Self {
        self.on_change_address = Some(Callback::new(move |()| f()));
        self
    }

    /// The subtotal: given, or the items' sum.
    #[must_use]
    pub fn subtotal_value(&self) -> f64 {
        self.subtotal
            .unwrap_or_else(|| self.items.iter().map(OrderItem::amount).sum())
    }

    /// The total: given, or subtotal, shipping and tax less the discount.
    #[must_use]
    pub fn total_value(&self) -> f64 {
        self.total.unwrap_or_else(|| {
            self.subtotal_value() + self.shipping.unwrap_or_default() + self.tax.unwrap_or_default()
                - self.discount.as_ref().map_or(0.0, |d| d.amount)
        })
    }

    fn money(&self, v: f64) -> String {
        format_money_exact(v, &self.currency)
    }

    /// How many items: "3 items".
    #[must_use]
    pub fn count_text(&self) -> String {
        let n: u32 = self.items.iter().map(|i| i.quantity).fold(0, u32::saturating_add);
        let [one, many] = &self.labels.items;
        format!("{n} {}", if n == 1 { one } else { many })
    }

    /// The charges as label and amount, in order.
    #[must_use]
    pub fn charges(&self) -> Vec<(String, String)> {
        let l = &self.labels;
        let mut out = vec![(l.subtotal.clone(), self.money(self.subtotal_value()))];
        if let Some(s) = self.shipping {
            let label = match &self.shipping_label {
                Some(x) => format!("{} \u{b7} {x}", l.shipping),
                None => l.shipping.clone(),
            };
            let amount = if s == 0.0 { l.free.clone() } else { self.money(s) };
            out.push((label, amount));
        }
        if let Some(d) = &self.discount {
            out.push((d.label.clone(), format!("-{}", self.money(d.amount))));
        }
        if let Some(t) = self.tax {
            out.push((l.tax.clone(), self.money(t)));
        }
        out
    }

    fn line_detail(&self, item: &OrderItem) -> String {
        let count = if item.quantity == 1 {
            format!("{} 1", self.labels.qty)
        } else {
            format!("{} \u{d7} {}", item.quantity, self.money(item.unit_price))
        };
        match &item.detail {
            Some(d) => format!("{d} \u{b7} {count}"),
            None => count,
        }
    }

    fn state(&self) -> u8 {
        if self.loading {
            2
        } else if self.items.is_empty() && !self.streaming {
            1
        } else {
            0
        }
    }
}

#[derive(Clone, Copy)]
struct Order {
    c: ChatcnHandle,
    data: Computed<OrderSummaryProps>,
    latest: Latest<OrderSummaryProps>,
    pending: Signal<Pending>,
    attempts: Signal<u64>,
    /// The pointer holds the pay button.
    holding: Signal<bool>,
    /// Step: Place order was pressed; Confirm and pay is live.
    armed: Signal<bool>,
    said: Signal<String>,
    open: Signal<bool>,
}

impl Order {
    fn status(self) -> OrderStatus {
        if let Some(s) = self.data.with(|p| p.status) {
            return s;
        }
        match self.pending.get() {
            Pending::Busy(_) => OrderStatus::Processing,
            Pending::Done(_) => OrderStatus::Success,
            Pending::Failed(_) => OrderStatus::Failed,
            Pending::Idle => OrderStatus::Review,
        }
    }

    fn order_number(self) -> Option<String> {
        self.data
            .with(|p| p.order_number.clone())
            .or_else(|| match self.pending.get() {
                Pending::Done(r) => r,
                _ => None,
            })
    }

    fn error(self) -> String {
        if let Pending::Failed(m) = self.pending.get()
            && !m.is_empty()
        {
            return m;
        }
        self.data
            .with(|p| p.error.clone().unwrap_or_else(|| p.labels.failed_default.clone()))
    }

    /// Paying is open: reviewing (or failed, to try again), assembled, not already placing.
    /// A payment sent and not answered guards the order even when the caller controls its status, until that
    /// status changes (the watch in `order_summary` lets the request go then).
    fn payable(self) -> bool {
        !matches!(self.pending.get(), Pending::Busy(_))
            && matches!(self.status(), OrderStatus::Review | OrderStatus::Failed)
            && !self.data.with(|p| p.streaming)
    }

    fn pay(self) {
        self.holding.set(false);
        self.armed.set(false);
        if !gui::untrack(|| self.payable()) {
            return;
        }
        let words = self.latest.now(|p| format!("{}\u{2026}", p.labels.processing));
        self.said.set(words);
        let reply = ActionReply::start(self.pending, self.attempts);
        match self.latest.now(|p| p.on_confirm.clone()) {
            Some(cb) => {
                let _ = cb.call(reply);
            }
            None => reply.done(None),
        }
    }

    fn arm(self, disarm: &Timer) {
        if !gui::untrack(|| self.payable()) {
            return;
        }
        self.armed.set(true);
        let words = self.latest.now(|p| p.labels.armed.clone());
        self.said.set(words);
        let armed = self.armed;
        disarm.start(ARMED, move || {
            if armed.is_alive() {
                armed.set(false);
            }
        });
    }
}

/// An order summary showing `props` (a value, or a closure).
pub fn order_summary<M>(props: impl IntoValue<OrderSummaryProps, M>) -> Element {
    let props = props.into_value();
    once::component(move || {
        let c = use_chatcn();
        let latest = Latest::new(props.clone());
        let data = Computed::new(move || crate::read(&props));
        let k = Order {
            c,
            data,
            latest,
            pending: Signal::new(Pending::Idle),
            attempts: Signal::new(0),
            holding: Signal::new(false),
            armed: Signal::new(false),
            said: Signal::new(String::new()),
            open: Signal::new(false),
        };
        let (hold, disarm) = (Timer::scoped(), Timer::scoped());
        release_on_change(move || data.with(|p| p.status), k.pending);
        gui::watch(
            move || k.pending.get(),
            move |p: &Pending, _| match p {
                Pending::Done(r) => {
                    let words = k.latest.now(|p| match r {
                        Some(n) => format!("{}, {} {n}", p.labels.placed, p.labels.order),
                        None => p.labels.placed.clone(),
                    });
                    k.said.set(words);
                }
                Pending::Failed(_) => {
                    let words = gui::untrack(|| k.error());
                    k.said.set(words);
                }
                _ => {}
            },
        );
        let compact = move || data.with(|p| p.layout == OrderLayout::Compact);
        div()
            .named("order-summary")
            .position(Position::Relative)
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .width(pct(100.0))
            .max_width(460.0)
            .radius(move || c.get().radius.xl)
            .border(1.0)
            .border_color(move || c.get().border)
            .background(move || c.get().card)
            .text_color(move || c.get().fg)
            .text_size(13.0)
            .child(announcer("order-summary-status", move || {
                let s = k.said.get();
                (!s.is_empty()).then_some(s)
            }))
            .child(dynamic_view(
                move || (data.with(OrderSummaryProps::state), compact()),
                move |s: &(u8, bool)| match *s {
                    (2, _) => skeleton(c).into_element(),
                    (1, _) => empty(k).into_element(),
                    (_, compact) => body(k, compact, hold.clone(), disarm.clone()).into_element(),
                },
            ))
    })
    .into_element()
}

fn skeleton(c: ChatcnHandle) -> Div {
    let line = move || {
        div()
            .display(Display::Flex)
            .justify_content(Justify::Between)
            .child(block(c, Some(140.0), 10.0))
            .child(block(c, Some(60.0), 10.0))
    };
    div()
        .named("order-summary-loading")
        .aria_label("Loading")
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(12.0)
        .padding(16.0)
        .child(block(c, Some(150.0), 14.0))
        .child(line())
        .child(line())
        .child(line())
        .child(block(c, None, 36.0))
}

fn empty(k: Order) -> Div {
    let Order { c, data, .. } = k;
    div()
        .named("order-summary-empty")
        .role(Role::Status)
        .display(Display::Flex)
        .align_items(Align::Center)
        .gap(10.0)
        .padding(16.0)
        .child(
            icon(glyphs::shopping_cart())
                .size(15.0)
                .aria_hidden(true)
                .text_color(move || c.get().fg_muted),
        )
        .child(text_bound(move || data.with(|p| p.labels.empty.clone())).font_weight(500))
}

fn line_item(k: Order, i: usize) -> Div {
    let Order { c, data, .. } = k;
    let item = move |f: fn(&OrderSummaryProps, &OrderItem) -> String| {
        move || data.with(|p| p.items.get(i).map(|it| f(p, it)).unwrap_or_default())
    };
    div()
        .named("order-summary-item")
        .role(Role::ListItem)
        .display(Display::Flex)
        .align_items(Align::Center)
        .gap(12.0)
        .child(
            div()
                .aria_hidden(true)
                .size(40.0)
                .flex_shrink(0.0)
                .radius(move || c.get().radius.md)
                .overflow(Overflow::Hidden)
                .border(1.0)
                .border_color(move || c.get().border)
                .background(move || c.get().fill)
                .display(Display::Flex)
                .align_items(Align::Center)
                .justify_content(Justify::Center)
                .text_color(move || c.get().fg_subtle)
                .child(dynamic_view(
                    move || Pic(data.with(|p| p.items.get(i).and_then(|it| it.image.clone()))),
                    |pic: &Pic| match &pic.0 {
                        Some(src) => image(src.clone()).size(40.0).into_element(),
                        None => icon(Icon::Image).size(14.0).into_element(),
                    },
                )),
        )
        .child(
            div()
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .flex_grow(1.0)
                .min_width(0.0)
                .child(text_bound(item(|_, it| it.title.clone())).line_clamp(1))
                .child(
                    text_bound(item(OrderSummaryProps::line_detail))
                        .text_size(12.0)
                        .text_color(move || c.get().fg_subtle),
                ),
        )
        .child(
            text_bound(item(|p, it| p.money(it.amount())))
                .tabular_nums(true)
                .flex_shrink(0.0),
        )
}

fn items(k: Order, compact: bool) -> Div {
    let Order { c, data, open, .. } = k;
    let list = move || {
        dynamic_view(
            move || data.with(|p| p.items.iter().map(|it| it.id.clone()).collect::<Vec<_>>()),
            move |ids: &Vec<String>| {
                div()
                    .named("order-summary-items")
                    .role(Role::List)
                    .display(Display::Flex)
                    .flex_direction(FlexDirection::Column)
                    .gap(10.0)
                    .children((0..ids.len()).map(move |i| line_item(k, i)))
                    .into_element()
            },
        )
    };
    let d = div()
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(10.0);
    let d = if compact {
        d.child(
            div().display(Display::Flex).child(
                button(ButtonVariant::Ghost, ButtonSize::Xs)
                    .named("order-summary-fold")
                    .aria_expanded(move || Some(open.get()))
                    .on_click(move |_| open.set(!open.get_untracked()))
                    .child(text_bound(move || {
                        data.with(|p| {
                            let [show_items, hide_items] = &p.labels.fold;
                            let verb = if open.get() { hide_items } else { show_items };
                            format!("{} \u{b7} {verb}", p.count_text())
                        })
                    }))
                    .child(dynamic_view(
                        move || open.get(),
                        |o: &bool| {
                            icon(if *o { Icon::ChevronUp } else { Icon::ChevronDown })
                                .size(12.0)
                                .into_element()
                        },
                    ))
                    .into_div()
                    .padding_left(0.0)
                    .text_color(move || c.get().fg_muted),
            ),
        )
        .child(show(
            move || open.get(),
            move || {
                let l = div().child(list());
                if motion::reduced() {
                    l
                } else {
                    l.animation(motion::fade_in(0.2))
                }
            },
        ))
    } else {
        d.child(list())
    };
    d.child(show(
        move || data.with(|p| p.streaming),
        move || {
            div()
                .named("order-summary-assembling")
                .display(Display::Flex)
                .align_items(Align::Center)
                .gap(8.0)
                .text_size(12.0)
                .text_color(move || c.get().fg_muted)
                .child(shadcn::spinner().size(12.0))
                .child(text_bound(move || {
                    data.with(|p| format!("{}\u{2026}", p.labels.assembling))
                }))
        },
    ))
}

/// The charges and the total: label and amount per row, money in tabular figures.
fn totals(k: Order) -> Div {
    let Order { c, data, .. } = k;
    div()
        .named("order-summary-totals")
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(8.0)
        .padding_top(12.0)
        .border_top(1.0)
        .border_color(move || c.get().border)
        .child(dynamic_view(
            move || data.with(OrderSummaryProps::charges),
            move |rows: &Vec<(String, String)>| {
                div()
                    .display(Display::Flex)
                    .flex_direction(FlexDirection::Column)
                    .gap(8.0)
                    .children(rows.iter().map(|(label, amount)| {
                        div()
                            .named("order-summary-charge")
                            .role(Role::Group)
                            .aria_label(format!("{label}: {amount}"))
                            .display(Display::Flex)
                            .justify_content(Justify::Between)
                            .gap(12.0)
                            .child(
                                gui::text(label.clone())
                                    .aria_hidden(true)
                                    .text_color(move || c.get().fg_muted),
                            )
                            .child(gui::text(amount.clone()).aria_hidden(true).tabular_nums(true))
                    }))
                    .into_element()
            },
        ))
        .child(
            div()
                .named("order-summary-total")
                .role(Role::Group)
                .aria_label(move || data.with(|p| Some(format!("{}: {}", p.labels.total, p.money(p.total_value())))))
                .display(Display::Flex)
                .justify_content(Justify::Between)
                .align_items(Align::Baseline)
                .padding_top(6.0)
                .child(
                    text_bound(move || data.with(|p| p.labels.total.clone()))
                        .aria_hidden(true)
                        .font_weight(500),
                )
                .child(
                    text_bound(move || data.with(|p| p.money(p.total_value())))
                        .named("order-summary-total-amount")
                        .aria_hidden(true)
                        .text_size(17.0)
                        .font_weight(600)
                        .tabular_nums(true),
                ),
        )
}

/// A Change link-button.
fn change(k: Order, name: &'static str, pick: fn(&OrderSummaryProps) -> Option<Callback<()>>, what: String) -> Div {
    let Order { c, data, latest, .. } = k;
    button(ButtonVariant::Ghost, ButtonSize::Xs)
        .named(name)
        .aria_label(move || Some(data.with(|p| format!("{} {what}", p.labels.change))))
        .on_click(move |_| {
            if let Some(cb) = latest.now(pick) {
                let _ = cb.call(());
            }
        })
        .child(text_bound(move || data.with(|p| p.labels.change.clone())))
        .into_div()
        .text_color(move || c.get().fg_muted)
}

fn payment_and_address(k: Order) -> Div {
    let Order { c, data, .. } = k;
    let block_of = move |name: &'static str,
                         glyph: Icon,
                         title: fn(&OrderSummaryLabels) -> String,
                         lines: fn(&OrderSummaryProps) -> Vec<String>| {
        div()
            .named(name)
            .role(Role::Group)
            .aria_label(move || Some(data.with(|p| title(&p.labels))))
            .display(Display::Flex)
            .align_items(Align::Start)
            .gap(10.0)
            .child(
                icon(glyph)
                    .size(14.0)
                    .aria_hidden(true)
                    .text_color(move || c.get().fg_subtle)
                    .margin_top(2.0),
            )
            .child(
                div()
                    .display(Display::Flex)
                    .flex_direction(FlexDirection::Column)
                    .gap(2.0)
                    .flex_grow(1.0)
                    .min_width(0.0)
                    .child(
                        text_bound(move || data.with(|p| title(&p.labels)))
                            .aria_hidden(true)
                            .text_size(12.0)
                            .text_color(move || c.get().fg_subtle),
                    )
                    .child(dynamic_view(
                        move || data.with(lines),
                        move |ls: &Vec<String>| {
                            div()
                                .display(Display::Flex)
                                .flex_direction(FlexDirection::Column)
                                .gap(2.0)
                                .children(ls.iter().enumerate().map(|(i, l)| {
                                    gui::text(l.clone())
                                        .text_color(move || if i == 0 { c.get().fg } else { c.get().fg_muted })
                                }))
                                .into_element()
                        },
                    )),
            )
    };
    div()
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(12.0)
        .padding_top(12.0)
        .border_top(1.0)
        .border_color(move || c.get().border)
        .child(show(
            move || data.with(|p| p.payment.is_some()),
            move || {
                block_of(
                    "order-summary-payment",
                    Icon::CreditCard,
                    |l| l.payment.clone(),
                    |p| {
                        p.payment
                            .as_ref()
                            .map(|m| {
                                let mut v = vec![format!("{} \u{2022}\u{2022}\u{2022}\u{2022} {}", m.brand, m.last4)];
                                if let Some(e) = &m.expiry {
                                    v.push(format!("{} {e}", p.labels.expires));
                                }
                                v
                            })
                            .unwrap_or_default()
                    },
                )
                .child(show(
                    move || data.with(|p| p.on_change_payment.is_some()),
                    move || {
                        let what = gui::untrack(|| data.with(|p| p.labels.payment.to_lowercase()));
                        change(k, "order-summary-change-payment", |p| p.on_change_payment.clone(), what)
                    },
                ))
            },
        ))
        .child(show(
            move || data.with(|p| p.shipping_address.is_some()),
            move || {
                block_of(
                    "order-summary-address",
                    glyphs::map_pin(),
                    |l| l.ship_to.clone(),
                    |p| {
                        p.shipping_address
                            .as_ref()
                            .map(|a| std::iter::once(a.name.clone()).chain(a.lines.iter().cloned()).collect())
                            .unwrap_or_default()
                    },
                )
                .child(show(
                    move || data.with(|p| p.on_change_address.is_some()),
                    move || {
                        let what = gui::untrack(|| data.with(|p| p.labels.ship_to.to_lowercase()));
                        change(k, "order-summary-change-address", |p| p.on_change_address.clone(), what)
                    },
                ))
            },
        ))
}

/// Hold to pay: the pointer held for `hold_ms` pays, a linear fill wiping across the label; letting go early
/// snaps it back in 200 ms. The keyboard arms on the first press and pays on the second.
fn hold_button(k: Order, hold: Timer, disarm: Timer) -> Div {
    let Order {
        c,
        data,
        holding,
        armed,
        ..
    } = k;
    let i = Interaction::new();
    let off = move || !k.payable();
    let ms = move || data.with(|p| p.hold_ms);
    let (down, up) = (hold.clone(), hold);
    let keys = disarm;
    let words = move || {
        data.with(|p| {
            let total = p.money(p.total_value());
            if armed.get() {
                format!("{} {total}", p.labels.confirm)
            } else {
                format!("{} {total}", p.labels.hold)
            }
        })
    };
    div()
        .named("order-summary-pay")
        .role(Role::Button)
        .aria_label(move || Some(words()))
        .aria_description(move || data.with(|p| p.labels.hold_how.clone()))
        .focusable()
        .unavailable(off)
        .interaction(i)
        .position(Position::Relative)
        .overflow(Overflow::Hidden)
        .display(Display::Flex)
        .align_items(Align::Center)
        .justify_content(Justify::Center)
        .height(36.0)
        .radius(move || c.get().radius.md)
        .background(move || c.get().inset)
        .border(1.0)
        .border_color(move || c.get().border)
        .cursor(Cursor::Pointer)
        .opacity(move || if off() { 0.5 } else { 1.0 })
        .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
        .on_drag(move |ev| match ev.phase {
            DragPhase::Start => {
                if gui::untrack(|| k.payable()) {
                    holding.set(true);
                    let wait = Duration::from_millis(u64::from(gui::untrack(ms)));
                    down.start(wait, move || {
                        if holding.is_alive() && holding.get_untracked() {
                            k.pay();
                        }
                    });
                }
            }
            DragPhase::Move => {}
            DragPhase::End | DragPhase::Cancel => {
                up.stop();
                holding.set(false);
            }
        })
        .on_key_down(move |ev| {
            if !(ev.is(NamedKey::Enter) || ev.is(NamedKey::Space)) {
                return false;
            }
            if armed.get_untracked() {
                keys.stop();
                k.pay();
            } else {
                k.arm(&keys);
            }
            true
        })
        .child(
            div()
                .named("order-summary-fill")
                .aria_hidden(true)
                .position(Position::Absolute)
                .left(0.0)
                .top(0.0)
                .bottom(0.0)
                .width(move || {
                    if holding.get() || armed.get() {
                        pct(100.0)
                    } else {
                        pct(0.0)
                    }
                })
                .background(move || c.get().fg)
                .transition(Properties::WIDTH)
                .ease(Easing::Linear)
                .duration_ms(move || {
                    if holding.get() {
                        f32::from(u16::try_from(ms()).unwrap_or(u16::MAX))
                    } else {
                        200.0
                    }
                }),
        )
        .child(
            div()
                .aria_hidden(true)
                .position(Position::Relative)
                .display(Display::Flex)
                .align_items(Align::Center)
                .gap(8.0)
                .font_weight(500)
                .text_color(move || {
                    if holding.get() || armed.get() {
                        c.get().card
                    } else {
                        c.get().fg
                    }
                })
                .child(icon(glyphs::lock()).size(13.0))
                .child(text_bound(words).tabular_nums(true)),
        )
}

/// Step: Place order arms Confirm and pay (named with the amount), which disarms after 8 s.
fn step_buttons(k: Order, disarm: Timer) -> Div {
    let Order { data, armed, .. } = k;
    let off = move || !k.payable();
    let arm_timer = disarm.clone();
    div().child(dynamic_view(
        move || armed.get(),
        move |on: &bool| {
            if *on {
                let t = disarm.clone();
                button(ButtonVariant::Default, ButtonSize::Default)
                    .named("order-summary-confirm")
                    .disabled(off)
                    .on_click(move |_| {
                        t.stop();
                        k.pay();
                    })
                    .child(icon(glyphs::lock()).size(13.0))
                    .child(text_bound(move || {
                        data.with(|p| format!("{} {}", p.labels.confirm, p.money(p.total_value())))
                    }))
                    .into_div()
                    .width(pct(100.0))
                    .into_element()
            } else {
                let t = arm_timer.clone();
                button(ButtonVariant::Default, ButtonSize::Default)
                    .named("order-summary-place")
                    .disabled(off)
                    .on_click(move |_| k.arm(&t))
                    .child(text_bound(move || data.with(|p| p.labels.place.clone())))
                    .into_div()
                    .width(pct(100.0))
                    .into_element()
            }
        },
    ))
}

/// Placed or failed, in words with an icon.
fn outcome(k: Order) -> Div {
    let Order { c, data, .. } = k;
    div().child(dynamic_view(
        move || k.status(),
        move |s: &OrderStatus| {
            let d = match s {
                OrderStatus::Processing => div()
                    .named("order-summary-processing")
                    .display(Display::Flex)
                    .align_items(Align::Center)
                    .justify_content(Justify::Center)
                    .gap(8.0)
                    .height(36.0)
                    .text_color(move || c.get().fg_muted)
                    .child(shadcn::spinner().size(14.0))
                    .child(text_bound(move || {
                        data.with(|p| format!("{}\u{2026}", p.labels.processing))
                    })),
                OrderStatus::Success => div()
                    .named("order-summary-placed")
                    .display(Display::Flex)
                    .flex_direction(FlexDirection::Column)
                    .gap(4.0)
                    .child(
                        div()
                            .display(Display::Flex)
                            .align_items(Align::Center)
                            .gap(8.0)
                            .text_color(move || c.get().status.green.fg)
                            .font_weight(500)
                            .child(icon(Icon::CircleCheck).size(15.0).aria_hidden(true))
                            .child(text_bound(move || {
                                data.with(|p| match k.order_number() {
                                    Some(n) => format!("{} \u{b7} {} {n}", p.labels.placed, p.labels.order),
                                    None => p.labels.placed.clone(),
                                })
                            })),
                    )
                    .child(show(
                        move || data.with(|p| p.receipt_note.is_some()),
                        move || {
                            text_bound(move || data.with(|p| p.receipt_note.clone().unwrap_or_default()))
                                .text_size(12.0)
                                .text_color(move || c.get().fg_muted)
                        },
                    )),
                OrderStatus::Failed => div()
                    .named("order-summary-failed")
                    .role(Role::Alert)
                    .display(Display::Flex)
                    .align_items(Align::Start)
                    .gap(8.0)
                    .padding(10.0)
                    .radius(move || c.get().radius.md)
                    .background(move || c.get().status.red.bg)
                    .text_color(move || c.get().status.red.fg)
                    .child(icon(Icon::CircleAlert).size(14.0).aria_hidden(true))
                    .child(
                        div()
                            .display(Display::Flex)
                            .flex_direction(FlexDirection::Column)
                            .gap(2.0)
                            .child(text_bound(move || data.with(|p| p.labels.failed.clone())).font_weight(500))
                            .child(text_bound(move || k.error()).text_size(12.0)),
                    ),
                OrderStatus::Review => div(),
            };
            if motion::reduced() {
                d
            } else {
                d.animation(motion::fade_in(motion::FAST))
            }
            .into_element()
        },
    ))
}

fn body(k: Order, compact: bool, hold: Timer, disarm: Timer) -> Div {
    let Order { c, data, latest, .. } = k;
    let pay = move || {
        let (hold, disarm) = (hold.clone(), disarm.clone());
        dynamic_view(
            move || data.with(|p| p.confirm_mode),
            move |m: &ConfirmMode| match m {
                ConfirmMode::Hold => hold_button(k, hold.clone(), disarm.clone()).into_element(),
                ConfirmMode::Step => step_buttons(k, disarm.clone()).into_element(),
            },
        )
    };
    let actions = div()
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(8.0)
        .child(outcome(k))
        .child(show(
            move || matches!(k.status(), OrderStatus::Review | OrderStatus::Failed),
            move || {
                div()
                    .display(Display::Flex)
                    .flex_direction(FlexDirection::Column)
                    .gap(8.0)
                    .child(pay())
                    .child(
                        div()
                            .display(Display::Flex)
                            .align_items(Align::Center)
                            .justify_content(Justify::Between)
                            .gap(8.0)
                            .text_size(12.0)
                            .text_color(move || c.get().fg_subtle)
                            .child(
                                text_bound(move || {
                                    data.with(|p| {
                                        if p.confirm_mode == ConfirmMode::Hold {
                                            p.labels.hold_hint.clone()
                                        } else {
                                            String::new()
                                        }
                                    })
                                })
                                .aria_hidden(true),
                            )
                            .child(show(
                                move || data.with(|p| p.on_cancel.is_some()),
                                move || {
                                    button(ButtonVariant::Ghost, ButtonSize::Xs)
                                        .named("order-summary-cancel")
                                        .on_click(move |_| {
                                            if let Some(cb) = latest.now(|p| p.on_cancel.clone()) {
                                                let _ = cb.call(());
                                            }
                                        })
                                        .child(text_bound(move || data.with(|p| p.labels.cancel.clone())))
                                        .into_div()
                                        .text_color(move || c.get().fg_muted)
                                },
                            )),
                    )
            },
        ));
    div()
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(14.0)
        .padding(16.0)
        .child(
            div()
                .display(Display::Flex)
                .justify_content(Justify::Between)
                .align_items(Align::Start)
                .gap(12.0)
                .child(
                    div()
                        .display(Display::Flex)
                        .flex_direction(FlexDirection::Column)
                        .gap(2.0)
                        .child(
                            text_bound(move || data.with(|p| p.labels.title.clone()))
                                .named("order-summary-title")
                                .role(Role::Heading)
                                .aria_level(3)
                                .font_weight(500),
                        )
                        .child(show(
                            move || data.with(|p| p.merchant.is_some()),
                            move || {
                                text_bound(move || {
                                    data.with(|p| {
                                        format!("{} {}", p.labels.with, p.merchant.clone().unwrap_or_default())
                                    })
                                })
                                .text_size(12.0)
                                .text_color(move || c.get().fg_subtle)
                            },
                        )),
                )
                .child(
                    text_bound(move || data.with(OrderSummaryProps::count_text))
                        .named("order-summary-count")
                        .text_size(12.0)
                        .text_color(move || c.get().fg_subtle),
                ),
        )
        .child(items(k, compact))
        .child(totals(k))
        .child(show(
            move || data.with(|p| p.payment.is_some() || p.shipping_address.is_some()),
            move || payment_and_address(k),
        ))
        .child(actions)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn totals_are_worked_out_and_free_shipping_reads_free() {
        let p = OrderSummaryProps::new(vec![
            OrderItem::new("a", "Brogue", 1, 112.0),
            OrderItem::new("b", "Socks", 2, 24.0),
        ])
        .currency("EUR".to_owned())
        .shipping(Some(0.0))
        .tax(Some(36.8));
        assert_eq!(p.count_text(), "3 items");
        assert!((p.total_value() - 196.8).abs() < 1e-9);
        assert_eq!(p.charges().get(1).map(|c| c.1.as_str()), Some("Free"));
        let socks = p.items.get(1).expect("socks");
        assert_eq!(p.line_detail(socks), "2 \u{d7} \u{20ac}24.00");
    }
}
