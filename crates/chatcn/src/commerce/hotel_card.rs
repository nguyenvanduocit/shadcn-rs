//! Hotel card: the cancellation timeline a listing never shows (a bar from now to check-in, green while a full refund
//! lasts, amber while half does, gray after, the dates under it and one sentence over it that says where you stand
//! today), the nightly price leading, Total opening the sums, how much the price moved since the search, and photos
//! one at a time with arrows and dots. Sold out greys the photo and offers nothing to buy.

use gui::component::{dynamic_view, once, show};
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Callback, Computed, Div, Element, Icon, Interaction, NamedKey, Role, Signal, div, icon, image, text_bound};
use shadcn::{ButtonSize, ButtonVariant, button};

use super::parts::{
    ActionReply, Latest, OnePress, Pending, Pic, col, count_of, done_line, error_line, failed, fold_toggle,
    format_price, iso_minutes, loading, narrow, rise, row, short_day, wall_minutes,
};
use super::product_detail::ProductPhoto;
use crate::motion;
use crate::theme::{ChatcnHandle, use_chatcn};

/// How much a cancellation gives back.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Refund {
    /// All of it.
    Full,
    /// Half.
    Partial,
    /// Nothing.
    #[default]
    None,
}

/// A phase of the cancellation policy: what a cancel gives back until `until`.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct CancelPhase {
    /// When it ends, an ISO date-time.
    pub until: String,
    /// What it gives back.
    pub refund: Refund,
}

impl CancelPhase {
    /// `refund` until `until`.
    #[must_use]
    pub fn new(until: impl Into<String>, refund: Refund) -> Self {
        Self {
            until: until.into(),
            refund,
        }
    }
}

/// Every string the card writes or announces.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct HotelCardLabels {
    /// "night" / "nights".
    pub night: String,
    /// "nights".
    pub nights: String,
    /// "a night".
    pub a_night: String,
    /// "Taxes and fees".
    pub taxes: String,
    /// "Total".
    pub total: String,
    /// "Reserve".
    pub reserve: String,
    /// "Reserving…".
    pub reserving: String,
    /// "Reserved".
    pub reserved: String,
    /// "Sold out for these dates".
    pub sold_out: String,
    /// "Free cancellation until".
    pub free_until: String,
    /// "Half refund until".
    pub half_until: String,
    /// "Non-refundable".
    pub none: String,
    /// "No refund from now on."
    pub none_now: String,
    /// "Down" / "Up" (… $12 a night since your search).
    pub down: String,
    /// "Up".
    pub up: String,
    /// "a night since your search".
    pub since_search: String,
    /// "Photo".
    pub photo: String,
    /// "of".
    pub of: String,
    /// "Previous photo".
    pub previous: String,
    /// "Next photo".
    pub next: String,
    /// "Couldn't load this hotel".
    pub error_heading: String,
    /// "Try again".
    pub try_again: String,
}

impl Default for HotelCardLabels {
    fn default() -> Self {
        let s = |x: &str| x.to_owned();
        Self {
            night: s("night"),
            nights: s("nights"),
            a_night: s("a night"),
            taxes: s("Taxes and fees"),
            total: s("Total"),
            reserve: s("Reserve"),
            reserving: s("Reserving…"),
            reserved: s("Reserved"),
            sold_out: s("Sold out for these dates"),
            free_until: s("Free cancellation until"),
            half_until: s("Half refund until"),
            none: s("Non-refundable"),
            none_now: s("No refund from now on."),
            down: s("Down"),
            up: s("Up"),
            since_search: s("a night since your search"),
            photo: s("Photo"),
            of: s("of"),
            previous: s("Previous photo"),
            next: s("Next photo"),
            error_heading: s("Couldn't load this hotel"),
            try_again: s("Try again"),
        }
    }
}

