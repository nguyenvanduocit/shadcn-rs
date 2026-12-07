//! Cart inline: a cart in a message. Steppers whose minus becomes a bin at one (removing is the same motion as
//! reducing), a Removed row with Undo in the removed line's place until the next change, a subtotal that rolls only
//! the digits that change, a free delivery line that names the exact amount left, and Check out.

use gui::component::{dynamic_view, once, show};
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Callback, Computed, Div, Element, Icon, ImageSource, Role, Signal, div, icon, image, text_bound};
use shadcn::{ButtonSize, ButtonVariant, button};

use super::glyphs;
use super::parts::{
    ActionReply, Latest, OnePress, Pending, Pic, block, col, error_line, format_price, meter, money, rise, rolling,
    row, stepper, windowed,
};
use crate::theme::{ChatcnHandle, use_chatcn};

/// One line of the cart.
#[derive(Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub struct CartLine {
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
    /// How many.
    pub quantity: u32,
    /// The most that can be had: caps the plus.
    pub max: Option<u32>,
    /// A problem with it: "Only 3 left".
    pub issue: Option<String>,
}

impl CartLine {
    /// Line `id`: `quantity` of `title` at `price`.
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

    setters!(detail: Option<String>, image: Option<ImageSource>, max: Option<u32>, issue: Option<String>);

    /// Price times quantity.
    #[must_use]
    pub fn total(&self) -> f64 {
        self.price * f64::from(self.quantity)
    }
}

/// Every string the cart writes or announces.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct CartInlineLabels {
    /// "Cart".
    pub cart: String,
    /// "Subtotal".
    pub subtotal: String,
    /// "Delivery".
    pub delivery: String,
    /// "Free".
    pub free: String,
    /// "Add" (Add $12.00 more for free delivery).
    pub add: String,
    /// "more for free delivery".
    pub more_for_free: String,
    /// "Free delivery".
    pub free_delivery: String,
    /// "Removed".
    pub removed: String,
    /// "Undo".
    pub undo: String,
    /// "Check out".
    pub check_out: String,
    /// "Checking out".
    pub checking_out: String,
    /// "Your cart is empty".
    pub empty: String,
    /// "Checkout failed. Nothing was charged; try again."
    pub checkout_failed: String,
}

impl Default for CartInlineLabels {
    fn default() -> Self {
        let s = |x: &str| x.to_owned();
        Self {
            cart: s("Cart"),
            subtotal: s("Subtotal"),
            delivery: s("Delivery"),
            free: s("Free"),
            add: s("Add"),
            more_for_free: s("more for free delivery"),
            free_delivery: s("Free delivery"),
            removed: s("Removed"),
            undo: s("Undo"),
            check_out: s("Check out"),
            checking_out: s("Checking out"),
            empty: s("Your cart is empty"),
            checkout_failed: s("Checkout failed. Nothing was charged; try again."),
        }
    }
}

/// A cart.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct CartInlineProps {
    /// The lines (the first value when the cart keeps its own copy).
    pub lines: Vec<CartLine>,
    /// Hears every change of the lines; set, the lines are the caller's.
    pub on_lines_change: Option<Callback<Vec<CartLine>>>,
    /// Delivery cost.
    pub shipping: Option<f64>,
    /// The subtotal from which delivery is free.
    pub free_shipping_at: Option<f64>,
    /// ISO currency code. Default USD.
    pub currency: String,
    /// Check out: the lines and the reply to answer (`failed` shows the error).
    pub on_checkout: Option<Callback<(Vec<CartLine>, ActionReply)>>,
    /// A skeleton.
    pub loading: bool,
    /// Locks every control.
    pub disabled: bool,
    /// Every string.
    pub labels: CartInlineLabels,
}

impl Default for CartInlineProps {
    fn default() -> Self {
        Self {
            lines: Vec::new(),
            on_lines_change: None,
            shipping: None,
            free_shipping_at: None,
            currency: "USD".to_owned(),
            on_checkout: None,
            loading: false,
            disabled: false,
            labels: CartInlineLabels::default(),
        }
    }
}

