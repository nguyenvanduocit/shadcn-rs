//! Product carousel: a snapping row of products with receipt style prices, one tab stop for the row, and a compare
//! tray. Tiles keep one height so prices line up; Compare toggles sit on the photo, and at the limit the other
//! toggles disable instead of silently replacing a pick.

use gui::component::{dynamic_view, each, once, show};
use gui::prelude::*;
use gui::text_bound;
use gui::value::IntoValue;
use gui::{Callback, Computed, Div, Element, Icon, ImageSource, Interaction, NamedKey, Role, Signal, div, icon, image};
use primitives::roving::Nav;
use primitives::{Keymap, Roving, RovingItem};
use shadcn::{ButtonSize, ButtonVariant, CheckedState, button, checkbox};

use super::parts::{Latest, Pic, block, col, failed, format_price, money, review_count, rise, row, stars};
use crate::theme::{ChatcnHandle, use_chatcn};

/// One product in the row.
#[derive(Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub struct CarouselProduct {
    /// Its id, which keys compare picks.
    pub id: String,
    /// What it is.
    pub title: String,
    /// The store.
    pub merchant: Option<String>,
    /// Its photo.
    pub image: Option<ImageSource>,
    /// The price, in major units.
    pub price: f64,
    /// A lower price now.
    pub sale_price: Option<f64>,
    /// Stars out of five.
    pub rating: Option<f64>,
    /// How many reviews.
    pub review_count: Option<u64>,
    /// Delivery: "Arrives Fri".
    pub delivery: Option<String>,
    /// A tag over the photo: "Best pick".
    pub tag: Option<String>,
    /// Can be bought. Default yes; no greys the tile and says sold out.
    pub available: bool,
}

impl CarouselProduct {
    /// Product `id` called `title` at `price`.
    #[must_use]
    pub fn new(id: impl Into<String>, title: impl Into<String>, price: f64) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            price,
            available: true,
            ..Self::default()
        }
    }

    setters!(
        merchant: Option<String>,
        image: Option<ImageSource>,
        sale_price: Option<f64>,
        rating: Option<f64>,
        review_count: Option<u64>,
        delivery: Option<String>,
        tag: Option<String>,
        available: bool,
    );

    /// The price paid now.
    #[must_use]
    pub fn now_price(&self) -> f64 {
        match self.sale_price {
            Some(s) if s < self.price => s,
            _ => self.price,
        }
    }
}

/// Every string the carousel writes or announces.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct ProductCarouselLabels {
    /// "Products" (the row's name without a title).
    pub products: String,
    /// "of" (2 of 6).
    pub of: String,
    /// "Compare".
    pub compare: String,
    /// "picked" (2 of 3 picked).
    pub picked: String,
    /// "Pick at least two to compare".
    pub need_two: String,
    /// "Sold out".
    pub sold_out: String,
    /// "Was".
    pub was: String,
    /// "Clear".
    pub clear: String,
    /// "Nothing found".
    pub nothing: String,
    /// "Couldn't load products".
    pub error_heading: String,
    /// "Try again".
    pub try_again: String,
}

impl Default for ProductCarouselLabels {
    fn default() -> Self {
        let s = |x: &str| x.to_owned();
        Self {
            products: s("Products"),
            of: s("of"),
            compare: s("Compare"),
            picked: s("picked"),
            need_two: s("Pick at least two to compare"),
            sold_out: s("Sold out"),
            was: s("Was"),
            clear: s("Clear"),
            nothing: s("Nothing found"),
            error_heading: s("Couldn't load products"),
            try_again: s("Try again"),
        }
    }
}

/// A row of products.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct ProductCarouselProps {
    /// The row.
    pub products: Vec<CarouselProduct>,
    /// Heading over the row.
    pub title: Option<String>,
    /// A line under the heading.
    pub description: Option<String>,
    /// ISO currency code. Default USD.
    pub currency: String,
    /// Tile width in px. Default 200.
    pub item_width: f32,
    /// A tile was opened.
    pub on_select: Option<Callback<CarouselProduct>>,
    /// Picked ids, controlled.
    pub compare: Option<Vec<String>>,
    /// Picked ids to start with.
    pub default_compare: Vec<String>,
    /// The picks changed.
    pub on_compare_change: Option<Callback<Vec<String>>>,
    /// Compare the picks: shows the toggles and the tray.
    pub on_compare: Option<Callback<Vec<String>>>,
    /// The most picks. Default 3.
    pub max_compare: usize,
    /// Skeleton tiles.
    pub loading: bool,
    /// Loading failed: what happened.
    pub error: Option<String>,
    /// Try again.
    pub on_retry: Option<Callback<()>>,
    /// What the empty row says.
    pub empty: Option<String>,
    /// Every string.
    pub labels: ProductCarouselLabels,
}

