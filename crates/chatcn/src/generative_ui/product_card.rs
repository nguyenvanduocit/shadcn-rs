//! Product card: a shopping agent's result. Photo, price and sale price in the right currency, a rating read as a
//! shape and as words, colour swatches and sizes that are real radio groups, stock, delivery, compare, and an Add to
//! cart that names what is missing, shows progress and confirms, at one width.

use std::collections::BTreeMap;

use gui::component::{dynamic_view, once, show};
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{
    Callback, Color, Computed, Div, Element, FocusHandle, Icon, ImageSource, Interaction, NamedKey, Role, Signal,
    Toggled, div, icon, image, text_bound,
};
use primitives::roving::Nav;
use primitives::{Availability, Keymap, Roving, RovingItem};
use shadcn::{ButtonSize, ButtonVariant, CheckedState, button, checkbox};

use super::glyphs;
use super::parts::{ActionReply, Pending, block, compact_count, format_money_exact, grouped, release_on_change};
use crate::agents::parts::{Latest, Pic, announcer};
use crate::motion;
use crate::theme::{ChatcnHandle, use_chatcn};

/// The choice per variant group, keyed by the group's name.
pub type ProductSelection = BTreeMap<String, String>;

/// One option of a variant group.
#[derive(Clone, Debug, PartialEq)]
pub struct ProductOption {
    /// Its value.
    pub value: String,
    /// What it is called: "Moss", "EU 42".
    pub label: String,
    /// A colour: the group becomes a swatch picker (the name is still read and shown).
    pub swatch: Option<Color>,
    /// In stock. Default yes.
    pub available: bool,
}

impl ProductOption {
    /// Option `value` called `label`.
    #[must_use]
    pub fn new(value: impl Into<String>, label: impl Into<String>) -> Self {
        Self {
            value: value.into(),
            label: label.into(),
            swatch: None,
            available: true,
        }
    }

    setters!(swatch: Option<Color>, available: bool);
}

/// A variant group: Color, Size.
#[derive(Clone, Debug, PartialEq)]
pub struct ProductVariant {
    /// Its name, which keys the selection.
    pub name: String,
    /// Its options.
    pub options: Vec<ProductOption>,
}

impl ProductVariant {
    /// Group `name` of `options`.
    #[must_use]
    pub fn new(name: impl Into<String>, options: Vec<ProductOption>) -> Self {
        Self {
            name: name.into(),
            options,
        }
    }
}

/// Whether it can be had.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ProductStock {
    /// Green.
    InStock,
    /// Amber: only a few left.
    LowStock,
    /// Gray; Add to cart is off.
    OutOfStock,
    /// Blue.
    Preorder,
}

/// Where Add to cart stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum CartState {
    /// Not added.
    #[default]
    Idle,
    /// Being added.
    Adding,
    /// Added.
    Added,
}

/// A grid card, or one list row.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum ProductLayout {
    /// A card.
    #[default]
    Grid,
    /// One row.
    List,
}

/// Every string the card writes or announces.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct ProductCardLabels {
    /// "Add to cart".
    pub add_to_cart: String,
    /// "Adding".
    pub adding: String,
    /// "Added to cart".
    pub added: String,
    /// "Select" (before a group's name: Select size).
    pub select: String,
    /// "Sale price".
    pub sale_price: String,
    /// "Regular price".
    pub regular_price: String,
    /// "off" (20% off).
    pub off: String,
    /// "Compare".
    pub compare: String,
    /// "In stock".
    pub in_stock: String,
    /// "Only" (Only 3 left).
    pub only: String,
    /// "left".
    pub left: String,
    /// "Low stock".
    pub low_stock: String,
    /// "Out of stock".
    pub out_of_stock: String,
    /// "Pre-order".
    pub preorder: String,
    /// "sold out".
    pub sold_out: String,
    /// "Rated".
    pub rated: String,
    /// "reviews".
    pub reviews: String,
    /// "Store unavailable".
    pub unavailable: String,
    /// "Try again".
    pub try_again: String,
    /// "No match".
    pub no_match: String,
    /// "Couldn't add it to your cart. Try again."
    pub add_failed: String,
}

impl Default for ProductCardLabels {
    fn default() -> Self {
        let s = |x: &str| x.to_owned();
        Self {
            add_to_cart: s("Add to cart"),
            adding: s("Adding"),
            added: s("Added to cart"),
            select: s("Select"),
            sale_price: s("Sale price"),
            regular_price: s("Regular price"),
            off: s("off"),
            compare: s("Compare"),
            in_stock: s("In stock"),
            only: s("Only"),
            left: s("left"),
            low_stock: s("Low stock"),
            out_of_stock: s("Out of stock"),
            preorder: s("Pre-order"),
            sold_out: s("sold out"),
            rated: s("Rated"),
            reviews: s("reviews"),
            unavailable: s("Store unavailable"),
            try_again: s("Try again"),
            no_match: s("No match"),
            add_failed: s("Couldn't add it to your cart. Check your connection and try again."),
        }
    }
}

