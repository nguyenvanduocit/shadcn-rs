//! Table booking: change the party and the times that cannot seat it step back and strike through instead of
//! disappearing. Each day carries three small ticks for how much is free for this party (amber when only a couple of
//! times remain, none when full); the time asked for is marked; times with few tables say how many are left; a day
//! with nothing for the party offers the waitlist. The button names the day, time and party; the confirmation gives
//! the reference.

use gui::component::{dynamic_view, once, show};
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Callback, Computed, Div, Element, Role, Signal, div, text_bound};
use primitives::{Keymap, Roving};
use shadcn::{ButtonSize, ButtonVariant, button};

use super::parts::{
    ActionReply, Answer, Latest, OnePress, Pending, col, done_line, error_line, failed, loading, radio, rise, row,
    short_day, stepper,
};
use crate::theme::{ChatcnHandle, use_chatcn};

/// The restaurant.
#[derive(Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub struct Restaurant {
    /// Its name.
    pub name: String,
    /// What it serves.
    pub cuisine: Option<String>,
    /// Where.
    pub area: Option<String>,
    /// Its price band: "€€".
    pub price: Option<String>,
}

impl Restaurant {
    /// `name`.
    #[must_use]
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            ..Self::default()
        }
    }

    setters!(cuisine: Option<String>, area: Option<String>, price: Option<String>);
}

/// A time a table can be booked.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct Slot {
    /// `HH:MM`.
    pub time: String,
    /// The largest party it seats.
    pub max_party: u32,
    /// Where: "Terrace".
    pub area: Option<String>,
    /// Tables left when few.
    pub left: Option<u32>,
}

impl Slot {
    /// `time` seating up to `max_party`.
    #[must_use]
    pub fn new(time: impl Into<String>, max_party: u32) -> Self {
        Self {
            time: time.into(),
            max_party,
            ..Self::default()
        }
    }

    setters!(area: Option<String>, left: Option<u32>);

    /// Whether it seats `party`.
    #[must_use]
    pub fn seats(&self, party: u32) -> bool {
        self.max_party >= party && self.left != Some(0)
    }
}

/// A day's times.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct BookingDay {
    /// The day, an ISO date.
    pub date: String,
    /// Its times.
    pub slots: Vec<Slot>,
    /// Closed that day.
    pub closed: bool,
}

impl BookingDay {
    /// `date` with `slots`.
    #[must_use]
    pub fn new(date: impl Into<String>, slots: Vec<Slot>) -> Self {
        Self {
            date: date.into(),
            slots,
            closed: false,
        }
    }

    setters!(closed: bool);

    /// How many times seat `party`.
    #[must_use]
    pub fn free_for(&self, party: u32) -> usize {
        if self.closed {
            0
        } else {
            self.slots.iter().filter(|s| s.seats(party)).count()
        }
    }
}

/// The pick.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct TableSelection {
    /// The day.
    pub date: String,
    /// The time.
    pub time: String,
}

impl TableSelection {
    /// `time` on `date`.
    #[must_use]
    pub fn new(date: impl Into<String>, time: impl Into<String>) -> Self {
        Self {
            date: date.into(),
            time: time.into(),
        }
    }
}

/// What Book sends.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct TableRequest {
    /// The day.
    pub date: String,
    /// The time.
    pub time: String,
    /// How many.
    pub party: u32,
}

/// Every string the card writes or announces.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct TableBookingLabels {
    /// "Party".
    pub party: String,
    /// "Days".
    pub days: String,
    /// "Times".
    pub times: String,
    /// "times free".
    pub times_free: String,
    /// "Closed".
    pub closed: String,
    /// "You asked for".
    pub requested: String,
    /// "left".
    pub left: String,
    /// "too small for".
    pub too_small: String,
    /// "Nothing for" (… 6 on this day).
    pub nothing_for: String,
    /// "on this day".
    pub on_this_day: String,
    /// "Join the waitlist".
    pub waitlist: String,
    /// "You're on the waitlist."
    pub waitlisted: String,
    /// "Book".
    pub book: String,
    /// "for".
    pub for_: String,
    /// "Booking…".
    pub booking: String,
    /// "Booked. Reference".
    pub booked: String,
    /// "Couldn't load the times".
    pub error_heading: String,
    /// "Try again".
    pub try_again: String,
}

