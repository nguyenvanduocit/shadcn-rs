//! Order receipt: the record after a purchase. Lines with their totals, the sums on dotted leaders (a description
//! list, the leaders hidden from the reader), refunds struck and tagged, payment, and a return window meter that
//! drains with the days left and turns amber in the last fifth. Receipts arrive still.

use gui::component::{dynamic_view, once, show};
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Callback, Computed, Div, Element, Icon, ImageSource, Role, Signal, div, icon, image, text, text_bound};
use shadcn::{ButtonSize, ButtonVariant, button};

use super::parts::{Latest, Pic, col, failed, fold_toggle, format_price, loading, meter, money, row, windowed};
use crate::generative_ui::parts::F;
use crate::hooks::use_copy;
use crate::theme::{ChatcnHandle, use_chatcn};

/// Where the order stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum ReceiptStatus {
    /// Paid.
    #[default]
    Paid,
    /// Refunded in full.
    Refunded,
    /// Some lines refunded.
    PartiallyRefunded,
    /// Cancelled.
    Cancelled,
}

/// One line of the order.
#[derive(Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub struct ReceiptLine {
    /// Its id.
    pub id: String,
    /// What it is.
    pub title: String,
    /// Size, colour.
    pub detail: Option<String>,
    /// Its photo.
    pub image: Option<ImageSource>,
    /// The unit price.
    pub price: f64,
    /// How many. Default 1.
    pub quantity: u32,
    /// Refunded: struck through with a tag.
    pub refunded: bool,
}

impl ReceiptLine {
    /// Line `id`: `title` at `price` each.
    #[must_use]
    pub fn new(id: impl Into<String>, title: impl Into<String>, price: f64) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            price,
            quantity: 1,
            ..Self::default()
        }
    }

    setters!(detail: Option<String>, image: Option<ImageSource>, quantity: u32, refunded: bool);

    /// The line's total: price times quantity.
    #[must_use]
    pub fn total(&self) -> f64 {
        self.price * f64::from(self.quantity)
    }
}

/// The return window.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReturnWindow {
    /// Its length in days.
    pub days: u32,
    /// Days left; zero or less is closed.
    pub days_left: i32,
    /// The last day, as written: "3 Dec".
    pub until: String,
}

impl ReturnWindow {
    /// `days_left` of `days`, until `until`.
    #[must_use]
    pub fn new(days: u32, days_left: i32, until: impl Into<String>) -> Self {
        Self {
            days,
            days_left,
            until: until.into(),
        }
    }

    /// Whether it has closed.
    #[must_use]
    pub const fn closed(&self) -> bool {
        self.days_left <= 0
    }

    /// The share left, 0 to 1.
    #[must_use]
    pub fn share(&self) -> f64 {
        if self.days == 0 {
            return 0.0;
        }
        (f64::from(self.days_left.max(0)) / f64::from(self.days)).clamp(0.0, 1.0)
    }

    /// In its last fifth.
    #[must_use]
    pub fn closing(&self) -> bool {
        !self.closed() && self.share() <= 0.2
    }
}

/// Every string the receipt writes.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct OrderReceiptLabels {
    /// "Order".
    pub order: String,
    /// "Copy order number".
    pub copy: String,
    /// "Copied".
    pub copied: String,
    /// "Paid".
    pub paid: String,
    /// "Refunded".
    pub refunded: String,
    /// "Partly refunded".
    pub partly_refunded: String,
    /// "Cancelled".
    pub cancelled: String,
    /// "Subtotal".
    pub subtotal: String,
    /// "Shipping".
    pub shipping: String,
    /// "Free".
    pub free: String,
    /// "Discount".
    pub discount: String,
    /// "Tax".
    pub tax: String,
    /// "Total".
    pub total: String,
    /// "Net paid".
    pub net_paid: String,
    /// "Paid with".
    pub paid_with: String,
    /// "Ship to".
    pub ship_to: String,
    /// "Show" (Show 3 more).
    pub show: String,
    /// "more".
    pub more: String,
    /// "Show fewer".
    pub fewer: String,
    /// "Return window".
    pub return_window: String,
    /// "days left".
    pub days_left: String,
    /// "until".
    pub until: String,
    /// "Return window closed on".
    pub closed_on: String,
    /// "Start a return".
    pub start_return: String,
    /// "Email".
    pub email: String,
    /// "Call".
    pub call: String,
    /// "Couldn't load the receipt".
    pub error_heading: String,
    /// "Try again".
    pub try_again: String,
}

