//! Card carousel: results in a horizontal rail (places, products, events). Cards snap one by one, the arrows page
//! the rail and disable at either end, and a picture holds its frame until it is there.

use std::collections::HashSet;
use std::rc::Rc;

use gui::component::{Row, dynamic_view, each, once, show};
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{
    Callback, Computed, Div, Element, Icon, ImageSource, NamedKey, Role, ScrollHandle, div, icon, image, text_bound,
};
use shadcn::{ButtonSize, ButtonVariant, button};

use super::glyphs;
use super::parts::{block, compact_count as format_compact_count, quiet_text, title_text};
use crate::agents::parts::{Latest, Pic};
use crate::motion;
use crate::research::selection_toolbar::slide_in;
use crate::theme::{ChatcnHandle, use_chatcn};

/// One result in the rail.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct CarouselItem {
    /// Its id, unique in the list.
    pub id: String,
    /// What it is called.
    pub title: String,
    /// A line under the title ("Coffee bar, SoMa").
    pub subtitle: Option<String>,
    /// Its picture; the frame holds its 4:3 (or `aspect`) shape until it is there.
    pub image: Option<ImageSource>,
    /// Its price, as written ("$180 / night").
    pub price: Option<String>,
    /// Stars out of five.
    pub rating: Option<f64>,
    /// How many reviews the rating rests on.
    pub reviews: Option<u64>,
    /// Short facts after the rating ("0.4 km", "Quiet").
    pub meta: Vec<String>,
    /// A tag over the picture ("Best Wi-Fi").
    pub badge: Option<String>,
    /// Where it links; the card becomes a link.
    pub href: Option<String>,
}

// Ratings are finite; a NaN only makes its card draw again.
impl Eq for CarouselItem {}

impl CarouselItem {
    /// Result `id` called `title`.
    #[must_use]
    pub fn new(id: impl Into<String>, title: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            ..Self::default()
        }
    }

    setters!(
        subtitle: Option<String>,
        image: Option<ImageSource>,
        price: Option<String>,
        rating: Option<f64>,
        reviews: Option<u64>,
        meta: Vec<String>,
        badge: Option<String>,
        href: Option<String>,
    );

    /// What a reader hears for the card: "Sightglass, Coffee bar, SoMa, rated 4.6 of 5, 2.1K reviews, 0.4 km".
    #[must_use]
    pub fn words(&self) -> String {
        let mut out = vec![self.title.clone()];
        out.extend(self.subtitle.clone());
        out.extend(self.price.clone());
        if let Some(r) = self.rating.filter(|r| r.is_finite()) {
            out.push(format!("rated {} of 5", rating_text(r)));
        }
        if let Some(n) = self.reviews {
            out.push(format!("{} reviews", format_compact_count(n)));
        }
        out.extend(self.meta.iter().cloned());
        out.join(", ")
    }
}

fn rating_text(r: f64) -> String {
    format!("{:.1}", r.clamp(0.0, 5.0))
}

/// Draws one card of your own: given the card's live handle.
#[derive(Clone)]
pub struct CarouselRender(Rc<dyn Fn(CarouselSlide) -> Element>);

impl PartialEq for CarouselRender {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

impl std::fmt::Debug for CarouselRender {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("CarouselRender")
    }
}

/// A card's place in the rail, live: read [`Self::item`] and [`Self::index`] inside bindings.
#[derive(Clone, Copy, Debug)]
pub struct CarouselSlide {
    row: Row<(usize, CarouselItem), (String, usize)>,
}

impl CarouselSlide {
    /// The result it shows now (tracked).
    #[must_use]
    pub fn item(&self) -> CarouselItem {
        self.row.with_item(|(_, it)| it.clone())
    }

    /// Its place, from 0 (tracked).
    #[must_use]
    pub fn index(&self) -> usize {
        self.row.index()
    }
}