impl Default for TableBookingLabels {
    fn default() -> Self {
        let s = |x: &str| x.to_owned();
        Self {
            party: s("Party"),
            days: s("Days"),
            times: s("Times"),
            times_free: s("times free"),
            closed: s("Closed"),
            requested: s("You asked for"),
            left: s("left"),
            too_small: s("too small for"),
            nothing_for: s("Nothing for"),
            on_this_day: s("on this day"),
            waitlist: s("Join the waitlist"),
            waitlisted: s("You're on the waitlist."),
            book: s("Book"),
            for_: s("for"),
            booking: s("Booking…"),
            booked: s("Booked. Reference"),
            error_heading: s("Couldn't load the times"),
            try_again: s("Try again"),
        }
    }
}

/// A table booking.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct TableBookingProps {
    /// The restaurant.
    pub restaurant: Restaurant,
    /// The days.
    pub days: Vec<BookingDay>,
    /// The party, controlled.
    pub party: Option<u32>,
    /// The party to start with. Default 2.
    pub default_party: u32,
    /// The party changed.
    pub on_party_change: Option<Callback<u32>>,
    /// The largest party. Default 8.
    pub max_party: u32,
    /// The pick, controlled.
    pub selection: Option<TableSelection>,
    /// The pick to start with.
    pub default_selection: Option<TableSelection>,
    /// The pick changed.
    pub on_selection_change: Option<Callback<TableSelection>>,
    /// The time asked for.
    pub requested: Option<String>,
    /// Deposit or no show rule over the button.
    pub policy: Option<String>,
    /// Book: answer with the reference.
    pub on_book: Option<Callback<(TableRequest, Answer<String>)>>,
    /// Join the waitlist for a day.
    pub on_waitlist: Option<Callback<(TableRequest, ActionReply)>>,
    /// A skeleton.
    pub loading: bool,
    /// Loading failed: what happened.
    pub error: Option<String>,
    /// Try again.
    pub on_retry: Option<Callback<()>>,
    /// Locks the card.
    pub disabled: bool,
    /// Every string.
    pub labels: TableBookingLabels,
}

impl Default for TableBookingProps {
    fn default() -> Self {
        Self {
            restaurant: Restaurant::default(),
            days: Vec::new(),
            party: None,
            default_party: 2,
            on_party_change: None,
            max_party: 8,
            selection: None,
            default_selection: None,
            on_selection_change: None,
            requested: None,
            policy: None,
            on_book: None,
            on_waitlist: None,
            loading: false,
            error: None,
            on_retry: None,
            disabled: false,
            labels: TableBookingLabels::default(),
        }
    }
}

impl TableBookingProps {
    /// A booking at `restaurant` over `days`.
    #[must_use]
    pub fn new(restaurant: Restaurant, days: Vec<BookingDay>) -> Self {
        Self {
            restaurant,
            days,
            ..Self::default()
        }
    }

    setters!(
        restaurant: Restaurant,
        days: Vec<BookingDay>,
        party: Option<u32>,
        default_party: u32,
        max_party: u32,
        selection: Option<TableSelection>,
        default_selection: Option<TableSelection>,
        requested: Option<String>,
        policy: Option<String>,
        loading: bool,
        error: Option<String>,
        disabled: bool,
        labels: TableBookingLabels,
    );

    /// The party calls `f`.
    #[must_use]
    pub fn on_party_change(mut self, f: impl Fn(u32) + 'static) -> Self {
        self.on_party_change = Some(Callback::new(f));
        self
    }