/// A hotel card.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct HotelCardProps {
    /// The hotel.
    pub name: String,
    /// Where: "Alfama, Lisbon".
    pub area: Option<String>,
    /// How far from what you asked about.
    pub distance: Option<String>,
    /// Its star class.
    pub stars: Option<u8>,
    /// Guest score out of 10.
    pub score: Option<f64>,
    /// The score's word: "Superb".
    pub score_word: Option<String>,
    /// How many reviews.
    pub review_count: Option<u64>,
    /// Photos.
    pub photos: Vec<ProductPhoto>,
    /// Check-in, an ISO date.
    pub check_in: String,
    /// Check-out, an ISO date.
    pub check_out: String,
    /// Who: "2 adults".
    pub guests: Option<String>,
    /// The room.
    pub room: Option<String>,
    /// Amenities.
    pub amenities: Vec<String>,
    /// The price a night.
    pub nightly: f64,
    /// Taxes and fees for the stay.
    pub taxes: f64,
    /// The price a night when you searched.
    pub searched_nightly: Option<f64>,
    /// The cancellation phases in order; the last runs to check-in.
    pub cancellation: Vec<CancelPhase>,
    /// Now, an ISO date-time; default the wall clock.
    pub now: Option<String>,
    /// ISO currency code. Default USD.
    pub currency: String,
    /// Reserve.
    pub on_reserve: Option<Callback<ActionReply>>,
    /// Sold out.
    pub sold_out: bool,
    /// A skeleton.
    pub loading: bool,
    /// Loading failed: what happened.
    pub error: Option<String>,
    /// Try again.
    pub on_retry: Option<Callback<()>>,
    /// Locks the card.
    pub disabled: bool,
    /// Every string.
    pub labels: HotelCardLabels,
}

impl Default for HotelCardProps {
    fn default() -> Self {
        Self {
            name: String::new(),
            area: None,
            distance: None,
            stars: None,
            score: None,
            score_word: None,
            review_count: None,
            photos: Vec::new(),
            check_in: String::new(),
            check_out: String::new(),
            guests: None,
            room: None,
            amenities: Vec::new(),
            nightly: 0.0,
            taxes: 0.0,
            searched_nightly: None,
            cancellation: Vec::new(),
            now: None,
            currency: "USD".to_owned(),
            on_reserve: None,
            sold_out: false,
            loading: false,
            error: None,
            on_retry: None,
            disabled: false,
            labels: HotelCardLabels::default(),
        }
    }
}

impl HotelCardProps {
    /// `name` from `check_in` to `check_out` at `nightly`.
    #[must_use]
    pub fn new(
        name: impl Into<String>,
        check_in: impl Into<String>,
        check_out: impl Into<String>,
        nightly: f64,
    ) -> Self {
        Self {
            name: name.into(),
            check_in: check_in.into(),
            check_out: check_out.into(),
            nightly,
            ..Self::default()
        }
    }

    setters!(
        name: String,
        area: Option<String>,
        distance: Option<String>,
        stars: Option<u8>,
        score: Option<f64>,
        score_word: Option<String>,
        review_count: Option<u64>,
        photos: Vec<ProductPhoto>,
        check_in: String,
        check_out: String,
        guests: Option<String>,
        room: Option<String>,
        amenities: Vec<String>,
        nightly: f64,
        taxes: f64,
        searched_nightly: Option<f64>,
        cancellation: Vec<CancelPhase>,
        now: Option<String>,
        currency: String,
        sold_out: bool,
        loading: bool,
        error: Option<String>,
        disabled: bool,
        labels: HotelCardLabels,
    );

    /// Reserve calls `f` with the reply.
    #[must_use]
    pub fn on_reserve(mut self, f: impl Fn(ActionReply) + 'static) -> Self {
        self.on_reserve = Some(Callback::new(f));
        self
    }

    /// Retrying calls `f`.
    #[must_use]
    pub fn on_retry(mut self, f: impl Fn() + 'static) -> Self {
        self.on_retry = Some(Callback::new(move |()| f()));
        self
    }

    /// The nights between check-in and check-out.
    #[must_use]
    pub fn nights(&self) -> u32 {
        match (
            super::parts::civil_days(&self.check_in),
            super::parts::civil_days(&self.check_out),
        ) {
            (Some(a), Some(b)) => u32::try_from(b.saturating_sub(a)).unwrap_or(0),
            _ => 0,
        }
    }