impl Default for OrderReceiptLabels {
    fn default() -> Self {
        let s = |x: &str| x.to_owned();
        Self {
            order: s("Order"),
            copy: s("Copy order number"),
            copied: s("Copied"),
            paid: s("Paid"),
            refunded: s("Refunded"),
            partly_refunded: s("Partly refunded"),
            cancelled: s("Cancelled"),
            subtotal: s("Subtotal"),
            shipping: s("Shipping"),
            free: s("Free"),
            discount: s("Discount"),
            tax: s("Tax"),
            total: s("Total"),
            net_paid: s("Net paid"),
            paid_with: s("Paid with"),
            ship_to: s("Ship to"),
            show: s("Show"),
            more: s("more"),
            fewer: s("Show fewer"),
            return_window: s("Return window"),
            days_left: s("days left"),
            until: s("until"),
            closed_on: s("Return window closed on"),
            start_return: s("Start a return"),
            email: s("Email"),
            call: s("Call"),
            error_heading: s("Couldn't load the receipt"),
            try_again: s("Try again"),
        }
    }
}

/// A receipt.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct OrderReceiptProps {
    /// The store.
    pub merchant: String,
    /// The order number; it copies.
    pub order_id: Option<String>,
    /// When it was placed, as written.
    pub placed_at: Option<String>,
    /// Where it stands.
    pub status: ReceiptStatus,
    /// The lines.
    pub lines: Vec<ReceiptLine>,
    /// Shipping; `0` reads Free.
    pub shipping: Option<f64>,
    /// A discount, as a positive amount taken off.
    pub discount: Option<f64>,
    /// What the discount is: "Welcome code".
    pub discount_label: Option<String>,
    /// Tax.
    pub tax: Option<f64>,
    /// What the tax is: "VAT".
    pub tax_label: Option<String>,
    /// The total, when it is not the sum.
    pub total: Option<f64>,
    /// Refunded so far: adds Refunded and Net paid.
    pub refunded_amount: Option<f64>,
    /// ISO currency code. Default USD.
    pub currency: String,
    /// How it was paid: "Card ending 4417".
    pub paid_with: Option<String>,
    /// Where it goes.
    pub ship_to: Option<String>,
    /// The return window.
    pub return_window: Option<ReturnWindow>,
    /// Start a return.
    pub on_start_return: Option<Callback<()>>,
    /// The store's email.
    pub email: Option<String>,
    /// The store's phone.
    pub phone: Option<String>,
    /// Opens a link (mailto:, tel:).
    pub on_open_url: Option<Callback<String>>,
    /// Lines shown before the rest fold. Default 3.
    pub visible_lines: usize,
    /// A skeleton.
    pub loading: bool,
    /// Loading failed: what happened.
    pub error: Option<String>,
    /// Try again.
    pub on_retry: Option<Callback<()>>,
    /// Every string.
    pub labels: OrderReceiptLabels,
}

impl Default for OrderReceiptProps {
    fn default() -> Self {
        Self {
            merchant: String::new(),
            order_id: None,
            placed_at: None,
            status: ReceiptStatus::Paid,
            lines: Vec::new(),
            shipping: None,
            discount: None,
            discount_label: None,
            tax: None,
            tax_label: None,
            total: None,
            refunded_amount: None,
            currency: "USD".to_owned(),
            paid_with: None,
            ship_to: None,
            return_window: None,
            on_start_return: None,
            email: None,
            phone: None,
            on_open_url: None,
            visible_lines: 3,
            loading: false,
            error: None,
            on_retry: None,
            labels: OrderReceiptLabels::default(),
        }
    }
}