    /// The pick calls `f`.
    #[must_use]
    pub fn on_selection_change(mut self, f: impl Fn(TableSelection) + 'static) -> Self {
        self.on_selection_change = Some(Callback::new(f));
        self
    }

    /// Book calls `f` with the request and the answer (the reference).
    #[must_use]
    pub fn on_book(mut self, f: impl Fn(TableRequest, Answer<String>) + 'static) -> Self {
        self.on_book = Some(Callback::new(move |(r, a)| f(r, a)));
        self
    }

    /// The waitlist calls `f` with the day and party (time empty) and the reply.
    #[must_use]
    pub fn on_waitlist(mut self, f: impl Fn(TableRequest, ActionReply) + 'static) -> Self {
        self.on_waitlist = Some(Callback::new(move |(r, a)| f(r, a)));
        self
    }

    /// Retrying calls `f`.
    #[must_use]
    pub fn on_retry(mut self, f: impl Fn() + 'static) -> Self {
        self.on_retry = Some(Callback::new(move |()| f()));
        self
    }

    /// A day's ticks for `party`: how many of three to fill, and whether it is short.
    #[must_use]
    pub fn ticks(&self, date: &str, party: u32) -> (usize, bool) {
        let free = self
            .days
            .iter()
            .find(|d| d.date == date)
            .map_or(0, |d| d.free_for(party));
        match free {
            0 => (0, false),
            1 | 2 => (free, true),
            _ => (3, false),
        }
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
struct Booking {
    c: ChatcnHandle,
    data: Computed<TableBookingProps>,
    latest: Latest<TableBookingProps>,
    local_party: Signal<Option<u32>>,
    local: Signal<Option<TableSelection>>,
    day: Signal<Option<String>>,
    book: Signal<Pending>,
    book_attempts: Signal<u64>,
    reference: Signal<Option<String>>,
    wait: Signal<Pending>,
    wait_attempts: Signal<u64>,
    press: OnePress,
}

impl Booking {
    fn party(self) -> u32 {
        self.data
            .with(|p| p.party)
            .or_else(|| self.local_party.get())
            .unwrap_or_else(|| self.data.with(|p| p.default_party))
            .max(1)
    }

    fn set_party(self, n: u32) {
        if self.latest.now(|p| p.disabled) {
            return;
        }
        let n = n.clamp(1, self.latest.now(|p| p.max_party.max(1)));
        if self.latest.now(|p| p.party.is_none()) {
            self.local_party.set(Some(n));
        }
        if let Some(cb) = self.latest.now(|p| p.on_party_change.clone()) {
            let _ = cb.call(n);
        }
    }

    /// The pick, only while it still seats the party.
    fn selection(self) -> Option<TableSelection> {
        let party = self.party();
        self.data.with(|p| {
            let s = p
                .selection
                .clone()
                .or_else(|| self.local.get())
                .or_else(|| p.default_selection.clone())?;
            let day = p.days.iter().find(|d| d.date == s.date && !d.closed)?;
            day.slots
                .iter()
                .any(|x| x.time == s.time && x.seats(party))
                .then_some(s)
        })
    }

    /// The day shown: picked, else the selection's, else the first open day.
    fn day_shown(self) -> Option<String> {
        self.day.get().or_else(|| self.selection().map(|s| s.date)).or_else(|| {
            self.data
                .with(|p| p.days.iter().find(|d| !d.closed).map(|d| d.date.clone()))
        })
    }

    fn select(self, s: TableSelection) {
        if self.latest.now(|p| p.disabled) {
            return;
        }
        if self.latest.now(|p| p.selection.is_none()) {
            self.local.set(Some(s.clone()));
        }
        if let Some(cb) = self.latest.now(|p| p.on_selection_change.clone()) {
            let _ = cb.call(s);
        }
    }

    fn book_now(self) {
        if self.latest.now(|p| p.disabled) || matches!(self.book.get_untracked(), Pending::Busy(_)) {
            return;
        }
        let Some(sel) = gui::untrack(|| self.selection()) else {
            return;
        };
        let Some(cb) = self.latest.now(|p| p.on_book.clone()) else {
            return;
        };
        let request = TableRequest {
            date: sel.date,
            time: sel.time,
            party: gui::untrack(|| self.party()),
        };
        self.press.run(|| {
            let _ = cb.call((request, Answer::start(self.book, self.book_attempts, self.reference)));
        });
    }

    fn waitlist(self) {
        if self.latest.now(|p| p.disabled) || matches!(self.wait.get_untracked(), Pending::Busy(_)) {
            return;
        }
        let Some(date) = gui::untrack(|| self.day_shown()) else {
            return;
        };
        let Some(cb) = self.latest.now(|p| p.on_waitlist.clone()) else {
            return;
        };
        let request = TableRequest {
            date,
            time: String::new(),
            party: gui::untrack(|| self.party()),
        };
        let _ = cb.call((request, ActionReply::start(self.wait, self.wait_attempts)));
    }
}

/// A table booking showing `props` (a value, or a closure).
pub fn table_booking<M>(props: impl IntoValue<TableBookingProps, M>) -> Element {
    let props = props.into_value();
    once::component(move || {
        let c = use_chatcn();
        let latest = Latest::new(props.clone());
        let data = Computed::new(move || crate::read(&props));
        let book = Signal::new(Pending::Idle);
        let k = Booking {
            c,
            data,
            latest,
            local_party: Signal::new(None),
            local: Signal::new(None),
            day: Signal::new(None),
            book,
            book_attempts: Signal::new(0),
            reference: Signal::new(None),
            wait: Signal::new(Pending::Idle),
            wait_attempts: Signal::new(0),
            press: OnePress::new(move || book.get()),
        };
        col(14.0)
            .named("table-booking")
            .role(Role::Region)
            .aria_label(move || Some(data.with(|p| p.restaurant.name.clone())))
            .width(pct(100.0))
            .max_width(460.0)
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
                        text_bound(move || data.with(|p| p.restaurant.name.clone()))
                            .role(Role::Heading)
                            .aria_level(3_usize)
                            .font_weight(600),
                    )
                    .child(
                        text_bound(move || {
                            data.with(|p| {
                                let r = &p.restaurant;
                                [r.cuisine.clone(), r.area.clone(), r.price.clone()]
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
            .child(dynamic_view(
                move || data.with(TableBookingProps::state),
                move |s: &u8| match s {
                    2 => failed(
                        c,
                        "table-booking-error",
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
                    1 => loading(
                        c,
                        "table-booking-loading",
                        &[(Some(120.0), 28.0), (None, 56.0), (None, 72.0)],
                    )
                    .into_element(),
                    _ => col(14.0)
                        .child(party(k))
                        .child(days(k))
                        .child(times(k))
                        .child(footer(k))
                        .into_element(),
                },
            ))
    })
    .into_element()
}

fn party(k: Booking) -> Div {
    let Booking { c, data, .. } = k;
    row(10.0)
        .child(text_bound(move || data.with(|p| p.labels.party.clone())).font_weight(500))
        .child(stepper(
            c,
            "table-booking-party",
            move || data.with(|p| p.labels.party.clone()),
            move || k.party(),
            1,
            move || Some(data.with(|p| p.max_party.max(1))),
            false,
            move || data.with(|p| p.disabled),
            move |n| k.set_party(n),
        ))
}

fn days(k: Booking) -> impl IntoElement {
    let Booking { c, data, .. } = k;
    dynamic_view(
        move || data.with(|p| p.days.iter().map(|d| d.date.clone()).collect::<Vec<_>>()),
        move |dates: &Vec<String>| {
            let roving: Roving<String> = Roving::new(Keymap::RADIO_GROUP, primitives::use_direction(None));
            let mut group = row(6.0)
                .named("table-booking-days")
                .role(Role::RadioGroup)
                .aria_label(move || Some(data.with(|p| p.labels.days.clone())))
                .flex_wrap(true);
            for date in dates {
                let (d1, d2, d3, d4) = (date.clone(), date.clone(), date.clone(), date.clone());
                let closed = Computed::new(move || data.with(|p| p.days.iter().any(|d| d.date == d1 && d.closed)));
                let closed = move || closed.get();
                let on = move || k.day_shown().as_deref() == Some(d2.as_str());
                let on2 = on.clone();
                let label = move || {
                    let party = k.party();
                    data.with(|p| {
                        let day = p.days.iter().find(|d| d.date == d3);
                        let free = day.map_or(0, |d| d.free_for(party));
                        if day.is_some_and(|d| d.closed) {
                            format!("{}, {}", short_day(&d3), p.labels.closed)
                        } else {
                            format!("{}, {free} {}", short_day(&d3), p.labels.times_free)
                        }
                    })
                };
                let ticks = move || k.party();
                let d5 = d4.clone();
                let mut ticks_row = row(2.0).aria_hidden(true);
                for t in 0..3_usize {
                    let d = d5.clone();
                    ticks_row = ticks_row.child(div().width(10.0).height(3.0).radius(999.0).background(move || {
                        let (n, short) = data.with(|p| p.ticks(&d, ticks()));
                        if t >= n {
                            c.get().border
                        } else if short {
                            c.get().status.amber.fg
                        } else {
                            c.get().fg
                        }
                    }));
                }
                group = group.child(
                    radio(
                        c,
                        roving,
                        date.clone(),
                        on,
                        move || !closed() && !data.with(|p| p.disabled),
                        label,
                        move |v| {
                            k.day.set(Some(v));
                        },
                    )
                    .named("table-booking-day")
                    .display(Display::Flex)
                    .flex_direction(FlexDirection::Column)
                    .align_items(Align::Center)
                    .gap(4.0)
                    .padding_x(10.0)
                    .padding_y(6.0)
                    .radius(move || c.get().radius.md)
                    .border(1.0)
                    .border_color(move || if on2() { c.get().fg } else { c.get().border })
                    .opacity(move || if closed() { 0.5 } else { 1.0 })
                    .child(gui::text(short_day(&d4)).text_size(12.0).aria_hidden(true))
                    .child(ticks_row),
                );
            }
            group.into_element()
        },
    )
}

fn times(k: Booking) -> impl IntoElement {
    let Booking { c, data, .. } = k;
    dynamic_view(
        move || k.day_shown(),
        move |day: &Option<String>| {
            let Some(date) = day.clone() else {
                return div().into_element();
            };
            let d0 = date.clone();
            let slots = move || {
                data.with(|p| {
                    p.days
                        .iter()
                        .find(|d| d.date == d0)
                        .map(|d| d.slots.iter().map(|s| s.time.clone()).collect::<Vec<_>>())
                })
                .unwrap_or_default()
            };
            let d1 = date.clone();
            let full = move || {
                data.with(|p| {
                    p.days
                        .iter()
                        .find(|d| d.date == d1)
                        .is_none_or(|d| d.free_for(k.party()) == 0)
                })
            };
            col(8.0)
                .animation(rise())
                .child(show(
                    move || data.with(|p| p.requested.is_some()),
                    move || {
                        text_bound(move || {
                            data.with(|p| format!("{} {}", p.labels.requested, p.requested.clone().unwrap_or_default()))
                        })
                        .named("table-booking-requested")
                        .text_size(12.0)
                        .text_color(move || c.get().fg_muted)
                    },
                ))
                .child(dynamic_view(slots, move |times: &Vec<String>| {
                    let roving: Roving<String> = Roving::new(Keymap::RADIO_GROUP, primitives::use_direction(None));
                    let mut group = row(6.0)
                        .named("table-booking-times")
                        .role(Role::RadioGroup)
                        .aria_label(move || Some(data.with(|p| p.labels.times.clone())))
                        .flex_wrap(true);
                    for time in times {
                        let (da, db, dc) = (date.clone(), date.clone(), date.clone());
                        let (t1, t2, t3, t4) = (time.clone(), time.clone(), time.clone(), time.clone());
                        let slot = Computed::new(move || {
                            data.with(|p| {
                                p.days
                                    .iter()
                                    .find(|d| d.date == da)
                                    .and_then(|d| d.slots.iter().find(|s| s.time == t1).cloned())
                                    .unwrap_or_default()
                            })
                        });
                        let slot = move || slot.get();
                        let fits = move || slot().seats(k.party());
                        let on = Computed::new(move || k.selection().is_some_and(|s| s.date == db && s.time == t2));
                        let on = move || on.get();
                        let on2 = on;
                        let asked = move || data.with(|p| p.requested.as_deref() == Some(t3.as_str()));
                        let label = move || {
                            let s = slot();
                            let party = k.party();
                            data.with(|p| {
                                let mut w = s.time.clone();
                                if let Some(a) = &s.area {
                                    w = format!("{w}, {a}");
                                }
                                if !s.seats(party) {
                                    w = format!("{w}, {} {party}", p.labels.too_small);
                                } else if let Some(n) = s.left.filter(|n| *n <= 2) {
                                    w = format!("{w}, {n} {}", p.labels.left);
                                }
                                if p.requested.as_deref() == Some(s.time.as_str()) {
                                    w = format!("{w}, {}", p.labels.requested);
                                }
                                w
                            })
                        };
                        group = group.child(
                            radio(
                                c,
                                roving,
                                t4,
                                on,
                                move || fits() && !data.with(|p| p.disabled),
                                label,
                                move |v| {
                                    k.select(TableSelection::new(dc.clone(), v));
                                },
                            )
                            .named("table-booking-time")
                            .position(Position::Relative)
                            .display(Display::Flex)
                            .flex_direction(FlexDirection::Column)
                            .align_items(Align::Center)
                            .padding_x(10.0)
                            .padding_y(6.0)
                            .radius(move || c.get().radius.md)
                            .border(1.0)
                            .border_color(move || if on2() { c.get().fg } else { c.get().border })
                            .background(move || if on2() { c.get().fg } else { c.get().card })
                            .text_color(move || {
                                if on2() {
                                    c.get().card
                                } else if fits() {
                                    c.get().fg
                                } else {
                                    c.get().fg_subtle
                                }
                            })
                            .opacity(move || if fits() { 1.0 } else { 0.6 })
                            .child(
                                text_bound(move || slot().time)
                                    .aria_hidden(true)
                                    .tabular_nums(true)
                                    .line_through(move || !fits()),
                            )
                            .child(
                                text_bound(move || {
                                    data.with(|p| {
                                        slot()
                                            .left
                                            .filter(|n| *n <= 2 && fits())
                                            .map(|n| format!("{n} {}", p.labels.left))
                                            .unwrap_or_default()
                                    })
                                })
                                .aria_hidden(true)
                                .text_size(10.0)
                                .text_color(move || c.get().status.amber.fg),
                            )
                            .child(show(asked, move || {
                                div()
                                    .aria_hidden(true)
                                    .position(Position::Absolute)
                                    .top(3.0)
                                    .right(3.0)
                                    .size(5.0)
                                    .radius(999.0)
                                    .background(move || c.get().accent)
                            })),
                        );
                    }
                    group.into_element()
                }))
                .child(show(full, move || {
                    col(6.0)
                        .named("table-booking-full")
                        .child(
                            text_bound(move || {
                                data.with(|p| {
                                    format!("{} {} {}", p.labels.nothing_for, k.party(), p.labels.on_this_day)
                                })
                            })
                            .role(Role::Status)
                            .text_color(move || c.get().fg_muted),
                        )
                        .child(show(
                            move || data.with(|p| p.on_waitlist.is_some()),
                            move || {
                                button(ButtonVariant::Outline, ButtonSize::Sm)
                                    .named("table-booking-waitlist")
                                    .disabled(move || {
                                        data.with(|p| p.disabled)
                                            || !matches!(k.wait.get(), Pending::Idle | Pending::Failed(_))
                                    })
                                    .on_click(move |_| k.waitlist())
                                    .child(text_bound(move || data.with(|p| p.labels.waitlist.clone())))
                                    .into_div()
                            },
                        ))
                        .child(show(
                            move || matches!(k.wait.get(), Pending::Done(_)),
                            move || {
                                done_line(c, "table-booking-waitlisted", move || {
                                    data.with(|p| p.labels.waitlisted.clone())
                                })
                            },
                        ))
                }))
                .into_element()
        },
    )
}

fn footer(k: Booking) -> Div {
    let Booking { c, data, .. } = k;
    let busy = move || matches!(k.book.get(), Pending::Busy(_));
    col(8.0)
        .child(show(
            move || data.with(|p| p.policy.is_some()),
            move || {
                text_bound(move || data.with(|p| p.policy.clone().unwrap_or_default()))
                    .text_size(12.0)
                    .text_color(move || c.get().fg_muted)
            },
        ))
        .child(show(
            move || data.with(|p| p.on_book.is_some()),
            move || {
                button(ButtonVariant::Default, ButtonSize::Default)
                    .named("table-booking-book")
                    .disabled(move || {
                        busy()
                            || data.with(|p| p.disabled)
                            || k.selection().is_none()
                            || matches!(k.book.get(), Pending::Done(_))
                    })
                    .on_click(move |_| k.book_now())
                    .child(show(busy, || shadcn::spinner().size(14.0)))
                    .child(text_bound(move || {
                        data.with(|p| {
                            if busy() {
                                return p.labels.booking.clone();
                            }
                            match k.selection() {
                                Some(s) => format!(
                                    "{} {}, {} {} {}",
                                    p.labels.book,
                                    short_day(&s.date),
                                    s.time,
                                    p.labels.for_,
                                    k.party()
                                ),
                                None => p.labels.book.clone(),
                            }
                        })
                    }))
                    .into_div()
                    .width(pct(100.0))
            },
        ))
        .child(show(
            move || matches!(k.book.get(), Pending::Done(_)),
            move || {
                done_line(c, "table-booking-booked", move || {
                    data.with(|p| {
                        format!("{} {}", p.labels.booked, k.reference.get().unwrap_or_default())
                            .trim()
                            .to_owned()
                    })
                })
            },
        ))
        .child(show(
            move || matches!(k.book.get(), Pending::Failed(_)) || matches!(k.wait.get(), Pending::Failed(_)),
            move || {
                error_line(c, "table-booking-book-error", move || {
                    match (k.book.get(), k.wait.get()) {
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

    #[test]
    fn ticks_count_the_times_that_seat_the_party() {
        let p = TableBookingProps::new(
            Restaurant::new("Casa Loureiro"),
            vec![
                BookingDay::new(
                    "2026-11-19",
                    vec![
                        Slot::new("19:00", 6),
                        Slot::new("19:30", 4),
                        Slot::new("20:00", 2),
                        Slot::new("21:00", 4).left(Some(0)),
                    ],
                ),
                BookingDay::new("2026-11-20", vec![]).closed(true),
            ],
        );
        assert_eq!(p.ticks("2026-11-19", 2), (3, false));
        assert_eq!(p.ticks("2026-11-19", 4), (2, true));
        assert_eq!(p.ticks("2026-11-19", 8), (0, false));
        assert_eq!(p.ticks("2026-11-20", 2), (0, false));
    }
}