    /// Nights × nightly + taxes.
    #[must_use]
    pub fn total(&self) -> f64 {
        self.nightly * f64::from(self.nights()) + self.taxes
    }

    fn now_minutes(&self) -> i64 {
        self.now.as_deref().and_then(iso_minutes).unwrap_or_else(wall_minutes)
    }

    /// The phase in force at `now` (minutes): its index, or none once every phase has ended.
    #[must_use]
    pub fn phase_at(&self, now: i64) -> Option<usize> {
        self.cancellation
            .iter()
            .position(|ph| iso_minutes(&ph.until).is_some_and(|u| now < u))
    }

    /// The sentence over the timeline.
    #[must_use]
    pub fn standing(&self, now: i64) -> String {
        let l = &self.labels;
        if self.cancellation.is_empty() {
            return l.none.clone();
        }
        match self.phase_at(now).and_then(|i| self.cancellation.get(i)) {
            Some(ph) if ph.refund == Refund::Full => format!("{} {}", l.free_until, when(&ph.until)),
            Some(ph) if ph.refund == Refund::Partial => format!("{} {}", l.half_until, when(&ph.until)),
            _ => l.none_now.clone(),
        }
    }

    /// The timeline's segments from `now` to check-in as (share of the bar, refund), and where each ends.
    #[must_use]
    pub fn segments(&self, now: i64) -> Vec<(f64, Refund, String)> {
        let Some(end) = iso_minutes(&self.check_in) else {
            return Vec::new();
        };
        let span = end.saturating_sub(now);
        if span <= 0 {
            return Vec::new();
        }
        let mut out = Vec::new();
        let mut from = now;
        for ph in &self.cancellation {
            let Some(until) = iso_minutes(&ph.until) else {
                continue;
            };
            let to = until.min(end);
            if to > from {
                out.push((share(to.saturating_sub(from), span), ph.refund, ph.until.clone()));
                from = to;
            }
        }
        if end > from {
            out.push((
                share(end.saturating_sub(from), span),
                Refund::None,
                self.check_in.clone(),
            ));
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
}

fn share(part: i64, whole: i64) -> f64 {
    let p = f64::from(i32::try_from(part.clamp(0, i64::from(i32::MAX))).unwrap_or(i32::MAX));
    let w = f64::from(i32::try_from(whole.clamp(1, i64::from(i32::MAX))).unwrap_or(i32::MAX));
    p / w
}

/// An ISO date-time as "Sun 15 Nov, 23:59".
fn when(iso: &str) -> String {
    match iso.get(11..16) {
        Some(t) => format!("{}, {t}", short_day(iso)),
        None => short_day(iso),
    }
}

#[derive(Clone, Copy)]
struct Card {
    c: ChatcnHandle,
    data: Computed<HotelCardProps>,
    latest: Latest<HotelCardProps>,
    photo: Signal<usize>,
    open: Signal<bool>,
    pending: Signal<Pending>,
    attempts: Signal<u64>,
    press: OnePress,
}

impl Card {
    fn reserve(self) {
        if self.latest.now(|p| p.disabled || p.sold_out) || matches!(self.pending.get_untracked(), Pending::Busy(_)) {
            return;
        }
        let Some(cb) = self.latest.now(|p| p.on_reserve.clone()) else {
            return;
        };
        self.press.run(|| {
            let _ = cb.call(ActionReply::start(self.pending, self.attempts));
        });
    }

    fn step(self, by: i64) {
        let n = self.data.with_untracked(|p| p.photos.len());
        if n == 0 {
            return;
        }
        let at = self.photo.get_untracked();
        let next = if by < 0 {
            at.saturating_sub(1)
        } else {
            at.saturating_add(1).min(n.saturating_sub(1))
        };
        self.photo.set(next);
    }
}

/// A hotel card showing `props` (a value, or a closure).
pub fn hotel_card<M>(props: impl IntoValue<HotelCardProps, M>) -> Element {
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
            photo: Signal::new(0),
            open: Signal::new(false),
            pending,
            attempts: Signal::new(0),
            press: OnePress::new(move || pending.get()),
        };
        // A new set of photos starts at the first.
        gui::watch(
            move || data.with(|p| p.photos.iter().map(|x| Pic(Some(x.src.clone()))).collect::<Vec<_>>()),
            move |_: &Vec<Pic>, _| k.photo.set(0),
        );
        div()
            .named("hotel-card")
            .role(Role::Article)
            .aria_label(move || Some(data.with(|p| p.name.clone())))
            .width(pct(100.0))
            .max_width(400.0)
            .radius(move || c.get().radius.xl)
            .border(1.0)
            .border_color(move || c.get().border)
            .background(move || c.get().card)
            .text_color(move || c.get().fg)
            .text_size(13.0)
            .overflow(Overflow::Hidden)
            .child(dynamic_view(
                move || data.with(HotelCardProps::state),
                move |s: &u8| match s {
                    2 => failed(
                        c,
                        "hotel-card-error",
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
                    .padding(16.0)
                    .into_element(),
                    1 => loading(
                        c,
                        "hotel-card-loading",
                        &[(None, 160.0), (Some(200.0), 16.0), (None, 40.0)],
                    )
                    .padding(16.0)
                    .into_element(),
                    _ => col(0.0)
                        .child(photos(k))
                        .child(
                            col(12.0)
                                .padding(16.0)
                                .child(identity(k))
                                .child(timeline(k))
                                .child(price(k))
                                .child(action(k)),
                        )
                        .into_element(),
                },
            ))
    })
    .into_element()
}

