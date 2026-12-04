//! Flight card: a flight option from a travel agent. Carrier, times and airports on a drawn route line (solid
//! squares at either end, hollow ones at stops), stops with their layovers (short, overnight or an airport change in
//! amber, saying why), then price, cabin, bags and one Select toggle. Return trips stack their legs.

use gui::component::{dynamic_view, once, show};
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Callback, Computed, Div, Element, Icon, Role, Signal, Toggled, div, icon, text_bound};
use shadcn::{ButtonSize, ButtonVariant, button};

use super::glyphs;
use super::parts::{block, format_money};
use crate::agents::parts::Latest;
use crate::motion;
use crate::theme::{ChatcnHandle, use_chatcn};

/// An airport at a time.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct FlightPlace {
    /// IATA code: LIS.
    pub code: String,
    /// Local time, as the fare API wrote it: 07:15.
    pub time: String,
    /// City: Lisbon.
    pub city: Option<String>,
    /// Airport name.
    pub airport: Option<String>,
    /// Terminal.
    pub terminal: Option<String>,
    /// Days after the leg's date: 1 writes +1.
    pub day_offset: u8,
}

impl FlightPlace {
    /// `code` at `time`.
    #[must_use]
    pub fn new(code: impl Into<String>, time: impl Into<String>) -> Self {
        Self {
            code: code.into(),
            time: time.into(),
            ..Self::default()
        }
    }

    setters!(city: Option<String>, airport: Option<String>, terminal: Option<String>, day_offset: u8);

    fn named(&self) -> String {
        match &self.city {
            Some(c) => format!("{c} {}", self.code),
            None => self.code.clone(),
        }
    }
}

/// A stop and its layover.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct FlightStop {
    /// IATA code.
    pub code: String,
    /// The layover in minutes.
    pub duration: u32,
    /// City.
    pub city: Option<String>,
    /// Overnight.
    pub overnight: bool,
    /// You change airports.
    pub airport_change: bool,
}

impl FlightStop {
    /// A stop at `code` of `duration` minutes.
    #[must_use]
    pub fn new(code: impl Into<String>, duration: u32) -> Self {
        Self {
            code: code.into(),
            duration,
            ..Self::default()
        }
    }

    setters!(city: Option<String>, overnight: bool, airport_change: bool);
}

/// One flight of a leg, for Details.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct FlightSegment {
    /// Carrier.
    pub carrier: String,
    /// Flight number: TP 201.
    pub flight_number: String,
    /// From.
    pub departure: FlightPlace,
    /// To.
    pub arrival: FlightPlace,
    /// Minutes in the air.
    pub duration: u32,
    /// Aircraft.
    pub aircraft: Option<String>,
}

impl FlightSegment {
    /// `flight_number` from `departure` to `arrival`, `duration` minutes.
    #[must_use]
    pub fn new(flight_number: impl Into<String>, departure: FlightPlace, arrival: FlightPlace, duration: u32) -> Self {
        Self {
            flight_number: flight_number.into(),
            departure,
            arrival,
            duration,
            ..Self::default()
        }
    }

    setters!(carrier: String, aircraft: Option<String>);
}

/// One way of a trip.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct FlightLeg {
    /// Carrier, always text.
    pub carrier: String,
    /// Outbound, Return.
    pub label: Option<String>,
    /// Thu, Nov 12.
    pub date: Option<String>,
    /// From.
    pub departure: FlightPlace,
    /// To.
    pub arrival: FlightPlace,
    /// Minutes door to door.
    pub duration: u32,
    /// Stops.
    pub stops: Vec<FlightStop>,
    /// Each flight, for Details.
    pub segments: Vec<FlightSegment>,
}

impl FlightLeg {
    /// `carrier` from `departure` to `arrival`, `duration` minutes.
    #[must_use]
    pub fn new(carrier: impl Into<String>, departure: FlightPlace, arrival: FlightPlace, duration: u32) -> Self {
        Self {
            carrier: carrier.into(),
            departure,
            arrival,
            duration,
            ..Self::default()
        }
    }

    setters!(label: Option<String>, date: Option<String>, stops: Vec<FlightStop>, segments: Vec<FlightSegment>);
}

/// Bags included.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub struct FlightBaggage {
    /// Carry-on bags.
    pub carry_on: u8,
    /// Checked bags.
    pub checked: u8,
}

/// The whole card, or one row.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum FlightLayout {
    /// The card.
    #[default]
    Full,
    /// One row.
    Compact,
}