impl OrderReceiptProps {
    /// A receipt from `merchant` for `lines`.
    #[must_use]
    pub fn new(merchant: impl Into<String>, lines: Vec<ReceiptLine>) -> Self {
        Self {
            merchant: merchant.into(),
            lines,
            ..Self::default()
        }
    }

    setters!(
        merchant: String,
        order_id: Option<String>,
        placed_at: Option<String>,
        status: ReceiptStatus,
        lines: Vec<ReceiptLine>,
        shipping: Option<f64>,
        discount: Option<f64>,
        discount_label: Option<String>,
        tax: Option<f64>,
        tax_label: Option<String>,
        total: Option<f64>,
        refunded_amount: Option<f64>,
        currency: String,
        paid_with: Option<String>,
        ship_to: Option<String>,
        return_window: Option<ReturnWindow>,
        email: Option<String>,
        phone: Option<String>,
        visible_lines: usize,
        loading: bool,
        error: Option<String>,
        labels: OrderReceiptLabels,
    );

    /// Start a return calls `f`.
    #[must_use]
    pub fn on_start_return(mut self, f: impl Fn() + 'static) -> Self {
        self.on_start_return = Some(Callback::new(move |()| f()));
        self
    }

    /// Links open through `f`.
    #[must_use]
    pub fn on_open_url(mut self, f: impl Fn(String) + 'static) -> Self {
        self.on_open_url = Some(Callback::new(f));
        self
    }

    /// Retrying calls `f`.
    #[must_use]
    pub fn on_retry(mut self, f: impl Fn() + 'static) -> Self {
        self.on_retry = Some(Callback::new(move |()| f()));
        self
    }

    /// The lines' sum.
    #[must_use]
    pub fn subtotal(&self) -> f64 {
        self.lines.iter().map(ReceiptLine::total).sum()
    }

    /// The total: as given, or the lines plus shipping and tax, less the discount.
    #[must_use]
    pub fn total_amount(&self) -> f64 {
        self.total.unwrap_or_else(|| {
            self.subtotal() + self.shipping.unwrap_or(0.0) + self.tax.unwrap_or(0.0)
                - self.discount.unwrap_or(0.0).abs()
        })
    }

    /// The sums, label and amount, in order (each one row of the description list). An amount of `None` reads
    /// Free.
    #[must_use]
    pub fn sums(&self) -> Vec<(String, Option<f64>, bool)> {
        let l = &self.labels;
        let mut out = vec![(l.subtotal.clone(), Some(self.subtotal()), false)];
        if let Some(s) = self.shipping {
            out.push((l.shipping.clone(), (s > 0.0).then_some(s), false));
        }
        if let Some(d) = self.discount {
            let label = self.discount_label.clone().unwrap_or_else(|| l.discount.clone());
            out.push((label, Some(-d.abs()), false));
        }
        if let Some(t) = self.tax {
            out.push((self.tax_label.clone().unwrap_or_else(|| l.tax.clone()), Some(t), false));
        }
        out.push((l.total.clone(), Some(self.total_amount()), true));
        if let Some(r) = self.refunded_amount {
            out.push((l.refunded.clone(), Some(-r.abs()), false));
            out.push((l.net_paid.clone(), Some(self.total_amount() - r.abs()), true));
        }
        out
    }

    fn state(&self) -> u8 {
        if self.error.is_some() {
            2
        } else if self.loading {
            1
        } else {
            0
        }
    }

    fn status_words(&self) -> String {
        let l = &self.labels;
        match self.status {
            ReceiptStatus::Paid => l.paid.clone(),
            ReceiptStatus::Refunded => l.refunded.clone(),
            ReceiptStatus::PartiallyRefunded => l.partly_refunded.clone(),
            ReceiptStatus::Cancelled => l.cancelled.clone(),
        }
    }
}

#[derive(Clone, Copy)]
struct Receipt {
    c: ChatcnHandle,
    data: Computed<OrderReceiptProps>,
    latest: Latest<OrderReceiptProps>,
    open: Signal<bool>,
}

impl Receipt {
    fn call(self, f: fn(&OrderReceiptProps) -> Option<Callback<()>>) {
        if let Some(cb) = self.latest.now(f) {
            let _ = cb.call(());
        }
    }

