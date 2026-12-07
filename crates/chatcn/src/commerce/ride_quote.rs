//! Ride quote: each option drawn on a shared clock from now, dashes while you wait for the car and a bar while you
//! ride, and every row says it in words too (minutes away, the arrival time, cheapest and fastest labelled). Busy
//! pricing adds an amber line with the multiplier; a moved price strikes the one quoted before; `price_max` makes a
//! range. Book answers with a driver and the card becomes the driver: how far away, who, the car, the plate set like
//! a plate, with Call, Message and Cancel ride.

use gui::component::{dynamic_view, once, show};
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Callback, Computed, Div, Element, Icon, Role, Signal, div, icon, text_bound};
use primitives::{Keymap, Roving};
use shadcn::{ButtonSize, ButtonVariant, button};

use super::glyphs;
use super::parts::{
    Answer, Latest, OnePress, Pending, clock_minutes, col, error_line, failed, fnum, format_price, hm, loading, narrow,
    radio, rise, row, wall_minutes, whole,
};
use crate::theme::{ChatcnHandle, use_chatcn};

/// A place on the route.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct Place {
    /// Its name.
    pub label: String,
    /// A line under it.
    pub detail: Option<String>,
}

impl Place {
    /// `label`.
    #[must_use]
    pub fn new(label: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            detail: None,
        }
    }

    setters!(detail: Option<String>);
}

/// A ride option.
#[derive(Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub struct RideOption {
    /// Its id.
    pub id: String,
    /// Its name: "Comfort".
    pub name: String,
    /// A line under it.
    pub detail: Option<String>,
    /// Seats.
    pub seats: Option<u32>,
    /// Minutes until pickup.
    pub pickup_in: u32,
    /// Minutes of riding.
    pub ride_for: u32,
    /// The price.
    pub price: f64,
    /// The top of a price range.
    pub price_max: Option<f64>,
    /// The price quoted before.
    pub was: Option<f64>,
    /// Busy pricing: the multiplier.
    pub busy: Option<f64>,
    /// Why it is not available.
    pub unavailable: Option<String>,
}

impl RideOption {
    /// `name`, `pickup_in` minutes away, `ride_for` minutes, at `price`.
    #[must_use]
    pub fn new(id: impl Into<String>, name: impl Into<String>, pickup_in: u32, ride_for: u32, price: f64) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            pickup_in,
            ride_for,
            price,
            ..Self::default()
        }
    }

    setters!(
        detail: Option<String>,
        seats: Option<u32>,
        price_max: Option<f64>,
        was: Option<f64>,
        busy: Option<f64>,
        unavailable: Option<String>,
    );

    /// Minutes from now until arrival.
    #[must_use]
    pub fn total(&self) -> u32 {
        self.pickup_in.saturating_add(self.ride_for)
    }
}

/// The driver on the way.
#[derive(Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub struct RideDriver {
    /// Their name.
    pub name: String,
    /// Their rating out of 5.
    pub rating: Option<f64>,
    /// The car: "Silver Toyota Corolla".
    pub car: String,
    /// The plate.
    pub plate: String,
    /// Minutes until pickup.
    pub pickup_in: Option<u32>,
}

impl RideDriver {
    /// `name` in `car` with `plate`.
    #[must_use]
    pub fn new(name: impl Into<String>, car: impl Into<String>, plate: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            car: car.into(),
            plate: plate.into(),
            ..Self::default()
        }
    }

    setters!(rating: Option<f64>, pickup_in: Option<u32>);
}

/// Every string the card writes or announces.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct RideQuoteLabels {
    /// "Rides".
    pub rides: String,
    /// "min away".
    pub away: String,
    /// "arrive".
    pub arrive: String,
    /// "Cheapest".
    pub cheapest: String,
    /// "Fastest".
    pub fastest: String,
    /// "Busy pricing".
    pub busy: String,
    /// "was".
    pub was: String,
    /// "Book".
    pub book: String,
    /// "Booking…".
    pub booking: String,
    /// "Your driver is".
    pub driver_is: String,
    /// "Call".
    pub call: String,
    /// "Message".
    pub message: String,
    /// "Cancel ride".
    pub cancel: String,
    /// "No rides nearby".
    pub empty: String,
    /// "Couldn't get prices".
    pub error_heading: String,
    /// "Try again".
    pub try_again: String,
}

