//! Flight options: every flight drawn on one shared clock from the earliest departure to the latest landing, solid
//! where it flies, a hairline where it waits, amber where the wait is a problem (short, overnight, or a change of
//! airport, each also said in words). Choosing a flight opens its fares side by side; sort by best, cheapest or
//! fastest; Hold places a timed hold that drains as a thin meter and lapses on its own; Book books.

use std::time::Duration;

use gui::component::{dynamic_view, once, show};
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Callback, Computed, Div, Element, Role, Signal, div, text_bound};
use primitives::{Keymap, Roving};
use shadcn::{ButtonSize, ButtonVariant, button};

use super::parts::{
    ActionReply, Latest, OnePress, Pending, clock_minutes, col, done_line, error_line, failed, fnum, format_price, hm,
    loading, meter, narrow, radio, rise, row, use_now, whole,
};
use crate::theme::{ChatcnHandle, use_chatcn};

/// A stop between flights.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct Connection {
    /// The airport code.
    pub code: String,
    /// Its city.
    pub city: Option<String>,
    /// Minutes after departure the wait starts.
    pub at: u32,
    /// How long the wait is, in minutes.
    pub layover: u32,
    /// The wait runs overnight.
    pub overnight: bool,
    /// The next flight leaves from another airport.
    pub airport_change: bool,
}

impl Connection {
    /// A `layover`-minute wait at `code`, `at` minutes after departure.
    #[must_use]
    pub fn new(code: impl Into<String>, at: u32, layover: u32) -> Self {
        Self {
            code: code.into(),
            at,
            layover,
            ..Self::default()
        }
    }

    setters!(city: Option<String>, overnight: bool, airport_change: bool);
}

/// A fare of an option.
#[derive(Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub struct Fare {
    /// Its id.
    pub id: String,
    /// Its name: "Light".
    pub name: String,
    /// The cabin.
    pub cabin: Option<String>,
    /// The price per traveller.
    pub price: f64,
    /// What it includes.
    pub includes: Vec<String>,
    /// What it leaves out.
    pub excludes: Vec<String>,
    /// Seats left when few.
    pub seats_left: Option<u32>,
}

impl Fare {
    /// Fare `name` at `price`.
    #[must_use]
    pub fn new(id: impl Into<String>, name: impl Into<String>, price: f64) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            price,
            ..Self::default()
        }
    }

    setters!(cabin: Option<String>, includes: Vec<String>, excludes: Vec<String>, seats_left: Option<u32>);
}

/// A flight option.
#[derive(Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub struct FlightOption {
    /// Its id.
    pub id: String,
    /// The carrier.
    pub carrier: String,
    /// The flight numbers.
    pub flights: Option<String>,
    /// From, a code.
    pub from: String,
    /// To, a code.
    pub to: String,
    /// Departs, `HH:MM`.
    pub departs: String,
    /// Arrives, `HH:MM`.
    pub arrives: String,
    /// Days after departure it lands.
    pub arrives_days: u32,
    /// Minutes door to door.
    pub duration: u32,
    /// The stops.
    pub connections: Vec<Connection>,
    /// The fares.
    pub fares: Vec<Fare>,
}

impl FlightOption {
    /// `carrier` from `from` at `departs` to `to`, `duration` minutes.
    #[must_use]
    pub fn new(
        id: impl Into<String>,
        carrier: impl Into<String>,
        (from, departs): (&str, &str),
        (to, arrives): (&str, &str),
        duration: u32,
    ) -> Self {
        Self {
            id: id.into(),
            carrier: carrier.into(),
            from: from.to_owned(),
            departs: departs.to_owned(),
            to: to.to_owned(),
            arrives: arrives.to_owned(),
            duration,
            ..Self::default()
        }
    }

    setters!(flights: Option<String>, arrives_days: u32, connections: Vec<Connection>, fares: Vec<Fare>);

    /// The cheapest fare's price.
    #[must_use]
    pub fn from_price(&self) -> Option<f64> {
        self.fares.iter().map(|f| f.price).reduce(f64::min)
    }

    /// The minute of the day it departs.
    #[must_use]
    pub fn start(&self) -> i64 {
        clock_minutes(&self.departs).unwrap_or(0)
    }

    /// The minute it lands, counted from the departure day's midnight.
    #[must_use]
    pub fn end(&self) -> i64 {
        self.start().saturating_add(i64::from(self.duration))
    }
}

/// The order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum FlightSort {
    /// Price and time weighed.
    #[default]
    Best,
    /// Cheapest first.
    Cheapest,
    /// Fastest first.
    Fastest,
}