    fn open_url(self, url: String) {
        if let Some(cb) = self.latest.now(|p| p.on_open_url.clone()) {
            let _ = cb.call(url);
        }
    }
}

/// An order receipt showing `props` (a value, or a closure).
pub fn order_receipt<M>(props: impl IntoValue<OrderReceiptProps, M>) -> Element {
    let props = props.into_value();
    once::component(move || {
        let c = use_chatcn();
        let latest = Latest::new(props.clone());
        let data = Computed::new(move || crate::read(&props));
        let k = Receipt {
            c,
            data,
            latest,
            open: Signal::new(false),
        };
        div()
            .named("order-receipt")
            .role(Role::Article)
            .aria_label(move || {
                data.with(|p| {
                    Some(match &p.order_id {
                        Some(id) => format!("{} {id}, {}", p.labels.order, p.merchant),
                        None => p.merchant.clone(),
                    })
                })
            })
            .width(pct(100.0))
            .max_width(440.0)
            .radius(move || c.get().radius.xl)
            .border(1.0)
            .border_color(move || c.get().border)
            .background(move || c.get().card)
            .text_color(move || c.get().fg)
            .text_size(13.0)
            .child(dynamic_view(
                move || data.with(OrderReceiptProps::state),
                move |s: &u8| match s {
                    2 => failed(
                        c,
                        "order-receipt-error",
                        move || data.with(|p| p.labels.error_heading.clone()),
                        move || data.with(|p| p.error.clone().unwrap_or_default()),
                        move || data.with(|p| p.labels.try_again.clone()),
                        move || data.with(|p| p.on_retry.is_some()),
                        move || k.call(|p| p.on_retry.clone()),
                    )
                    .into_element(),
                    1 => loading(
                        c,
                        "order-receipt-loading",
                        &[
                            (Some(140.0), 14.0),
                            (None, 40.0),
                            (None, 40.0),
                            (Some(200.0), 12.0),
                            (None, 12.0),
                        ],
                    )
                    .into_element(),
                    _ => col(0.0)
                        .child(header(k))
                        .child(lines(k))
                        .child(sums(k))
                        .child(footer(k))
                        .into_element(),
                },
            ))
    })
    .into_element()
}

fn header(k: Receipt) -> Div {
    let Receipt { c, data, .. } = k;
    let copier = use_copy();
    row(8.0)
        .named("order-receipt-header")
        .justify_content(Justify::Between)
        .padding(14.0)
        .border_bottom(1.0)
        .border_color(move || c.get().border)
        .child(
            col(2.0)
                .child(
                    text_bound(move || data.with(|p| p.merchant.clone()))
                        .role(Role::Heading)
                        .aria_level(3)
                        .font_weight(500),
                )
                .child(
                    row(6.0)
                        .text_size(12.0)
                        .text_color(move || c.get().fg_muted)
                        .child(show(
                            move || data.with(|p| p.order_id.is_some()),
                            move || {
                                row(4.0)
                                    .child(
                                        text_bound(move || {
                                            data.with(|p| {
                                                format!("{} {}", p.labels.order, p.order_id.clone().unwrap_or_default())
                                            })
                                        })
                                        .named("order-receipt-id")
                                        .tabular_nums(true),
                                    )
                                    .child(
                                        button(ButtonVariant::Ghost, ButtonSize::IconXs)
                                            .named("order-receipt-copy")
                                            .aria_label(move || {
                                                Some(data.with(|p| {
                                                    if copier.copied() {
                                                        p.labels.copied.clone()
                                                    } else {
                                                        p.labels.copy.clone()
                                                    }
                                                }))
                                            })
                                            .on_click(move |_| {
                                                if let Some(id) = data.with_untracked(|p| p.order_id.clone()) {
                                                    copier.copy(id);
                                                }
                                            })
                                            .child(dynamic_view(
                                                move || copier.copied(),
                                                |done: &bool| {
                                                    icon(if *done { Icon::Check } else { Icon::Copy })
                                                        .size(12.0)
                                                        .animation(crate::motion::swap_in(0.8))
                                                        .into_element()
                                                },
                                            ))
                                            .into_div(),
                                    )
                            },
                        ))
                        .child(show(
                            move || data.with(|p| p.placed_at.is_some()),
                            move || {
                                text_bound(move || {
                                    data.with(|p| format!("\u{b7} {}", p.placed_at.clone().unwrap_or_default()))
                                })
                            },
                        )),
                ),
        )
        .child(
            text_bound(move || data.with(OrderReceiptProps::status_words))
                .named("order-receipt-status")
                .padding_x(8.0)
                .padding_y(2.0)
                .radius(999.0)
                .text_size(11.0)
                .font_weight(500)
                .background(move || {
                    let t = c.get();
                    match data.with(|p| p.status) {
                        ReceiptStatus::Paid => t.status.green.bg,
                        ReceiptStatus::Cancelled => t.fill,
                        _ => t.status.amber.bg,
                    }
                })
                .text_color(move || {
                    let t = c.get();
                    match data.with(|p| p.status) {
                        ReceiptStatus::Paid => t.status.green.fg,
                        ReceiptStatus::Cancelled => t.fg_muted,
                        _ => t.status.amber.fg,
                    }
                }),
        )
}