/// A product.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct ProductCardProps {
    /// What it is; without one the card shows the empty state.
    pub title: String,
    /// The store.
    pub merchant: Option<String>,
    /// Its page: the title becomes a link.
    pub href: Option<String>,
    /// Its photo, in a 4:3 frame held until it is there; without one a quiet glyph.
    pub image: Option<ImageSource>,
    /// What the photo shows.
    pub image_alt: Option<String>,
    /// A tag over the photo: Best match.
    pub badge: Option<String>,
    /// The price, in major units.
    pub price: Option<f64>,
    /// A lower price now: it strikes the regular one.
    pub sale_price: Option<f64>,
    /// ISO currency code. Default USD.
    pub currency: String,
    /// Stars out of five.
    pub rating: Option<f64>,
    /// How many reviews; from ten thousand they go compact (12.9K).
    pub review_count: Option<u64>,
    /// The variant groups.
    pub variants: Vec<ProductVariant>,
    /// The choices, controlled.
    pub selection: Option<ProductSelection>,
    /// The choices to start with, uncontrolled.
    pub default_selection: ProductSelection,
    /// A choice changed: every group's choice.
    pub on_selection_change: Option<Callback<ProductSelection>>,
    /// Stock.
    pub stock: Option<ProductStock>,
    /// How many are left (low stock).
    pub stock_count: Option<u32>,
    /// Delivery: "Free delivery Thu, Oct 29".
    pub shipping: Option<String>,
    /// Add to cart: the choices and the reply to answer (`done`, or `failed` with what to do).
    pub on_add_to_cart: Option<Callback<(ProductSelection, ActionReply)>>,
    /// Where Add to cart stands, controlled.
    pub cart_state: Option<CartState>,
    /// Offer Compare.
    pub comparable: bool,
    /// Compared, controlled.
    pub compared: Option<bool>,
    /// Compared to start with.
    pub default_compared: bool,
    /// Compare changed.
    pub on_compared_change: Option<Callback<bool>>,
    /// Opens a link (the title's).
    pub on_open_url: Option<Callback<String>>,
    /// Grid card or list row.
    pub layout: ProductLayout,
    /// A skeleton in the final shape.
    pub loading: bool,
    /// The store failed: what happened.
    pub error: Option<String>,
    /// Try again.
    pub on_retry: Option<Callback<()>>,
    /// What the empty state says.
    pub empty: Option<String>,
    /// Every string.
    pub labels: ProductCardLabels,
}

impl Default for ProductCardProps {
    fn default() -> Self {
        Self {
            title: String::new(),
            merchant: None,
            href: None,
            image: None,
            image_alt: None,
            badge: None,
            price: None,
            sale_price: None,
            currency: "USD".to_owned(),
            rating: None,
            review_count: None,
            variants: Vec::new(),
            selection: None,
            default_selection: ProductSelection::new(),
            on_selection_change: None,
            stock: None,
            stock_count: None,
            shipping: None,
            on_add_to_cart: None,
            cart_state: None,
            comparable: false,
            compared: None,
            default_compared: false,
            on_compared_change: None,
            on_open_url: None,
            layout: ProductLayout::Grid,
            loading: false,
            error: None,
            on_retry: None,
            empty: None,
            labels: ProductCardLabels::default(),
        }
    }
}

impl ProductCardProps {
    /// `title` at `price`.
    #[must_use]
    pub fn new(title: impl Into<String>, price: f64) -> Self {
        Self {
            title: title.into(),
            price: Some(price),
            ..Self::default()
        }
    }

    setters!(
        title: String,
        merchant: Option<String>,
        href: Option<String>,
        image: Option<ImageSource>,
        image_alt: Option<String>,
        badge: Option<String>,
        price: Option<f64>,
        sale_price: Option<f64>,
        currency: String,
        rating: Option<f64>,
        review_count: Option<u64>,
        variants: Vec<ProductVariant>,
        selection: Option<ProductSelection>,
        default_selection: ProductSelection,
        stock: Option<ProductStock>,
        stock_count: Option<u32>,
        shipping: Option<String>,
        cart_state: Option<CartState>,
        comparable: bool,
        compared: Option<bool>,
        default_compared: bool,
        layout: ProductLayout,
        loading: bool,
        error: Option<String>,
        empty: Option<String>,
        labels: ProductCardLabels,
    );

    /// A choice calls `f` with every group's choice.
    #[must_use]
    pub fn on_selection_change(mut self, f: impl Fn(ProductSelection) + 'static) -> Self {
        self.on_selection_change = Some(Callback::new(f));
        self
    }

    /// Add to cart calls `f` with the choices and the reply to answer.
    #[must_use]
    pub fn on_add_to_cart(mut self, f: impl Fn(ProductSelection, ActionReply) + 'static) -> Self {
        self.on_add_to_cart = Some(Callback::new(move |(s, r)| f(s, r)));
        self
    }