/// The pick.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct FlightSelection {
    /// The option's id.
    pub option: String,
    /// The fare's id.
    pub fare: String,
}

impl FlightSelection {
    /// `fare` of `option`.
    #[must_use]
    pub fn new(option: impl Into<String>, fare: impl Into<String>) -> Self {
        Self {
            option: option.into(),
            fare: fare.into(),
        }
    }
}

/// Every string the card writes or announces.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct FlightOptionsLabels {
    /// "Best", "Cheapest", "Fastest".
    pub sorts: [String; 3],
    /// "Sort".
    pub sort: String,
    /// "Flights".
    pub flights: String,
    /// "Fares".
    pub fares: String,
    /// "Direct".
    pub direct: String,
    /// "stop" / "stops".
    pub stop: String,
    /// "stops".
    pub stops: String,
    /// "Short connection".
    pub short: String,
    /// "Overnight".
    pub overnight: String,
    /// "Change airport".
    pub airport_change: String,
    /// "seats left".
    pub seats_left: String,
    /// "Hold".
    pub hold: String,
    /// "Held. The hold ends in".
    pub held: String,
    /// "The hold has lapsed."
    pub lapsed: String,
    /// "Book".
    pub book: String,
    /// "Booking…".
    pub booking: String,
    /// "Booked".
    pub booked: String,
    /// "No flights found".
    pub empty: String,
    /// "Couldn't load flights".
    pub error_heading: String,
    /// "Try again".
    pub try_again: String,
}

impl Default for FlightOptionsLabels {
    fn default() -> Self {
        let s = |x: &str| x.to_owned();
        Self {
            sorts: [s("Best"), s("Cheapest"), s("Fastest")],
            sort: s("Sort"),
            flights: s("Flights"),
            fares: s("Fares"),
            direct: s("Direct"),
            stop: s("stop"),
            stops: s("stops"),
            short: s("Short connection"),
            overnight: s("Overnight"),
            airport_change: s("Change airport"),
            seats_left: s("seats left"),
            hold: s("Hold"),
            held: s("Held. The hold ends in"),
            lapsed: s("The hold has lapsed."),
            book: s("Book"),
            booking: s("Booking…"),
            booked: s("Booked"),
            empty: s("No flights found"),
            error_heading: s("Couldn't load flights"),
            try_again: s("Try again"),
        }
    }
}

/// Flight options.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct FlightOptionsProps {
    /// Header.
    pub title: String,
    /// The line under it.
    pub description: Option<String>,
    /// The options.
    pub options: Vec<FlightOption>,
    /// ISO currency code. Default USD.
    pub currency: String,
    /// Travellers; multiplies the total. Default 1.
    pub travellers: u32,
    /// The pick, controlled.
    pub selection: Option<FlightSelection>,
    /// The pick to start with.
    pub default_selection: Option<FlightSelection>,
    /// The pick changed.
    pub on_selection_change: Option<Callback<FlightSelection>>,
    /// The order, controlled.
    pub sort: Option<FlightSort>,
    /// The order to start with.
    pub default_sort: FlightSort,
    /// The order changed.
    pub on_sort_change: Option<Callback<FlightSort>>,
    /// Minutes under which a layover is flagged. Default 60.
    pub short_connection: u32,
    /// Minutes a hold lasts; none hides Hold.
    pub hold_for: Option<u32>,
    /// Place a hold.
    pub on_hold: Option<Callback<(FlightSelection, ActionReply)>>,
    /// Book.
    pub on_book: Option<Callback<(FlightSelection, ActionReply)>>,
    /// A skeleton.
    pub loading: bool,
    /// Loading failed: what happened.
    pub error: Option<String>,
    /// Try again.
    pub on_retry: Option<Callback<()>>,
    /// Locks the card.
    pub disabled: bool,
    /// Every string.
    pub labels: FlightOptionsLabels,
}

impl Default for FlightOptionsProps {
    fn default() -> Self {
        Self {
            title: String::new(),
            description: None,
            options: Vec::new(),
            currency: "USD".to_owned(),
            travellers: 1,
            selection: None,
            default_selection: None,
            on_selection_change: None,
            sort: None,
            default_sort: FlightSort::Best,
            on_sort_change: None,
            short_connection: 60,
            hold_for: None,
            on_hold: None,
            on_book: None,
            loading: false,
            error: None,
            on_retry: None,
            disabled: false,
            labels: FlightOptionsLabels::default(),
        }
    }
}