/// Every string the card writes or reads out.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct FlightCardLabels {
    /// "Select flights".
    pub select: String,
    /// "Selected".
    pub selected: String,
    /// "Details".
    pub details: String,
    /// "Nonstop".
    pub nonstop: String,
    /// "stop".
    pub stop: String,
    /// "stops".
    pub stops: String,
    /// "short connection".
    pub short: String,
    /// "overnight".
    pub overnight: String,
    /// "change airports".
    pub airport_change: String,
    /// "Layover in".
    pub layover: String,
    /// "seats left at this price".
    pub seats_left: String,
    /// "checked bag" / "checked bags".
    pub checked: [String; 2],
    /// "Carry-on only".
    pub carry_on_only: String,
    /// "No bags included".
    pub no_bags: String,
    /// "departs".
    pub departs: String,
    /// "arrives".
    pub arrives: String,
    /// "next day" / "days later".
    pub later: [String; 2],
    /// "hours", "minutes".
    pub units: [String; 2],
    /// "Fare unavailable".
    pub unavailable: String,
    /// "Try again".
    pub try_again: String,
    /// "No flights".
    pub no_flights: String,
}

impl Default for FlightCardLabels {
    fn default() -> Self {
        let s = |x: &str| x.to_owned();
        Self {
            select: s("Select flights"),
            selected: s("Selected"),
            details: s("Details"),
            nonstop: s("Nonstop"),
            stop: s("stop"),
            stops: s("stops"),
            short: s("short connection"),
            overnight: s("overnight"),
            airport_change: s("change airports"),
            layover: s("Layover in"),
            seats_left: s("seats left at this price"),
            checked: [s("checked bag"), s("checked bags")],
            carry_on_only: s("Carry-on only"),
            no_bags: s("No bags included"),
            departs: s("departs"),
            arrives: s("arrives"),
            later: [s("next day"), s("days later")],
            units: [s("hours"), s("minutes")],
            unavailable: s("Fare unavailable"),
            try_again: s("Try again"),
            no_flights: s("No flights"),
        }
    }
}

/// A flight option.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct FlightCardProps {
    /// The legs; without any the card shows the empty state.
    pub legs: Vec<FlightLeg>,
    /// The fare, in major units.
    pub price: Option<f64>,
    /// ISO currency code. Default USD.
    pub currency: String,
    /// "Round trip, 1 adult".
    pub price_note: Option<String>,
    /// Economy.
    pub cabin: Option<String>,
    /// Classic.
    pub fare_name: Option<String>,
    /// Bags included.
    pub baggage: Option<FlightBaggage>,
    /// Seats left at this fare: an amber note.
    pub seats_left: Option<u32>,
    /// Cheapest, Fastest.
    pub badge: Option<String>,
    /// A layover under this many minutes is short. Default 60.
    pub short_connection: u32,
    /// Selected, controlled.
    pub selected: Option<bool>,
    /// Select was toggled: whether it is now selected.
    pub on_select: Option<Callback<bool>>,
    /// The Select button's words.
    pub select_label: Option<String>,
    /// Full or one row.
    pub layout: FlightLayout,
    /// A skeleton in the final shape.
    pub loading: bool,
    /// The fare failed: what happened.
    pub error: Option<String>,
    /// Try again.
    pub on_retry: Option<Callback<()>>,
    /// What the empty state says.
    pub empty: Option<String>,
    /// Every string.
    pub labels: FlightCardLabels,
}

impl Default for FlightCardProps {
    fn default() -> Self {
        Self {
            legs: Vec::new(),
            price: None,
            currency: "USD".to_owned(),
            price_note: None,
            cabin: None,
            fare_name: None,
            baggage: None,
            seats_left: None,
            badge: None,
            short_connection: 60,
            selected: None,
            on_select: None,
            select_label: None,
            layout: FlightLayout::Full,
            loading: false,
            error: None,
            on_retry: None,
            empty: None,
            labels: FlightCardLabels::default(),
        }
    }
}

impl FlightCardProps {
    /// `legs` at `price`.
    #[must_use]
    pub fn new(legs: Vec<FlightLeg>, price: f64) -> Self {
        Self {
            legs,
            price: Some(price),
            ..Self::default()
        }
    }

    setters!(
        legs: Vec<FlightLeg>,
        price: Option<f64>,
        currency: String,
        price_note: Option<String>,
        cabin: Option<String>,
        fare_name: Option<String>,
        baggage: Option<FlightBaggage>,
        seats_left: Option<u32>,
        badge: Option<String>,
        short_connection: u32,
        selected: Option<bool>,
        select_label: Option<String>,
        layout: FlightLayout,
        loading: bool,
        error: Option<String>,
        empty: Option<String>,
        labels: FlightCardLabels,
    );

