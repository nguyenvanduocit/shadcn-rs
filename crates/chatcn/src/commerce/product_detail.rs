//! Product detail: one product in a message. Photos with a thumbnail strip, a receipt style price, stock and
//! delivery, a fit checklist against what was asked (met or not, said in words), and one Buy button that names
//! the price, keeps its footprint while the order goes through and becomes the confirmation.

use gui::component::{dynamic_view, once, show};
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Callback, Computed, Div, Element, Icon, ImageSource, Role, Signal, div, icon, image};
use gui::{text, text_bound};
use primitives::{Keymap, Roving};
use shadcn::{ButtonSize, ButtonVariant, button};

use super::glyphs;
use super::parts::{
    ActionReply, Latest, OnePress, Pending, Pic, announcer, col, error_line, failed, format_price, loading, money,
    radio, review_count, rise, row, sr_text, stars,
};
use crate::motion;
use crate::theme::{ChatcnHandle, use_chatcn};

/// One photo.
#[derive(Clone, Debug, PartialEq)]
pub struct ProductPhoto {
    /// The picture.
    pub src: ImageSource,
    /// What it shows.
    pub alt: Option<String>,
}

impl ProductPhoto {
    /// A photo of `src`.
    #[must_use]
    pub fn new(src: ImageSource) -> Self {
        Self { src, alt: None }
    }

    setters!(alt: Option<String>);
}

/// One thing the person asked for, and whether this product meets it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FitItem {
    /// What was asked: "Under $150".
    pub label: String,
    /// Met.
    pub met: bool,
}

impl FitItem {
    /// `label`, met or not.
    #[must_use]
    pub fn new(label: impl Into<String>, met: bool) -> Self {
        Self {
            label: label.into(),
            met,
        }
    }
}

/// Whether it can be had.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum StockLevel {
    /// Green.
    #[default]
    InStock,
    /// Amber: a few left.
    LowStock,
    /// Gray; nothing can be bought.
    OutOfStock,
    /// Blue: ships later.
    Preorder,
}

/// Gallery beside the details when there is room, or stacked.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum ProductDetailLayout {
    /// Side by side once the card is wide enough; stacked when not.
    #[default]
    Wide,
    /// Always stacked.
    Compact,
}

/// Every string the card writes or announces.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct ProductDetailLabels {
    /// "Buy for" (before the price).
    pub buy_for: String,
    /// "Buy".
    pub buy: String,
    /// "Buying".
    pub buying: String,
    /// "Bought".
    pub bought: String,
    /// "Pre-order for".
    pub preorder_for: String,
    /// "Sold out".
    pub sold_out: String,
    /// "View in store".
    pub view_in_store: String,
    /// "Against what you asked for".
    pub fit_heading: String,
    /// "Meets".
    pub meets: String,
    /// "Does not meet".
    pub does_not_meet: String,
    /// "Was".
    pub was: String,
    /// "Save".
    pub save: String,
    /// "In stock".
    pub in_stock: String,
    /// "left" (3 left).
    pub left: String,
    /// "Low stock".
    pub low_stock: String,
    /// "Pre-order".
    pub preorder: String,
    /// "Verified store".
    pub verified: String,
    /// "Rated".
    pub rated: String,
    /// "reviews".
    pub reviews: String,
    /// "Photo".
    pub photo: String,
    /// "of".
    pub of: String,
    /// "Photos".
    pub photos: String,
    /// "Couldn't load this product".
    pub error_heading: String,
    /// "Try again".
    pub try_again: String,
    /// "The order did not go through. Nothing was charged."
    pub buy_failed: String,
}

impl Default for ProductDetailLabels {
    fn default() -> Self {
        let s = |x: &str| x.to_owned();
        Self {
            buy_for: s("Buy for"),
            buy: s("Buy"),
            buying: s("Buying"),
            bought: s("Bought"),
            preorder_for: s("Pre-order for"),
            sold_out: s("Sold out"),
            view_in_store: s("View in store"),
            fit_heading: s("Against what you asked for"),
            meets: s("Meets"),
            does_not_meet: s("Does not meet"),
            was: s("Was"),
            save: s("Save"),
            in_stock: s("In stock"),
            left: s("left"),
            low_stock: s("Low stock"),
            preorder: s("Pre-order"),
            verified: s("Verified store"),
            rated: s("Rated"),
            reviews: s("reviews"),
            photo: s("Photo"),
            of: s("of"),
            photos: s("Photos"),
            error_heading: s("Couldn't load this product"),
            try_again: s("Try again"),
            buy_failed: s("The order did not go through. Nothing was charged."),
        }
    }
}