impl CartInlineProps {
    /// A cart of `lines`.
    #[must_use]
    pub fn new(lines: Vec<CartLine>) -> Self {
        Self {
            lines,
            ..Self::default()
        }
    }

    setters!(
        lines: Vec<CartLine>,
        shipping: Option<f64>,
        free_shipping_at: Option<f64>,
        currency: String,
        loading: bool,
        disabled: bool,
        labels: CartInlineLabels,
    );

    /// The lines are the caller's: every change calls `f`.
    #[must_use]
    pub fn on_lines_change(mut self, f: impl Fn(Vec<CartLine>) + 'static) -> Self {
        self.on_lines_change = Some(Callback::new(f));
        self
    }

    /// Check out calls `f` with the lines and the reply.
    #[must_use]
    pub fn on_checkout(mut self, f: impl Fn(Vec<CartLine>, ActionReply) + 'static) -> Self {
        self.on_checkout = Some(Callback::new(move |(l, r)| f(l, r)));
        self
    }
}

/// The delivery line: what is left to free delivery, or that it is free.
#[must_use]
pub fn free_delivery_left(subtotal: f64, free_at: f64) -> Option<f64> {
    let left = free_at - subtotal;
    (left > 0.005).then_some(left)
}

/// A row of the list: a line, or the Undo row a removed line leaves in its place.
#[derive(Clone, Debug, PartialEq, Default)]
enum CartRow {
    #[default]
    None,
    Line(CartLine),
    Removed(CartLine),
}

#[derive(Clone, Copy)]
struct Cart {
    c: ChatcnHandle,
    data: Computed<CartInlineProps>,
    latest: Latest<CartInlineProps>,
    local: Signal<Vec<CartLine>>,
    /// The last removed line and where it was, until the next change.
    removed: Signal<Option<(CartLine, usize)>>,
    pending: Signal<Pending>,
    attempts: Signal<u64>,
    press: OnePress,
}

impl Cart {
    fn lines(self) -> Vec<CartLine> {
        if self.data.with(|p| p.on_lines_change.is_some()) {
            self.data.with(|p| p.lines.clone())
        } else {
            self.local.get()
        }
    }

    fn subtotal(self) -> f64 {
        self.lines().iter().map(CartLine::total).sum()
    }

    fn delivery(self) -> f64 {
        let sub = self.subtotal();
        self.data.with(|p| match (p.shipping, p.free_shipping_at) {
            (_, Some(free)) if free_delivery_left(sub, free).is_none() => 0.0,
            (Some(s), _) => s,
            _ => 0.0,
        })
    }

    fn total(self) -> f64 {
        self.subtotal() + self.delivery()
    }

    fn locked(self) -> bool {
        self.data.with(|p| p.disabled) || matches!(self.pending.get(), Pending::Busy(_))
    }

    /// Every change goes here: it clears the Undo row unless it is the removal itself.
    fn commit(self, next: Vec<CartLine>, removed: Option<(CartLine, usize)>) {
        self.removed.set(removed);
        if self.latest.now(|p| p.on_lines_change.is_none()) {
            self.local.set(next.clone());
        }
        if let Some(cb) = self.latest.now(|p| p.on_lines_change.clone()) {
            let _ = cb.call(next);
        }
    }

    fn set_quantity(self, id: &str, n: u32) {
        if gui::untrack(|| self.locked()) {
            return;
        }
        let mut next = gui::untrack(|| self.lines());
        let Some(at) = next.iter().position(|l| l.id == id) else {
            return;
        };
        if n == 0 {
            let line = next.remove(at);
            self.commit(next, Some((line, at)));
            return;
        }
        if let Some(line) = next.get_mut(at) {
            let n = line.max.map_or(n, |m| n.min(m));
            if line.quantity == n {
                return;
            }
            line.quantity = n;
        }
        self.commit(next, None);
    }

    /// Put the removed line back where it was, unless it is there already.
    fn undo(self) {
        let Some((line, at)) = self.removed.get_untracked() else {
            return;
        };
        let mut next = gui::untrack(|| self.lines());
        if next.iter().any(|l| l.id == line.id) {
            self.removed.set(None);
            return;
        }
        next.insert(at.min(next.len()), line);
        self.commit(next, None);
    }