impl Default for ProductCarouselProps {
    fn default() -> Self {
        Self {
            products: Vec::new(),
            title: None,
            description: None,
            currency: "USD".to_owned(),
            item_width: 200.0,
            on_select: None,
            compare: None,
            default_compare: Vec::new(),
            on_compare_change: None,
            on_compare: None,
            max_compare: 3,
            loading: false,
            error: None,
            on_retry: None,
            empty: None,
            labels: ProductCarouselLabels::default(),
        }
    }
}

impl ProductCarouselProps {
    /// A row of `products`.
    #[must_use]
    pub fn new(products: Vec<CarouselProduct>) -> Self {
        Self {
            products,
            ..Self::default()
        }
    }

    setters!(
        products: Vec<CarouselProduct>,
        title: Option<String>,
        description: Option<String>,
        currency: String,
        item_width: f32,
        compare: Option<Vec<String>>,
        default_compare: Vec<String>,
        max_compare: usize,
        loading: bool,
        error: Option<String>,
        empty: Option<String>,
        labels: ProductCarouselLabels,
    );

    /// Opening a tile calls `f` with its product.
    #[must_use]
    pub fn on_select(mut self, f: impl Fn(CarouselProduct) + 'static) -> Self {
        self.on_select = Some(Callback::new(f));
        self
    }

    /// A change of picks calls `f` with every picked id.
    #[must_use]
    pub fn on_compare_change(mut self, f: impl Fn(Vec<String>) + 'static) -> Self {
        self.on_compare_change = Some(Callback::new(f));
        self
    }

    /// Compare calls `f` with the picked ids.
    #[must_use]
    pub fn on_compare(mut self, f: impl Fn(Vec<String>) + 'static) -> Self {
        self.on_compare = Some(Callback::new(f));
        self
    }

    /// Retrying calls `f`.
    #[must_use]
    pub fn on_retry(mut self, f: impl Fn() + 'static) -> Self {
        self.on_retry = Some(Callback::new(move |()| f()));
        self
    }

    fn state(&self) -> u8 {
        if self.error.is_some() {
            3
        } else if self.loading {
            2
        } else if self.products.is_empty() {
            1
        } else {
            0
        }
    }

    fn ids(&self) -> Vec<String> {
        self.products.iter().map(|p| p.id.clone()).collect()
    }
}

#[derive(Clone, Copy)]
struct Carousel {
    c: ChatcnHandle,
    data: Computed<ProductCarouselProps>,
    latest: Latest<ProductCarouselProps>,
    local: Signal<Vec<String>>,
    /// The tile that holds the row's tab stop, by id.
    current: Signal<Option<String>>,
}

impl Carousel {
    /// The picks, only those still in the row, in the row's order.
    fn picks(self) -> Vec<String> {
        let raw = self
            .data
            .with(|p| p.compare.clone())
            .unwrap_or_else(|| self.local.get());
        self.data.with(|p| {
            p.products
                .iter()
                .filter(|x| raw.contains(&x.id))
                .map(|x| x.id.clone())
                .collect()
        })
    }

    fn picked(self, id: &str) -> bool {
        self.picks().iter().any(|p| p == id)
    }

    fn full(self) -> bool {
        self.picks().len() >= self.data.with(|p| p.max_compare.max(1))
    }

    fn toggle(self, id: &str, on: bool) {
        let mut next = gui::untrack(|| self.picks());
        if on {
            if next.iter().any(|p| p == id) || gui::untrack(|| self.full()) {
                return;
            }
            next.push(id.to_owned());
        } else {
            next.retain(|p| p != id);
        }
        if self.latest.now(|p| p.compare.is_none()) {
            self.local.set(next.clone());
        }
        if let Some(cb) = self.latest.now(|p| p.on_compare_change.clone()) {
            let _ = cb.call(next);
        }
    }

    fn clear(self) {
        if self.latest.now(|p| p.compare.is_none()) {
            self.local.set(Vec::new());
        }
        if let Some(cb) = self.latest.now(|p| p.on_compare_change.clone()) {
            let _ = cb.call(Vec::new());
        }
    }