/// A rail of results.
#[derive(Clone, PartialEq, Debug)]
#[non_exhaustive]
pub struct CardCarouselProps {
    /// The heading over the rail; it names the carousel.
    pub title: Option<String>,
    /// A quiet line under the heading.
    pub description: Option<String>,
    /// The results.
    pub items: Vec<CarouselItem>,
    /// A card's width. Default 224.
    pub item_width: f32,
    /// The picture's width over its height. Default 4 / 3.
    pub aspect: f32,
    /// Picking a card calls this with it and its place; cards become buttons.
    pub on_select: Option<Callback<(CarouselItem, usize)>>,
    /// Opening a card that has an `href` calls this with it.
    pub on_open_url: Option<Callback<String>>,
    /// Your own card in place of the kit's.
    pub render_item: Option<CarouselRender>,
    /// How many cards to reserve while loading or streaming. Default 4.
    pub expected_count: usize,
    /// Reserved cards in the final shape.
    pub loading: bool,
    /// Still arriving: the rest is reserved, and new cards rise in once.
    pub streaming: bool,
    /// What an empty result says.
    pub empty: Option<String>,
}

impl Default for CardCarouselProps {
    fn default() -> Self {
        Self {
            title: None,
            description: None,
            items: Vec::new(),
            item_width: 224.0,
            aspect: 4.0 / 3.0,
            on_select: None,
            on_open_url: None,
            render_item: None,
            expected_count: 4,
            loading: false,
            streaming: false,
            empty: None,
        }
    }
}

impl CardCarouselProps {
    /// A rail of `items`.
    #[must_use]
    pub fn new(items: Vec<CarouselItem>) -> Self {
        Self {
            items,
            ..Self::default()
        }
    }

    setters!(
        title: Option<String>,
        description: Option<String>,
        items: Vec<CarouselItem>,
        item_width: f32,
        aspect: f32,
        expected_count: usize,
        loading: bool,
        streaming: bool,
        empty: Option<String>,
    );

    /// Picking a card calls `f` with it and its place.
    #[must_use]
    pub fn on_select(mut self, f: impl Fn(CarouselItem, usize) + 'static) -> Self {
        self.on_select = Some(Callback::new(move |(item, i)| f(item, i)));
        self
    }

    /// Opening a linked card calls `f` with its `href`.
    #[must_use]
    pub fn on_open_url(mut self, f: impl Fn(String) + 'static) -> Self {
        self.on_open_url = Some(Callback::new(f));
        self
    }

    /// Each card is drawn by `f`.
    #[must_use]
    pub fn render_item(mut self, f: impl Fn(CarouselSlide) -> Element + 'static) -> Self {
        self.render_item = Some(CarouselRender(Rc::new(f)));
        self
    }

    /// How many reserved cards show: the expected count less what arrived, while loading or streaming.
    #[must_use]
    pub fn reserved(&self) -> usize {
        if self.loading {
            self.expected_count.max(1)
        } else if self.streaming {
            self.expected_count.saturating_sub(self.items.len())
        } else {
            0
        }
    }

    fn is_empty(&self) -> bool {
        !self.loading && !self.streaming && self.items.is_empty()
    }

    fn width(&self) -> f32 {
        if self.item_width.is_finite() && self.item_width > 0.0 {
            self.item_width
        } else {
            224.0
        }
    }

    fn ratio(&self) -> f32 {
        if self.aspect.is_finite() && self.aspect > 0.0 {
            self.aspect
        } else {
            4.0 / 3.0
        }
    }
}

/// The gap between cards.
const GAP: f32 = 12.0;

/// A card carousel showing `props` (a value, or a closure).
pub fn card_carousel<M>(props: impl IntoValue<CardCarouselProps, M>) -> Element {
    let props = props.into_value();
    once::component(move || {
        let c = use_chatcn();
        let latest = Latest::new(props.clone());
        let data = Computed::new(move || crate::read(&props));
        let scroll = ScrollHandle::new();
        // Cards there at mount, or that arrive while not streaming, appear at once; only streamed ones rise in.
        let first: Rc<HashSet<String>> = Rc::new(gui::untrack(|| {
            data.with(|p| p.items.iter().map(|i| i.id.clone()).collect())
        }));
        let name = move || {
            data.with(|p| {
                Some(
                    p.title
                        .clone()
                        .filter(|t| !t.is_empty())
                        .unwrap_or_else(|| "Results".to_owned()),
                )
            })
        };
        div()
            .named("card-carousel")
            .role(Role::Region)
            .aria_role_description("carousel")
            .aria_label(name)
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .gap(12.0)
            .min_width(0.0)
            .width(pct(100.0))
            .text_color(move || c.get().fg)
            .child(header(c, data, scroll))
            .child(show(
                move || data.with(CardCarouselProps::is_empty),
                move || {
                    div()
                        .named("card-carousel-empty")
                        .role(Role::Status)
                        .display(Display::Flex)
                        .justify_content(Justify::Center)
                        .padding(28.0)
                        .radius(move || c.get().radius.lg)
                        .background(move || c.get().inset)
                        .text_size(13.0)
                        .text_color(move || c.get().fg_muted)
                        .child(text_bound(move || {
                            data.with(|p| p.empty.clone().unwrap_or_else(|| "No results.".to_owned()))
                        }))
                },
            ))
            .child(show(
                move || data.with(|p| !p.is_empty()),
                move || rail(c, data, latest, scroll, first.clone()),
            ))
    })
    .into_element()
}