    fn checkout(self) {
        if gui::untrack(|| self.locked() || self.lines().is_empty()) {
            return;
        }
        let Some(cb) = self.latest.now(|p| p.on_checkout.clone()) else {
            return;
        };
        let lines = gui::untrack(|| self.lines());
        self.press.run(|| {
            let reply = ActionReply::start(self.pending, self.attempts);
            let _ = cb.call((lines, reply));
        });
    }

    fn rows(self) -> Vec<CartRow> {
        let mut rows: Vec<CartRow> = self.lines().into_iter().map(CartRow::Line).collect();
        if let Some((line, at)) = self.removed.get() {
            rows.insert(at.min(rows.len()), CartRow::Removed(line));
        }
        rows
    }
}

/// An inline cart showing `props` (a value, or a closure).
pub fn cart_inline<M>(props: impl IntoValue<CartInlineProps, M>) -> Element {
    let props = props.into_value();
    once::component(move || {
        let c = use_chatcn();
        let latest = Latest::new(props.clone());
        let data = Computed::new(move || crate::read(&props));
        let pending = Signal::new(Pending::Idle);
        let k = Cart {
            c,
            data,
            latest,
            local: Signal::new(gui::untrack(|| data.with(|p| p.lines.clone()))),
            removed: Signal::new(None),
            pending,
            attempts: Signal::new(0),
            press: OnePress::new(move || pending.get()),
        };
        // A controlled cart that changes from outside ends the Undo offer, as any change does.
        gui::watch(
            move || data.with(|p| p.on_lines_change.is_some().then(|| p.lines.clone())),
            move |_: &Option<Vec<CartLine>>, _| {
                if let Some((line, _)) = k.removed.get_untracked()
                    && gui::untrack(|| k.lines()).iter().any(|l| l.id == line.id)
                {
                    k.removed.set(None);
                }
            },
        );
        col(0.0)
            .named("cart-inline")
            .role(Role::Region)
            .aria_label(move || Some(data.with(|p| p.labels.cart.clone())))
            .width(pct(100.0))
            .max_width(460.0)
            .radius(move || c.get().radius.xl)
            .border(1.0)
            .border_color(move || c.get().border)
            .background(move || c.get().card)
            .text_color(move || c.get().fg)
            .text_size(13.0)
            .opacity(move || if data.with(|p| p.disabled) { 0.6 } else { 1.0 })
            .child(dynamic_view(
                move || {
                    (
                        data.with(|p| p.loading),
                        k.lines().is_empty() && k.removed.get().is_none(),
                    )
                },
                move |s: &(bool, bool)| match s {
                    (true, _) => col(10.0)
                        .named("cart-inline-loading")
                        .role(Role::Status)
                        .aria_label("Loading")
                        .padding(14.0)
                        .child(block(c, None, 40.0))
                        .child(block(c, None, 40.0))
                        .child(block(c, Some(160.0), 12.0))
                        .into_element(),
                    (_, true) => row(8.0)
                        .named("cart-inline-empty")
                        .role(Role::Status)
                        .padding(16.0)
                        .text_color(move || c.get().fg_muted)
                        .child(
                            icon(crate::generative_ui::glyphs::shopping_cart())
                                .size(14.0)
                                .aria_hidden(true),
                        )
                        .child(text_bound(move || data.with(|p| p.labels.empty.clone())))
                        .into_element(),
                    _ => col(0.0).child(list(k)).child(summary(k)).into_element(),
                },
            ))
    })
    .into_element()
}

fn list(k: Cart) -> Div {
    let rows = Computed::new(move || k.rows());
    div()
        .named("cart-inline-lines")
        .padding_x(14.0)
        .padding_y(6.0)
        .child(windowed(
            56.0,
            360.0,
            rows,
            |r: &CartRow| match r {
                CartRow::Line(l) => l.id.clone(),
                CartRow::Removed(l) => format!("removed:{}", l.id),
                CartRow::None => String::new(),
            },
            move |item| {
                div().child(dynamic_view(
                    move || item.with(|r| matches!(r, CartRow::Removed(_))),
                    move |removed: &bool| {
                        if *removed {
                            removed_row(k, item)
                        } else {
                            line_row(k, item)
                        }
                        .into_element()
                    },
                ))
            },
        ))
}