    /// Select calls `f` with whether it is now selected.
    #[must_use]
    pub fn on_select(mut self, f: impl Fn(bool) + 'static) -> Self {
        self.on_select = Some(Callback::new(f));
        self
    }

    /// Retrying calls `f`.
    #[must_use]
    pub fn on_retry(mut self, f: impl Fn() + 'static) -> Self {
        self.on_retry = Some(Callback::new(move |()| f()));
        self
    }

    /// A duration as written: "17 h 25 min", "55 min", "2 h".
    #[must_use]
    pub fn duration_text(minutes: u32) -> String {
        match (minutes / 60, minutes % 60) {
            (0, m) => format!("{m} min"),
            (h, 0) => format!("{h} h"),
            (h, m) => format!("{h} h {m} min"),
        }
    }

    fn duration_words(&self, minutes: u32) -> String {
        let [hours, mins] = &self.labels.units;
        match (minutes / 60, minutes % 60) {
            (0, m) => format!("{m} {mins}"),
            (h, 0) => format!("{h} {hours}"),
            (h, m) => format!("{h} {hours} {m} {mins}"),
        }
    }

    /// Why a stop is flagged ("short connection, overnight"), if it is.
    #[must_use]
    pub fn stop_flag(&self, stop: &FlightStop) -> Option<String> {
        let l = &self.labels;
        let mut why = Vec::new();
        if stop.duration < self.short_connection {
            why.push(l.short.clone());
        }
        if stop.overnight {
            why.push(l.overnight.clone());
        }
        if stop.airport_change {
            why.push(l.airport_change.clone());
        }
        (!why.is_empty()).then(|| why.join(", "))
    }

    fn leg(&self, i: usize) -> Option<&FlightLeg> {
        self.legs.get(i)
    }

    /// The stops line: "Nonstop", "1 stop, EWR", "2 stops, EWR, ORD".
    #[must_use]
    pub fn stops_text(&self, leg: &FlightLeg) -> String {
        let l = &self.labels;
        match leg.stops.len() {
            0 => l.nonstop.clone(),
            n => {
                let codes = leg.stops.iter().map(|s| s.code.as_str()).collect::<Vec<_>>().join(", ");
                format!("{n} {}, {codes}", if n == 1 { &l.stop } else { &l.stops })
            }
        }
    }

    fn flagged(&self, leg: &FlightLeg) -> bool {
        leg.stops.iter().any(|s| self.stop_flag(s).is_some())
    }

    /// The leg read as one sentence.
    #[must_use]
    pub fn leg_words(&self, leg: &FlightLeg) -> String {
        let l = &self.labels;
        let [next_day, days_later] = &l.later;
        let later = match leg.arrival.day_offset {
            0 => String::new(),
            1 => format!(" {next_day}"),
            n => format!(" {n} {days_later}"),
        };
        let mut s = format!(
            "{}, {} {} {}, {} {} {}{later}, {}, {}",
            leg.carrier,
            l.departs,
            leg.departure.named(),
            leg.departure.time,
            l.arrives,
            leg.arrival.named(),
            leg.arrival.time,
            self.duration_words(leg.duration),
            self.stops_text(leg)
        );
        for stop in &leg.stops {
            s.push_str(&format!(
                ", {} {} {}",
                l.layover,
                stop.city.clone().unwrap_or_else(|| stop.code.clone()),
                self.duration_words(stop.duration)
            ));
            if let Some(why) = self.stop_flag(stop) {
                s.push_str(&format!(", {why}"));
            }
        }
        s
    }

    /// The bags in words: "1 checked bag", "Carry-on only", "No bags included".
    #[must_use]
    pub fn baggage_text(&self) -> Option<String> {
        let b = self.baggage?;
        let l = &self.labels;
        let [bag, bags] = &l.checked;
        Some(match (b.checked, b.carry_on) {
            (0, 0) => l.no_bags.clone(),
            (0, _) => l.carry_on_only.clone(),
            (1, _) => format!("1 {bag}"),
            (n, _) => format!("{n} {bags}"),
        })
    }

    /// The fare line: "Economy, Classic".
    fn fare_text(&self) -> Option<String> {
        let parts = [self.cabin.clone(), self.fare_name.clone()]
            .into_iter()
            .flatten()
            .collect::<Vec<_>>();
        (!parts.is_empty()).then(|| parts.join(", "))
    }