fn header(c: ChatcnHandle, data: Computed<CardCarouselProps>, scroll: ScrollHandle) -> Div {
    let page = move |dir: f32| {
        let Some(l) = scroll.layout() else { return };
        let step = data.with(CardCarouselProps::width) + GAP;
        let fit = ((l.bounds.width + GAP) / step).floor().max(1.0);
        // Snap to a card's start, then move a whole view of cards.
        let at = (l.offset.0 / step).round();
        let to = ((at + dir * fit) * step).clamp(0.0, l.max.0.max(0.0));
        scroll.scroll_to((to, 0.0));
    };
    let at_start = move || scroll.layout().is_none_or(|l| l.offset.0 <= 0.5);
    let at_end = move || scroll.layout().is_none_or(|l| l.offset.0 >= l.max.0 - 0.5);
    let arrow = move |next: bool| {
        button(ButtonVariant::Outline, ButtonSize::IconSm)
            .named(if next {
                "card-carousel-next"
            } else {
                "card-carousel-previous"
            })
            .aria_label(Some(if next { "Next results" } else { "Previous results" }.to_owned()))
            .disabled(move || if next { at_end() } else { at_start() })
            .on_click(move |_| page(if next { 1.0 } else { -1.0 }))
            .child(icon(if next { Icon::ChevronRight } else { Icon::ChevronLeft }).size(14.0))
            .into_div()
            .size(28.0)
            .hit_slop(8.0)
    };
    div()
        .display(Display::Flex)
        .align_items(Align::End)
        .gap(12.0)
        .child(
            div()
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .gap(2.0)
                .flex_grow(1.0)
                .min_width(0.0)
                .child(show(
                    move || data.with(|p| p.title.is_some()),
                    move || {
                        title_text(c, "card-carousel-title", move || {
                            data.with(|p| p.title.clone().unwrap_or_default())
                        })
                        .role(Role::Heading)
                        .aria_level(3)
                    },
                ))
                .child(show(
                    move || data.with(|p| p.description.is_some()),
                    move || {
                        quiet_text(c, "card-carousel-description", move || {
                            data.with(|p| p.description.clone().unwrap_or_default())
                        })
                        .text_color(move || c.get().fg_subtle)
                    },
                )),
        )
        .child(show(
            move || data.with(|p| !p.is_empty()),
            move || {
                div()
                    .display(Display::Flex)
                    .gap(4.0)
                    .flex_shrink(0.0)
                    .child(arrow(false))
                    .child(arrow(true))
            },
        ))
}

fn rail(
    c: ChatcnHandle,
    data: Computed<CardCarouselProps>,
    latest: Latest<CardCarouselProps>,
    scroll: ScrollHandle,
    first: Rc<HashSet<String>>,
) -> Div {
    // Equal ids are told apart by their occurrence, so a repeated id never collides with another card's key.
    let cards = move || {
        data.with(|p| {
            let mut seen: std::collections::HashMap<&str, usize> = std::collections::HashMap::new();
            p.items
                .iter()
                .map(|it| {
                    let n = seen.entry(it.id.as_str()).or_insert(0);
                    let k = *n;
                    *n = n.saturating_add(1);
                    (k, it.clone())
                })
                .collect::<Vec<_>>()
        })
    };
    div()
        .named("card-carousel-rail")
        .role(Role::List)
        .display(Display::Flex)
        .gap(GAP)
        .overflow(Overflow::Scroll)
        .track_scroll(&scroll)
        .padding_x(4.0)
        .padding_top(4.0)
        .padding_bottom(8.0)
        .margin_x(-4.0)
        .child(each(
            cards,
            |(k, it): &(usize, CarouselItem)| (it.id.clone(), *k),
            move |row| slide(c, data, latest, row, first.clone()),
        ))
        .child(each(
            move || (0..data.with(CardCarouselProps::reserved)).collect::<Vec<_>>(),
            |i: &usize| *i,
            move |_| reserved(c, data),
        ))
}