/// The lines, folding after `visible_lines`, windowed.
fn lines(k: Receipt) -> Div {
    let Receipt { c, data, open, .. } = k;
    let shown = Computed::new(move || {
        data.with(|p| {
            if open.get() || p.lines.len() <= p.visible_lines.max(1) {
                p.lines.clone()
            } else {
                p.lines.iter().take(p.visible_lines.max(1)).cloned().collect()
            }
        })
    });
    let hidden = move || data.with(|p| p.lines.len().saturating_sub(p.visible_lines.max(1)));
    col(0.0)
        .named("order-receipt-lines")
        .padding_x(14.0)
        .padding_y(6.0)
        .child(windowed(
            48.0,
            420.0,
            shown,
            |l: &ReceiptLine| l.id.clone(),
            move |line| line_row(k, line),
        ))
        .child(show(
            move || hidden() > 0,
            move || {
                div().padding_y(6.0).child(fold_toggle(
                    c,
                    "order-receipt-fold",
                    move || {
                        if open.get() {
                            data.with(|p| p.labels.fewer.clone())
                        } else {
                            data.with(|p| format!("{} {} {}", p.labels.show, hidden(), p.labels.more))
                        }
                    },
                    move || open.get(),
                    move || open.update(|o| *o = !*o),
                ))
            },
        ))
}

fn line_row(k: Receipt, line: Computed<ReceiptLine>) -> Div {
    let Receipt { c, data, .. } = k;
    let currency = move || data.with(|p| p.currency.clone());
    row(10.0)
        .named("order-receipt-line")
        .padding_y(6.0)
        .child(
            div()
                .aria_hidden(true)
                .size(36.0)
                .flex_shrink(0.0)
                .radius(move || c.get().radius.md)
                .overflow(Overflow::Hidden)
                .background(move || c.get().fill)
                .child(dynamic_view(
                    move || Pic(line.with(|l| l.image.clone())),
                    |pic: &Pic| match &pic.0 {
                        Some(src) => image(src.clone()).size(36.0).into_element(),
                        None => div().into_element(),
                    },
                )),
        )
        .child(
            col(2.0)
                .flex_grow(1.0)
                .child(
                    row(6.0)
                        .child(
                            text_bound(move || line.with(|l| l.title.clone()))
                                .line_clamp(1)
                                .line_through(move || line.with(|l| l.refunded))
                                .text_color(move || {
                                    if line.with(|l| l.refunded) {
                                        c.get().fg_muted
                                    } else {
                                        c.get().fg
                                    }
                                }),
                        )
                        .child(show(
                            move || line.with(|l| l.refunded),
                            move || {
                                text_bound(move || data.with(|p| p.labels.refunded.clone()))
                                    .named("order-receipt-refunded-tag")
                                    .padding_x(5.0)
                                    .radius(move || c.get().radius.sm)
                                    .text_size(10.0)
                                    .font_weight(500)
                                    .background(move || c.get().status.amber.bg)
                                    .text_color(move || c.get().status.amber.fg)
                            },
                        )),
                )
                .child(
                    text_bound(move || {
                        line.with(|l| {
                            let each = if l.quantity > 1 {
                                format!("{} \u{d7} {}", l.quantity, format_price(l.price, &currency()))
                            } else {
                                String::new()
                            };
                            match (&l.detail, each.is_empty()) {
                                (Some(d), false) => format!("{d} \u{b7} {each}"),
                                (Some(d), true) => d.clone(),
                                (None, _) => each,
                            }
                        })
                    })
                    .text_size(12.0)
                    .text_color(move || c.get().fg_subtle),
                ),
        )
        .child(
            div()
                .aria_label(move || {
                    line.with(|l| {
                        let amount = format_price(l.total(), &currency());
                        Some(if l.refunded {
                            format!("{amount}, {}", data.with(|p| p.labels.refunded.clone()))
                        } else {
                            amount
                        })
                    })
                })
                .child(
                    money(c, "order-receipt-line-total", 13.0, move || {
                        (line.with(ReceiptLine::total), currency())
                    })
                    .aria_hidden(true)
                    .line_through(move || line.with(|l| l.refunded)),
                ),
        )
}