fn photos(k: Card) -> impl IntoElement {
    let Card { c, data, photo, .. } = k;
    show(
        move || data.with(|p| !p.photos.is_empty()),
        move || {
            let i = Interaction::new();
            let n = move || data.with(|p| p.photos.len());
            div()
                .named("hotel-card-photos")
                .role(Role::Region)
                .aria_role_description("carousel")
                .aria_label(move || {
                    Some(data.with(|p| {
                        format!(
                            "{} {} {} {}",
                            p.labels.photo,
                            photo.get().saturating_add(1),
                            p.labels.of,
                            n()
                        )
                    }))
                })
                .focusable()
                .interaction(i)
                .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
                .on_key_down(move |ev| {
                    if ev.is(NamedKey::ArrowLeft) {
                        k.step(-1);
                        true
                    } else if ev.is(NamedKey::ArrowRight) {
                        k.step(1);
                        true
                    } else {
                        false
                    }
                })
                .position(Position::Relative)
                .height(180.0)
                .background(move || c.get().fill)
                .opacity(move || if data.with(|p| p.sold_out) { 0.5 } else { 1.0 })
                .child(dynamic_view(
                    move || Pic(data.with(|p| p.photos.get(photo.get()).map(|x| x.src.clone()))),
                    move |pic: &Pic| match &pic.0 {
                        Some(src) => image(src.clone())
                            .named("hotel-card-photo")
                            .aria_label(move || {
                                data.with(|p| p.photos.get(photo.get_untracked()).and_then(|x| x.alt.clone()))
                            })
                            .position(Position::Absolute)
                            .inset(0.0)
                            .animation(motion::fade_in(motion::FAST))
                            .into_element(),
                        None => div().into_element(),
                    },
                ))
                .child(show(
                    move || n() > 1 && (i.hovered() || i.focus_within()),
                    move || {
                        let arrow = move |by: i64, name: &'static str, glyph: Icon, side_left: bool| {
                            let b = button(ButtonVariant::Outline, ButtonSize::IconSm)
                                .named(name)
                                .aria_label(move || {
                                    Some(data.with(|p| {
                                        if by < 0 {
                                            p.labels.previous.clone()
                                        } else {
                                            p.labels.next.clone()
                                        }
                                    }))
                                })
                                .on_click(move |_| k.step(by))
                                .child(icon(glyph).size(14.0))
                                .into_div()
                                .position(Position::Absolute)
                                .top(pct(50.0))
                                .translate_y(gui::style::Calc::fraction(-0.5));
                            if side_left { b.left(8.0) } else { b.right(8.0) }
                        };
                        div()
                            .position(Position::Absolute)
                            .inset(0.0)
                            .animation(motion::fade_in(motion::FAST))
                            .child(arrow(-1, "hotel-card-previous", Icon::ChevronLeft, true))
                            .child(arrow(1, "hotel-card-next", Icon::ChevronRight, false))
                    },
                ))
                .child(
                    row(4.0)
                        .aria_hidden(true)
                        .position(Position::Absolute)
                        .bottom(8.0)
                        .left(0.0)
                        .right(0.0)
                        .justify_content(Justify::Center)
                        .child(gui::component::each(
                            move || (0..n()).collect::<Vec<usize>>(),
                            |i: &usize| *i,
                            move |r: gui::component::Row<usize, usize>| {
                                div()
                                    .size(6.0)
                                    .radius(999.0)
                                    .background(move || c.get().card)
                                    .opacity(move || if photo.get() == r.key() { 1.0 } else { 0.5 })
                            },
                        )),
                )
                .child(show(
                    move || data.with(|p| p.sold_out),
                    move || {
                        div()
                            .named("hotel-card-sold-out")
                            .position(Position::Absolute)
                            .top(8.0)
                            .left(8.0)
                            .padding_x(8.0)
                            .padding_y(2.0)
                            .radius(999.0)
                            .background(move || c.get().card)
                            .text_size(12.0)
                            .font_weight(500)
                            .child(text_bound(move || data.with(|p| p.labels.sold_out.clone())))
                    },
                ))
        },
    )
}