/// A product in a message.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct ProductDetailProps {
    /// What it is.
    pub title: String,
    /// The store.
    pub merchant: Option<String>,
    /// The store's identity was confirmed.
    pub merchant_verified: bool,
    /// The photos; more than one adds a thumbnail strip.
    pub images: Vec<ProductPhoto>,
    /// The price, in major units.
    pub price: Option<f64>,
    /// A lower price now: it shows the saving.
    pub sale_price: Option<f64>,
    /// ISO currency code. Default USD.
    pub currency: String,
    /// Stars out of five.
    pub rating: Option<f64>,
    /// How many reviews; compact from ten thousand.
    pub review_count: Option<u64>,
    /// Stock; sold out disables Buy.
    pub stock: Option<StockLevel>,
    /// How many are left (low stock).
    pub stock_count: Option<u32>,
    /// Delivery: "Arrives Sat 8 Nov".
    pub delivery: Option<String>,
    /// Returns: "Free returns for 30 days".
    pub returns: Option<String>,
    /// One line about it.
    pub summary: Option<String>,
    /// What the person asked for, met or not.
    pub matches: Vec<FitItem>,
    /// Side by side or stacked.
    pub layout: ProductDetailLayout,
    /// Buy: the reply to answer (`done`, or `failed` with the message shown under the button).
    pub on_buy: Option<Callback<ActionReply>>,
    /// The confirmation line once bought.
    pub bought_note: Option<String>,
    /// The store's page: adds View in store.
    pub href: Option<String>,
    /// Opens a link.
    pub on_open_url: Option<Callback<String>>,
    /// A skeleton in the final shape.
    pub loading: bool,
    /// Loading failed: what happened.
    pub error: Option<String>,
    /// Try again.
    pub on_retry: Option<Callback<()>>,
    /// Buy is off.
    pub disabled: bool,
    /// Every string.
    pub labels: ProductDetailLabels,
}

impl Default for ProductDetailProps {
    fn default() -> Self {
        Self {
            title: String::new(),
            merchant: None,
            merchant_verified: false,
            images: Vec::new(),
            price: None,
            sale_price: None,
            currency: "USD".to_owned(),
            rating: None,
            review_count: None,
            stock: None,
            stock_count: None,
            delivery: None,
            returns: None,
            summary: None,
            matches: Vec::new(),
            layout: ProductDetailLayout::Wide,
            on_buy: None,
            bought_note: None,
            href: None,
            on_open_url: None,
            loading: false,
            error: None,
            on_retry: None,
            disabled: false,
            labels: ProductDetailLabels::default(),
        }
    }
}