fn line_of(row: &CartRow) -> CartLine {
    match row {
        CartRow::Line(l) | CartRow::Removed(l) => l.clone(),
        CartRow::None => CartLine::default(),
    }
}

fn line_row(k: Cart, item: Computed<CartRow>) -> Div {
    let Cart { c, data, .. } = k;
    let line = move || item.with(line_of);
    let id = move || item.with(|r| line_of(r).id);
    let currency = move || data.with(|p| p.currency.clone());
    row(10.0)
        .named("cart-inline-line")
        .padding_y(8.0)
        .animation(rise())
        .child(
            div()
                .aria_hidden(true)
                .size(40.0)
                .flex_shrink(0.0)
                .radius(move || c.get().radius.md)
                .overflow(Overflow::Hidden)
                .background(move || c.get().fill)
                .child(dynamic_view(
                    move || Pic(item.with(|r| line_of(r).image)),
                    |pic: &Pic| match &pic.0 {
                        Some(src) => image(src.clone()).size(40.0).into_element(),
                        None => div().into_element(),
                    },
                )),
        )
        .child(
            col(2.0)
                .flex_grow(1.0)
                .child(text_bound(move || line().title).line_clamp(1))
                .child(
                    text_bound(move || line().detail.unwrap_or_default())
                        .text_size(12.0)
                        .text_color(move || c.get().fg_subtle),
                )
                .child(show(
                    move || item.with(|r| line_of(r).issue.is_some()),
                    move || {
                        row(4.0)
                            .named("cart-inline-issue")
                            .text_size(12.0)
                            .text_color(move || c.get().status.amber.fg)
                            .child(icon(Icon::TriangleAlert).size(11.0).aria_hidden(true))
                            .child(text_bound(move || line().issue.unwrap_or_default()))
                    },
                )),
        )
        .child(stepper(
            c,
            "cart-inline-stepper",
            move || line().title,
            move || line().quantity,
            1,
            move || line().max,
            true,
            move || k.locked(),
            move |n| k.set_quantity(&gui::untrack(id), n),
        ))
        .child(
            div()
                .min_width(72.0)
                .display(Display::Flex)
                .justify_content(Justify::End)
                .child(money(c, "cart-inline-line-total", 13.0, move || {
                    (line().total(), currency())
                })),
        )
}

fn removed_row(k: Cart, item: Computed<CartRow>) -> Div {
    let Cart { c, data, .. } = k;
    row(8.0)
        .named("cart-inline-removed")
        .role(Role::Status)
        .justify_content(Justify::Between)
        .padding_y(8.0)
        .text_color(move || c.get().fg_muted)
        .animation(rise())
        .child(text_bound(move || {
            data.with(|p| format!("{} {}", p.labels.removed, item.with(|r| line_of(r).title)))
        }))
        .child(
            button(ButtonVariant::Ghost, ButtonSize::Xs)
                .named("cart-inline-undo")
                .disabled(move || data.with(|p| p.disabled))
                .on_click(move |_| k.undo())
                .child(icon(glyphs::undo()).size(12.0))
                .child(text_bound(move || data.with(|p| p.labels.undo.clone())))
                .into_div(),
        )
}