fn identity(k: Card) -> Div {
    let Card { c, data, .. } = k;
    col(4.0)
        .child(
            row(8.0)
                .justify_content(Justify::Between)
                .align_items(Align::Start)
                .child(
                    col(2.0)
                        .min_width(0.0)
                        .child(
                            text_bound(move || data.with(|p| p.name.clone()))
                                .role(Role::Heading)
                                .aria_level(3_usize)
                                .font_weight(600)
                                .text_size(15.0),
                        )
                        .child(
                            text_bound(move || {
                                data.with(|p| {
                                    let stars = p.stars.map(|s| format!("{s}★"));
                                    [stars, p.area.clone(), p.distance.clone()]
                                        .into_iter()
                                        .flatten()
                                        .collect::<Vec<_>>()
                                        .join(" · ")
                                })
                            })
                            .text_size(12.0)
                            .text_color(move || c.get().fg_muted),
                        ),
                )
                .child(show(
                    move || data.with(|p| p.score.is_some()),
                    move || {
                        row(6.0)
                            .named("hotel-card-score")
                            .child(
                                text_bound(move || data.with(|p| p.score_word.clone().unwrap_or_default()))
                                    .text_size(12.0)
                                    .font_weight(500),
                            )
                            .child(
                                div()
                                    .padding_x(6.0)
                                    .padding_y(2.0)
                                    .radius(move || c.get().radius.sm)
                                    .background(move || c.get().fg)
                                    .text_color(move || c.get().card)
                                    .font_weight(600)
                                    .tabular_nums(true)
                                    .child(text_bound(move || {
                                        data.with(|p| format!("{:.1}", p.score.unwrap_or_default()))
                                    })),
                            )
                    },
                )),
        )
        .child(
            text_bound(move || {
                data.with(|p| {
                    let dates = format!("{} – {}", short_day(&p.check_in), short_day(&p.check_out));
                    let nights = count_of(u64::from(p.nights()), &p.labels.night, &p.labels.nights);
                    [Some(dates), Some(nights), p.guests.clone(), p.room.clone()]
                        .into_iter()
                        .flatten()
                        .collect::<Vec<_>>()
                        .join(" · ")
                })
            })
            .named("hotel-card-stay")
            .text_size(12.0),
        )
        .child(show(
            move || data.with(|p| !p.amenities.is_empty()),
            move || {
                text_bound(move || data.with(|p| p.amenities.join(" · ")))
                    .text_size(12.0)
                    .text_color(move || c.get().fg_muted)
            },
        ))
}