fn slide(
    c: ChatcnHandle,
    data: Computed<CardCarouselProps>,
    latest: Latest<CardCarouselProps>,
    row: Row<(usize, CarouselItem), (String, usize)>,
    first: Rc<HashSet<String>>,
) -> Div {
    // Whether this card streamed in after mount: decided once, as it arrives.
    let rises = gui::untrack(|| {
        data.with(|p| p.streaming) && !row.with_item(|(_, it)| first.contains(&it.id)) && !motion::reduced()
    });
    let total = move || data.with(|p| p.items.len());
    let kind = move || {
        let custom = data.with(|p| p.render_item.is_some());
        let linked = row.with_item(|(_, it)| it.href.is_some()) && data.with(|p| p.on_open_url.is_some());
        let picks = data.with(|p| p.on_select.is_some());
        (custom, linked, picks)
    };
    let s = div()
        .named("card-carousel-slide")
        .role(Role::ListItem)
        .aria_role_description("slide")
        .aria_label(move || {
            Some(format!(
                "{} of {}: {}",
                row.index().saturating_add(1),
                total(),
                row.with_item(|(_, it)| it.title.clone())
            ))
        })
        .position(Position::Relative)
        .flex_shrink(0.0)
        .width(move || data.with(CardCarouselProps::width))
        .child(dynamic_view(kind, move |k: &(bool, bool, bool)| {
            let (custom, linked, picks) = *k;
            if custom {
                let draw = data.with_untracked(|p| p.render_item.clone());
                return draw.map_or(Element::Empty, |d| (d.0)(CarouselSlide { row }));
            }
            let body = card(c, data, row);
            if !(linked || picks) {
                return body.into_element();
            }
            let open = move || {
                let (item, i) = (row.item_untracked().1, row.index());
                if linked && let Some(href) = item.href.clone() {
                    if let Some(cb) = latest.now(|p| p.on_open_url.clone()) {
                        let _ = cb.call(href);
                    }
                    return;
                }
                if let Some(cb) = latest.now(|p| p.on_select.clone()) {
                    let _ = cb.call((item, i));
                }
            };
            let i = gui::Interaction::new();
            body.named("card-carousel-card")
                .role(if linked { Role::Link } else { Role::Button })
                .aria_label(move || Some(row.with_item(|(_, it)| it.words())))
                .focusable()
                .interaction(i)
                .cursor(Cursor::Pointer)
                .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
                .shadow(move || {
                    c.shadcn().shadow(if i.hovered() {
                        shadcn::theme::ShadowStep::Md
                    } else {
                        shadcn::theme::ShadowStep::Sm
                    })
                })
                .on_click(move |_| open())
                .on_key_down(move |ev| {
                    if ev.is(NamedKey::Enter) || ev.is(NamedKey::Space) {
                        open();
                        true
                    } else {
                        false
                    }
                })
                .into_element()
        }));
    if rises { s.animation(slide_in()) } else { s }
}