/// The sums: a description list, each amount on a dotted leader the reader does not hear.
fn sums(k: Receipt) -> impl IntoElement {
    let Receipt { c, data, .. } = k;
    dynamic_view(
        move || {
            data.with(OrderReceiptProps::sums)
                .into_iter()
                .map(|(l, a, s)| (l, a.map(F), s))
                .collect::<Vec<_>>()
        },
        move |rows: &Vec<(String, Option<F>, bool)>| {
            col(6.0)
                .named("order-receipt-sums")
                .role(Role::DescriptionList)
                .padding_x(14.0)
                .padding_y(10.0)
                .border_top(1.0)
                .border_color(move || c.get().border)
                .children(rows.iter().map(|(label, amount, strong)| {
                    let (label, amount, strong) = (label.clone(), amount.map(|a| a.0), *strong);
                    let free = move || data.with(|p| p.labels.free.clone());
                    row(6.0)
                        .named("order-receipt-sum")
                        .align_items(Align::Baseline)
                        .font_weight(if strong { 600 } else { 400 })
                        .text_size(if strong { 14.0 } else { 13.0 })
                        .child(text(label).role(Role::Term).flex_shrink(0.0))
                        .child(
                            text("\u{b7} ".repeat(80))
                                .aria_hidden(true)
                                .nowrap(true)
                                .overflow(Overflow::Hidden)
                                .flex_grow(1.0)
                                .min_width(8.0)
                                .text_size(11.0)
                                .text_color(move || c.get().fg_faint),
                        )
                        .child(
                            div().role(Role::Definition).child(match amount {
                                Some(v) => money(
                                    c,
                                    "order-receipt-sum-amount",
                                    if strong { 14.0 } else { 13.0 },
                                    move || (v, data.with(|p| p.currency.clone())),
                                )
                                .into_element(),
                                None => text_bound(free).into_element(),
                            }),
                        )
                        .into_element()
                }))
                .into_element()
        },
    )
}