impl Default for RideQuoteLabels {
    fn default() -> Self {
        let s = |x: &str| x.to_owned();
        Self {
            rides: s("Rides"),
            away: s("min away"),
            arrive: s("arrive"),
            cheapest: s("Cheapest"),
            fastest: s("Fastest"),
            busy: s("Busy pricing"),
            was: s("was"),
            book: s("Book"),
            booking: s("Booking…"),
            driver_is: s("Your driver is"),
            call: s("Call"),
            message: s("Message"),
            cancel: s("Cancel ride"),
            empty: s("No rides nearby"),
            error_heading: s("Couldn't get prices"),
            try_again: s("Try again"),
        }
    }
}

/// A ride quote.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct RideQuoteProps {
    /// From.
    pub pickup: Place,
    /// To.
    pub dropoff: Place,
    /// The distance, as written.
    pub distance: Option<String>,
    /// The options.
    pub options: Vec<RideOption>,
    /// The chosen id, controlled.
    pub value: Option<String>,
    /// The chosen id to start with.
    pub default_value: Option<String>,
    /// The choice changed.
    pub on_value_change: Option<Callback<String>>,
    /// ISO currency code. Default USD.
    pub currency: String,
    /// Now as `HH:MM` for arrival times; default the wall clock.
    pub now: Option<String>,
    /// Book: answer with the driver.
    pub on_request: Option<Callback<(RideOption, Answer<RideDriver>)>>,
    /// The driver, controlled; shows the driver card.
    pub driver: Option<RideDriver>,
    /// Cancel the ride.
    pub on_cancel: Option<Callback<()>>,
    /// Call the driver.
    pub on_call: Option<Callback<()>>,
    /// Message the driver.
    pub on_message: Option<Callback<()>>,
    /// A skeleton.
    pub loading: bool,
    /// Loading failed: what happened.
    pub error: Option<String>,
    /// Try again.
    pub on_retry: Option<Callback<()>>,
    /// Locks the card.
    pub disabled: bool,
    /// Every string.
    pub labels: RideQuoteLabels,
}

impl Default for RideQuoteProps {
    fn default() -> Self {
        Self {
            pickup: Place::default(),
            dropoff: Place::default(),
            distance: None,
            options: Vec::new(),
            value: None,
            default_value: None,
            on_value_change: None,
            currency: "USD".to_owned(),
            now: None,
            on_request: None,
            driver: None,
            on_cancel: None,
            on_call: None,
            on_message: None,
            loading: false,
            error: None,
            on_retry: None,
            disabled: false,
            labels: RideQuoteLabels::default(),
        }
    }
}

impl RideQuoteProps {
    /// A quote from `pickup` to `dropoff` over `options`.
    #[must_use]
    pub fn new(pickup: Place, dropoff: Place, options: Vec<RideOption>) -> Self {
        Self {
            pickup,
            dropoff,
            options,
            ..Self::default()
        }
    }

    setters!(
        pickup: Place,
        dropoff: Place,
        distance: Option<String>,
        options: Vec<RideOption>,
        value: Option<String>,
        default_value: Option<String>,
        currency: String,
        now: Option<String>,
        driver: Option<RideDriver>,
        loading: bool,
        error: Option<String>,
        disabled: bool,
        labels: RideQuoteLabels,
    );

    /// The choice calls `f`.
    #[must_use]
    pub fn on_value_change(mut self, f: impl Fn(String) + 'static) -> Self {
        self.on_value_change = Some(Callback::new(f));
        self
    }