    fn state(&self) -> u8 {
        if self.error.is_some() {
            3
        } else if self.loading {
            2
        } else if self.legs.is_empty() {
            1
        } else {
            0
        }
    }
}

#[derive(Clone, Copy)]
struct Flight {
    c: ChatcnHandle,
    data: Computed<FlightCardProps>,
    latest: Latest<FlightCardProps>,
    local: Signal<bool>,
}

impl Flight {
    fn selected(self) -> bool {
        self.data.with(|p| p.selected).unwrap_or_else(|| self.local.get())
    }

    fn toggle(self) {
        let next = !gui::untrack(|| self.selected());
        if self.latest.now(|p| p.selected.is_none()) {
            self.local.set(next);
        }
        if let Some(cb) = self.latest.now(|p| p.on_select.clone()) {
            let _ = cb.call(next);
        }
    }
}

/// A flight card showing `props` (a value, or a closure).
pub fn flight_card<M>(props: impl IntoValue<FlightCardProps, M>) -> Element {
    let props = props.into_value();
    once::component(move || {
        let c = use_chatcn();
        let latest = Latest::new(props.clone());
        let data = Computed::new(move || crate::read(&props));
        let k = Flight {
            c,
            data,
            latest,
            local: Signal::new(false),
        };
        let compact = move || data.with(|p| p.layout == FlightLayout::Compact);
        div()
            .named("flight-card")
            .position(Position::Relative)
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .width(pct(100.0))
            .max_width(move || if compact() { 620.0 } else { 520.0 })
            .radius(move || c.get().radius.xl)
            .border(1.0)
            .border_color(move || if k.selected() { c.get().accent } else { c.get().border })
            .ring(move || k.selected().then(|| Ring::new(1.0, c.get().accent)))
            .background(move || c.get().card)
            .text_color(move || c.get().fg)
            .text_size(13.0)
            .child(dynamic_view(
                move || {
                    (
                        data.with(FlightCardProps::state),
                        compact(),
                        data.with(|p| p.legs.len()),
                    )
                },
                move |s: &(u8, bool, usize)| match *s {
                    (3, ..) => failed(k).into_element(),
                    (2, compact, _) => skeleton(c, compact).into_element(),
                    (1, ..) => empty(k).into_element(),
                    (_, true, n) => compact_row(k, n).into_element(),
                    (_, false, n) => full(k, n).into_element(),
                },
            ))
    })
    .into_element()
}

fn skeleton(c: ChatcnHandle, compact: bool) -> Div {
    let times = div()
        .display(Display::Flex)
        .align_items(Align::Center)
        .gap(16.0)
        .child(block(c, Some(56.0), 22.0))
        .child(div().flex_grow(1.0).child(block(c, None, 2.0)))
        .child(block(c, Some(56.0), 22.0));
    let d = div()
        .named("flight-card-loading")
        .aria_label("Loading")
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(12.0)
        .padding(16.0)
        .child(block(c, Some(180.0), 12.0))
        .child(times);
    if compact {
        d
    } else {
        d.child(block(c, Some(90.0), 20.0)).child(block(c, Some(220.0), 10.0))
    }
}