/// The kit's card: the picture in its frame with the badge, then the title, the subtitle and the facts.
fn card(c: ChatcnHandle, data: Computed<CardCarouselProps>, row: Row<(usize, CarouselItem), (String, usize)>) -> Div {
    let item = move |f: fn(&CarouselItem) -> Option<String>| move || row.with_item(|(_, it)| f(it)).unwrap_or_default();
    let has = move |f: fn(&CarouselItem) -> bool| move || row.with_item(|(_, it)| f(it));
    div()
        .named("card-carousel-card")
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .height(pct(100.0))
        .width(pct(100.0))
        .overflow(Overflow::Hidden)
        .radius(move || c.get().radius.lg)
        .background(move || c.get().card)
        .border(1.0)
        .border_color(move || c.get().border)
        .child(
            div()
                .named("card-carousel-frame")
                .aria_hidden(true)
                .position(Position::Relative)
                .width(pct(100.0))
                .aspect_ratio(move || data.with(CardCarouselProps::ratio))
                .overflow(Overflow::Hidden)
                .background(move || c.get().fill)
                .child(dynamic_view(
                    move || Pic(row.with_item(|(_, it)| it.image.clone())),
                    |pic: &Pic| match &pic.0 {
                        Some(src) => image(src.clone())
                            .named("card-carousel-image")
                            .position(Position::Absolute)
                            .inset(0.0)
                            .animation(motion::fade_in(0.2))
                            .into_element(),
                        None => Element::Empty,
                    },
                ))
                .child(show(has(|it| it.badge.is_some()), move || {
                    text_bound(item(|it| it.badge.clone()))
                        .named("card-carousel-badge")
                        .position(Position::Absolute)
                        .left(8.0)
                        .top(8.0)
                        .padding_x(6.0)
                        .padding_y(2.0)
                        .radius(move || c.get().radius.sm)
                        .background(move || c.get().card)
                        .text_size(12.0)
                        .font_weight(500)
                })),
        )
        .child(
            div()
                .aria_hidden(true)
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .gap(2.0)
                .padding(12.0)
                .min_width(0.0)
                .child(
                    div()
                        .display(Display::Flex)
                        .justify_content(Justify::Between)
                        .align_items(Align::Baseline)
                        .gap(8.0)
                        .child(
                            text_bound(move || row.with_item(|(_, it)| it.title.clone()))
                                .named("card-carousel-card-title")
                                .text_size(14.0)
                                .font_weight(500)
                                .line_clamp(1)
                                .min_width(0.0),
                        )
                        .child(show(has(|it| it.price.is_some()), move || {
                            text_bound(item(|it| it.price.clone()))
                                .text_size(13.0)
                                .font_weight(500)
                                .tabular_nums(true)
                                .flex_shrink(0.0)
                        })),
                )
                .child(show(has(|it| it.subtitle.is_some()), move || {
                    text_bound(item(|it| it.subtitle.clone()))
                        .text_size(13.0)
                        .line_clamp(1)
                        .text_color(move || c.get().fg_subtle)
                }))
                .child(show(has(|it| it.rating.is_some() || !it.meta.is_empty()), move || {
                    facts(c, row)
                })),
        )
}

/// The rating (a star and its number, then the review count) and the short facts, dot separated.
fn facts(c: ChatcnHandle, row: Row<(usize, CarouselItem), (String, usize)>) -> Div {
    div()
        .named("card-carousel-facts")
        .display(Display::Flex)
        .flex_wrap(true)
        .align_items(Align::Center)
        .gap(4.0)
        .margin_top(4.0)
        .text_size(12.0)
        .text_color(move || c.get().fg_subtle)
        .child(show(
            move || row.with_item(|(_, it)| it.rating.is_some()),
            move || {
                div()
                    .named("card-carousel-rating")
                    .display(Display::Flex)
                    .align_items(Align::Center)
                    .gap(2.0)
                    .tabular_nums(true)
                    .text_color(move || c.get().fg)
                    .child(icon(glyphs::star_filled()).size(11.0))
                    .child(text_bound(move || {
                        row.with_item(|(_, it)| it.rating.map(rating_text).unwrap_or_default())
                    }))
                    .child(
                        text_bound(move || {
                            row.with_item(|(_, it)| {
                                it.reviews
                                    .map(|n| format!("({})", format_compact_count(n)))
                                    .unwrap_or_default()
                            })
                        })
                        .text_color(move || c.get().fg_subtle),
                    )
            },
        ))
        .child(text_bound(move || {
            row.with_item(|(_, it)| {
                let lead = if it.rating.is_some() && !it.meta.is_empty() {
                    "\u{b7} "
                } else {
                    ""
                };
                format!("{lead}{}", it.meta.join(" \u{b7} "))
            })
        }))
}

fn reserved(c: ChatcnHandle, data: Computed<CardCarouselProps>) -> Div {
    div()
        .named("card-carousel-reserved")
        .aria_hidden(true)
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .flex_shrink(0.0)
        .width(move || data.with(CardCarouselProps::width))
        .overflow(Overflow::Hidden)
        .radius(move || c.get().radius.lg)
        .border(1.0)
        .border_color(move || c.get().border)
        .background(move || c.get().card)
        .child(
            div()
                .width(pct(100.0))
                .aspect_ratio(move || data.with(CardCarouselProps::ratio))
                .background(move || c.get().fill),
        )
        .child(
            div()
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .gap(8.0)
                .padding(12.0)
                .child(block(c, Some(150.0), 12.0))
                .child(block(c, Some(100.0), 12.0))
                .child(block(c, Some(132.0), 8.0)),
        )
}