    fn open(self, id: &str) {
        let product = self.latest.now(|p| p.products.iter().find(|x| x.id == id).cloned());
        if let (Some(product), Some(cb)) = (product, self.latest.now(|p| p.on_select.clone())) {
            let _ = cb.call(product);
        }
    }

    fn compare(self) {
        let picks = gui::untrack(|| self.picks());
        if picks.len() < 2 {
            return;
        }
        if let Some(cb) = self.latest.now(|p| p.on_compare.clone()) {
            let _ = cb.call(picks);
        }
    }
}

/// A product carousel showing `props` (a value, or a closure).
pub fn product_carousel<M>(props: impl IntoValue<ProductCarouselProps, M>) -> Element {
    let props = props.into_value();
    once::component(move || {
        let c = use_chatcn();
        let latest = Latest::new(props.clone());
        let data = Computed::new(move || crate::read(&props));
        let k = Carousel {
            c,
            data,
            latest,
            local: Signal::new(gui::untrack(|| data.with(|p| p.default_compare.clone()))),
            current: Signal::new(None),
        };
        // Picks and the tab stop follow ids that leave the row.
        gui::watch(
            move || data.with(ProductCarouselProps::ids),
            move |ids: &Vec<String>, _| {
                if k.local.with_untracked(|l| l.iter().any(|x| !ids.contains(x))) {
                    k.local.update(|l| l.retain(|x| ids.contains(x)));
                }
                if k.current
                    .with_untracked(|c| c.as_ref().is_some_and(|c| !ids.contains(c)))
                {
                    k.current.set(None);
                }
            },
        );
        col(12.0)
            .named("product-carousel")
            .width(pct(100.0))
            .min_width(0.0)
            .text_color(move || c.get().fg)
            .text_size(13.0)
            .child(show(
                move || data.with(|p| p.title.is_some() || p.description.is_some()),
                move || {
                    col(2.0)
                        .child(
                            text_bound(move || data.with(|p| p.title.clone().unwrap_or_default()))
                                .named("product-carousel-title")
                                .role(Role::Heading)
                                .aria_level(3)
                                .text_size(14.0)
                                .font_weight(500),
                        )
                        .child(
                            text_bound(move || data.with(|p| p.description.clone().unwrap_or_default()))
                                .text_color(move || c.get().fg_muted),
                        )
                },
            ))
            .child(dynamic_view(
                move || data.with(ProductCarouselProps::state),
                move |s: &u8| match s {
                    3 => failed(
                        c,
                        "product-carousel-error",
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
                    .radius(move || c.get().radius.xl)
                    .border(1.0)
                    .border_color(move || c.get().border)
                    .into_element(),
                    2 => row(12.0)
                        .named("product-carousel-loading")
                        .role(Role::Status)
                        .aria_label("Loading")
                        .overflow(Overflow::Hidden)
                        .children((0..3).map(move |_| {
                            col(8.0)
                                .width(move || data.with(|p| p.item_width))
                                .flex_shrink(0.0)
                                .child(block(c, None, 150.0))
                                .child(block(c, Some(140.0), 12.0))
                                .child(block(c, Some(70.0), 14.0))
                        }))
                        .into_element(),
                    1 => row(8.0)
                        .named("product-carousel-empty")
                        .role(Role::Status)
                        .padding(16.0)
                        .radius(move || c.get().radius.xl)
                        .border(1.0)
                        .border_color(move || c.get().border)
                        .text_color(move || c.get().fg_muted)
                        .child(icon(Icon::Search).size(14.0).aria_hidden(true))
                        .child(text_bound(move || {
                            data.with(|p| p.empty.clone().unwrap_or_else(|| p.labels.nothing.clone()))
                        }))
                        .into_element(),
                    _ => col(10.0).child(rail(k)).child(tray(k)).into_element(),
                },
            ))
    })
    .into_element()
}

/// The row: a carousel region, one tab stop, arrows and Home and End move between tiles.
fn rail(k: Carousel) -> Div {
    let Carousel { data, .. } = k;
    let roving: Roving<String> = Roving::new(Keymap::TOOLBAR, primitives::use_direction(None));
    div()
        .named("product-carousel-rail")
        .role(Role::Region)
        .aria_role_description("carousel")
        .aria_label(move || data.with(|p| Some(p.title.clone().unwrap_or_else(|| p.labels.products.clone()))))
        .display(Display::Flex)
        .gap(12.0)
        .overflow_x(Overflow::Scroll)
        .scrollbar_hidden(true)
        .padding_y(2.0)
        .align_items(Align::Stretch)
        .child(each(
            move || data.with(ProductCarouselProps::ids),
            String::clone,
            move |row| tile(k, roving, row.key()),
        ))
}

fn tile(k: Carousel, roving: Roving<String>, id: String) -> Div {
    let Carousel { c, data, .. } = k;
    let focus = gui::FocusHandle::new();
    let i = Interaction::new();
    let id_for = id.clone();
    let item = move |f: fn(&CarouselProduct) -> Option<String>| {
        let id = id_for.clone();
        move || data.with(|p| p.products.iter().find(|x| x.id == id).and_then(f))
    };
    let product = {
        let id = id.clone();
        move || {
            data.with(|p| p.products.iter().find(|x| x.id == id).cloned())
                .unwrap_or_default()
        }
    };
    let p1 = product.clone();
    let position = {
        let id = id.clone();
        move || {
            data.with(|p| {
                let at = p
                    .products
                    .iter()
                    .position(|x| x.id == id)
                    .unwrap_or(0)
                    .saturating_add(1);
                format!("{at} {} {}", p.labels.of, p.products.len())
            })
        }
    };
    let title = item(|x| Some(x.title.clone()));
    let t2 = title.clone();
    let available = {
        let p = product.clone();
        move || p().available
    };
    let a2 = available.clone();
    let (open_id, key_id, rov_id) = (id.clone(), id.clone(), id.clone());
    let p_label = product.clone();
    let compare_on = move || data.with(|p| p.on_compare.is_some());
    let d = col(8.0)
        .named("product-carousel-tile")
        .role(Role::Group)
        .aria_role_description("slide")
        .aria_label(move || Some(format!("{}: {}", position(), t2().unwrap_or_default())))
        .interaction(i)
        .cursor(Cursor::Pointer)
        .width(move || data.with(|p| p.item_width))
        .flex_shrink(0.0)
        .padding(8.0)
        .radius(move || c.get().radius.xl)
        .border(1.0)
        .border_color(move || {
            if i.hovered() {
                c.get().border_hover
            } else {
                c.get().border
            }
        })
        .background(move || c.get().card)
        .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
        .on_click(move |_| {
            k.current.set(Some(open_id.clone()));
            k.open(&open_id);
        })
        .on_key_down(move |ev| {
            if ev.is(NamedKey::Enter) {
                k.open(&key_id);
                return true;
            }
            match roving.key(focus, ev) {
                Nav::Moved(v) => {
                    k.current.set(Some(v));
                    true
                }
                n => n.consumed(),
            }
        })
        .child(
            div()
                .named("product-carousel-photo")
                .position(Position::Relative)
                .width(pct(100.0))
                .aspect_ratio(1.0)
                .radius(move || c.get().radius.lg)
                .overflow(Overflow::Hidden)
                .background(move || c.get().fill)
                .opacity(move || if available() { 1.0 } else { 0.5 })
                .child(dynamic_view(
                    move || Pic(p1().image),
                    move |pic: &Pic| match &pic.0 {
                        Some(src) => image(src.clone())
                            .aria_hidden(true)
                            .position(Position::Absolute)
                            .inset(0.0)
                            .into_element(),
                        None => div()
                            .aria_hidden(true)
                            .position(Position::Absolute)
                            .inset(0.0)
                            .display(Display::Flex)
                            .align_items(Align::Center)
                            .justify_content(Justify::Center)
                            .text_color(move || c.get().fg_subtle)
                            .child(icon(Icon::Image).size(20.0))
                            .into_element(),
                    },
                ))
                .child(show(
                    {
                        let t = item(|x| x.tag.clone());
                        move || t().is_some()
                    },
                    {
                        let t = item(|x| x.tag.clone());
                        move || {
                            let t = t.clone();
                            text_bound(move || t().unwrap_or_default())
                                .named("product-carousel-tag")
                                .position(Position::Absolute)
                                .left(6.0)
                                .top(6.0)
                                .padding_x(6.0)
                                .padding_y(2.0)
                                .radius(move || c.get().radius.sm)
                                .background(move || c.get().card)
                                .text_size(11.0)
                                .font_weight(500)
                        }
                    },
                ))
                .child(show(compare_on, move || toggle(k, i, id.clone(), p_label.clone()))),
        )
        .child(
            col(2.0)
                .flex_grow(1.0)
                .child(
                    text_bound(move || title().unwrap_or_default())
                        .named("product-carousel-tile-title")
                        .font_weight(500)
                        .line_clamp(2),
                )
                .child(
                    text_bound({
                        let m = item(|x| x.merchant.clone());
                        move || m().unwrap_or_default()
                    })
                    .text_size(12.0)
                    .line_clamp(1)
                    .text_color(move || c.get().fg_subtle),
                ),
        )
        .child(price_line(k, product.clone()))
        .child(dynamic_view(a2, move |on: &bool| {
            if *on {
                let pr = product.clone();
                let pr2 = product.clone();
                col(2.0)
                    .text_size(12.0)
                    .text_color(move || c.get().fg_muted)
                    .child(show(
                        {
                            let pr = pr.clone();
                            move || pr().rating.is_some()
                        },
                        move || {
                            let pr = pr.clone();
                            let pr2 = pr.clone();
                            row(4.0).child(stars(c, move || pr().rating.unwrap_or_default())).child(
                                text_bound(move || {
                                    let x = pr2();
                                    x.review_count
                                        .map(review_count)
                                        .map(|n| format!("({n})"))
                                        .unwrap_or_default()
                                })
                                .tabular_nums(true),
                            )
                        },
                    ))
                    .child(text_bound(move || pr2().delivery.unwrap_or_default()))
                    .into_element()
            } else {
                text_bound(move || data.with(|p| p.labels.sold_out.clone()))
                    .named("product-carousel-sold-out")
                    .text_size(12.0)
                    .text_color(move || c.get().fg_subtle)
                    .into_element()
            }
        }));
    roving.member_bound(d, focus, move || RovingItem::new(rov_id.clone(), focus))
}

/// A tile's prices: now in receipt style, the old one struck and read as Was.
fn price_line(k: Carousel, product: impl Fn() -> CarouselProduct + Clone + 'static) -> Div {
    let Carousel { c, data, .. } = k;
    let (p1, p2, p3, p4) = (product.clone(), product.clone(), product.clone(), product);
    row(6.0)
        .align_items(Align::Baseline)
        .aria_label(move || {
            let x = p1();
            let cur = data.with(|p| p.currency.clone());
            let now = format_price(x.now_price(), &cur);
            Some(match x.sale_price {
                Some(s) if s < x.price => format!(
                    "{now}, {} {}",
                    data.with(|p| p.labels.was.clone()),
                    format_price(x.price, &cur)
                ),
                _ => now,
            })
        })
        .child(
            money(c, "product-carousel-price", 15.0, move || {
                (p2().now_price(), data.with(|p| p.currency.clone()))
            })
            .aria_hidden(true)
            .font_weight(600),
        )
        .child(show(
            move || p3().sale_price.is_some_and(|s| s < p3().price),
            move || {
                let p4 = p4.clone();
                text_bound(move || format_price(p4().price, &data.with(|p| p.currency.clone())))
                    .aria_hidden(true)
                    .line_through(true)
                    .tabular_nums(true)
                    .text_size(12.0)
                    .text_color(move || c.get().fg_subtle)
            },
        ))
}

/// A tile's Compare toggle: a real checkbox named with the product, on the photo. It shows on hover, focus or
/// when picked (always on touch); only the current tile's is a tab stop; at the limit an unpicked one disables.
fn toggle(k: Carousel, tile: Interaction, id: String, product: impl Fn() -> CarouselProduct + Clone + 'static) -> Div {
    let Carousel { c, data, .. } = k;
    let (i1, i2, i3, i4) = (id.clone(), id.clone(), id.clone(), id);
    let disabled = move || !k.picked(&i1) && k.full();
    let d2 = disabled;
    // gui reports no pointer kind, so touch shows the toggle on the press that hovers the tile (filed).
    let shown = move || tile.hovered() || tile.focus_within() || k.picked(&i2);
    let s2 = shown.clone();
    let p2 = product;
    div()
        .named("product-carousel-compare")
        .position(Position::Absolute)
        .right(6.0)
        .top(6.0)
        .display(Display::Flex)
        .align_items(Align::Center)
        .gap(6.0)
        .padding_x(6.0)
        .padding_y(4.0)
        .radius(move || c.get().radius.md)
        .background(move || c.get().card)
        .text_size(11.0)
        .opacity(move || if shown() { 1.0 } else { 0.0 })
        .transition(Properties::OPACITY)
        .duration_ms(crate::motion::FAST * 1000.0)
        .child(
            checkbox()
                .checked(move || {
                    if k.picked(&i3) {
                        CheckedState::Checked
                    } else {
                        CheckedState::Unchecked
                    }
                })
                .disabled(d2)
                .on_change(move |on: bool| k.toggle(&i4, on))
                .class(move |d| {
                    let p = p2.clone();
                    let s = s2.clone();
                    let cur = {
                        let p = p.clone();
                        move || k.current.get().is_some_and(|id| id == p().id)
                    };
                    d.named("product-carousel-compare-box")
                        .tab_stop(move || cur() && s())
                        .aria_label(move || Some(data.with(|l| format!("{} {}", l.labels.compare, p().title))))
                }),
        )
        .child(text_bound(move || data.with(|p| p.labels.compare.clone())).aria_hidden(true))
}

/// The tray under the rail once something is picked: the picked photos stacked, a count against the limit (a
/// polite live region), Clear, and one Compare that needs two.
fn tray(k: Carousel) -> impl IntoElement {
    let Carousel { c, data, .. } = k;
    let count_words = move || {
        data.with(|p| {
            format!(
                "{} {} {} {}",
                k.picks().len(),
                p.labels.of,
                p.max_compare.max(1),
                p.labels.picked
            )
        })
    };
    show(
        move || data.with(|p| p.on_compare.is_some()) && !k.picks().is_empty(),
        move || {
            row(10.0)
                .named("product-carousel-tray")
                .padding(8.0)
                .radius(move || c.get().radius.lg)
                .border(1.0)
                .border_color(move || c.get().border)
                .background(move || c.get().card)
                .animation(rise())
                .child(div().display(Display::Flex).child(each(
                    move || k.picks(),
                    String::clone,
                    move |row| {
                        let id = row.key();
                        div()
                            .aria_hidden(true)
                            .size(28.0)
                            .radius(move || c.get().radius.sm)
                            .overflow(Overflow::Hidden)
                            .border(2.0)
                            .border_color(move || c.get().card)
                            .background(move || c.get().fill)
                            .child(dynamic_view(
                                move || {
                                    Pic(data
                                        .with(|p| p.products.iter().find(|x| x.id == id).and_then(|x| x.image.clone())))
                                },
                                |pic: &Pic| match &pic.0 {
                                    Some(src) => image(src.clone()).size(24.0).into_element(),
                                    None => div().into_element(),
                                },
                            ))
                    },
                )))
                .child(
                    div()
                        .named("product-carousel-count")
                        .role(Role::Status)
                        .aria_live(gui::Live::Polite)
                        .flex_grow(1.0)
                        .text_size(12.0)
                        .text_color(move || c.get().fg_muted)
                        .child(text_bound(count_words)),
                )
                .child(
                    button(ButtonVariant::Ghost, ButtonSize::Sm)
                        .named("product-carousel-clear")
                        .on_click(move |_| k.clear())
                        .child(text_bound(move || data.with(|p| p.labels.clear.clone())))
                        .into_div(),
                )
                .child(
                    button(ButtonVariant::Default, ButtonSize::Sm)
                        .named("product-carousel-compare-button")
                        .disabled(move || k.picks().len() < 2)
                        .aria_label(move || {
                            Some(if k.picks().len() < 2 {
                                data.with(|p| p.labels.need_two.clone())
                            } else {
                                data.with(|p| format!("{} {}", p.labels.compare, k.picks().len()))
                            })
                        })
                        .on_click(move |_| k.compare())
                        .child(text_bound(move || {
                            data.with(|p| format!("{} {}", p.labels.compare, k.picks().len()))
                        }))
                        .into_div(),
                )
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_sale_price_is_paid_only_when_lower() {
        let p = CarouselProduct::new("a", "A", 100.0).sale_price(Some(80.0));
        assert!((p.now_price() - 80.0).abs() < f64::EPSILON);
        let q = CarouselProduct::new("b", "B", 100.0).sale_price(Some(120.0));
        assert!((q.now_price() - 100.0).abs() < f64::EPSILON);
    }
}