fn failed(k: Flight) -> Div {
    let Flight { c, data, latest, .. } = k;
    div()
        .named("flight-card-error")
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
                                .named("flight-card-retry")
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

fn empty(k: Flight) -> Div {
    let Flight { c, data, .. } = k;
    div()
        .named("flight-card-empty")
        .role(Role::Status)
        .display(Display::Flex)
        .gap(10.0)
        .padding(16.0)
        .child(
            icon(glyphs::plane())
                .size(15.0)
                .aria_hidden(true)
                .text_color(move || c.get().fg_muted),
        )
        .child(
            div()
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .gap(4.0)
                .child(text_bound(move || data.with(|p| p.labels.no_flights.clone())).font_weight(500))
                .child(
                    text_bound(move || data.with(|p| p.empty.clone().unwrap_or_default()))
                        .text_color(move || c.get().fg_muted),
                ),
        )
}

/// A square mark: solid at either end, hollow at a stop, amber when the stop is flagged.
fn mark(c: ChatcnHandle, solid: bool, amber: bool) -> Div {
    let tone = move || {
        if amber {
            c.get().status.amber.fg
        } else {
            c.get().fg_muted
        }
    };
    let d = div().size(7.0).flex_shrink(0.0).radius(1.0);
    if solid {
        d.background(move || c.get().fg)
    } else {
        d.border(1.0).border_color(tone).background(move || c.get().card)
    }
}

/// The route line: solid squares at either end, a hollow one per stop. Follows the page direction.
fn route(k: Flight, i: usize) -> impl IntoElement {
    let Flight { c, data, .. } = k;
    dynamic_view(
        move || {
            data.with(|p| {
                p.leg(i)
                    .map(|l| l.stops.iter().map(|s| p.stop_flag(s).is_some()).collect::<Vec<_>>())
                    .unwrap_or_default()
            })
        },
        move |flags: &Vec<bool>| {
            let line = move || {
                div()
                    .flex_grow(1.0)
                    .height(1.0)
                    .background(move || c.get().border_strong)
            };
            let mut d = div()
                .named("flight-card-route")
                .aria_hidden(true)
                .display(Display::Flex)
                .align_items(Align::Center)
                .width(pct(100.0))
                .child(mark(c, true, false));
            for amber in flags {
                d = d.child(line()).child(mark(c, false, *amber));
            }
            d.child(line()).child(mark(c, true, false)).into_element()
        },
    )
}

/// A time over its airport: "07:15" then "LIS Lisbon"; the arrival carries +1.
fn place(k: Flight, i: usize, arrival: bool) -> Div {
    let Flight { c, data, .. } = k;
    let with = move |f: fn(&FlightPlace) -> String| {
        move || {
            data.with(|p| {
                p.leg(i)
                    .map(|l| f(if arrival { &l.arrival } else { &l.departure }))
                    .unwrap_or_default()
            })
        }
    };
    div()
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .align_items(if arrival { Align::End } else { Align::Start })
        .flex_shrink(0.0)
        .child(
            div()
                .display(Display::Flex)
                .align_items(Align::Start)
                .gap(2.0)
                .child(
                    text_bound(with(|pl| pl.time.clone()))
                        .named(if arrival {
                            "flight-card-arrival"
                        } else {
                            "flight-card-departure"
                        })
                        .text_size(18.0)
                        .font_weight(500)
                        .tabular_nums(true),
                )
                .child(show(
                    move || arrival && data.with(|p| p.leg(i).is_some_and(|l| l.arrival.day_offset > 0)),
                    move || {
                        text_bound(with(|pl| format!("+{}", pl.day_offset)))
                            .named("flight-card-day-offset")
                            .text_size(10.0)
                            .text_color(move || c.get().fg_muted)
                    },
                )),
        )
        .child(
            div()
                .display(Display::Flex)
                .gap(4.0)
                .text_size(12.0)
                .child(
                    text_bound(with(|pl| pl.code.clone()))
                        .font_weight(600)
                        .text_color(move || c.get().fg_muted),
                )
                .child(
                    text_bound(with(|pl| pl.city.clone().unwrap_or_default()))
                        .line_clamp(1)
                        .text_color(move || c.get().fg_subtle),
                ),
        )
}

/// The times row: departure, the line with its duration and stops, arrival.
fn times(k: Flight, i: usize) -> Div {
    let Flight { c, data, .. } = k;
    div()
        .aria_hidden(true)
        .display(Display::Flex)
        .align_items(Align::Center)
        .gap(16.0)
        .child(place(k, i, false))
        .child(
            div()
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .align_items(Align::Center)
                .gap(4.0)
                .flex_grow(1.0)
                .min_width(60.0)
                .padding_x(16.0)
                .child(
                    text_bound(move || {
                        data.with(|p| {
                            p.leg(i)
                                .map(|l| FlightCardProps::duration_text(l.duration))
                                .unwrap_or_default()
                        })
                    })
                    .text_size(11.0)
                    .text_color(move || c.get().fg_muted),
                )
                .child(route(k, i))
                .child(
                    text_bound(move || data.with(|p| p.leg(i).map(|l| p.stops_text(l)).unwrap_or_default()))
                        .named("flight-card-stops")
                        .text_size(11.0)
                        .text_color(move || {
                            if data.with(|p| p.leg(i).is_some_and(|l| p.flagged(l))) {
                                c.get().status.amber.fg
                            } else {
                                c.get().fg_muted
                            }
                        }),
                ),
        )
        .child(place(k, i, true))
}

/// Details: each flight and each layover, the flagged ones saying why.
fn details(k: Flight, i: usize) -> Div {
    let Flight { c, data, .. } = k;
    let lines = move || {
        data.with(|p| {
            let Some(leg) = p.leg(i) else {
                return Vec::new();
            };
            let mut out: Vec<(String, bool)> = Vec::new();
            let flights = leg.segments.len().max(leg.stops.len().saturating_add(1));
            for n in 0..flights {
                if let Some(s) = leg.segments.get(n) {
                    let carrier = if s.carrier.is_empty() {
                        leg.carrier.clone()
                    } else {
                        s.carrier.clone()
                    };
                    let aircraft = s.aircraft.clone().map(|a| format!(" \u{b7} {a}")).unwrap_or_default();
                    out.push((
                        format!(
                            "{carrier} {} \u{b7} {} {} \u{2192} {} {} \u{b7} {}{aircraft}",
                            s.flight_number,
                            s.departure.code,
                            s.departure.time,
                            s.arrival.code,
                            s.arrival.time,
                            FlightCardProps::duration_text(s.duration)
                        ),
                        false,
                    ));
                }
                if let Some(stop) = leg.stops.get(n) {
                    let at = match &stop.city {
                        Some(city) => format!("{city} ({})", stop.code),
                        None => stop.code.clone(),
                    };
                    let flag = p.stop_flag(stop);
                    let why = flag.clone().map(|w| format!(" \u{b7} {w}")).unwrap_or_default();
                    out.push((
                        format!(
                            "{} {at} \u{b7} {}{why}",
                            p.labels.layover,
                            FlightCardProps::duration_text(stop.duration)
                        ),
                        flag.is_some(),
                    ));
                }
            }
            out
        })
    };
    let d = div()
        .named("flight-card-details")
        .role(Role::List)
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(6.0)
        .padding(10.0)
        .radius(move || c.get().radius.md)
        .background(move || c.get().inset)
        .text_size(12.0)
        .child(dynamic_view(lines, move |rows: &Vec<(String, bool)>| {
            div()
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .gap(6.0)
                .children(rows.iter().map(|(words, amber)| {
                    let amber = *amber;
                    div()
                        .named("flight-card-detail")
                        .role(Role::ListItem)
                        .display(Display::Flex)
                        .align_items(Align::Center)
                        .gap(6.0)
                        .text_color(move || {
                            if amber {
                                c.get().status.amber.fg
                            } else {
                                c.get().fg_muted
                            }
                        })
                        .child(show(
                            move || amber,
                            || icon(Icon::TriangleAlert).size(12.0).aria_hidden(true),
                        ))
                        .child(gui::text(words.clone()))
                }))
                .into_element()
        }));
    if motion::reduced() {
        d
    } else {
        d.animation(motion::fade_in(0.2))
    }
}

/// One leg: its carrier line with Details, the times row, and Details when open.
fn leg(k: Flight, i: usize) -> Div {
    let Flight { c, data, .. } = k;
    let open = Signal::new(false);
    let head = div()
        .display(Display::Flex)
        .align_items(Align::Center)
        .gap(6.0)
        .child(
            text_bound(move || data.with(|p| p.leg(i).map(|l| l.carrier.clone()).unwrap_or_default()))
                .named("flight-card-carrier")
                .aria_hidden(true)
                .font_weight(500),
        )
        .child(
            text_bound(move || {
                data.with(|p| {
                    p.leg(i)
                        .map(|l| {
                            let bits = [l.label.clone(), l.date.clone()]
                                .into_iter()
                                .flatten()
                                .collect::<Vec<_>>();
                            if bits.is_empty() {
                                String::new()
                            } else {
                                format!("\u{b7} {}", bits.join(", "))
                            }
                        })
                        .unwrap_or_default()
                })
            })
            .aria_hidden(true)
            .text_size(12.0)
            .text_color(move || c.get().fg_subtle),
        )
        .child(show(
            move || i == 0 && data.with(|p| p.badge.is_some()),
            move || {
                text_bound(move || data.with(|p| p.badge.clone().unwrap_or_default()))
                    .named("flight-card-badge")
                    .padding_x(6.0)
                    .radius(999.0)
                    .text_size(11.0)
                    .background(move || c.get().fill)
            },
        ))
        .child(div().flex_grow(1.0))
        .child(
            button(ButtonVariant::Ghost, ButtonSize::Xs)
                .named("flight-card-details-toggle")
                .aria_label(move || Some(data.with(|p| p.labels.details.clone())))
                .aria_expanded(move || Some(open.get()))
                .on_click(move |_| open.set(!open.get_untracked()))
                .child(text_bound(move || data.with(|p| p.labels.details.clone())))
                .child(dynamic_view(
                    move || open.get(),
                    |o: &bool| {
                        icon(if *o { Icon::ChevronUp } else { Icon::ChevronDown })
                            .size(12.0)
                            .into_element()
                    },
                ))
                .into_div()
                .text_color(move || c.get().fg_muted),
        );
    div()
        .named("flight-card-leg")
        .role(Role::Group)
        .aria_label(move || data.with(|p| p.leg(i).map(|l| p.leg_words(l))))
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(12.0)
        .padding(16.0)
        .when(i > 0, |d| d.border_top(1.0).border_color(move || c.get().border))
        .child(head)
        .child(times(k, i))
        .child(show(move || open.get(), move || details(k, i)))
}

/// Select: a toggle; selected swaps to a check and Selected.
fn select(k: Flight, size: ButtonSize) -> Div {
    let Flight { data, .. } = k;
    button(ButtonVariant::Default, size)
        .named("flight-card-select")
        .on_click(move |_| k.toggle())
        .child(dynamic_view(
            move || k.selected(),
            move |on: &bool| {
                let on = *on;
                let row = div()
                    .display(Display::Flex)
                    .align_items(Align::Center)
                    .gap(6.0)
                    .when(on, |d| d.child(icon(Icon::Check).size(13.0)))
                    .child(text_bound(move || {
                        data.with(|p| {
                            if on {
                                p.labels.selected.clone()
                            } else {
                                p.select_label.clone().unwrap_or_else(|| p.labels.select.clone())
                            }
                        })
                    }));
                if motion::reduced() {
                    row
                } else {
                    row.animation(motion::fade_in(motion::FAST))
                }
                .into_element()
            },
        ))
        .into_div()
        .aria_pressed(move || Some(if k.selected() { Toggled::True } else { Toggled::False }))
}

/// The fare line: cabin and fare, bags, seats left in amber.
fn fare(k: Flight) -> Div {
    let Flight { c, data, .. } = k;
    div()
        .named("flight-card-fare")
        .display(Display::Flex)
        .flex_wrap(true)
        .align_items(Align::Center)
        .gap(6.0)
        .text_size(12.0)
        .text_color(move || c.get().fg_muted)
        .child(text_bound(move || data.with(|p| p.fare_text().unwrap_or_default())))
        .child(show(
            move || data.with(|p| p.baggage.is_some()),
            move || {
                div()
                    .display(Display::Flex)
                    .align_items(Align::Center)
                    .gap(4.0)
                    .child(text_bound(move || {
                        if data.with(|p| p.fare_text().is_some()) {
                            "\u{b7}".to_owned()
                        } else {
                            String::new()
                        }
                    }))
                    .child(icon(glyphs::briefcase()).size(12.0).aria_hidden(true))
                    .child(text_bound(move || data.with(|p| p.baggage_text().unwrap_or_default())))
            },
        ))
        .child(show(
            move || data.with(|p| p.seats_left.is_some()),
            move || {
                text_bound(move || {
                    data.with(|p| format!("\u{b7} {} {}", p.seats_left.unwrap_or_default(), p.labels.seats_left))
                })
                .named("flight-card-seats")
                .text_color(move || c.get().status.amber.fg)
            },
        ))
}

fn price_text(data: Computed<FlightCardProps>) -> impl Fn() -> String + Copy + 'static {
    move || data.with(|p| p.price.map(|v| format_money(v, &p.currency)).unwrap_or_default())
}