    /// Book calls `f` with the option and the answer.
    #[must_use]
    pub fn on_request(mut self, f: impl Fn(RideOption, Answer<RideDriver>) + 'static) -> Self {
        self.on_request = Some(Callback::new(move |(o, a)| f(o, a)));
        self
    }

    /// Cancel ride calls `f`.
    #[must_use]
    pub fn on_cancel(mut self, f: impl Fn() + 'static) -> Self {
        self.on_cancel = Some(Callback::new(move |()| f()));
        self
    }

    /// Call calls `f`.
    #[must_use]
    pub fn on_call(mut self, f: impl Fn() + 'static) -> Self {
        self.on_call = Some(Callback::new(move |()| f()));
        self
    }

    /// Message calls `f`.
    #[must_use]
    pub fn on_message(mut self, f: impl Fn() + 'static) -> Self {
        self.on_message = Some(Callback::new(move |()| f()));
        self
    }

    /// Retrying calls `f`.
    #[must_use]
    pub fn on_retry(mut self, f: impl Fn() + 'static) -> Self {
        self.on_retry = Some(Callback::new(move |()| f()));
        self
    }

    /// The cheapest and the fastest available option ids.
    #[must_use]
    pub fn marks(&self) -> (Option<String>, Option<String>) {
        let open = || self.options.iter().filter(|o| o.unavailable.is_none());
        let cheap = open().min_by(|a, b| a.price.total_cmp(&b.price)).map(|o| o.id.clone());
        let fast = open().min_by_key(|o| o.total()).map(|o| o.id.clone());
        (cheap, fast)
    }

    /// The price as written: a range with `price_max`.
    #[must_use]
    pub fn price_words(&self, o: &RideOption) -> String {
        match o.price_max {
            Some(m) if m > o.price => format!(
                "{}–{}",
                format_price(o.price, &self.currency),
                format_price(m, &self.currency)
            ),
            _ => format_price(o.price, &self.currency),
        }
    }

    /// The clock time `minutes` from now.
    #[must_use]
    pub fn at(&self, minutes: u32) -> String {
        let now = self
            .now
            .as_deref()
            .and_then(clock_minutes)
            .unwrap_or_else(|| wall_minutes().rem_euclid(1440));
        hm(now.saturating_add(i64::from(minutes)))
    }