fn footer(k: Receipt) -> Div {
    let Receipt { c, data, .. } = k;
    col(10.0)
        .named("order-receipt-footer")
        .padding(14.0)
        .border_top(1.0)
        .border_color(move || c.get().border)
        .text_size(12.0)
        .child(show(
            move || data.with(|p| p.paid_with.is_some() || p.ship_to.is_some()),
            move || {
                col(4.0)
                    .text_color(move || c.get().fg_muted)
                    .child(show(
                        move || data.with(|p| p.paid_with.is_some()),
                        move || {
                            text_bound(move || {
                                data.with(|p| {
                                    format!("{} {}", p.labels.paid_with, p.paid_with.clone().unwrap_or_default())
                                })
                            })
                        },
                    ))
                    .child(show(
                        move || data.with(|p| p.ship_to.is_some()),
                        move || {
                            text_bound(move || {
                                data.with(|p| format!("{} {}", p.labels.ship_to, p.ship_to.clone().unwrap_or_default()))
                            })
                        },
                    ))
            },
        ))
        .child(show(
            move || data.with(|p| p.return_window.is_some()),
            move || window(k),
        ))
        .child(show(
            move || data.with(|p| p.email.is_some() || p.phone.is_some()),
            move || {
                row(6.0)
                    .child(show(
                        move || data.with(|p| p.email.is_some()),
                        move || {
                            button(ButtonVariant::Link, ButtonSize::Xs)
                                .named("order-receipt-email")
                                .on_click(move |_| {
                                    if let Some(e) = data.with_untracked(|p| p.email.clone()) {
                                        k.open_url(format!("mailto:{e}"));
                                    }
                                })
                                .child(text_bound(move || data.with(|p| p.labels.email.clone())))
                                .into_div()
                        },
                    ))
                    .child(show(
                        move || data.with(|p| p.phone.is_some()),
                        move || {
                            button(ButtonVariant::Link, ButtonSize::Xs)
                                .named("order-receipt-phone")
                                .on_click(move |_| {
                                    if let Some(t) = data.with_untracked(|p| p.phone.clone()) {
                                        k.open_url(format!("tel:{}", t.replace(' ', "")));
                                    }
                                })
                                .child(text_bound(move || data.with(|p| p.labels.call.clone())))
                                .into_div()
                        },
                    ))
            },
        ))
}

/// The return window: a meter of the days left (amber in the last fifth), its words, and Start a return; past
/// the date it says the window closed and the button goes.
fn window(k: Receipt) -> Div {
    let Receipt { c, data, .. } = k;
    let w = move || {
        data.with(|p| p.return_window.clone())
            .unwrap_or_else(|| ReturnWindow::new(0, 0, ""))
    };
    let closed = move || w().closed();
    col(6.0)
        .named("order-receipt-return")
        .child(
            row(8.0)
                .justify_content(Justify::Between)
                .child(
                    text_bound(move || {
                        let w = w();
                        data.with(|p| {
                            if w.closed() {
                                format!("{} {}", p.labels.closed_on, w.until)
                            } else {
                                format!(
                                    "{}: {} {} {} {}",
                                    p.labels.return_window, w.days_left, p.labels.days_left, p.labels.until, w.until
                                )
                            }
                        })
                    })
                    .named("order-receipt-return-words")
                    .text_color(move || {
                        if w().closing() {
                            c.get().status.amber.fg
                        } else {
                            c.get().fg_muted
                        }
                    }),
                )
                .child(show(
                    move || !closed() && data.with(|p| p.on_start_return.is_some()),
                    move || {
                        button(ButtonVariant::Outline, ButtonSize::Xs)
                            .named("order-receipt-start-return")
                            .on_click(move |_| k.call(|p| p.on_start_return.clone()))
                            .child(text_bound(move || data.with(|p| p.labels.start_return.clone())))
                            .into_div()
                    },
                )),
        )
        .child(show(
            move || !closed(),
            move || {
                meter(
                    c,
                    "order-receipt-return-meter",
                    move || w().share(),
                    move || {
                        if w().closing() {
                            c.get().status.amber.fg
                        } else {
                            c.get().fg_subtle
                        }
                    },
                )
            },
        ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_total_is_the_lines_shipping_and_tax_less_the_discount() {
        let p = OrderReceiptProps::new(
            "Northfold Supply",
            vec![
                ReceiptLine::new("a", "Daypack", 138.0),
                ReceiptLine::new("b", "Bottle", 24.0).quantity(2),
            ],
        )
        .shipping(Some(0.0))
        .discount(Some(18.6))
        .tax(Some(24.36));
        assert!((p.subtotal() - 186.0).abs() < 1e-9);
        assert!((p.total_amount() - 191.76).abs() < 1e-9);
        let sums = p.sums();
        assert_eq!(sums.get(1).map(|s| s.1), Some(None), "free shipping reads Free");
        assert!(ReturnWindow::new(30, 5, "3 Dec").closing());
        assert!(!ReturnWindow::new(30, 7, "3 Dec").closing());
        assert!(ReturnWindow::new(30, 0, "3 Dec").closed());
    }
}