impl FlightOptionsProps {
    /// `options` under `title`.
    #[must_use]
    pub fn new(title: impl Into<String>, options: Vec<FlightOption>) -> Self {
        Self {
            title: title.into(),
            options,
            ..Self::default()
        }
    }

    setters!(
        title: String,
        description: Option<String>,
        options: Vec<FlightOption>,
        currency: String,
        travellers: u32,
        selection: Option<FlightSelection>,
        default_selection: Option<FlightSelection>,
        sort: Option<FlightSort>,
        default_sort: FlightSort,
        short_connection: u32,
        hold_for: Option<u32>,
        loading: bool,
        error: Option<String>,
        disabled: bool,
        labels: FlightOptionsLabels,
    );

    /// The pick calls `f`.
    #[must_use]
    pub fn on_selection_change(mut self, f: impl Fn(FlightSelection) + 'static) -> Self {
        self.on_selection_change = Some(Callback::new(f));
        self
    }

    /// The order calls `f`.
    #[must_use]
    pub fn on_sort_change(mut self, f: impl Fn(FlightSort) + 'static) -> Self {
        self.on_sort_change = Some(Callback::new(f));
        self
    }

    /// Hold calls `f` with the pick and the reply.
    #[must_use]
    pub fn on_hold(mut self, f: impl Fn(FlightSelection, ActionReply) + 'static) -> Self {
        self.on_hold = Some(Callback::new(move |(s, r)| f(s, r)));
        self
    }

    /// Book calls `f` with the pick and the reply.
    #[must_use]
    pub fn on_book(mut self, f: impl Fn(FlightSelection, ActionReply) + 'static) -> Self {
        self.on_book = Some(Callback::new(move |(s, r)| f(s, r)));
        self
    }

    /// Retrying calls `f`.
    #[must_use]
    pub fn on_retry(mut self, f: impl Fn() + 'static) -> Self {
        self.on_retry = Some(Callback::new(move |()| f()));
        self
    }

    /// The option ids in `sort` order; ties keep the given order.
    #[must_use]
    pub fn order(&self, sort: FlightSort) -> Vec<String> {
        let mut v: Vec<&FlightOption> = self.options.iter().collect();
        let price = |o: &FlightOption| o.from_price().unwrap_or(f64::MAX);
        match sort {
            FlightSort::Cheapest => v.sort_by(|a, b| price(a).total_cmp(&price(b))),
            FlightSort::Fastest => v.sort_by_key(|o| o.duration),
            FlightSort::Best => {
                // Price plus a value of time: each hour weighs a fiftieth of the cheapest fare.
                let floor = self
                    .options
                    .iter()
                    .filter_map(FlightOption::from_price)
                    .reduce(f64::min)
                    .unwrap_or(0.0);
                let score = |o: &FlightOption| price(o) + f64::from(o.duration) / 60.0 * floor / 50.0;
                v.sort_by(|a, b| score(a).total_cmp(&score(b)));
            }
        }
        v.into_iter().map(|o| o.id.clone()).collect()
    }

    /// The cheapest and the fastest option ids.
    #[must_use]
    pub fn marks(&self) -> (Option<String>, Option<String>) {
        (
            self.order(FlightSort::Cheapest).first().cloned(),
            self.order(FlightSort::Fastest).first().cloned(),
        )
    }

    /// The shared clock: the earliest departure and the latest landing, in minutes.
    #[must_use]
    pub fn span(&self) -> (i64, i64) {
        let lo = self.options.iter().map(FlightOption::start).min().unwrap_or(0);
        let hi = self.options.iter().map(FlightOption::end).max().unwrap_or(1);
        (lo, hi.max(lo.saturating_add(1)))
    }