    /// An option in words: name, minutes away, arrival, price, labels.
    #[must_use]
    pub fn words(&self, o: &RideOption) -> String {
        let l = &self.labels;
        let (cheap, fast) = self.marks();
        let mut parts = vec![
            o.name.clone(),
            format!("{} {}", o.pickup_in, l.away),
            format!("{} {}", l.arrive, self.at(o.total())),
            self.price_words(o),
        ];
        if let Some(w) = o.was.filter(|w| (w - o.price).abs() >= 0.005) {
            parts.push(format!("{} {}", l.was, format_price(w, &self.currency)));
        }
        if let Some(b) = o.busy {
            parts.push(format!("{} ×{b:.1}", l.busy));
        }
        if cheap.as_deref() == Some(o.id.as_str()) {
            parts.push(l.cheapest.clone());
        }
        if fast.as_deref() == Some(o.id.as_str()) {
            parts.push(l.fastest.clone());
        }
        if let Some(why) = &o.unavailable {
            parts.push(why.clone());
        }
        parts.join(", ")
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

#[derive(Clone, Copy)]
struct Quote {
    c: ChatcnHandle,
    data: Computed<RideQuoteProps>,
    latest: Latest<RideQuoteProps>,
    local: Signal<Option<String>>,
    pending: Signal<Pending>,
    attempts: Signal<u64>,
    got: Signal<Option<RideDriver>>,
    driver: Signal<Option<RideDriver>>,
    press: OnePress,
}

impl Quote {
    fn chosen(self) -> Option<String> {
        self.data.with(|p| {
            let want = p
                .value
                .clone()
                .or_else(|| self.local.get())
                .or_else(|| p.default_value.clone());
            let ok = |id: &String| p.options.iter().any(|o| &o.id == id && o.unavailable.is_none());
            want.filter(ok)
                .or_else(|| p.options.iter().find(|o| o.unavailable.is_none()).map(|o| o.id.clone()))
        })
    }

    fn driver_now(self) -> Option<RideDriver> {
        self.data.with(|p| p.driver.clone()).or_else(|| self.driver.get())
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

    fn request(self) {
        if self.latest.now(|p| p.disabled) || matches!(self.pending.get_untracked(), Pending::Busy(_)) {
            return;
        }
        let Some(id) = gui::untrack(|| self.chosen()) else {
            return;
        };
        let Some(option) = self
            .data
            .with_untracked(|p| p.options.iter().find(|o| o.id == id).cloned())
        else {
            return;
        };
        let Some(cb) = self.latest.now(|p| p.on_request.clone()) else {
            return;
        };
        self.press.run(|| {
            let _ = cb.call((option, Answer::start(self.pending, self.attempts, self.got)));
        });
    }

    fn cancel(self) {
        self.driver.set(None);
        self.pending.set(Pending::Idle);
        if let Some(cb) = self.latest.now(|p| p.on_cancel.clone()) {
            let _ = cb.call(());
        }
    }
}

/// A ride quote showing `props` (a value, or a closure).
pub fn ride_quote<M>(props: impl IntoValue<RideQuoteProps, M>) -> Element {
    let props = props.into_value();
    once::component(move || {
        let c = use_chatcn();
        let latest = Latest::new(props.clone());
        let data = Computed::new(move || crate::read(&props));
        let pending = Signal::new(Pending::Idle);
        let k = Quote {
            c,
            data,
            latest,
            local: Signal::new(None),
            pending,
            attempts: Signal::new(0),
            got: Signal::new(None),
            driver: Signal::new(None),
            press: OnePress::new(move || pending.get()),
        };
        // The app answered with a driver: the card becomes the driver.
        gui::watch(
            move || pending.get(),
            move |s: &Pending, _| {
                if matches!(s, Pending::Done(_))
                    && let Some(d) = k.got.get_untracked()
                {
                    k.got.set(None);
                    k.driver.set(Some(d));
                }
            },
        );
        col(12.0)
            .named("ride-quote")
            .role(Role::Region)
            .aria_label(move || Some(data.with(|p| format!("{} → {}", p.pickup.label, p.dropoff.label))))
            .width(pct(100.0))
            .max_width(440.0)
            .padding(16.0)
            .radius(move || c.get().radius.xl)
            .border(1.0)
            .border_color(move || c.get().border)
            .background(move || c.get().card)
            .text_color(move || c.get().fg)
            .text_size(13.0)
            .child(route(k))
            .child(dynamic_view(
                move || (data.with(RideQuoteProps::state), k.driver_now().is_some()),
                move |s: &(u8, bool)| match s {
                    (2, _) => failed(
                        c,
                        "ride-quote-error",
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
                    (1, _) => {
                        loading(c, "ride-quote-loading", &[(None, 48.0), (None, 48.0), (None, 32.0)]).into_element()
                    }
                    (_, true) => driver_card(k).into_element(),
                    _ => col(10.0).child(options(k)).child(book(k)).into_element(),
                },
            ))
    })
    .into_element()
}

fn route(k: Quote) -> Div {
    let Quote { c, data, .. } = k;
    let place = move |pick: bool| {
        row(8.0)
            .align_items(Align::Start)
            .child(
                div()
                    .aria_hidden(true)
                    .margin_top(Length::Px(4.0))
                    .size(8.0)
                    .radius(if pick { 999.0 } else { 1.0 })
                    .background(move || c.get().fg),
            )
            .child(
                col(1.0)
                    .child(text_bound(move || {
                        data.with(|p| {
                            if pick {
                                p.pickup.label.clone()
                            } else {
                                p.dropoff.label.clone()
                            }
                        })
                    }))
                    .child(
                        text_bound(move || {
                            data.with(|p| {
                                let d = if pick { &p.pickup.detail } else { &p.dropoff.detail };
                                d.clone().unwrap_or_default()
                            })
                        })
                        .text_size(12.0)
                        .text_color(move || c.get().fg_muted),
                    ),
            )
    };
    col(4.0)
        .named("ride-quote-route")
        .child(place(true))
        .child(place(false))
        .child(show(
            move || data.with(|p| p.distance.is_some()),
            move || {
                text_bound(move || data.with(|p| p.distance.clone().unwrap_or_default()))
                    .text_size(12.0)
                    .text_color(move || c.get().fg_subtle)
            },
        ))
}

/// The shared clock from now: dashes for the wait, a bar for the ride.
fn clock_bar(c: ChatcnHandle, data: Computed<RideQuoteProps>, id: String) -> Div {
    let segs = move || {
        data.with(|p| {
            let span =
                fnum(usize::try_from(p.options.iter().map(RideOption::total).max().unwrap_or(1).max(1)).unwrap_or(1));
            let o = p.options.iter().find(|o| o.id == id).cloned().unwrap_or_default();
            let share = |m: u32| whole(fnum(usize::try_from(m).unwrap_or(0)) / span * 10_000.0);
            (share(o.pickup_in), share(o.ride_for))
        })
    };
    div()
        .aria_hidden(true)
        .child(dynamic_view(segs, move |(wait, ride): &(i64, i64)| {
            let grow = |v: i64| narrow(f64::from(i32::try_from(v).unwrap_or(0)) / 10_000.0);
            let rest = 10_000_i64.saturating_sub(wait.saturating_add(*ride));
            let mut dashes = row(2.0)
                .flex_grow(grow(*wait))
                .flex_basis(Length::Px(0.0))
                .overflow(Overflow::Hidden);
            for _ in 0..12 {
                dashes = dashes.child(
                    div()
                        .width(4.0)
                        .height(2.0)
                        .flex_shrink(0.0)
                        .background(move || c.get().border_strong),
                );
            }
            row(0.0)
                .height(6.0)
                .align_items(Align::Center)
                .child(dashes)
                .child(
                    div()
                        .flex_grow(grow(*ride))
                        .flex_basis(Length::Px(0.0))
                        .height(6.0)
                        .radius(999.0)
                        .background(move || c.get().fg),
                )
                .child(div().flex_grow(grow(rest)).flex_basis(Length::Px(0.0)))
                .into_element()
        }))
}

fn options(k: Quote) -> impl IntoElement {
    let Quote { c, data, .. } = k;
    dynamic_view(
        move || data.with(|p| p.options.iter().map(|o| o.id.clone()).collect::<Vec<_>>()),
        move |ids: &Vec<String>| {
            if ids.is_empty() {
                return text_bound(move || data.with(|p| p.labels.empty.clone()))
                    .named("ride-quote-empty")
                    .text_color(move || c.get().fg_muted)
                    .into_element();
            }
            let roving: Roving<String> = Roving::new(Keymap::RADIO_GROUP, primitives::use_direction(None));
            let mut group = col(6.0)
                .named("ride-quote-options")
                .role(Role::RadioGroup)
                .aria_label(move || Some(data.with(|p| p.labels.rides.clone())));
            for id in ids {
                let (i1, i2, i3, i4) = (id.clone(), id.clone(), id.clone(), id.clone());
                let opt = Computed::new(move || {
                    data.with(|p| p.options.iter().find(|o| o.id == i1).cloned().unwrap_or_default())
                });
                let opt = move || opt.get();
                let on = Computed::new(move || k.chosen().as_deref() == Some(i2.as_str()));
                let on = move || on.get();
                let on2 = on;
                let open = move || opt().unavailable.is_none();
                let words = move || data.with(|p| p.words(&opt()));
                group = group.child(
                    radio(
                        c,
                        roving,
                        i3,
                        on,
                        move || open() && !data.with(|p| p.disabled),
                        words,
                        move |v| k.pick(v),
                    )
                    .named("ride-quote-option")
                    .padding(10.0)
                    .radius(move || c.get().radius.lg)
                    .border(1.0)
                    .border_color(move || if on2() { c.get().fg } else { c.get().border })
                    .opacity(move || if open() { 1.0 } else { 0.5 })
                    .child(
                        col(6.0)
                            .aria_hidden(true)
                            .child(
                                row(8.0)
                                    .justify_content(Justify::Between)
                                    .child(
                                        row(6.0)
                                            .child(icon(glyphs::car()).size(14.0))
                                            .child(text_bound(move || opt().name).font_weight(500))
                                            .child(
                                                text_bound(move || {
                                                    data.with(|p| {
                                                        let o = opt();
                                                        let (cheap, fast) = p.marks();
                                                        let mut t = Vec::new();
                                                        if cheap.as_deref() == Some(o.id.as_str()) {
                                                            t.push(p.labels.cheapest.clone());
                                                        }
                                                        if fast.as_deref() == Some(o.id.as_str()) {
                                                            t.push(p.labels.fastest.clone());
                                                        }
                                                        t.join(" · ")
                                                    })
                                                })
                                                .text_size(11.0)
                                                .text_color(move || c.get().status.green.fg),
                                            ),
                                    )
                                    .child(
                                        row(6.0)
                                            .align_items(Align::Baseline)
                                            .child(
                                                text_bound(move || {
                                                    data.with(|p| {
                                                        let o = opt();
                                                        o.was
                                                            .filter(|w| (w - o.price).abs() >= 0.005)
                                                            .map(|w| format_price(w, &p.currency))
                                                            .unwrap_or_default()
                                                    })
                                                })
                                                .line_through(true)
                                                .text_size(12.0)
                                                .text_color(move || c.get().fg_subtle),
                                            )
                                            .child(
                                                text_bound(move || data.with(|p| p.price_words(&opt())))
                                                    .tabular_nums(true)
                                                    .font_weight(600),
                                            ),
                                    ),
                            )
                            .child(clock_bar(c, data, i4))
                            .child(
                                text_bound(move || {
                                    let o = opt();
                                    data.with(|p| {
                                        let mut s = format!(
                                            "{} {} · {} {}",
                                            o.pickup_in,
                                            p.labels.away,
                                            p.labels.arrive,
                                            p.at(o.total())
                                        );
                                        if let Some(why) = &o.unavailable {
                                            s = why.clone();
                                        }
                                        s
                                    })
                                })
                                .text_size(12.0)
                                .text_color(move || c.get().fg_muted),
                            )
                            .child(show(
                                move || opt().busy.is_some(),
                                move || {
                                    text_bound(move || {
                                        data.with(|p| format!("{} ×{:.1}", p.labels.busy, opt().busy.unwrap_or(1.0)))
                                    })
                                    .named("ride-quote-busy")
                                    .text_size(12.0)
                                    .text_color(move || c.get().status.amber.fg)
                                },
                            )),
                    ),
                );
            }
            group.into_element()
        },
    )
}

fn book(k: Quote) -> Div {
    let Quote { c, data, .. } = k;
    let busy = move || matches!(k.pending.get(), Pending::Busy(_));
    col(8.0)
        .child(show(
            move || data.with(|p| p.on_request.is_some()),
            move || {
                button(ButtonVariant::Default, ButtonSize::Default)
                    .named("ride-quote-book")
                    .disabled(move || busy() || data.with(|p| p.disabled) || k.chosen().is_none())
                    .on_click(move |_| k.request())
                    .child(show(busy, || shadcn::spinner().size(14.0)))
                    .child(text_bound(move || {
                        data.with(|p| {
                            if busy() {
                                return p.labels.booking.clone();
                            }
                            match k.chosen().and_then(|id| p.options.iter().find(|o| o.id == id).cloned()) {
                                Some(o) => format!("{} {} · {}", p.labels.book, o.name, p.price_words(&o)),
                                None => p.labels.book.clone(),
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
                error_line(c, "ride-quote-book-error", move || match k.pending.get() {
                    Pending::Failed(m) => m,
                    _ => String::new(),
                })
            },
        ))
}

fn driver_card(k: Quote) -> Div {
    let Quote { c, data, .. } = k;
    let d = move || k.driver_now().unwrap_or_default();
    let away = move || {
        let dr = d();
        dr.pickup_in.or_else(|| {
            k.chosen()
                .and_then(|id| data.with(|p| p.options.iter().find(|o| o.id == id).map(|o| o.pickup_in)))
        })
    };
    let side = move |name: &'static str, words: fn(&RideQuoteLabels) -> String, glyph: Icon, which: u8| {
        button(ButtonVariant::Outline, ButtonSize::Sm)
            .named(name)
            .on_click(move |_| match which {
                0 => {
                    if let Some(cb) = k.latest.now(|p| p.on_call.clone()) {
                        let _ = cb.call(());
                    }
                }
                1 => {
                    if let Some(cb) = k.latest.now(|p| p.on_message.clone()) {
                        let _ = cb.call(());
                    }
                }
                _ => k.cancel(),
            })
            .child(icon(glyph).size(13.0))
            .child(text_bound(move || data.with(|p| words(&p.labels))))
            .into_div()
    };
    col(10.0)
        .named("ride-quote-driver")
        .role(Role::Status)
        .aria_live(gui::Live::Polite)
        .animation(rise())
        .child(
            text_bound(move || {
                data.with(|p| match away() {
                    Some(m) => format!("{} {} {} {}", p.labels.driver_is, d().name, m, p.labels.away),
                    None => format!("{} {}", p.labels.driver_is, d().name),
                })
            })
            .font_weight(500),
        )
        .child(
            row(8.0)
                .justify_content(Justify::Between)
                .child(
                    col(1.0).child(text_bound(move || d().car)).child(
                        text_bound(move || d().rating.map(|r| format!("★ {r:.1}")).unwrap_or_default())
                            .text_size(12.0)
                            .text_color(move || c.get().fg_muted),
                    ),
                )
                .child(
                    div()
                        .named("ride-quote-plate")
                        .padding_x(8.0)
                        .padding_y(3.0)
                        .radius(4.0)
                        .border(2.0)
                        .border_color(move || c.get().fg)
                        .background(move || c.get().status.amber.bg)
                        .font_family(move || c.mono())
                        .font_weight(700)
                        .text_size(14.0)
                        .child(text_bound(move || d().plate)),
                ),
        )
        .child(
            row(6.0)
                .child(show(
                    move || data.with(|p| p.on_call.is_some()),
                    move || side("ride-quote-call", |l| l.call.clone(), glyphs::phone(), 0),
                ))
                .child(show(
                    move || data.with(|p| p.on_message.is_some()),
                    move || side("ride-quote-message", |l| l.message.clone(), glyphs::message_circle(), 1),
                ))
                .child(div().flex_grow(1.0))
                .child(side("ride-quote-cancel", |l| l.cancel.clone(), Icon::X, 2)),
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn options_say_arrival_and_label_the_cheapest_and_fastest() {
        let p = RideQuoteProps::new(
            Place::new("Rua da Prata 112"),
            Place::new("Lisbon Airport, Terminal 1"),
            vec![
                RideOption::new("pool", "Shared", 9, 31, 11.4),
                RideOption::new("x", "Comfort", 3, 19, 17.9).was(Some(16.5)),
            ],
        )
        .currency("EUR".to_owned())
        .now(Some("09:40".to_owned()));
        assert_eq!(p.marks(), (Some("pool".to_owned()), Some("x".to_owned())));
        assert_eq!(p.at(22), "10:02");
        let x = p.options.get(1).cloned().unwrap_or_default();
        assert!(p.words(&x).contains("arrive 10:02"));
        assert!(p.words(&x).contains("Fastest"));
    }
}