    /// Compare calls `f` with whether it is on.
    #[must_use]
    pub fn on_compared_change(mut self, f: impl Fn(bool) + 'static) -> Self {
        self.on_compared_change = Some(Callback::new(f));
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

    /// Whether the sale price is lower than the price.
    fn on_sale(&self) -> bool {
        matches!((self.price, self.sale_price), (Some(p), Some(s)) if s < p)
    }

    /// The price paid now.
    fn now_price(&self) -> Option<f64> {
        if self.on_sale() {
            self.sale_price
        } else {
            self.price.or(self.sale_price)
        }
    }

    /// The price paid now, as written: "$112.00".
    #[must_use]
    pub fn price_text(&self) -> Option<String> {
        self.now_price().map(|v| format_money_exact(v, &self.currency))
    }

    /// The price in words: "Sale price $112.00, Regular price $140.00".
    #[must_use]
    pub fn price_words(&self) -> Option<String> {
        let l = &self.labels;
        let now = self.price_text()?;
        if self.on_sale() {
            let was = format_money_exact(self.price.unwrap_or_default(), &self.currency);
            Some(format!("{} {now}, {} {was}", l.sale_price, l.regular_price))
        } else {
            Some(now)
        }
    }

    /// The saving: "20% off".
    #[must_use]
    pub fn off_text(&self) -> Option<String> {
        if !self.on_sale() {
            return None;
        }
        let (p, s) = (self.price?, self.sale_price?);
        Some(format!(
            "{}% {}",
            grouped((1.0 - s / p) * 100.0, 0, true),
            self.labels.off
        ))
    }

    /// The review count as written: grouped below ten thousand (2,140), compact from there (12.9K).
    fn reviews_text(n: u64) -> String {
        if n < 10_000 {
            grouped(f64::from(u32::try_from(n).unwrap_or(u32::MAX)), 0, true)
        } else {
            compact_count(n)
        }
    }

    /// The rating in words: "Rated 4.6 of 5, 2,140 reviews".
    #[must_use]
    pub fn rating_words(&self) -> Option<String> {
        let r = self.rating?;
        let l = &self.labels;
        let count = self
            .review_count
            .map(|n| format!(", {} {}", Self::reviews_text(n), l.reviews))
            .unwrap_or_default();
        Some(format!("{} {:.1} of 5{count}", l.rated, r.clamp(0.0, 5.0)))
    }

    /// The stock in words: "In stock", "Only 3 left".
    #[must_use]
    pub fn stock_text(&self) -> Option<String> {
        let l = &self.labels;
        Some(match self.stock? {
            ProductStock::InStock => l.in_stock.clone(),
            ProductStock::LowStock => match self.stock_count {
                Some(n) => format!("{} {n} {}", l.only, l.left),
                None => l.low_stock.clone(),
            },
            ProductStock::OutOfStock => l.out_of_stock.clone(),
            ProductStock::Preorder => l.preorder.clone(),
        })
    }

    /// The choice in `group` given `chosen` (what was picked): a group with one available option is chosen for you.
    fn choice_in(&self, chosen: &ProductSelection, group: &ProductVariant) -> Option<String> {
        if let Some(v) = chosen.get(&group.name)
            && group.options.iter().any(|o| o.value == *v && o.available)
        {
            return Some(v.clone());
        }
        let mut open = group.options.iter().filter(|o| o.available);
        match (open.next(), open.next()) {
            (Some(only), None) => Some(only.value.clone()),
            _ => None,
        }
    }

    /// Every group's choice, the single-option ones filled in.
    #[must_use]
    pub fn resolved(&self, chosen: &ProductSelection) -> ProductSelection {
        self.variants
            .iter()
            .filter_map(|g| self.choice_in(chosen, g).map(|v| (g.name.clone(), v)))
            .collect()
    }

    /// The first group still without a choice.
    fn missing(&self, chosen: &ProductSelection) -> Option<String> {
        self.variants
            .iter()
            .find(|g| self.choice_in(chosen, g).is_none())
            .map(|g| g.name.clone())
    }

    /// The variant groups' shape: names and option values, which decides the pickers drawn.
    fn shape(&self) -> Vec<(String, Vec<String>)> {
        self.variants
            .iter()
            .map(|g| (g.name.clone(), g.options.iter().map(|o| o.value.clone()).collect()))
            .collect()
    }

    fn state(&self) -> u8 {
        if self.error.is_some() {
            3
        } else if self.loading {
            2
        } else if self.title.trim().is_empty() {
            1
        } else {
            0
        }
    }
}

/// What the parts share.
#[derive(Clone, Copy)]
struct Product {
    c: ChatcnHandle,
    data: Computed<ProductCardProps>,
    latest: Latest<ProductCardProps>,
    /// The choices kept here when the caller does not control them.
    local: Signal<ProductSelection>,
    compared: Signal<bool>,
    pending: Signal<Pending>,
    attempts: Signal<u64>,
    /// Added since the choices last changed.
    added: Signal<bool>,
    failure: Signal<Option<String>>,
    said: Signal<String>,
}

impl Product {
    fn chosen(self) -> ProductSelection {
        match self.data.with(|p| p.selection.clone()) {
            Some(s) => s,
            None => self.local.get(),
        }
    }

    fn choice(self, group: &str) -> Option<String> {
        let chosen = self.chosen();
        self.data.with(|p| {
            p.variants
                .iter()
                .find(|g| g.name == group)
                .and_then(|g| p.choice_in(&chosen, g))
        })
    }

    fn missing(self) -> Option<String> {
        let chosen = self.chosen();
        self.data.with(|p| p.missing(&chosen))
    }

    fn cart(self) -> CartState {
        if let Some(s) = self.data.with(|p| p.cart_state) {
            return s;
        }
        if matches!(self.pending.get(), Pending::Busy(_)) {
            CartState::Adding
        } else if self.added.get() {
            CartState::Added
        } else {
            CartState::Idle
        }
    }

    fn sold_out(self) -> bool {
        self.data.with(|p| p.stock == Some(ProductStock::OutOfStock))
    }

    fn pick(self, group: &str, value: &str) {
        let mut next = gui::untrack(|| self.chosen());
        if next.get(group).map(String::as_str) == Some(value) {
            return;
        }
        next.insert(group.to_owned(), value.to_owned());
        self.added.set(false);
        self.failure.set(None);
        if self.latest.now(|p| p.selection.is_none()) {
            self.local.set(next.clone());
        }
        if let Some(cb) = self.latest.now(|p| p.on_selection_change.clone()) {
            let all = self.latest.now(|p| p.resolved(&next));
            let _ = cb.call(all);
        }
    }

    fn compare(self, on: bool) {
        if self.latest.now(|p| p.compared.is_none()) {
            self.compared.set(on);
        }
        if let Some(cb) = self.latest.now(|p| p.on_compared_change.clone()) {
            let _ = cb.call(on);
        }
    }