    /// What is wrong with a connection, in words.
    #[must_use]
    pub fn problems(&self, c: &Connection) -> Vec<String> {
        let l = &self.labels;
        let mut out = Vec::new();
        if c.layover < self.short_connection {
            out.push(l.short.clone());
        }
        if c.overnight {
            out.push(l.overnight.clone());
        }
        if c.airport_change {
            out.push(l.airport_change.clone());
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

#[derive(Clone, Copy)]
struct Card {
    c: ChatcnHandle,
    data: Computed<FlightOptionsProps>,
    latest: Latest<FlightOptionsProps>,
    local: Signal<Option<FlightSelection>>,
    local_sort: Signal<Option<FlightSort>>,
    hold: Signal<Pending>,
    hold_attempts: Signal<u64>,
    held_at: Signal<Option<Duration>>,
    book: Signal<Pending>,
    book_attempts: Signal<u64>,
    press: OnePress,
    now: Signal<Duration>,
}

impl Card {
    fn sort(self) -> FlightSort {
        self.data
            .with(|p| p.sort)
            .or_else(|| self.local_sort.get())
            .unwrap_or_else(|| self.data.with(|p| p.default_sort))
    }

    fn selection(self) -> Option<FlightSelection> {
        self.data.with(|p| {
            let s = p
                .selection
                .clone()
                .or_else(|| self.local.get())
                .or_else(|| p.default_selection.clone())?;
            let o = p.options.iter().find(|o| o.id == s.option)?;
            o.fares.iter().any(|f| f.id == s.fare).then_some(s)
        })
    }

    fn select(self, s: FlightSelection) {
        if self.latest.now(|p| p.disabled) {
            return;
        }
        self.held_at.set(None);
        if self.latest.now(|p| p.selection.is_none()) {
            self.local.set(Some(s.clone()));
        }
        if let Some(cb) = self.latest.now(|p| p.on_selection_change.clone()) {
            let _ = cb.call(s);
        }
    }

    fn pick_option(self, id: String) {
        let fare = self.data.with_untracked(|p| {
            p.options
                .iter()
                .find(|o| o.id == id)
                .and_then(|o| o.fares.first().map(|f| f.id.clone()))
        });
        if let Some(fare) = fare {
            self.select(FlightSelection::new(id, fare));
        }
    }

    fn set_sort(self, s: FlightSort) {
        if self.latest.now(|p| p.sort.is_none()) {
            self.local_sort.set(Some(s));
        }
        if let Some(cb) = self.latest.now(|p| p.on_sort_change.clone()) {
            let _ = cb.call(s);
        }
    }

    /// Seconds left on the hold; none without one, zero once lapsed.
    fn hold_left(self) -> Option<u64> {
        let at = self.held_at.get()?;
        let total = u64::from(self.data.with(|p| p.hold_for.unwrap_or(0))).saturating_mul(60);
        let gone = self.now.get().saturating_sub(at).as_secs();
        Some(total.saturating_sub(gone))
    }

    fn act(self, hold: bool) {
        if self.latest.now(|p| p.disabled) {
            return;
        }
        let Some(sel) = gui::untrack(|| self.selection()) else {
            return;
        };
        let (state, attempts, cb) = if hold {
            (self.hold, self.hold_attempts, self.latest.now(|p| p.on_hold.clone()))
        } else {
            (self.book, self.book_attempts, self.latest.now(|p| p.on_book.clone()))
        };
        if matches!(state.get_untracked(), Pending::Busy(_)) {
            return;
        }
        let Some(cb) = cb else {
            return;
        };
        self.press.run(|| {
            let _ = cb.call((sel, ActionReply::start(state, attempts)));
        });
    }
}

/// Flight options showing `props` (a value, or a closure).
pub fn flight_options<M>(props: impl IntoValue<FlightOptionsProps, M>) -> Element {
    let props = props.into_value();
    once::component(move || {
        let c = use_chatcn();
        let latest = Latest::new(props.clone());
        let data = Computed::new(move || crate::read(&props));
        let hold = Signal::new(Pending::Idle);
        let book = Signal::new(Pending::Idle);
        let held_at = Signal::new(None);
        let now = use_now(Duration::from_secs(1), move || held_at.get().is_some());
        let k = Card {
            c,
            data,
            latest,
            local: Signal::new(None),
            local_sort: Signal::new(None),
            hold,
            hold_attempts: Signal::new(0),
            held_at,
            book,
            book_attempts: Signal::new(0),
            press: OnePress::new(move || (hold.get(), book.get())),
            now,
        };
        // A placed hold starts draining now.
        gui::watch(
            move || hold.get(),
            move |s: &Pending, _| {
                if matches!(s, Pending::Done(_)) {
                    held_at.set(Some(gui::clock::current_time()));
                }
            },
        );
        col(12.0)
            .named("flight-options")
            .role(Role::Region)
            .aria_label(move || Some(data.with(|p| p.title.clone())))
            .width(pct(100.0))
            .max_width(560.0)
            .padding(16.0)
            .radius(move || c.get().radius.xl)
            .border(1.0)
            .border_color(move || c.get().border)
            .background(move || c.get().card)
            .text_color(move || c.get().fg)
            .text_size(13.0)
            .child(
                col(2.0)
                    .child(
                        text_bound(move || data.with(|p| p.title.clone()))
                            .role(Role::Heading)
                            .aria_level(3_usize)
                            .font_weight(600),
                    )
                    .child(
                        text_bound(move || data.with(|p| p.description.clone().unwrap_or_default()))
                            .text_size(12.0)
                            .text_color(move || c.get().fg_muted),
                    ),
            )
            .child(dynamic_view(
                move || data.with(FlightOptionsProps::state),
                move |s: &u8| match s {
                    2 => failed(
                        c,
                        "flight-options-error",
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
                    1 => {
                        loading(c, "flight-options-loading", &[(None, 52.0), (None, 52.0), (None, 52.0)]).into_element()
                    }
                    _ => col(12.0)
                        .child(sorts(k))
                        .child(list(k))
                        .child(fares(k))
                        .child(actions(k))
                        .into_element(),
                },
            ))
    })
    .into_element()
}

fn sorts(k: Card) -> Div {
    let Card { c, data, .. } = k;
    let roving: Roving<FlightSort> = Roving::new(Keymap::RADIO_GROUP, primitives::use_direction(None));
    let mut group = row(4.0)
        .named("flight-options-sort")
        .role(Role::RadioGroup)
        .aria_label(move || Some(data.with(|p| p.labels.sort.clone())));
    for (i, s) in [FlightSort::Best, FlightSort::Cheapest, FlightSort::Fastest]
        .into_iter()
        .enumerate()
    {
        let label = move || data.with(|p| p.labels.sorts.get(i).cloned().unwrap_or_default());
        let on = move || k.sort() == s;
        group = group.child(
            radio(
                c,
                roving,
                s,
                on,
                move || !data.with(|p| p.disabled),
                label,
                move |v| k.set_sort(v),
            )
            .named("flight-options-sort-option")
            .padding_x(10.0)
            .padding_y(4.0)
            .radius(999.0)
            .text_size(12.0)
            .background(move || if on() { c.get().fg } else { c.get().fill })
            .text_color(move || if on() { c.get().card } else { c.get().fg })
            .child(text_bound(label)),
        );
    }
    group
}

fn list(k: Card) -> impl IntoElement {
    let Card { c, data, .. } = k;
    dynamic_view(
        move || data.with(|p| p.order(k.sort())),
        move |ids: &Vec<String>| {
            if ids.is_empty() {
                return text_bound(move || data.with(|p| p.labels.empty.clone()))
                    .named("flight-options-empty")
                    .text_color(move || c.get().fg_muted)
                    .into_element();
            }
            let roving: Roving<String> = Roving::new(Keymap::RADIO_GROUP, primitives::use_direction(None));
            let mut group = col(6.0)
                .named("flight-options-list")
                .role(Role::RadioGroup)
                .aria_label(move || Some(data.with(|p| p.labels.flights.clone())));
            for id in ids.iter().cloned() {
                group = group.child(option_row(k, roving, id));
            }
            group.into_element()
        },
    )
}

fn option_row(k: Card, roving: Roving<String>, id: String) -> Div {
    let Card { c, data, .. } = k;
    let (i1, i2, i3) = (id.clone(), id.clone(), id.clone());
    let opt = move || data.with(|p| p.options.iter().find(|o| o.id == i1).cloned().unwrap_or_default());
    let on = move || k.selection().is_some_and(|s| s.option == i2);
    let on2 = on.clone();
    let (opt1, opt2, opt3) = (opt.clone(), opt.clone(), opt.clone());
    let words = move || {
        let o = opt();
        data.with(|p| {
            let stops = match o.connections.len() {
                0 => p.labels.direct.clone(),
                1 => format!("1 {}", p.labels.stop),
                n => format!("{n} {}", p.labels.stops),
            };
            let (cheap, fast) = p.marks();
            let mut tags = Vec::new();
            if cheap.as_deref() == Some(o.id.as_str()) {
                tags.push(p.labels.sorts.get(1).cloned().unwrap_or_default());
            }
            if fast.as_deref() == Some(o.id.as_str()) {
                tags.push(p.labels.sorts.get(2).cloned().unwrap_or_default());
            }
            let problems: Vec<String> = o.connections.iter().flat_map(|x| p.problems(x)).collect();
            let plus = if o.arrives_days > 0 {
                format!(" +{}", o.arrives_days)
            } else {
                String::new()
            };
            let price = o.from_price().map(|v| format_price(v, &p.currency)).unwrap_or_default();
            [
                Some(format!("{} {}–{}{plus}", o.carrier, o.departs, o.arrives)),
                Some(format!("{}h {:02}m", o.duration / 60, o.duration % 60)),
                Some(stops),
                (!problems.is_empty()).then(|| problems.join(", ")),
                Some(price),
                (!tags.is_empty()).then(|| tags.join(", ")),
            ]
            .into_iter()
            .flatten()
            .collect::<Vec<_>>()
            .join(", ")
        })
    };
    radio(
        c,
        roving,
        i3,
        on,
        move || !data.with(|p| p.disabled),
        words,
        move |v| k.pick_option(v),
    )
    .named("flight-options-option")
    .padding(10.0)
    .radius(move || c.get().radius.lg)
    .border(1.0)
    .border_color(move || if on2() { c.get().fg } else { c.get().border })
    .child(
        col(6.0)
            .aria_hidden(true)
            .child(
                row(8.0)
                    .justify_content(Justify::Between)
                    .child(
                        text_bound(move || {
                            let o = opt1();
                            let plus = if o.arrives_days > 0 {
                                format!(" +{}", o.arrives_days)
                            } else {
                                String::new()
                            };
                            format!("{}–{}{plus} · {}", o.departs, o.arrives, o.carrier)
                        })
                        .tabular_nums(true)
                        .font_weight(500),
                    )
                    .child(
                        text_bound(move || {
                            data.with(|p| {
                                opt2()
                                    .from_price()
                                    .map(|v| format_price(v, &p.currency))
                                    .unwrap_or_default()
                            })
                        })
                        .tabular_nums(true)
                        .font_weight(600),
                    ),
            )
            .child(timeline_bar(k, id))
            .child(
                text_bound(move || {
                    let o = opt3();
                    data.with(|p| {
                        let mut parts = vec![format!("{}h {:02}m", o.duration / 60, o.duration % 60)];
                        for x in &o.connections {
                            let why = p.problems(x);
                            let wait = format!("{}h {:02}m in {}", x.layover / 60, x.layover % 60, x.code);
                            parts.push(if why.is_empty() {
                                wait
                            } else {
                                format!("{wait} ({})", why.join(", "))
                            });
                        }
                        if o.connections.is_empty() {
                            parts.push(p.labels.direct.clone());
                        }
                        parts.join(" · ")
                    })
                })
                .text_size(12.0)
                .text_color(move || c.get().fg_muted),
            ),
    )
}

/// One flight on the shared clock: flying solid, waits as a hairline, a problem wait amber.
fn timeline_bar(k: Card, id: String) -> Div {
    let Card { c, data, .. } = k;
    let segments = move || {
        data.with(|p| {
            let (lo, hi) = p.span();
            let span = fnum(usize::try_from(hi.saturating_sub(lo)).unwrap_or(1));
            let Some(o) = p.options.iter().find(|o| o.id == id) else {
                return Vec::new();
            };
            let to_share = |m: i64| fnum(usize::try_from(m.max(0)).unwrap_or(0)) / span;
            let mut segs = vec![(to_share(o.start().saturating_sub(lo)), 0_u8)];
            let mut t = 0_u32;
            for x in &o.connections {
                segs.push((to_share(i64::from(x.at.saturating_sub(t))), 1));
                segs.push((
                    to_share(i64::from(x.layover)),
                    if p.problems(x).is_empty() { 2 } else { 3 },
                ));
                t = x.at.saturating_add(x.layover);
            }
            segs.push((to_share(i64::from(o.duration.saturating_sub(t))), 1));
            segs.into_iter()
                .map(|(s, kind)| (whole(s * 10_000.0), kind))
                .collect::<Vec<(i64, u8)>>()
        })
    };
    div()
        .aria_hidden(true)
        .child(dynamic_view(segments, move |segs: &Vec<(i64, u8)>| {
            let mut bar = row(0.0).height(6.0).align_items(Align::Center);
            for (share, kind) in segs.iter().copied() {
                let grow = narrow(f64::from(i32::try_from(share).unwrap_or(0)) / 10_000.0);
                let seg = div().flex_grow(grow).flex_basis(Length::Px(0.0));
                bar = bar.child(match kind {
                    0 => seg,
                    1 => seg.height(6.0).radius(999.0).background(move || c.get().fg),
                    2 => seg.height(1.0).background(move || c.get().border_strong),
                    _ => seg.height(2.0).background(move || c.get().status.amber.fg),
                });
            }
            bar.into_element()
        }))
}

fn fares(k: Card) -> impl IntoElement {
    let Card { c, data, .. } = k;
    dynamic_view(
        move || {
            let sel = k.selection()?;
            data.with(|p| {
                p.options
                    .iter()
                    .find(|o| o.id == sel.option)
                    .map(|o| (o.id.clone(), o.fares.iter().map(|f| f.id.clone()).collect::<Vec<_>>()))
            })
        },
        move |picked: &Option<(String, Vec<String>)>| {
            let Some((option, ids)) = picked.clone() else {
                return div().into_element();
            };
            let roving: Roving<String> = Roving::new(Keymap::RADIO_GROUP, primitives::use_direction(None));
            let mut group = row(8.0)
                .named("flight-options-fares")
                .role(Role::RadioGroup)
                .aria_label(move || Some(data.with(|p| p.labels.fares.clone())))
                .align_items(Align::Stretch)
                .animation(rise());
            for fid in ids {
                let (o1, o2, f1, f2, f3) = (option.clone(), option.clone(), fid.clone(), fid.clone(), fid);
                let fare = move || {
                    data.with(|p| {
                        p.options
                            .iter()
                            .find(|o| o.id == o1)
                            .and_then(|o| o.fares.iter().find(|f| f.id == f1).cloned())
                            .unwrap_or_default()
                    })
                };
                let (fare1, fare2, fare3, fare4, fare5) =
                    (fare.clone(), fare.clone(), fare.clone(), fare.clone(), fare.clone());
                let on = move || k.selection().is_some_and(|s| s.fare == f2);
                let on2 = on.clone();
                let label = move || {
                    let f = fare();
                    data.with(|p| {
                        let mut s = format!("{}, {}", f.name, format_price(f.price, &p.currency));
                        if let Some(n) = f.seats_left {
                            s = format!("{s}, {n} {}", p.labels.seats_left);
                        }
                        s
                    })
                };
                group = group.child(
                    radio(
                        c,
                        roving,
                        f3,
                        on,
                        move || !data.with(|p| p.disabled),
                        label,
                        move |v| {
                            k.select(FlightSelection::new(o2.clone(), v));
                        },
                    )
                    .named("flight-options-fare")
                    .flex_grow(1.0)
                    .flex_basis(Length::Px(0.0))
                    .padding(10.0)
                    .radius(move || c.get().radius.lg)
                    .border(1.0)
                    .border_color(move || if on2() { c.get().fg } else { c.get().border })
                    .child(
                        col(4.0)
                            .aria_hidden(true)
                            .child(text_bound(move || fare1().name).font_weight(500))
                            .child(
                                text_bound(move || data.with(|p| format_price(fare2().price, &p.currency)))
                                    .tabular_nums(true)
                                    .font_weight(600),
                            )
                            .child(
                                text_bound(move || {
                                    fare3()
                                        .includes
                                        .iter()
                                        .map(|x| format!("✓ {x}"))
                                        .collect::<Vec<_>>()
                                        .join("\n")
                                })
                                .text_size(12.0),
                            )
                            .child(
                                text_bound(move || {
                                    fare4()
                                        .excludes
                                        .iter()
                                        .map(|x| format!("– {x}"))
                                        .collect::<Vec<_>>()
                                        .join("\n")
                                })
                                .text_size(12.0)
                                .text_color(move || c.get().fg_subtle),
                            )
                            .child(
                                text_bound(move || {
                                    data.with(|p| {
                                        fare5()
                                            .seats_left
                                            .map(|n| format!("{n} {}", p.labels.seats_left))
                                            .unwrap_or_default()
                                    })
                                })
                                .text_size(12.0)
                                .text_color(move || c.get().status.amber.fg),
                            ),
                    ),
                );
            }
            group.into_element()
        },
    )
}

fn actions(k: Card) -> Div {
    let Card { c, data, .. } = k;
    let total = move || {
        let sel = k.selection()?;
        data.with(|p| {
            let fare = p
                .options
                .iter()
                .find(|o| o.id == sel.option)?
                .fares
                .iter()
                .find(|f| f.id == sel.fare)?;
            Some(fare.price * f64::from(p.travellers.max(1)))
        })
    };
    let hold_busy = move || matches!(k.hold.get(), Pending::Busy(_));
    let book_busy = move || matches!(k.book.get(), Pending::Busy(_));
    let lapsed = move || k.hold_left() == Some(0);
    col(8.0)
        .child(show(
            move || k.hold_left().is_some(),
            move || {
                col(4.0)
                    .named("flight-options-hold")
                    .animation(rise())
                    .child(
                        text_bound(move || {
                            data.with(|p| match k.hold_left() {
                                Some(0) => p.labels.lapsed.clone(),
                                Some(s) => format!("{} {}", p.labels.held, hm(i64::try_from(s / 60).unwrap_or(0))),
                                None => String::new(),
                            })
                        })
                        .role(Role::Timer)
                        .text_size(12.0)
                        .text_color(move || {
                            if lapsed() {
                                c.get().fg_muted
                            } else {
                                c.get().status.green.fg
                            }
                        }),
                    )
                    .child(meter(
                        c,
                        "flight-options-hold-meter",
                        move || {
                            let total = f64::from(data.with(|p| p.hold_for.unwrap_or(1)).max(1)) * 60.0;
                            let left = k.hold_left().unwrap_or(0);
                            f64::from(u32::try_from(left).unwrap_or(u32::MAX)) / total
                        },
                        move || c.get().status.green.fg,
                    ))
            },
        ))
        .child(
            row(8.0)
                .justify_content(Justify::End)
                .child(show(
                    move || data.with(|p| p.on_hold.is_some() && p.hold_for.is_some()),
                    move || {
                        button(ButtonVariant::Outline, ButtonSize::Sm)
                            .named("flight-options-hold-button")
                            .disabled(move || {
                                hold_busy()
                                    || data.with(|p| p.disabled)
                                    || k.selection().is_none()
                                    || k.hold_left().is_some_and(|s| s > 0)
                            })
                            .on_click(move |_| k.act(true))
                            .child(show(hold_busy, || shadcn::spinner().size(13.0)))
                            .child(text_bound(move || data.with(|p| p.labels.hold.clone())))
                            .into_div()
                    },
                ))
                .child(show(
                    move || data.with(|p| p.on_book.is_some()),
                    move || {
                        button(ButtonVariant::Default, ButtonSize::Sm)
                            .named("flight-options-book")
                            .disabled(move || {
                                book_busy()
                                    || data.with(|p| p.disabled)
                                    || total().is_none()
                                    || matches!(k.book.get(), Pending::Done(_))
                            })
                            .on_click(move |_| k.act(false))
                            .child(show(book_busy, || shadcn::spinner().size(13.0)))
                            .child(text_bound(move || {
                                data.with(|p| {
                                    if book_busy() {
                                        p.labels.booking.clone()
                                    } else {
                                        match total() {
                                            Some(t) => format!("{} · {}", p.labels.book, format_price(t, &p.currency)),
                                            None => p.labels.book.clone(),
                                        }
                                    }
                                })
                            }))
                            .into_div()
                    },
                )),
        )
        .child(show(
            move || matches!(k.book.get(), Pending::Done(_)),
            move || {
                done_line(c, "flight-options-booked", move || {
                    data.with(|p| p.labels.booked.clone())
                })
            },
        ))
        .child(show(
            move || matches!(k.book.get(), Pending::Failed(_)) || matches!(k.hold.get(), Pending::Failed(_)),
            move || {
                error_line(c, "flight-options-action-error", move || {
                    match (k.book.get(), k.hold.get()) {
                        (Pending::Failed(m), _) | (_, Pending::Failed(m)) => m,
                        _ => String::new(),
                    }
                })
            },
        ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn opts() -> Vec<FlightOption> {
        vec![
            FlightOption::new("a", "TAP", ("LIS", "10:05"), ("SFO", "13:40"), 935)
                .fares(vec![Fare::new("a1", "Light", 612.0)]),
            FlightOption::new("b", "United", ("LIS", "07:00"), ("SFO", "12:10"), 790)
                .connections(vec![Connection::new("EWR", 455, 45)])
                .fares(vec![Fare::new("b1", "Basic", 655.0)]),
        ]
    }

    #[test]
    fn sorts_mark_the_cheapest_and_fastest_and_flag_short_waits() {
        let p = FlightOptionsProps::new("Lisbon to San Francisco", opts());
        assert_eq!(p.order(FlightSort::Cheapest), vec!["a".to_owned(), "b".to_owned()]);
        assert_eq!(p.order(FlightSort::Fastest), vec!["b".to_owned(), "a".to_owned()]);
        assert_eq!(p.marks(), (Some("a".to_owned()), Some("b".to_owned())));
        let wait = Connection::new("EWR", 455, 45);
        assert_eq!(p.problems(&wait), vec!["Short connection".to_owned()]);
        assert_eq!(p.span(), (420, 1540));
    }
}