fn full(k: Flight, n: usize) -> Div {
    let Flight { c, data, .. } = k;
    div()
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .children((0..n).map(move |i| leg(k, i)))
        .child(
            div()
                .display(Display::Flex)
                .align_items(Align::End)
                .justify_content(Justify::Between)
                .gap(12.0)
                .padding(16.0)
                .border_top(1.0)
                .border_color(move || c.get().border)
                .child(
                    div()
                        .display(Display::Flex)
                        .flex_direction(FlexDirection::Column)
                        .gap(4.0)
                        .min_width(0.0)
                        .child(
                            text_bound(price_text(data))
                                .named("flight-card-price")
                                .text_size(18.0)
                                .font_weight(600)
                                .tabular_nums(true),
                        )
                        .child(show(
                            move || data.with(|p| p.price_note.is_some()),
                            move || {
                                text_bound(move || data.with(|p| p.price_note.clone().unwrap_or_default()))
                                    .text_size(12.0)
                                    .text_color(move || c.get().fg_subtle)
                            },
                        ))
                        .child(fare(k)),
                )
                .child(select(k, ButtonSize::Default)),
        )
}

fn compact_row(k: Flight, n: usize) -> Div {
    let Flight { c, data, .. } = k;
    let line = move |i: usize| {
        div()
            .named("flight-card-leg")
            .role(Role::Group)
            .aria_label(move || data.with(|p| p.leg(i).map(|l| p.leg_words(l))))
            .display(Display::Flex)
            .align_items(Align::Center)
            .gap(10.0)
            .child(
                div()
                    .aria_hidden(true)
                    .display(Display::Flex)
                    .flex_direction(FlexDirection::Column)
                    .min_width(0.0)
                    .child(
                        text_bound(move || {
                            data.with(|p| {
                                p.leg(i)
                                    .map(|l| {
                                        let plus = if l.arrival.day_offset > 0 {
                                            format!(" +{}", l.arrival.day_offset)
                                        } else {
                                            String::new()
                                        };
                                        format!("{} \u{2013} {}{plus}", l.departure.time, l.arrival.time)
                                    })
                                    .unwrap_or_default()
                            })
                        })
                        .font_weight(500)
                        .tabular_nums(true),
                    )
                    .child(
                        text_bound(move || {
                            data.with(|p| {
                                p.leg(i)
                                    .map(|l| {
                                        format!("{} \u{b7} {}\u{2013}{}", l.carrier, l.departure.code, l.arrival.code)
                                    })
                                    .unwrap_or_default()
                            })
                        })
                        .text_size(12.0)
                        .line_clamp(1)
                        .text_color(move || c.get().fg_subtle),
                    ),
            )
            .child(div().flex_grow(1.0))
            .child(
                div()
                    .aria_hidden(true)
                    .display(Display::Flex)
                    .flex_direction(FlexDirection::Column)
                    .align_items(Align::End)
                    .text_size(12.0)
                    .child(text_bound(move || {
                        data.with(|p| {
                            p.leg(i)
                                .map(|l| FlightCardProps::duration_text(l.duration))
                                .unwrap_or_default()
                        })
                    }))
                    .child(
                        text_bound(move || data.with(|p| p.leg(i).map(|l| p.stops_text(l)).unwrap_or_default()))
                            .named("flight-card-stops")
                            .text_color(move || {
                                if data.with(|p| p.leg(i).is_some_and(|l| p.flagged(l))) {
                                    c.get().status.amber.fg
                                } else {
                                    c.get().fg_muted
                                }
                            }),
                    ),
            )
    };
    div()
        .named("flight-card-compact")
        .display(Display::Flex)
        .align_items(Align::Center)
        .gap(16.0)
        .padding(12.0)
        .child(
            div()
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .gap(8.0)
                .flex_grow(1.0)
                .min_width(0.0)
                .child(show(
                    move || data.with(|p| p.badge.is_some()),
                    move || {
                        div().display(Display::Flex).child(
                            text_bound(move || data.with(|p| p.badge.clone().unwrap_or_default()))
                                .named("flight-card-badge")
                                .padding_x(6.0)
                                .radius(999.0)
                                .text_size(11.0)
                                .background(move || c.get().fill),
                        )
                    },
                ))
                .children((0..n).map(line)),
        )
        .child(
            div()
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .align_items(Align::End)
                .gap(6.0)
                .flex_shrink(0.0)
                .child(
                    text_bound(price_text(data))
                        .named("flight-card-price")
                        .text_size(15.0)
                        .font_weight(600)
                        .tabular_nums(true),
                )
                .child(select(k, ButtonSize::Sm)),
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_leg_reads_as_one_sentence_and_short_or_overnight_stops_say_why() {
        let leg = FlightLeg::new(
            "TAP Air Portugal",
            FlightPlace::new("SFO", "21:30").city(Some("San Francisco".to_owned())),
            FlightPlace::new("LIS", "20:05")
                .city(Some("Lisbon".to_owned()))
                .day_offset(1),
            755,
        )
        .stops(vec![FlightStop::new("EWR", 50).city(Some("Newark".to_owned()))]);
        let p = FlightCardProps::new(vec![leg.clone()], 1184.0);
        assert_eq!(p.stops_text(&leg), "1 stop, EWR");
        assert_eq!(
            p.leg_words(&leg),
            "TAP Air Portugal, departs San Francisco SFO 21:30, arrives Lisbon LIS 20:05 next day, 12 hours 35 minutes, \
             1 stop, EWR, Layover in Newark 50 minutes, short connection"
        );
        assert_eq!(FlightCardProps::duration_text(1045), "17 h 25 min");
        let bags = p.baggage(Some(FlightBaggage {
            carry_on: 1,
            checked: 0,
        }));
        assert_eq!(bags.baggage_text().as_deref(), Some("Carry-on only"));
    }
}