/// The cancellation timeline: one sentence that carries the meaning, then a decorative bar from now to check-in.
fn timeline(k: Card) -> Div {
    let Card { c, data, .. } = k;
    let now = move || data.with(HotelCardProps::now_minutes);
    let tone = move |r: Refund| match r {
        Refund::Full => c.get().status.green.fg,
        Refund::Partial => c.get().status.amber.fg,
        Refund::None => c.get().border_strong,
    };
    col(6.0)
        .child(
            text_bound(move || data.with(|p| p.standing(now())))
                .named("hotel-card-standing")
                .text_size(12.0)
                .font_weight(500)
                .text_color(move || {
                    let ph = data.with(|p| p.phase_at(now()).and_then(|i| p.cancellation.get(i)).map(|x| x.refund));
                    match ph {
                        Some(Refund::Full) => c.get().status.green.fg,
                        Some(Refund::Partial) => c.get().status.amber.fg,
                        _ => c.get().fg_muted,
                    }
                }),
        )
        .child(dynamic_view(
            move || {
                data.with(|p| {
                    p.segments(now())
                        .into_iter()
                        .map(|(s, r, until)| (super::parts::whole(s * 1000.0), r, until))
                        .collect::<Vec<_>>()
                })
            },
            move |segs: &Vec<(i64, Refund, String)>| {
                let mut bar = row(2.0).aria_hidden(true).height(6.0);
                let mut dates = row(0.0)
                    .aria_hidden(true)
                    .text_size(11.0)
                    .text_color(move || c.get().fg_subtle);
                for (share, r, until) in segs.iter().cloned() {
                    let grow = narrow(f64::from(i32::try_from(share).unwrap_or(0)) / 1000.0);
                    bar = bar.child(div().flex_grow(grow).radius(999.0).background(move || tone(r)));
                    dates = dates.child(div().flex_grow(grow).child(gui::text(short_day(&until))));
                }
                col(4.0)
                    .named("hotel-card-timeline")
                    .child(bar)
                    .child(dates)
                    .into_element()
            },
        ))
}

fn price(k: Card) -> Div {
    let Card { c, data, open, .. } = k;
    col(6.0)
        .child(
            row(8.0)
                .justify_content(Justify::Between)
                .align_items(Align::Baseline)
                .child(
                    row(4.0)
                        .align_items(Align::Baseline)
                        .child(
                            text_bound(move || data.with(|p| format_price(p.nightly, &p.currency)))
                                .named("hotel-card-nightly")
                                .font_weight(600)
                                .text_size(17.0)
                                .tabular_nums(true),
                        )
                        .child(
                            text_bound(move || data.with(|p| p.labels.a_night.clone()))
                                .text_size(12.0)
                                .text_color(move || c.get().fg_muted),
                        ),
                )
                .child(fold_toggle(
                    c,
                    "hotel-card-total",
                    move || data.with(|p| format!("{} {}", p.labels.total, format_price(p.total(), &p.currency))),
                    move || open.get(),
                    move || open.set(!open.get_untracked()),
                )),
        )
        .child(show(
            move || data.with(|p| p.searched_nightly.is_some_and(|s| (s - p.nightly).abs() >= 0.005)),
            move || {
                text_bound(move || {
                    data.with(|p| {
                        let was = p.searched_nightly.unwrap_or(p.nightly);
                        let (word, by) = if p.nightly < was {
                            (&p.labels.down, was - p.nightly)
                        } else {
                            (&p.labels.up, p.nightly - was)
                        };
                        format!("{word} {} {}", format_price(by, &p.currency), p.labels.since_search)
                    })
                })
                .named("hotel-card-moved")
                .text_size(12.0)
                .text_color(move || {
                    if data.with(|p| p.searched_nightly.is_some_and(|s| p.nightly < s)) {
                        c.get().status.green.fg
                    } else {
                        c.get().status.amber.fg
                    }
                })
            },
        ))
        .child(show(
            move || open.get(),
            move || {
                let line = move |label: Box<dyn Fn(&HotelCardProps) -> String>,
                                 value: Box<dyn Fn(&HotelCardProps) -> f64>| {
                    row(8.0)
                        .justify_content(Justify::Between)
                        .child(text_bound(move || data.with(|p| label(p))))
                        .child(
                            text_bound(move || data.with(|p| format_price(value(p), &p.currency))).tabular_nums(true),
                        )
                };
                col(4.0)
                    .named("hotel-card-sums")
                    .text_size(12.0)
                    .animation(rise())
                    .child(line(
                        Box::new(|p| {
                            format!(
                                "{} × {}",
                                format_price(p.nightly, &p.currency),
                                count_of(u64::from(p.nights()), &p.labels.night, &p.labels.nights)
                            )
                        }),
                        Box::new(|p| p.nightly * f64::from(p.nights())),
                    ))
                    .child(line(Box::new(|p| p.labels.taxes.clone()), Box::new(|p| p.taxes)))
                    .child(line(Box::new(|p| p.labels.total.clone()), Box::new(HotelCardProps::total)).font_weight(600))
            },
        ))
}