fn summary(k: Cart) -> Div {
    let Cart { c, data, .. } = k;
    let currency = move || data.with(|p| p.currency.clone());
    let left = move || {
        data.with(|p| p.free_shipping_at)
            .and_then(|f| free_delivery_left(k.subtotal(), f))
    };
    let words = move || {
        data.with(|p| match left() {
            Some(l) => format!(
                "{} {} {}",
                p.labels.add,
                format_price(l, &p.currency),
                p.labels.more_for_free
            ),
            None => p.labels.free_delivery.clone(),
        })
    };
    col(10.0)
        .padding(14.0)
        .border_top(1.0)
        .border_color(move || c.get().border)
        .child(show(
            move || data.with(|p| p.free_shipping_at.is_some()),
            move || {
                col(6.0)
                    .named("cart-inline-free")
                    .child(
                        row(6.0)
                            .text_size(12.0)
                            .text_color(move || {
                                if left().is_none() {
                                    c.get().status.green.fg
                                } else {
                                    c.get().fg_muted
                                }
                            })
                            .child(show(
                                move || left().is_none(),
                                || icon(Icon::Check).size(12.0).aria_hidden(true),
                            ))
                            .child(text_bound(words).named("cart-inline-free-words")),
                    )
                    .child(meter(
                        c,
                        "cart-inline-free-meter",
                        move || {
                            let at = data.with(|p| p.free_shipping_at.unwrap_or(1.0));
                            if at <= 0.0 { 1.0 } else { k.subtotal() / at }
                        },
                        move || {
                            if left().is_none() {
                                c.get().status.green.fg
                            } else {
                                c.get().fg
                            }
                        },
                    ))
            },
        ))
        .child(
            row(8.0)
                .justify_content(Justify::Between)
                .text_color(move || c.get().fg_muted)
                .child(text_bound(move || data.with(|p| p.labels.subtotal.clone())))
                .child(
                    div()
                        .named("cart-inline-subtotal")
                        .aria_label(move || Some(format_price(k.subtotal(), &currency())))
                        .text_color(move || c.get().fg)
                        .font_weight(500)
                        .child(rolling("cart-inline-subtotal-digits", move || {
                            format_price(k.subtotal(), &currency())
                        })),
                ),
        )
        .child(show(
            move || data.with(|p| p.shipping.is_some() || p.free_shipping_at.is_some()),
            move || {
                row(8.0)
                    .justify_content(Justify::Between)
                    .text_color(move || c.get().fg_muted)
                    .child(text_bound(move || data.with(|p| p.labels.delivery.clone())))
                    .child(
                        text_bound(move || {
                            let d = k.delivery();
                            if d <= 0.0 {
                                data.with(|p| p.labels.free.clone())
                            } else {
                                format_price(d, &currency())
                            }
                        })
                        .tabular_nums(true),
                    )
            },
        ))
        .child(show(
            move || data.with(|p| p.on_checkout.is_some()),
            move || {
                let busy = move || matches!(k.pending.get(), Pending::Busy(_));
                button(ButtonVariant::Default, ButtonSize::Default)
                    .named("cart-inline-checkout")
                    .disabled(move || data.with(|p| p.disabled) || k.lines().is_empty())
                    .aria_label(move || {
                        Some(data.with(|p| {
                            if busy() {
                                p.labels.checking_out.clone()
                            } else {
                                format!("{}, {}", p.labels.check_out, format_price(k.total(), &p.currency))
                            }
                        }))
                    })
                    .on_click(move |_| k.checkout())
                    .child(show(busy, || shadcn::spinner().size(14.0)))
                    .child(text_bound(move || {
                        data.with(|p| {
                            if busy() {
                                p.labels.checking_out.clone()
                            } else {
                                format!("{} \u{b7} {}", p.labels.check_out, format_price(k.total(), &p.currency))
                            }
                        })
                    }))
                    .into_div()
                    .width(pct(100.0))
            },
        ))
        .child(show(
            move || matches!(k.pending.get(), Pending::Failed(_)),
            move || {
                error_line(c, "cart-inline-error", move || match k.pending.get() {
                    Pending::Failed(m) if !m.is_empty() => m,
                    _ => data.with(|p| p.labels.checkout_failed.clone()),
                })
            },
        ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn free_delivery_names_what_is_left() {
        assert_eq!(
            free_delivery_left(388.0, 400.0).map(|l| (l * 100.0).round()),
            Some(1200.0)
        );
        assert_eq!(free_delivery_left(400.0, 400.0), None);
        assert!((CartLine::new("a", "A", 12.5, 3).total() - 37.5).abs() < 1e-9);
    }
}