    fn is_compared(self) -> bool {
        self.data.with(|p| p.compared).unwrap_or_else(|| self.compared.get())
    }

    fn add(self) {
        // An unanswered add holds the button even when the caller controls the cart state.
        if gui::untrack(|| {
            self.missing().is_some()
                || self.sold_out()
                || self.cart() == CartState::Adding
                || matches!(self.pending.get(), Pending::Busy(_))
        }) {
            return;
        }
        self.failure.set(None);
        let chosen = gui::untrack(|| self.chosen());
        let all = self.latest.now(|p| p.resolved(&chosen));
        match self.latest.now(|p| p.on_add_to_cart.clone()) {
            Some(cb) => {
                let words = self.latest.now(|p| format!("{}\u{2026}", p.labels.adding));
                self.said.set(words);
                let reply = ActionReply::start(self.pending, self.attempts);
                let _ = cb.call((all, reply));
            }
            None => self.added.set(true),
        }
    }

    fn open(self) {
        if let (Some(url), Some(cb)) = (
            self.latest.now(|p| p.href.clone()),
            self.latest.now(|p| p.on_open_url.clone()),
        ) {
            let _ = cb.call(url);
        }
    }
}

/// A product card showing `props` (a value, or a closure).
pub fn product_card<M>(props: impl IntoValue<ProductCardProps, M>) -> Element {
    let props = props.into_value();
    once::component(move || {
        let c = use_chatcn();
        let latest = Latest::new(props.clone());
        let data = Computed::new(move || crate::read(&props));
        let k = Product {
            c,
            data,
            latest,
            local: Signal::new(gui::untrack(|| data.with(|p| p.default_selection.clone()))),
            compared: Signal::new(gui::untrack(|| data.with(|p| p.default_compared))),
            pending: Signal::new(Pending::Idle),
            attempts: Signal::new(0),
            added: Signal::new(false),
            failure: Signal::new(None),
            said: Signal::new(String::new()),
        };
        gui::watch(
            move || k.pending.get(),
            move |p: &Pending, _| match p {
                Pending::Done(_) => {
                    k.added.set(true);
                    let words = k.latest.now(|p| p.labels.added.clone());
                    k.said.set(words);
                }
                Pending::Failed(msg) => {
                    let msg = if msg.is_empty() {
                        k.latest.now(|p| p.labels.add_failed.clone())
                    } else {
                        msg.clone()
                    };
                    k.failure.set(Some(msg.clone()));
                    k.said.set(msg);
                }
                _ => {}
            },
        );
        release_on_change(move || data.with(|p| p.cart_state), k.pending);
        let list = move || data.with(|p| p.layout == ProductLayout::List);
        div()
            .named("product-card")
            .role(Role::Article)
            .aria_label(move || data.with(|p| (!p.title.is_empty()).then(|| p.title.clone())))
            .position(Position::Relative)
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .width(pct(100.0))
            .max_width(move || if list() { 640.0 } else { 290.0 })
            .overflow(Overflow::Hidden)
            .radius(move || c.get().radius.xl)
            .border(1.0)
            .border_color(move || c.get().border)
            .background(move || c.get().card)
            .text_color(move || c.get().fg)
            .text_size(13.0)
            .child(announcer("product-card-status", move || {
                let s = k.said.get();
                (!s.is_empty()).then_some(s)
            }))
            .child(dynamic_view(
                move || (data.with(ProductCardProps::state), list()),
                move |s: &(u8, bool)| match *s {
                    (3, _) => failed(k).into_element(),
                    (2, list) => skeleton(c, list).into_element(),
                    (1, _) => empty(k).into_element(),
                    (_, true) => row(k).into_element(),
                    _ => grid(k).into_element(),
                },
            ))
    })
    .into_element()
}

fn skeleton(c: ChatcnHandle, list: bool) -> Div {
    let lines = div()
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(8.0)
        .padding(16.0)
        .flex_grow(1.0)
        .child(block(c, Some(110.0), 10.0))
        .child(block(c, Some(200.0), 14.0))
        .child(block(c, Some(90.0), 10.0))
        .child(block(c, Some(80.0), 18.0))
        .child(block(c, None, 32.0));
    let frame = div()
        .aria_hidden(true)
        .background(move || c.get().fill)
        .flex_shrink(0.0);
    let d = div()
        .named("product-card-loading")
        .aria_label("Loading")
        .display(Display::Flex);
    if list {
        d.child(frame.width(132.0).aspect_ratio(1.0)).child(lines)
    } else {
        d.flex_direction(FlexDirection::Column)
            .child(frame.width(pct(100.0)).aspect_ratio(4.0 / 3.0))
            .child(lines)
    }
}

fn failed(k: Product) -> Div {
    let Product { c, data, latest, .. } = k;
    div()
        .named("product-card-error")
        .role(Role::Alert)
        .display(Display::Flex)
        .gap(10.0)
        .padding(16.0)
        .child(icon(Icon::CircleAlert).size(15.0).aria_hidden(true))
        .child(
            div()
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .gap(6.0)
                .child(text_bound(move || data.with(|p| p.labels.unavailable.clone())).font_weight(500))
                .child(
                    text_bound(move || data.with(|p| p.error.clone().unwrap_or_default()))
                        .text_color(move || c.get().fg_muted),
                )
                .child(show(
                    move || data.with(|p| p.on_retry.is_some()),
                    move || {
                        div().display(Display::Flex).child(
                            button(ButtonVariant::Outline, ButtonSize::Sm)
                                .named("product-card-retry")
                                .on_click(move |_| {
                                    if let Some(cb) = latest.now(|p| p.on_retry.clone()) {
                                        let _ = cb.call(());
                                    }
                                })
                                .child(icon(Icon::RotateCcw).size(13.0))
                                .child(text_bound(move || data.with(|p| p.labels.try_again.clone())))
                                .into_div(),
                        )
                    },
                )),
        )
}

fn empty(k: Product) -> Div {
    let Product { c, data, .. } = k;
    div()
        .named("product-card-empty")
        .role(Role::Status)
        .display(Display::Flex)
        .gap(10.0)
        .padding(16.0)
        .child(
            icon(glyphs::package())
                .size(15.0)
                .aria_hidden(true)
                .text_color(move || c.get().fg_muted),
        )
        .child(
            div()
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .gap(4.0)
                .child(text_bound(move || data.with(|p| p.labels.no_match.clone())).font_weight(500))
                .child(
                    text_bound(move || data.with(|p| p.empty.clone().unwrap_or_default()))
                        .text_color(move || c.get().fg_muted),
                ),
        )
}

/// The photo frame: the photo fading in, or a quiet glyph; the badge and Compare over it.
fn frame(k: Product, list: bool) -> Div {
    let Product { c, data, .. } = k;
    let d = div()
        .named("product-card-frame")
        .position(Position::Relative)
        .flex_shrink(0.0)
        .overflow(Overflow::Hidden)
        .background(move || c.get().fill)
        .child(dynamic_view(
            move || Pic(data.with(|p| p.image.clone())),
            move |pic: &Pic| match &pic.0 {
                Some(src) => image(src.clone())
                    .named("product-card-image")
                    .aria_label(move || data.with(|p| p.image_alt.clone()))
                    .position(Position::Absolute)
                    .inset(0.0)
                    .animation(motion::fade_in(0.2))
                    .into_element(),
                None => div()
                    .aria_hidden(true)
                    .position(Position::Absolute)
                    .inset(0.0)
                    .display(Display::Flex)
                    .align_items(Align::Center)
                    .justify_content(Justify::Center)
                    .text_color(move || c.get().fg_subtle)
                    .child(icon(Icon::Image).size(22.0))
                    .into_element(),
            },
        ))
        .child(show(
            move || data.with(|p| p.badge.is_some()),
            move || {
                text_bound(move || data.with(|p| p.badge.clone().unwrap_or_default()))
                    .named("product-card-badge")
                    .position(Position::Absolute)
                    .left(8.0)
                    .top(8.0)
                    .padding_x(6.0)
                    .padding_y(2.0)
                    .radius(move || c.get().radius.sm)
                    .background(move || c.get().card)
                    .text_size(11.0)
                    .font_weight(500)
            },
        ))
        .child(show(
            move || data.with(|p| p.comparable) && !list,
            move || compare(k).position(Position::Absolute).right(8.0).top(8.0),
        ));
    if list {
        d.width(132.0).aspect_ratio(1.0)
    } else {
        d.width(pct(100.0)).aspect_ratio(4.0 / 3.0)
    }
}

/// Compare: a checkbox and its word on a chip.
fn compare(k: Product) -> Div {
    let Product { c, data, .. } = k;
    div()
        .named("product-card-compare")
        .display(Display::Flex)
        .align_items(Align::Center)
        .gap(6.0)
        .padding_x(8.0)
        .padding_y(4.0)
        .radius(move || c.get().radius.md)
        .background(move || c.get().card)
        .text_size(12.0)
        .child(
            checkbox()
                .checked(move || {
                    if k.is_compared() {
                        CheckedState::Checked
                    } else {
                        CheckedState::Unchecked
                    }
                })
                .on_change(move |on: bool| k.compare(on))
                .class(move |d| {
                    d.named("product-card-compare-box")
                        .aria_label(move || Some(data.with(|p| format!("{} {}", p.labels.compare, p.title))))
                }),
        )
        .child(text_bound(move || data.with(|p| p.labels.compare.clone())).aria_hidden(true))
}

/// The title: a link to its page when it has one.
fn title(k: Product) -> impl IntoElement {
    let Product { c, data, .. } = k;
    dynamic_view(
        move || data.with(|p| p.href.is_some()),
        move |linked: &bool| {
            let t = text_bound(move || data.with(|p| p.title.clone()))
                .named("product-card-title")
                .text_size(14.0)
                .font_weight(500)
                .line_clamp(2);
            if !*linked {
                return t.role(Role::Heading).aria_level(3).into_element();
            }
            let i = Interaction::new();
            div()
                .named("product-card-link")
                .role(Role::Link)
                .aria_label(move || Some(data.with(|p| p.title.clone())))
                .focusable()
                .interaction(i)
                .cursor(Cursor::Pointer)
                .radius(move || c.get().radius.xs)
                .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
                .on_click(move |_| k.open())
                .on_key_down(move |ev| {
                    if ev.is(NamedKey::Enter) {
                        k.open();
                        true
                    } else {
                        false
                    }
                })
                .child(t.aria_hidden(true))
                .into_element()
        },
    )
}

/// Five stars filled to the nearest half: a shape for the eye; the words go to the reader.
fn stars(c: ChatcnHandle, rating: impl Fn() -> f64 + Copy + 'static) -> Div {
    let star = move |i: u8| {
        let fill = move || {
            let r = (rating().clamp(0.0, 5.0) * 2.0).round() / 2.0;
            (r - f64::from(i)).clamp(0.0, 1.0)
        };
        div()
            .position(Position::Relative)
            .size(11.0)
            .child(
                icon(glyphs::star_filled())
                    .size(11.0)
                    .text_color(move || c.get().fill_active),
            )
            .child(
                div()
                    .position(Position::Absolute)
                    .left(0.0)
                    .top(0.0)
                    .height(11.0)
                    .width(move || 11.0 * super::parts::narrow(fill()))
                    .overflow(Overflow::Hidden)
                    .child(icon(glyphs::star_filled()).size(11.0).text_color(move || c.get().fg)),
            )
    };
    div()
        .named("product-card-stars")
        .aria_hidden(true)
        .display(Display::Flex)
        .gap(2.0)
        .children((0..5).map(star))
}

fn rating(k: Product) -> Div {
    let Product { c, data, .. } = k;
    div()
        .named("product-card-rating")
        .aria_label(move || data.with(ProductCardProps::rating_words))
        .display(Display::Flex)
        .align_items(Align::Center)
        .gap(6.0)
        .text_size(12.0)
        .text_color(move || c.get().fg_muted)
        .child(stars(c, move || data.with(|p| p.rating.unwrap_or_default())))
        .child(
            text_bound(move || {
                data.with(|p| {
                    let r = format!("{:.1}", p.rating.unwrap_or_default().clamp(0.0, 5.0));
                    match p.review_count {
                        Some(n) => format!("{r} ({})", ProductCardProps::reviews_text(n)),
                        None => r,
                    }
                })
            })
            .aria_hidden(true)
            .tabular_nums(true),
        )
}

fn price(k: Product) -> Div {
    let Product { c, data, .. } = k;
    div()
        .named("product-card-price")
        .aria_label(move || data.with(ProductCardProps::price_words))
        .display(Display::Flex)
        .align_items(Align::Baseline)
        .flex_wrap(true)
        .gap(6.0)
        .child(
            text_bound(move || data.with(|p| p.price_text().unwrap_or_default()))
                .aria_hidden(true)
                .text_size(16.0)
                .font_weight(600)
                .tabular_nums(true),
        )
        .child(show(
            move || data.with(ProductCardProps::on_sale),
            move || {
                div()
                    .aria_hidden(true)
                    .display(Display::Flex)
                    .align_items(Align::Baseline)
                    .gap(6.0)
                    .text_size(12.0)
                    .text_color(move || c.get().fg_subtle)
                    .child(
                        text_bound(move || data.with(|p| format_money_exact(p.price.unwrap_or_default(), &p.currency)))
                            .named("product-card-regular")
                            .line_through(true)
                            .tabular_nums(true),
                    )
                    .child(
                        text_bound(move || data.with(|p| p.off_text().unwrap_or_default()))
                            .text_color(move || c.get().fg_muted),
                    )
            },
        ))
}

/// One variant group: a radio group named by the group, one Tab stop, arrows move and choose.
fn picker(k: Product, gi: usize, name: String, values: Vec<String>) -> Div {
    let Product { c, data, .. } = k;
    let roving: Roving<String> = Roving::new(Keymap::RADIO_GROUP, primitives::use_direction(None));
    let group = name.clone();
    let opt = move |vi: usize, f: fn(&ProductOption) -> Option<String>| {
        data.with(|p| p.variants.get(gi).and_then(|g| g.options.get(vi)).and_then(f))
    };
    let swatched = move || {
        data.with(|p| {
            p.variants
                .get(gi)
                .is_some_and(|g| g.options.iter().any(|o| o.swatch.is_some()))
        })
    };
    let chosen_label = {
        let group = group.clone();
        move || {
            let v = k.choice(&group)?;
            data.with(|p| {
                p.variants
                    .get(gi)
                    .and_then(|g| g.options.iter().find(|o| o.value == v))
                    .map(|o| o.label.clone())
            })
        }
    };
    let options = values.into_iter().enumerate().map(move |(vi, value)| {
        let focus = FocusHandle::new();
        let i = Interaction::new();
        let group = group.clone();
        let (on_group, pick_group) = (group.clone(), group.clone());
        let on = {
            let value = value.clone();
            move || k.choice(&on_group).as_deref() == Some(value.as_str())
        };
        let on2 = on.clone();
        let on3 = on.clone();
        let available = move || {
            data.with(|p| {
                p.variants
                    .get(gi)
                    .and_then(|g| g.options.get(vi))
                    .is_some_and(|o| o.available)
            })
        };
        let swatch = move || {
            data.with(|p| {
                p.variants
                    .get(gi)
                    .and_then(|g| g.options.get(vi))
                    .and_then(|o| o.swatch)
            })
        };
        let label = move || {
            let name = opt(vi, |o| Some(o.label.clone())).unwrap_or_default();
            if available() {
                name
            } else {
                format!("{name}, {}", data.with(|p| p.labels.sold_out.clone()))
            }
        };
        let pick_value = value.clone();
        let pick = move || {
            if gui::untrack(available) {
                k.pick(&pick_group, &pick_value);
            }
        };
        let pick2 = pick.clone();
        let d = div()
            .named("product-card-option")
            .role(Role::RadioButton)
            .aria_label(move || Some(label()))
            .aria_checked(move || Some(if on() { Toggled::True } else { Toggled::False }))
            .interaction(i)
            .cursor(move || if available() { Cursor::Pointer } else { Cursor::Default })
            .position(Position::Relative)
            .display(Display::Flex)
            .align_items(Align::Center)
            .justify_content(Justify::Center)
            .transition(Properties::COLORS)
            .duration_ms(motion::FAST * 1000.0)
            .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
            .on_click(move |_| pick())
            .on_key_down(move |ev| {
                if ev.is(NamedKey::Space) {
                    pick2();
                    return true;
                }
                match roving.key(focus, ev) {
                    Nav::Moved(v) => {
                        k.pick(&group, &v);
                        true
                    }
                    n => n.consumed(),
                }
            })
            .child(dynamic_view(
                move || swatch().is_some(),
                move |is_swatch: &bool| {
                    if *is_swatch {
                        // A colour disc; sold out is struck with a slash, never by colour alone.
                        div()
                            .size(22.0)
                            .radius(999.0)
                            .border(1.0)
                            .border_color(move || c.get().border_strong)
                            .background(move || swatch().unwrap_or(Color::TRANSPARENT))
                            .opacity(move || if available() { 1.0 } else { 0.45 })
                            .display(Display::Flex)
                            .align_items(Align::Center)
                            .justify_content(Justify::Center)
                            .text_color(move || c.get().fg)
                            .child(show(move || !available(), || icon(Icon::Slash).size(14.0)))
                            .into_element()
                    } else {
                        text_bound(move || opt(vi, |o| Some(o.label.clone())).unwrap_or_default())
                            .line_through(move || !available())
                            .tabular_nums(true)
                            .into_element()
                    }
                },
            ));
        let d = if gui::untrack(swatched) {
            d.size(30.0).radius(999.0).border(2.0).border_color(
                move || {
                    if on2() { c.get().fg } else { Color::TRANSPARENT }
                },
            )
        } else {
            d.min_width(36.0)
                .height(30.0)
                .padding_x(10.0)
                .radius(move || c.get().radius.md)
                .border(1.0)
                .border_color(move || if on3() { c.get().fg } else { c.get().border })
                .text_color(move || if available() { c.get().fg } else { c.get().fg_subtle })
        };
        roving.member_bound(d, focus, move || {
            RovingItem::new(value.clone(), focus)
                .availability(if available() {
                    Availability::Enabled
                } else {
                    Availability::Disabled
                })
                .label(label())
        })
    });
    let legend_name = name.clone();
    div()
        .named("product-card-variant")
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(6.0)
        .child(
            div()
                .aria_hidden(true)
                .display(Display::Flex)
                .gap(4.0)
                .text_size(12.0)
                .text_color(move || c.get().fg_muted)
                .child(gui::text(format!("{legend_name}:")))
                .child(text_bound(move || chosen_label().unwrap_or_default()).text_color(move || c.get().fg)),
        )
        .child(
            div()
                .named("product-card-options")
                .role(Role::RadioGroup)
                .aria_label(Some(name))
                .display(Display::Flex)
                .flex_wrap(true)
                .gap(6.0)
                .children(options),
        )
}

fn variants(k: Product) -> impl IntoElement {
    let Product { data, .. } = k;
    dynamic_view(
        move || data.with(ProductCardProps::shape),
        move |shape: &Vec<(String, Vec<String>)>| {
            div()
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .gap(12.0)
                .children(
                    shape
                        .iter()
                        .enumerate()
                        .map(|(gi, (name, values))| picker(k, gi, name.clone(), values.clone())),
                )
                .into_element()
        },
    )
}

fn stock(k: Product) -> Div {
    let Product { c, data, .. } = k;
    let tone = move || {
        let t = c.get();
        match data.with(|p| p.stock) {
            Some(ProductStock::InStock) => t.status.green.fg,
            Some(ProductStock::LowStock) => t.status.amber.fg,
            Some(ProductStock::Preorder) => t.status.blue.fg,
            _ => t.fg_subtle,
        }
    };
    div()
        .named("product-card-stock")
        .display(Display::Flex)
        .flex_wrap(true)
        .align_items(Align::Center)
        .gap(6.0)
        .text_size(12.0)
        .text_color(move || c.get().fg_muted)
        .child(show(
            move || data.with(|p| p.stock.is_some()),
            move || {
                div()
                    .display(Display::Flex)
                    .align_items(Align::Center)
                    .gap(4.0)
                    .text_color(tone)
                    .child(dynamic_view(
                        move || data.with(|p| p.stock),
                        |s: &Option<ProductStock>| {
                            let g = match s {
                                Some(ProductStock::InStock) => Icon::Check,
                                Some(ProductStock::LowStock) => Icon::TriangleAlert,
                                Some(ProductStock::Preorder) => Icon::Clock,
                                _ => Icon::CircleX,
                            };
                            icon(g).size(12.0).aria_hidden(true).into_element()
                        },
                    ))
                    .child(text_bound(move || data.with(|p| p.stock_text().unwrap_or_default())))
            },
        ))
        .child(show(
            move || data.with(|p| p.shipping.is_some()),
            move || {
                text_bound(move || {
                    data.with(|p| {
                        let lead = if p.stock.is_some() { "\u{b7} " } else { "" };
                        format!("{lead}{}", p.shipping.clone().unwrap_or_default())
                    })
                })
            },
        ))
}

/// Add to cart: says what is missing until every group has a choice, then Adding with a spinner, then Added.
/// The label crossfades; the button keeps its width.
fn add_button(k: Product, list: bool) -> Div {
    let Product { c, data, .. } = k;
    let blocked = move || k.missing().is_some() || k.sold_out();
    let face = move || match k.cart() {
        CartState::Adding => 1_u8,
        CartState::Added => 2,
        CartState::Idle => 0,
    };
    let idle_words = move || {
        data.with(|p| {
            let l = &p.labels;
            if p.stock == Some(ProductStock::OutOfStock) {
                return l.out_of_stock.clone();
            }
            match k.missing() {
                Some(g) => format!("{} {}", l.select, g.to_lowercase()),
                None => l.add_to_cart.clone(),
            }
        })
    };
    let b = button(
        ButtonVariant::Default,
        if list { ButtonSize::Sm } else { ButtonSize::Default },
    )
    .named("product-card-add")
    .disabled(blocked)
    .aria_label(move || {
        Some(match face() {
            1 => data.with(|p| p.labels.adding.clone()),
            2 => data.with(|p| p.labels.added.clone()),
            _ => idle_words(),
        })
    })
    .on_click(move |_| k.add())
    .child(dynamic_view(face, move |f: &u8| {
        let (g, words): (Element, Box<dyn Fn() -> String>) = match f {
            1 => (
                shadcn::spinner().size(14.0).into_element(),
                Box::new(move || data.with(|p| p.labels.adding.clone())),
            ),
            2 => (
                icon(Icon::Check).size(14.0).into_element(),
                Box::new(move || data.with(|p| p.labels.added.clone())),
            ),
            _ => (
                icon(glyphs::shopping_cart()).size(14.0).into_element(),
                Box::new(idle_words),
            ),
        };
        let row = div()
            .display(Display::Flex)
            .align_items(Align::Center)
            .gap(8.0)
            .child(g)
            .child(text_bound(words));
        if motion::reduced() {
            row
        } else {
            row.animation(motion::fade_in(motion::FAST))
        }
        .into_element()
    }))
    .into_div();
    let b = if list { b.min_width(148.0) } else { b.width(pct(100.0)) };
    div()
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(6.0)
        .child(b)
        .child(show(
            move || k.failure.get().is_some(),
            move || {
                text_bound(move || k.failure.get().unwrap_or_default())
                    .named("product-card-add-error")
                    .role(Role::Alert)
                    .text_size(12.0)
                    .text_color(move || c.get().status.red.fg)
            },
        ))
}

fn merchant(k: Product) -> impl IntoElement {
    let Product { c, data, .. } = k;
    show(
        move || data.with(|p| p.merchant.is_some()),
        move || {
            text_bound(move || data.with(|p| p.merchant.clone().unwrap_or_default()))
                .named("product-card-merchant")
                .text_size(12.0)
                .line_clamp(1)
                .text_color(move || c.get().fg_subtle)
        },
    )
}

fn grid(k: Product) -> Div {
    let Product { data, .. } = k;
    div()
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .flex_grow(1.0)
        .child(frame(k, false))
        .child(
            div()
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .flex_grow(1.0)
                .gap(12.0)
                .padding(16.0)
                .child(
                    div()
                        .display(Display::Flex)
                        .flex_direction(FlexDirection::Column)
                        .gap(4.0)
                        .child(merchant(k))
                        .child(title(k))
                        .child(show(move || data.with(|p| p.rating.is_some()), move || rating(k))),
                )
                .child(show(move || data.with(|p| p.now_price().is_some()), move || price(k)))
                .child(variants(k))
                .child(show(
                    move || data.with(|p| p.stock.is_some() || p.shipping.is_some()),
                    move || stock(k),
                ))
                .child(div().flex_grow(1.0))
                .child(add_button(k, false)),
        )
}

fn row(k: Product) -> Div {
    let Product { data, .. } = k;
    div()
        .named("product-card-row")
        .display(Display::Flex)
        .child(frame(k, true))
        .child(
            div()
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .flex_grow(1.0)
                .min_width(0.0)
                .gap(4.0)
                .padding(14.0)
                .child(merchant(k))
                .child(title(k))
                .child(show(move || data.with(|p| p.rating.is_some()), move || rating(k)))
                .child(show(
                    move || data.with(|p| p.stock.is_some() || p.shipping.is_some()),
                    move || stock(k),
                )),
        )
        .child(
            div()
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .align_items(Align::End)
                .justify_content(Justify::Between)
                .gap(10.0)
                .padding(14.0)
                .flex_shrink(0.0)
                .child(show(move || data.with(|p| p.now_price().is_some()), move || price(k)))
                .child(show(
                    move || data.with(|p| p.comparable),
                    move || compare(k).padding(0.0),
                ))
                .child(add_button(k, true)),
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn brogue() -> ProductCardProps {
        ProductCardProps::new("Harlow suede brogue", 140.0)
            .sale_price(Some(112.0))
            .rating(Some(4.6))
            .review_count(Some(2140))
            .variants(vec![
                ProductVariant::new("Color", vec![ProductOption::new("moss", "Moss")]),
                ProductVariant::new(
                    "Size",
                    vec![
                        ProductOption::new("40", "40").available(false),
                        ProductOption::new("41", "41"),
                    ],
                ),
            ])
    }

    #[test]
    fn prices_and_rating_read_in_words_and_lone_options_are_chosen() {
        let p = brogue();
        assert_eq!(
            p.price_words().as_deref(),
            Some("Sale price $112.00, Regular price $140.00")
        );
        assert_eq!(p.off_text().as_deref(), Some("20% off"));
        assert_eq!(p.rating_words().as_deref(), Some("Rated 4.6 of 5, 2,140 reviews"));
        assert_eq!(ProductCardProps::reviews_text(12_890), "12.9K");
        // Moss is the only colour, and 41 the only size in stock.
        let all = p.resolved(&ProductSelection::new());
        assert_eq!(all.get("Color").map(String::as_str), Some("moss"));
        assert_eq!(all.get("Size").map(String::as_str), Some("41"));
        assert_eq!(p.missing(&ProductSelection::new()), None);
    }
}