fn action(k: Card) -> Div {
    let Card { c, data, .. } = k;
    let busy = move || matches!(k.pending.get(), Pending::Busy(_));
    col(8.0)
        .child(show(
            move || data.with(|p| p.on_reserve.is_some() && !p.sold_out),
            move || {
                button(ButtonVariant::Default, ButtonSize::Default)
                    .named("hotel-card-reserve")
                    .disabled(move || {
                        busy() || data.with(|p| p.disabled) || matches!(k.pending.get(), Pending::Done(_))
                    })
                    .on_click(move |_| k.reserve())
                    .child(show(busy, || shadcn::spinner().size(14.0)))
                    .child(text_bound(move || {
                        data.with(|p| {
                            if busy() {
                                p.labels.reserving.clone()
                            } else {
                                p.labels.reserve.clone()
                            }
                        })
                    }))
                    .into_div()
                    .width(pct(100.0))
            },
        ))
        .child(show(
            move || matches!(k.pending.get(), Pending::Done(_)),
            move || {
                done_line(c, "hotel-card-reserved", move || {
                    data.with(|p| p.labels.reserved.clone())
                })
            },
        ))
        .child(show(
            move || matches!(k.pending.get(), Pending::Failed(_)),
            move || {
                error_line(c, "hotel-card-reserve-error", move || match k.pending.get() {
                    Pending::Failed(m) => m,
                    _ => String::new(),
                })
            },
        ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_timeline_splits_now_to_check_in_by_refund() {
        let p = HotelCardProps::new("Casa do Miradouro", "2026-11-19", "2026-11-22", 186.0)
            .taxes(54.6)
            .now(Some("2026-11-13T00:00".to_owned()))
            .cancellation(vec![
                CancelPhase::new("2026-11-15T00:00", Refund::Full),
                CancelPhase::new("2026-11-18T00:00", Refund::Partial),
            ]);
        assert_eq!(p.nights(), 3);
        assert!((p.total() - 612.6).abs() < 1e-9);
        let now = iso_minutes("2026-11-13T00:00").unwrap_or_default();
        let segs = p.segments(now);
        assert_eq!(
            segs.iter().map(|s| s.1).collect::<Vec<_>>(),
            vec![Refund::Full, Refund::Partial, Refund::None]
        );
        assert!((segs.iter().map(|s| s.0).sum::<f64>() - 1.0).abs() < 1e-9);
        assert_eq!(p.standing(now), "Free cancellation until Sun 15 Nov, 00:00");
        let late = iso_minutes("2026-11-18T06:00").unwrap_or_default();
        assert_eq!(p.standing(late), "No refund from now on.");
    }
}