impl ProductDetailProps {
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
        merchant_verified: bool,
        images: Vec<ProductPhoto>,
        price: Option<f64>,
        sale_price: Option<f64>,
        currency: String,
        rating: Option<f64>,
        review_count: Option<u64>,
        stock: Option<StockLevel>,
        stock_count: Option<u32>,
        delivery: Option<String>,
        returns: Option<String>,
        summary: Option<String>,
        matches: Vec<FitItem>,
        layout: ProductDetailLayout,
        bought_note: Option<String>,
        href: Option<String>,
        loading: bool,
        error: Option<String>,
        disabled: bool,
        labels: ProductDetailLabels,
    );

    /// Buy calls `f` with the reply to answer.
    #[must_use]
    pub fn on_buy(mut self, f: impl Fn(ActionReply) + 'static) -> Self {
        self.on_buy = Some(Callback::new(f));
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

    /// Whether a lower sale price applies.
    fn on_sale(&self) -> bool {
        matches!((self.price, self.sale_price), (Some(p), Some(s)) if s < p)
    }

    /// The price paid now.
    #[must_use]
    pub fn now_price(&self) -> Option<f64> {
        if self.on_sale() {
            self.sale_price
        } else {
            self.price.or(self.sale_price)
        }
    }

    /// The prices in words: "$128.00, Was $150.00".
    #[must_use]
    pub fn price_words(&self) -> Option<String> {
        let now = format_price(self.now_price()?, &self.currency);
        if self.on_sale() {
            let was = format_price(self.price.unwrap_or_default(), &self.currency);
            Some(format!("{now}, {} {was}", self.labels.was))
        } else {
            Some(now)
        }
    }

    /// The stock in words: "In stock", "3 left".
    #[must_use]
    pub fn stock_words(&self) -> Option<String> {
        let l = &self.labels;
        Some(match self.stock? {
            StockLevel::InStock => l.in_stock.clone(),
            StockLevel::LowStock => match self.stock_count {
                Some(n) => format!("{n} {}", l.left),
                None => l.low_stock.clone(),
            },
            StockLevel::OutOfStock => l.sold_out.clone(),
            StockLevel::Preorder => l.preorder.clone(),
        })
    }

    /// The rating in words: "Rated 4.7 of 5, 1,284 reviews".
    #[must_use]
    pub fn rating_words(&self) -> Option<String> {
        let r = self.rating?;
        let count = self
            .review_count
            .map(|n| format!(", {} {}", review_count(n), self.labels.reviews))
            .unwrap_or_default();
        Some(format!("{} {:.1} of 5{count}", self.labels.rated, r.clamp(0.0, 5.0)))
    }

    /// What Buy says at rest: "Buy for $138.00", "Pre-order for $138.00", "Sold out".
    #[must_use]
    pub fn buy_words(&self) -> String {
        let l = &self.labels;
        if self.stock == Some(StockLevel::OutOfStock) {
            return l.sold_out.clone();
        }
        let lead = if self.stock == Some(StockLevel::Preorder) {
            &l.preorder_for
        } else {
            &l.buy_for
        };
        match self.now_price() {
            Some(p) => format!("{lead} {}", format_price(p, &self.currency)),
            None => l.buy.clone(),
        }
    }

    /// The photos' identity: a new set of photos starts at the first.
    fn photo_keys(&self) -> Vec<Pic> {
        self.images.iter().map(|p| Pic(Some(p.src.clone()))).collect()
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
}

/// What the parts share.
#[derive(Clone, Copy)]
struct Detail {
    c: ChatcnHandle,
    data: Computed<ProductDetailProps>,
    latest: Latest<ProductDetailProps>,
    photo: Signal<usize>,
    pending: Signal<Pending>,
    attempts: Signal<u64>,
    press: OnePress,
}

impl Detail {
    fn sold_out(self) -> bool {
        self.data.with(|p| p.stock == Some(StockLevel::OutOfStock))
    }

    fn bought(self) -> bool {
        matches!(self.pending.get(), Pending::Done(_))
    }

    fn busy(self) -> bool {
        matches!(self.pending.get(), Pending::Busy(_))
    }

    fn blocked(self) -> bool {
        self.sold_out() || self.data.with(|p| p.disabled || p.on_buy.is_none())
    }

    fn buy(self) {
        if gui::untrack(|| self.blocked() || self.busy() || self.bought()) {
            return;
        }
        let Some(cb) = self.latest.now(|p| p.on_buy.clone()) else {
            return;
        };
        self.press.run(|| {
            let reply = ActionReply::start(self.pending, self.attempts);
            let _ = cb.call(reply);
        });
    }

    fn open(self) {
        if let (Some(url), Some(cb)) = (
            self.latest.now(|p| p.href.clone()),
            self.latest.now(|p| p.on_open_url.clone()),
        ) {
            let _ = cb.call(url);
        }
    }

    fn photos(self) -> usize {
        self.data.with(|p| p.images.len())
    }
}

/// A product detail card showing `props` (a value, or a closure).
pub fn product_detail<M>(props: impl IntoValue<ProductDetailProps, M>) -> Element {
    let props = props.into_value();
    once::component(move || {
        let c = use_chatcn();
        let latest = Latest::new(props.clone());
        let data = Computed::new(move || crate::read(&props));
        let pending = Signal::new(Pending::Idle);
        let k = Detail {
            c,
            data,
            latest,
            photo: Signal::new(0),
            pending,
            attempts: Signal::new(0),
            press: OnePress::new(move || pending.get()),
        };
        // A new set of photos starts at the first.
        gui::watch(
            move || data.with(ProductDetailProps::photo_keys),
            move |_: &Vec<Pic>, _| k.photo.set(0),
        );
        div()
            .named("product-detail")
            .role(Role::Article)
            .aria_label(move || data.with(|p| (!p.title.is_empty()).then(|| p.title.clone())))
            .position(Position::Relative)
            .width(pct(100.0))
            .max_width(680.0)
            .radius(move || c.get().radius.xl)
            .border(1.0)
            .border_color(move || c.get().border)
            .background(move || c.get().card)
            .text_color(move || c.get().fg)
            .text_size(13.0)
            .child(announcer("product-detail-status", move || match k.pending.get() {
                Pending::Busy(_) => Some(data.with(|p| format!("{}\u{2026}", p.labels.buying))),
                Pending::Done(_) => Some(data.with(|p| p.labels.bought.clone())),
                _ => None,
            }))
            .child(dynamic_view(
                move || data.with(ProductDetailProps::state),
                move |s: &u8| match s {
                    2 => failed(
                        c,
                        "product-detail-error",
                        move || data.with(|p| p.labels.error_heading.clone()),
                        move || data.with(|p| p.error.clone().unwrap_or_default()),
                        move || data.with(|p| p.labels.try_again.clone()),
                        move || data.with(|p| p.on_retry.is_some()),
                        move || {
                            if let Some(cb) = latest.now(|p| p.on_retry.clone()) {
                                let _ = cb.call(());
                            }
                        },
                    )
                    .into_element(),
                    1 => row(4.0)
                        .align_items(Align::Start)
                        .padding(12.0)
                        .child(
                            div()
                                .aria_hidden(true)
                                .size(200.0)
                                .flex_shrink(0.0)
                                .radius(10.0)
                                .background(move || c.get().fill),
                        )
                        .child(
                            loading(
                                c,
                                "product-detail-loading",
                                &[
                                    (Some(100.0), 10.0),
                                    (Some(180.0), 14.0),
                                    (Some(90.0), 20.0),
                                    (None, 36.0),
                                ],
                            )
                            .flex_grow(1.0),
                        )
                        .into_element(),
                    _ => body(k).into_element(),
                },
            ))
    })
    .into_element()
}

fn body(k: Detail) -> Div {
    let Detail { data, .. } = k;
    let compact = move || data.with(|p| p.layout == ProductDetailLayout::Compact);
    div()
        .named("product-detail-body")
        .display(Display::Flex)
        .flex_wrap(true)
        .flex_direction(move || {
            if compact() {
                FlexDirection::Column
            } else {
                FlexDirection::Row
            }
        })
        .gap(16.0)
        .padding(12.0)
        .child(gallery(k))
        .child(details(k))
}

/// The photo, its crossfade and the thumbnail strip (a radio group, one tab stop).
fn gallery(k: Detail) -> Div {
    let Detail { c, data, photo, .. } = k;
    let compact = move || data.with(|p| p.layout == ProductDetailLayout::Compact);
    col(8.0)
        .named("product-detail-gallery")
        .flex_shrink(0.0)
        .width(move || if compact() { pct(100.0) } else { Length::Px(224.0) })
        .child(
            div()
                .named("product-detail-photo")
                .position(Position::Relative)
                .width(pct(100.0))
                .aspect_ratio(1.0)
                .max_height(move || if compact() { 260.0 } else { 224.0 })
                .radius(move || c.get().radius.lg)
                .overflow(Overflow::Hidden)
                .background(move || c.get().fill)
                .opacity(move || if k.sold_out() { 0.55 } else { 1.0 })
                .child(dynamic_view(
                    move || Pic(data.with(|p| p.images.get(photo.get()).map(|i| i.src.clone()))),
                    move |pic: &Pic| match &pic.0 {
                        Some(src) => image(src.clone())
                            .named("product-detail-image")
                            .aria_label(move || {
                                data.with(|p| p.images.get(photo.get_untracked()).and_then(|i| i.alt.clone()))
                            })
                            .position(Position::Absolute)
                            .inset(0.0)
                            .animation(motion::fade_in(motion::DISCLOSE))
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
                )),
        )
        .child(show(move || k.photos() > 1, move || thumbs(k)))
}

fn thumbs(k: Detail) -> impl IntoElement {
    let Detail { c, data, photo, .. } = k;
    dynamic_view(
        move || k.photos(),
        move |n: &usize| {
            let roving: Roving<usize> = Roving::new(Keymap::TOOLBAR, primitives::use_direction(None));
            let n = *n;
            row(6.0)
                .named("product-detail-thumbs")
                .role(Role::RadioGroup)
                .aria_label(move || Some(data.with(|p| p.labels.photos.clone())))
                .children((0..n).map(move |i| {
                    let label = move || {
                        data.with(|p| format!("{} {} {} {n}", p.labels.photo, i.saturating_add(1), p.labels.of))
                    };
                    radio(
                        c,
                        roving,
                        i,
                        move || photo.get() == i,
                        || true,
                        label,
                        move |v| photo.set(v),
                    )
                    .named("product-detail-thumb")
                    .size(40.0)
                    .radius(move || c.get().radius.md)
                    .overflow(Overflow::Hidden)
                    .border(1.0)
                    .border_color(move || if photo.get() == i { c.get().fg } else { c.get().border })
                    .opacity(move || if photo.get() == i { 1.0 } else { 0.7 })
                    .background(move || c.get().fill)
                    .child(dynamic_view(
                        move || Pic(data.with(|p| p.images.get(i).map(|im| im.src.clone()))),
                        |pic: &Pic| match &pic.0 {
                            Some(src) => image(src.clone()).size(40.0).aria_hidden(true).into_element(),
                            None => div().into_element(),
                        },
                    ))
                }))
                .into_element()
        },
    )
}

fn details(k: Detail) -> Div {
    let Detail { c, data, .. } = k;
    col(10.0)
        .named("product-detail-details")
        .flex_grow(1.0)
        .flex_basis(260.0)
        .padding_x(4.0)
        .padding_y(2.0)
        .child(
            col(4.0)
                .child(show(
                    move || data.with(|p| p.merchant.is_some()),
                    move || {
                        row(4.0)
                            .named("product-detail-merchant")
                            .text_size(12.0)
                            .text_color(move || c.get().fg_muted)
                            .child(text_bound(move || {
                                data.with(|p| p.merchant.clone().unwrap_or_default())
                            }))
                            .child(show(
                                move || data.with(|p| p.merchant_verified),
                                move || {
                                    div()
                                        .aria_label(move || Some(data.with(|p| p.labels.verified.clone())))
                                        .role(Role::Image)
                                        .child(icon(Icon::BadgeCheck).size(12.0))
                                },
                            ))
                    },
                ))
                .child(
                    text_bound(move || data.with(|p| p.title.clone()))
                        .named("product-detail-title")
                        .role(Role::Heading)
                        .aria_level(3)
                        .text_size(16.0)
                        .font_weight(500)
                        .line_clamp(2),
                )
                .child(show(
                    move || data.with(|p| p.rating.is_some()),
                    move || {
                        row(6.0)
                            .named("product-detail-rating")
                            .aria_label(move || data.with(ProductDetailProps::rating_words))
                            .text_size(12.0)
                            .text_color(move || c.get().fg_muted)
                            .child(stars(c, move || data.with(|p| p.rating.unwrap_or_default())))
                            .child(
                                text_bound(move || {
                                    data.with(|p| {
                                        let r = format!("{:.1}", p.rating.unwrap_or_default().clamp(0.0, 5.0));
                                        match p.review_count {
                                            Some(n) => format!("{r}  ({})", review_count(n)),
                                            None => r,
                                        }
                                    })
                                })
                                .aria_hidden(true)
                                .tabular_nums(true),
                            )
                    },
                )),
        )
        .child(show(move || data.with(|p| p.now_price().is_some()), move || price(k)))
        .child(show(
            move || data.with(|p| p.summary.is_some()),
            move || {
                text_bound(move || data.with(|p| p.summary.clone().unwrap_or_default()))
                    .named("product-detail-summary")
                    .text_color(move || c.get().fg_muted)
            },
        ))
        .child(stock_line(k))
        .child(show(move || data.with(|p| !p.matches.is_empty()), move || fit(k)))
        .child(actions(k))
}

fn price(k: Detail) -> Div {
    let Detail { c, data, .. } = k;
    row(8.0)
        .named("product-detail-price")
        .align_items(Align::Baseline)
        .aria_label(move || data.with(ProductDetailProps::price_words))
        .child(
            money(c, "product-detail-now", 22.0, move || {
                data.with(|p| (p.now_price().unwrap_or_default(), p.currency.clone()))
            })
            .aria_hidden(true)
            .font_weight(600),
        )
        .child(show(
            move || data.with(ProductDetailProps::on_sale),
            move || {
                row(6.0)
                    .aria_hidden(true)
                    .align_items(Align::Baseline)
                    .text_size(12.0)
                    .child(
                        text_bound(move || data.with(|p| format_price(p.price.unwrap_or_default(), &p.currency)))
                            .named("product-detail-was")
                            .line_through(true)
                            .tabular_nums(true)
                            .text_color(move || c.get().fg_subtle),
                    )
                    .child(
                        text_bound(move || {
                            data.with(|p| {
                                let save = p.price.unwrap_or_default() - p.sale_price.unwrap_or_default();
                                format!("{} {}", p.labels.save, format_price(save, &p.currency))
                            })
                        })
                        .named("product-detail-save")
                        .text_color(move || c.get().status.green.fg),
                    )
            },
        ))
}

fn stock_line(k: Detail) -> Div {
    let Detail { c, data, .. } = k;
    let tone = move || {
        let t = c.get();
        match data.with(|p| p.stock) {
            Some(StockLevel::InStock) => t.status.green.fg,
            Some(StockLevel::LowStock) => t.status.amber.fg,
            Some(StockLevel::Preorder) => t.status.blue.fg,
            _ => t.fg_subtle,
        }
    };
    let dot = move || text("\u{b7}").aria_hidden(true).text_color(move || c.get().fg_subtle);
    row(6.0)
        .named("product-detail-stock")
        .flex_wrap(true)
        .text_size(12.0)
        .text_color(move || c.get().fg_muted)
        .child(show(
            move || data.with(|p| p.stock.is_some()),
            move || {
                row(4.0)
                    .text_color(tone)
                    .child(dynamic_view(
                        move || data.with(|p| p.stock),
                        |s: &Option<StockLevel>| {
                            let g = match s {
                                Some(StockLevel::InStock) => Icon::Check,
                                Some(StockLevel::LowStock) => Icon::TriangleAlert,
                                Some(StockLevel::Preorder) => Icon::Clock,
                                _ => Icon::CircleX,
                            };
                            icon(g).size(12.0).aria_hidden(true).into_element()
                        },
                    ))
                    .child(text_bound(move || data.with(|p| p.stock_words().unwrap_or_default())))
            },
        ))
        .child(show(
            move || data.with(|p| p.delivery.is_some()),
            move || {
                row(6.0)
                    .child(show(move || data.with(|p| p.stock.is_some()), dot))
                    .child(text_bound(move || {
                        data.with(|p| p.delivery.clone().unwrap_or_default())
                    }))
            },
        ))
        .child(show(
            move || data.with(|p| p.returns.is_some()),
            move || {
                row(6.0)
                    .child(show(
                        move || data.with(|p| p.stock.is_some() || p.delivery.is_some()),
                        dot,
                    ))
                    .child(text_bound(move || data.with(|p| p.returns.clone().unwrap_or_default())))
            },
        ))
}

/// The fit checklist: a tick or a dash, with Meets or Does not meet in hidden text.
fn fit(k: Detail) -> Div {
    let Detail { c, data, .. } = k;
    let chips = dynamic_view(
        move || data.with(|p| p.matches.clone()),
        move |items: &Vec<FitItem>| {
            row(6.0)
                .role(Role::List)
                .flex_wrap(true)
                .children(items.iter().map(|m| {
                    let met = m.met;
                    let label = m.label.clone();
                    row(5.0)
                        .named(if met {
                            "product-detail-fit-met"
                        } else {
                            "product-detail-fit-unmet"
                        })
                        .role(Role::ListItem)
                        .height(24.0)
                        .padding_x(8.0)
                        .radius(move || c.get().radius.md)
                        .text_size(12.0)
                        .background(move || if met { c.get().fill } else { gui::Color::TRANSPARENT })
                        .border(move || if met { 0.0 } else { 1.0 })
                        .border_color(move || c.get().border)
                        .text_color(move || if met { c.get().fg } else { c.get().fg_muted })
                        .child(
                            icon(if met { Icon::Check } else { Icon::Minus })
                                .size(12.0)
                                .aria_hidden(true)
                                .text_color(move || {
                                    if met {
                                        c.get().status.green.fg
                                    } else {
                                        c.get().fg_subtle
                                    }
                                }),
                        )
                        .child(sr_text(move || {
                            data.with(|p| {
                                if met {
                                    p.labels.meets.clone()
                                } else {
                                    p.labels.does_not_meet.clone()
                                }
                            })
                        }))
                        .child(text(label))
                        .into_element()
                }))
                .into_element()
        },
    );
    col(6.0)
        .named("product-detail-fit")
        .child(
            text_bound(move || data.with(|p| p.labels.fit_heading.clone()))
                .text_size(12.0)
                .text_color(move || c.get().fg_subtle),
        )
        .child(chips)
}

/// Buy and View in store; the confirmation or the error under them.
fn actions(k: Detail) -> Div {
    let Detail { c, data, .. } = k;
    let face = move || {
        if k.bought() {
            2_u8
        } else if k.busy() {
            1
        } else {
            0
        }
    };
    let words = move || match face() {
        2 => data.with(|p| p.labels.bought.clone()),
        1 => data.with(|p| p.labels.buying.clone()),
        _ => data.with(ProductDetailProps::buy_words),
    };
    let buy = button(ButtonVariant::Default, ButtonSize::Default)
        .named("product-detail-buy")
        .disabled(move || k.blocked())
        .aria_label(move || Some(words()))
        .on_click(move |_| k.buy())
        .child(dynamic_view(face, move |f: &u8| {
            let g = match f {
                2 => icon(Icon::Check).size(14.0).into_element(),
                1 => shadcn::spinner().size(14.0).into_element(),
                _ => div().into_element(),
            };
            let r = row(8.0).child(g).child(text_bound(words));
            // The label swaps in place with a fade (a blur fade in the docs; the blur is a filter gui does not run).
            r.animation(motion::fade_in(0.18)).into_element()
        }))
        .into_div()
        .flex_grow(1.0);
    col(6.0)
        .child(row(8.0).child(buy).child(show(
            move || data.with(|p| p.href.is_some()),
            move || {
                button(ButtonVariant::Outline, ButtonSize::Default)
                    .named("product-detail-store")
                    .on_click(move |_| k.open())
                    .child(text_bound(move || data.with(|p| p.labels.view_in_store.clone())))
                    .child(icon(Icon::ExternalLink).size(14.0))
                    .into_div()
            },
        )))
        .child(show(
            move || k.bought() && data.with(|p| p.bought_note.is_some()),
            move || {
                row(6.0)
                    .named("product-detail-bought")
                    .text_size(12.0)
                    .text_color(move || c.get().fg_muted)
                    .animation(rise())
                    .child(icon(glyphs::store()).size(12.0).aria_hidden(true))
                    .child(text_bound(move || {
                        data.with(|p| p.bought_note.clone().unwrap_or_default())
                    }))
            },
        ))
        .child(show(
            move || matches!(k.pending.get(), Pending::Failed(_)),
            move || {
                error_line(c, "product-detail-buy-error", move || match k.pending.get() {
                    Pending::Failed(m) if !m.is_empty() => m,
                    _ => data.with(|p| p.labels.buy_failed.clone()),
                })
            },
        ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prices_stock_and_buy_read_in_words() {
        let p = ProductDetailProps::new("Tarn 22 L daypack", 150.0)
            .sale_price(Some(128.0))
            .rating(Some(4.7))
            .review_count(Some(1284))
            .stock(Some(StockLevel::LowStock))
            .stock_count(Some(3));
        assert_eq!(p.price_words().as_deref(), Some("$128.00, Was $150.00"));
        assert_eq!(p.rating_words().as_deref(), Some("Rated 4.7 of 5, 1,284 reviews"));
        assert_eq!(p.stock_words().as_deref(), Some("3 left"));
        assert_eq!(p.buy_words(), "Buy for $128.00");
        let sold = p.stock(Some(StockLevel::OutOfStock));
        assert_eq!(sold.buy_words(), "Sold out");
    }
}
