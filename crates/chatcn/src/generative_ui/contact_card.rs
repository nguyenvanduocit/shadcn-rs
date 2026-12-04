//! Contact card: a person or a business the agent found. A person shows their local time and how far it is from
//! yours; a business shows whether it is open now, worked out from its hours in its own zone (hours past midnight
//! included). Every value copies.

use std::rc::Rc;
use std::time::{Duration, SystemTime};

use gui::clock::{self, TimerId};
use gui::component::{dynamic_view, each, once, show};
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{
    AriaCurrent, Callback, Computed, Div, Element, Icon, ImageSource, Role, Scope, Signal, div, icon, image, text_bound,
};
use shadcn::{ButtonSize, ButtonVariant, button};

use super::glyphs;
use super::parts::{block, compact_count};
use crate::agents::parts::{Latest, Pic};
use crate::composer::ScheduleZone;
use crate::composer::zone::{DAY, seconds_of, weekday};
use crate::hooks::copy::{Copier, use_copy};
use crate::motion;
use crate::theme::{ChatcnHandle, use_chatcn};

/// A person or a business.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum ContactKind {
    /// A person: local time and the offset from yours.
    #[default]
    Person,
    /// A business: open now, from its hours.
    Business,
}

/// The whole card, or one row.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum ContactLayout {
    /// The card.
    #[default]
    Full,
    /// One row with icon actions.
    Compact,
}

/// A text link (no brand marks).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ContactLink {
    /// "Website".
    pub label: String,
    /// Where it goes.
    pub href: String,
}

impl ContactLink {
    /// `label` linking to `href`.
    #[must_use]
    pub fn new(label: impl Into<String>, href: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            href: href.into(),
        }
    }
}

/// One day's opening, in the business's zone, 24 hour times. A close at or before the open runs past midnight.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ContactHours {
    /// 0 is Sunday.
    pub day: u8,
    /// "08:00".
    pub open: String,
    /// "19:00"; "02:00" after an evening open runs into the next day.
    pub close: String,
}

impl ContactHours {
    /// `day` from `open` to `close`.
    #[must_use]
    pub fn new(day: u8, open: impl Into<String>, close: impl Into<String>) -> Self {
        Self {
            day,
            open: open.into(),
            close: close.into(),
        }
    }
}

/// Every string the card writes, for translation.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct ContactCardLabels {
    /// "local time".
    pub local_time: String,
    /// "behind" (their clock is behind yours).
    pub behind: String,
    /// "ahead".
    pub ahead: String,
    /// "same time as you".
    pub same_time: String,
    /// "Open now".
    pub open_now: String,
    /// "Closes soon".
    pub closes_soon: String,
    /// "Closed".
    pub closed: String,
    /// "until".
    pub until: String,
    /// "opens".
    pub opens: String,
    /// "Hours".
    pub hours: String,
    /// Day names from Sunday.
    pub days: [String; 7],
    /// "Email", "Phone", "Address", "Links": the rows' names.
    pub email: String,
    /// "Phone".
    pub phone: String,
    /// "Address".
    pub address: String,
    /// "Links".
    pub links: String,
    /// "Call".
    pub call: String,
    /// "Copy".
    pub copy: String,
    /// "Copied".
    pub copied: String,
    /// "Contact unavailable".
    pub unavailable: String,
    /// "Try again".
    pub try_again: String,
    /// "No contact found".
    pub not_found: String,
}

impl Default for ContactCardLabels {
    fn default() -> Self {
        let s = |x: &str| x.to_owned();
        Self {
            local_time: s("local time"),
            behind: s("behind"),
            ahead: s("ahead"),
            same_time: s("same time as you"),
            open_now: s("Open now"),
            closes_soon: s("Closes soon"),
            closed: s("Closed"),
            until: s("until"),
            opens: s("opens"),
            hours: s("Hours"),
            days: ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"].map(s),
            email: s("Email"),
            phone: s("Phone"),
            address: s("Address"),
            links: s("Links"),
            call: s("Call"),
            copy: s("Copy"),
            copied: s("Copied"),
            unavailable: s("Contact unavailable"),
            try_again: s("Try again"),
            not_found: s("No contact found"),
        }
    }
}

/// A contact.
#[derive(Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub struct ContactCardProps {
    /// Person or business.
    pub kind: ContactKind,
    /// The name; without one the card shows the empty state.
    pub name: String,
    /// A photo; initials when there is none.
    pub avatar: Option<ImageSource>,
    /// "she/her".
    pub pronouns: Option<String>,
    /// A person's job.
    pub job_title: Option<String>,
    /// A business's category.
    pub category: Option<String>,
    /// The company, or the neighbourhood.
    pub company: Option<String>,
    /// Email address.
    pub email: Option<String>,
    /// Phone number, kept left to right.
    pub phone: Option<String>,
    /// Text links.
    pub links: Vec<ContactLink>,
    /// Their zone: local time for a person, the open state for a business.
    pub time_zone: Option<ScheduleZone>,
    /// Your zone, for how far their clock is from yours. UTC when not given.
    pub my_time_zone: Option<ScheduleZone>,
    /// Street address.
    pub address: Option<String>,
    /// Where the address links (a map).
    pub address_href: Option<String>,
    /// Opening hours; missing days are closed.
    pub hours: Vec<ContactHours>,
    /// A business's rating out of five.
    pub rating: Option<f64>,
    /// How many reviews.
    pub review_count: Option<u64>,
    /// A pinned clock (previews, tests); gui's wall clock when not given.
    pub now: Option<SystemTime>,
    /// Called before the mailto link opens.
    pub on_email: Option<Callback<()>>,
    /// Called before the tel link opens.
    pub on_call: Option<Callback<()>>,
    /// Opens a link (mailto, tel, http).
    pub on_open_url: Option<Callback<String>>,
    /// Full or one row.
    pub layout: ContactLayout,
    /// A skeleton in the final shape.
    pub loading: bool,
    /// The lookup failed: what happened and what to do.
    pub error: Option<String>,
    /// Try the lookup again.
    pub on_retry: Option<Callback<()>>,
    /// What the empty state says.
    pub empty: Option<String>,
    /// Every string, for translation.
    pub labels: ContactCardLabels,
}

impl ContactCardProps {
    /// A person called `name`.
    #[must_use]
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            ..Self::default()
        }
    }

    setters!(
        kind: ContactKind,
        name: String,
        avatar: Option<ImageSource>,
        pronouns: Option<String>,
        job_title: Option<String>,
        category: Option<String>,
        company: Option<String>,
        email: Option<String>,
        phone: Option<String>,
        links: Vec<ContactLink>,
        time_zone: Option<ScheduleZone>,
        my_time_zone: Option<ScheduleZone>,
        address: Option<String>,
        address_href: Option<String>,
        hours: Vec<ContactHours>,
        rating: Option<f64>,
        review_count: Option<u64>,
        now: Option<SystemTime>,
        layout: ContactLayout,
        loading: bool,
        error: Option<String>,
        empty: Option<String>,
        labels: ContactCardLabels,
    );

    /// Called before the mailto link opens.
    #[must_use]
    pub fn on_email(mut self, f: impl Fn() + 'static) -> Self {
        self.on_email = Some(Callback::new(move |()| f()));
        self
    }

    /// Called before the tel link opens.
    #[must_use]
    pub fn on_call(mut self, f: impl Fn() + 'static) -> Self {
        self.on_call = Some(Callback::new(move |()| f()));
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

    /// Up to two initials: "AN".
    #[must_use]
    pub fn initials(&self) -> String {
        self.name
            .split_whitespace()
            .filter_map(|w| w.chars().find(|c| c.is_alphanumeric()))
            .take(2)
            .flat_map(char::to_uppercase)
            .collect()
    }

    /// The line under the name: job and company, or category and company.
    #[must_use]
    pub fn role_line(&self) -> String {
        let first = match self.kind {
            ContactKind::Person => self.job_title.clone(),
            ContactKind::Business => self.category.clone(),
        };
        first
            .into_iter()
            .chain(self.company.clone())
            .collect::<Vec<_>>()
            .join(" \u{b7} ")
    }

    /// Their local time at `now`: "4:42 PM".
    #[must_use]
    pub fn local_time(&self, now: SystemTime) -> Option<String> {
        let zone = self.time_zone.as_ref()?;
        let local = zone.local_seconds(seconds_of(now));
        Some(clock_text(local.rem_euclid(DAY)))
    }

    /// How far their clock is from yours at `now`: "6 h behind", "5 h 30 min ahead", "same time as you".
    #[must_use]
    pub fn offset_words(&self, now: SystemTime) -> Option<String> {
        let theirs = self.time_zone.as_ref()?;
        let mine = self.my_time_zone.clone().unwrap_or_default();
        let at = seconds_of(now);
        let diff = theirs.offset_at(at).saturating_sub(mine.offset_at(at));
        let l = &self.labels;
        if diff == 0 {
            return Some(l.same_time.clone());
        }
        let (h, m) = (diff.unsigned_abs() / 60, diff.unsigned_abs() % 60);
        let span = match (h, m) {
            (0, m) => format!("{m} min"),
            (h, 0) => format!("{h} h"),
            (h, m) => format!("{h} h {m} min"),
        };
        Some(format!("{span} {}", if diff < 0 { &l.behind } else { &l.ahead }))
    }

    /// Whether the business is open at `now`, from its hours in its zone.
    #[must_use]
    pub fn open_state(&self, now: SystemTime) -> Option<OpenState> {
        if self.kind != ContactKind::Business || self.hours.is_empty() {
            return None;
        }
        let zone = self.time_zone.clone().unwrap_or_default();
        let local = zone.local_seconds(seconds_of(now));
        let day = local.div_euclid(DAY);
        let minute = local.rem_euclid(DAY) / 60;
        // Open spans as (start, end) minutes from the start of today, for yesterday through a week ahead.
        let mut spans: Vec<(i64, i64)> = Vec::new();
        for offset in -1..8_i64 {
            let wd = weekday(day.saturating_add(offset));
            for h in self.hours.iter().filter(|h| u32::from(h.day) == wd) {
                let (Some(o), Some(c)) = (minutes(&h.open), minutes(&h.close)) else {
                    continue;
                };
                let base = offset.saturating_mul(1440);
                let end = if c <= o { c.saturating_add(1440) } else { c };
                spans.push((base.saturating_add(o), base.saturating_add(end)));
            }
        }
        spans.sort_unstable();
        if let Some(&(_, end)) = spans.iter().find(|(s, e)| (*s..*e).contains(&minute)) {
            let until = clock_24(end.rem_euclid(1440));
            return Some(if end.saturating_sub(minute) <= 60 {
                OpenState::ClosingSoon { until }
            } else {
                OpenState::Open { until }
            });
        }
        let next = spans.iter().find(|(s, _)| *s > minute).map(|&(s, _)| {
            let d = s.div_euclid(1440);
            let at = clock_24(s.rem_euclid(1440));
            if d == 0 {
                at
            } else {
                let wd = weekday(day.saturating_add(d));
                let name = usize::try_from(wd)
                    .ok()
                    .and_then(|i| self.labels.days.get(i))
                    .cloned()
                    .unwrap_or_default();
                format!("{name} {at}")
            }
        });
        Some(OpenState::Closed { next })
    }

    /// The text the footer's Copy puts on the clipboard: every value, one per line.
    #[must_use]
    pub fn copy_text(&self) -> String {
        let mut out = vec![self.name.clone()];
        let role = self.role_line();
        if !role.is_empty() {
            out.push(role);
        }
        out.extend(self.email.clone());
        out.extend(self.phone.clone());
        out.extend(self.address.clone());
        out.extend(self.links.iter().map(|l| format!("{}: {}", l.label, l.href)));
        out.join("\n")
    }

    fn state(&self) -> u8 {
        if self.error.is_some() {
            3
        } else if self.loading {
            2
        } else if self.name.trim().is_empty() {
            1
        } else {
            0
        }
    }
}

/// A business's open state.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum OpenState {
    /// Open, until a time more than an hour away.
    Open {
        /// "19:00".
        until: String,
    },
    /// Open, closing within the hour.
    ClosingSoon {
        /// "19:00".
        until: String,
    },
    /// Closed, with the next opening when there is one this week.
    Closed {
        /// "08:00" today, or "Mon 08:00".
        next: Option<String>,
    },
}

/// "08:30" as minutes since midnight.
fn minutes(t: &str) -> Option<i64> {
    let (h, m) = t.trim().split_once(':')?;
    let (h, m) = (h.parse::<i64>().ok()?, m.parse::<i64>().ok()?);
    ((0..=24).contains(&h) && (0..60).contains(&m)).then(|| h.saturating_mul(60).saturating_add(m))
}

fn clock_24(minute: i64) -> String {
    format!("{:02}:{:02}", minute / 60, minute % 60)
}

/// Seconds into the day as "4:42 PM".
fn clock_text(seconds: i64) -> String {
    let (h, m) = (seconds / 3600, (seconds % 3600) / 60);
    let (h12, half) = match h {
        0 => (12, "AM"),
        1..=11 => (h, "AM"),
        12 => (12, "PM"),
        _ => (h.saturating_sub(12), "PM"),
    };
    format!("{h12}:{m:02} {half}")
}

/// A minute tick aligned to the wall clock's minutes while `active()`; tracked.
fn use_minute(active: impl Fn() -> bool + 'static) -> Signal<u64> {
    let scope = Scope::new();
    let tick = scope.run(|| Signal::new(0_u64));
    let timer: Signal<Option<TimerId>> = scope.run(|| Signal::new(None));
    fn arm(scope: Scope, tick: Signal<u64>, timer: Signal<Option<TimerId>>) {
        if let Some(t) = timer.get_untracked() {
            clock::cancel(t);
        }
        let into = u64::try_from(seconds_of(clock::wall_time()).rem_euclid(60)).unwrap_or(0);
        let wait = Duration::from_secs(60_u64.saturating_sub(into).max(1));
        let t = scope.run(|| {
            clock::after(wait, move || {
                if scope.is_alive() && tick.is_alive() {
                    tick.set(tick.get_untracked().wrapping_add(1));
                    arm(scope, tick, timer);
                }
            })
        });
        timer.set(Some(t));
    }
    let active = Rc::new(active);
    if gui::untrack(|| active()) {
        arm(scope, tick, timer);
    }
    gui::watch(
        move || active(),
        move |on, _| {
            if *on {
                tick.set(tick.get_untracked().wrapping_add(1));
                arm(scope, tick, timer);
            } else if let Some(t) = timer.get_untracked() {
                clock::cancel(t);
                timer.set(None);
            }
        },
    );
    tick
}

/// A contact card showing `props` (a value, or a closure).
pub fn contact_card<M>(props: impl IntoValue<ContactCardProps, M>) -> Element {
    let props = props.into_value();
    once::component(move || {
        let c = use_chatcn();
        let latest = Latest::new(props.clone());
        let data = Computed::new(move || crate::read(&props));
        // The clock: pinned, or the wall clock read again on each minute while a zone is shown.
        let tick = use_minute(move || data.with(|p| p.now.is_none() && p.time_zone.is_some()));
        let now = Computed::new(move || {
            tick.get();
            data.with(|p| p.now).unwrap_or_else(clock::wall_time)
        });
        let ctx = Card { c, data, latest, now };
        let compact = move || data.with(|p| p.layout == ContactLayout::Compact);
        div()
            .named("contact-card")
            .aria_label(move || data.with(|p| (!p.name.is_empty()).then(|| p.name.clone())))
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .width(pct(100.0))
            .max_width(move || if compact() { 480.0 } else { 460.0 })
            .radius(move || c.get().radius.xl)
            .border(1.0)
            .border_color(move || c.get().border)
            .background(move || c.get().card)
            .text_color(move || c.get().fg)
            .text_size(13.0)
            .child(dynamic_view(
                move || (data.with(ContactCardProps::state), compact()),
                move |k: &(u8, bool)| match *k {
                    (3, _) => failed(ctx).into_element(),
                    (2, compact) => skeleton(c, compact).into_element(),
                    (1, _) => empty(ctx).into_element(),
                    (_, true) => compact_row(ctx).into_element(),
                    _ => full(ctx).into_element(),
                },
            ))
    })
    .into_element()
}

/// What the card's parts share.
#[derive(Clone, Copy)]
struct Card {
    c: ChatcnHandle,
    data: Computed<ContactCardProps>,
    latest: Latest<ContactCardProps>,
    now: Computed<SystemTime>,
}

impl Card {
    fn labels<R>(self, f: impl FnOnce(&ContactCardLabels) -> R) -> R {
        self.data.with(|p| f(&p.labels))
    }

    fn open(self, url: String) {
        if let Some(cb) = self.latest.now(|p| p.on_open_url.clone()) {
            let _ = cb.call(url);
        }
    }

    fn email(self) {
        if let Some(cb) = self.latest.now(|p| p.on_email.clone()) {
            let _ = cb.call(());
        }
        if let Some(e) = self.latest.now(|p| p.email.clone()) {
            self.open(format!("mailto:{e}"));
        }
    }

    fn call(self) {
        if let Some(cb) = self.latest.now(|p| p.on_call.clone()) {
            let _ = cb.call(());
        }
        if let Some(n) = self.latest.now(|p| p.phone.clone()) {
            let digits: String = n.chars().filter(|ch| ch.is_ascii_digit() || *ch == '+').collect();
            self.open(format!("tel:{digits}"));
        }
    }
}

fn skeleton(c: ChatcnHandle, compact: bool) -> Div {
    let head = div()
        .display(Display::Flex)
        .gap(12.0)
        .align_items(Align::Center)
        .child(
            block(
                c,
                Some(if compact { 36.0 } else { 48.0 }),
                if compact { 36.0 } else { 48.0 },
            )
            .radius(999.0),
        )
        .child(
            div()
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .gap(8.0)
                .child(block(c, Some(140.0), 12.0))
                .child(block(c, Some(220.0), 10.0)),
        );
    let d = div()
        .named("contact-card-loading")
        .aria_label("Loading")
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(14.0)
        .padding(16.0)
        .child(head);
    if compact {
        return d.padding(12.0);
    }
    (0..3).fold(d, |d, i| {
        d.child(
            div()
                .display(Display::Flex)
                .gap(12.0)
                .align_items(Align::Center)
                .child(block(c, Some(16.0), 16.0).radius(999.0))
                .child(block(
                    c,
                    Some([200.0, 160.0, 130.0].get(i).copied().unwrap_or(150.0)),
                    10.0,
                )),
        )
    })
}

fn failed(k: Card) -> Div {
    let Card { c, data, latest, .. } = k;
    div()
        .named("contact-card-error")
        .role(Role::Alert)
        .display(Display::Flex)
        .gap(10.0)
        .padding(16.0)
        .child(
            icon(Icon::CircleAlert)
                .size(15.0)
                .aria_hidden(true)
                .text_color(move || c.get().status.red.fg),
        )
        .child(
            div()
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .gap(6.0)
                .child(text_bound(move || k.labels(|l| l.unavailable.clone())).font_weight(500))
                .child(
                    text_bound(move || data.with(|p| p.error.clone().unwrap_or_default()))
                        .text_color(move || c.get().fg_muted),
                )
                .child(show(
                    move || data.with(|p| p.on_retry.is_some()),
                    move || {
                        div().display(Display::Flex).child(
                            button(ButtonVariant::Outline, ButtonSize::Sm)
                                .named("contact-card-retry")
                                .on_click(move |_| {
                                    if let Some(cb) = latest.now(|p| p.on_retry.clone()) {
                                        let _ = cb.call(());
                                    }
                                })
                                .child(icon(Icon::RotateCcw).size(13.0))
                                .child(text_bound(move || k.labels(|l| l.try_again.clone())))
                                .into_div(),
                        )
                    },
                )),
        )
}

fn empty(k: Card) -> Div {
    let Card { c, data, .. } = k;
    div()
        .named("contact-card-empty")
        .role(Role::Status)
        .display(Display::Flex)
        .gap(10.0)
        .padding(16.0)
        .child(
            icon(Icon::UserRoundX)
                .size(15.0)
                .aria_hidden(true)
                .text_color(move || c.get().fg_muted),
        )
        .child(
            div()
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .gap(4.0)
                .child(text_bound(move || k.labels(|l| l.not_found.clone())).font_weight(500))
                .child(
                    text_bound(move || data.with(|p| p.empty.clone().unwrap_or_default()))
                        .text_color(move || c.get().fg_muted),
                ),
        )
}

/// The avatar: the photo, or initials on a circle (a rounded square for a business).
fn avatar(k: Card, size: f32) -> Div {
    let Card { c, data, .. } = k;
    div()
        .named("contact-card-avatar")
        .aria_hidden(true)
        .size(size)
        .flex_shrink(0.0)
        .overflow(Overflow::Hidden)
        .radius(move || {
            if data.with(|p| p.kind == ContactKind::Business) {
                c.get().radius.md
            } else {
                999.0
            }
        })
        .border(1.0)
        .border_color(move || c.get().border)
        .background(move || c.get().fill)
        .display(Display::Flex)
        .align_items(Align::Center)
        .justify_content(Justify::Center)
        .text_size(size * 0.33)
        .font_weight(500)
        .text_color(move || c.get().fg_muted)
        .child(dynamic_view(
            move || Pic(data.with(|p| p.avatar.clone())),
            move |pic: &Pic| match &pic.0 {
                Some(src) => image(src.clone())
                    .size(size)
                    .animation(motion::fade_in(0.2))
                    .into_element(),
                None => text_bound(move || data.with(ContactCardProps::initials)).into_element(),
            },
        ))
}

/// The open state's words and tone: (mark colour, "Open now", "· until 19:00").
fn open_words(k: Card) -> Option<(u8, String, String)> {
    let now = k.now.get();
    k.data.with(|p| {
        let l = &p.labels;
        p.open_state(now).map(|s| match s {
            OpenState::Open { until } => (0, l.open_now.clone(), format!("\u{b7} {} {until}", l.until)),
            OpenState::ClosingSoon { until } => (1, l.closes_soon.clone(), format!("\u{b7} {} {until}", l.until)),
            OpenState::Closed { next } => (
                2,
                l.closed.clone(),
                next.map(|n| format!("\u{b7} {} {n}", l.opens)).unwrap_or_default(),
            ),
        })
    })
}

/// The open state: a square mark and the words, so colour is never the only sign.
fn open_line(k: Card) -> Div {
    let c = k.c;
    let tone = move || {
        let t = c.get();
        match open_words(k).map(|w| w.0) {
            Some(0) => t.status.green.fg,
            Some(1) => t.status.amber.fg,
            _ => t.fg_muted,
        }
    };
    div()
        .named("contact-card-open")
        .display(Display::Flex)
        .align_items(Align::Center)
        .gap(6.0)
        .child(div().size(6.0).radius(1.0).aria_hidden(true).background(tone))
        .child(
            text_bound(move || open_words(k).map(|w| w.1).unwrap_or_default())
                .font_weight(500)
                .text_color(tone),
        )
        .child(text_bound(move || open_words(k).map(|w| w.2).unwrap_or_default()).text_color(move || c.get().fg_muted))
}

/// A labelled row: its icon, its value, and a copy button that shows on hover or focus.
fn row(
    k: Card,
    name: &'static str,
    glyph: Icon,
    label: fn(&ContactCardLabels) -> String,
    value: Div,
    copy: Option<fn(&ContactCardProps) -> Option<String>>,
) -> Div {
    let c = k.c;
    let i = gui::Interaction::new();
    let copier = use_copy();
    let r = div()
        .named(name)
        .role(Role::Group)
        .aria_label(move || Some(k.labels(label)))
        .interaction(i)
        .display(Display::Flex)
        .align_items(Align::Center)
        .gap(12.0)
        .min_height(24.0)
        .child(
            icon(glyph)
                .size(14.0)
                .aria_hidden(true)
                .text_color(move || c.get().fg_subtle),
        )
        .child(value.flex_grow(1.0).min_width(0.0));
    match copy {
        None => r,
        // Shown while the row is hovered or holds focus (in any modality), so the keyboard reaches it.
        Some(read) => r.child(copy_button(
            k,
            copier,
            move || i.hovered() || i.focus_within(),
            move || k.latest.now(read),
            label,
        )),
    }
}

fn copy_button(
    k: Card,
    copier: Copier,
    visible: impl Fn() -> bool + Copy + 'static,
    value: impl Fn() -> Option<String> + 'static,
    label: fn(&ContactCardLabels) -> String,
) -> Div {
    let c = k.c;
    button(ButtonVariant::Ghost, ButtonSize::IconXs)
        .named("contact-card-copy-value")
        .aria_label(move || {
            Some(if copier.copied() {
                k.labels(|l| l.copied.clone())
            } else {
                k.labels(|l| format!("{} {}", l.copy, label(l).to_lowercase()))
            })
        })
        .on_click(move |_| {
            if let Some(v) = value() {
                copier.copy(v);
            }
        })
        .child(dynamic_view(
            move || copier.copied(),
            |done: &bool| {
                icon(if *done { Icon::Check } else { Icon::Copy })
                    .size(12.0)
                    .animation(motion::swap_in(0.9))
                    .into_element()
            },
        ))
        .into_div()
        .opacity(move || if visible() || copier.copied() { 1.0 } else { 0.0 })
        .text_color(move || c.get().fg_muted)
}

fn link(
    k: Card,
    name: &'static str,
    words: impl Fn() -> String + 'static,
    href: impl Fn() -> Option<String> + 'static,
) -> Div {
    let c = k.c;
    let i = gui::Interaction::new();
    div()
        .named(name)
        .role(Role::Link)
        .focusable()
        .interaction(i)
        .cursor(Cursor::Pointer)
        .display(Display::Flex)
        .align_items(Align::Center)
        .gap(4.0)
        .text_color(move || if i.hovered() { c.get().fg } else { c.get().fg_muted })
        .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
        .radius(move || c.get().radius.xs)
        .on_click(move |_| {
            if let Some(h) = gui::untrack(&href) {
                k.open(h);
            }
        })
        .child(text_bound(words))
}

fn full(k: Card) -> Div {
    let Card { c, data, .. } = k;
    let copier = use_copy();
    let hours_open = Signal::new(false);
    let is_business = move || data.with(|p| p.kind == ContactKind::Business);
    let head = div()
        .display(Display::Flex)
        .gap(12.0)
        .align_items(Align::Center)
        .child(avatar(k, 48.0))
        .child(
            div()
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .gap(3.0)
                .min_width(0.0)
                .child(
                    div()
                        .display(Display::Flex)
                        .align_items(Align::Baseline)
                        .gap(6.0)
                        .child(
                            text_bound(move || data.with(|p| p.name.clone()))
                                .named("contact-card-name")
                                .role(Role::Heading)
                                .aria_level(3)
                                .text_size(14.0)
                                .font_weight(500),
                        )
                        .child(show(
                            move || data.with(|p| p.pronouns.is_some()),
                            move || {
                                text_bound(move || data.with(|p| p.pronouns.clone().unwrap_or_default()))
                                    .text_size(11.0)
                                    .text_color(move || c.get().fg_subtle)
                            },
                        )),
                )
                .child(show(
                    move || data.with(|p| !p.role_line().is_empty()),
                    move || {
                        text_bound(move || data.with(ContactCardProps::role_line))
                            .named("contact-card-role")
                            .text_size(12.0)
                            .text_color(move || c.get().fg_muted)
                    },
                ))
                .child(show(
                    move || data.with(|p| p.rating.is_some()),
                    move || {
                        div()
                            .display(Display::Flex)
                            .align_items(Align::Center)
                            .gap(4.0)
                            .text_size(11.0)
                            .tabular_nums(true)
                            .child(icon(glyphs::star_filled()).size(10.0).aria_hidden(true))
                            .child(text_bound(move || {
                                data.with(|p| {
                                    let r = p
                                        .rating
                                        .map(|r| format!("{:.1}", r.clamp(0.0, 5.0)))
                                        .unwrap_or_default();
                                    match p.review_count {
                                        Some(n) => format!("{r} ({})", grouped_count(n)),
                                        None => r,
                                    }
                                })
                            }))
                            .aria_label(move || {
                                data.with(|p| {
                                    p.rating.map(|r| {
                                        let reviews = p
                                            .review_count
                                            .map(|n| format!(", {} reviews", compact_count(n)))
                                            .unwrap_or_default();
                                        format!("Rated {:.1} of 5{reviews}", r.clamp(0.0, 5.0))
                                    })
                                })
                            })
                    },
                )),
        );
    let time_row = move || {
        let value = div()
            .display(Display::Flex)
            .flex_wrap(true)
            .gap(4.0)
            .child(
                text_bound(move || {
                    let now = k.now.get();
                    data.with(|p| p.local_time(now).unwrap_or_default())
                })
                .named("contact-card-local-time")
                .font_weight(500),
            )
            .child(
                text_bound(move || {
                    let now = k.now.get();
                    data.with(|p| {
                        let off = p.offset_words(now).map(|o| format!(" \u{b7} {o}")).unwrap_or_default();
                        format!("{}{off}", p.labels.local_time)
                    })
                })
                .text_color(move || c.get().fg_muted),
            );
        row(
            k,
            "contact-card-time",
            Icon::Clock,
            |l| l.local_time.clone(),
            value,
            None,
        )
    };
    let hours_row = move || {
        let value = div()
            .display(Display::Flex)
            .align_items(Align::Center)
            .justify_content(Justify::Between)
            .gap(8.0)
            .child(open_line(k))
            .child(
                button(ButtonVariant::Ghost, ButtonSize::Xs)
                    .named("contact-card-hours-toggle")
                    .aria_expanded(move || Some(hours_open.get()))
                    .on_click(move |_| hours_open.set(!hours_open.get_untracked()))
                    .child(text_bound(move || k.labels(|l| l.hours.clone())))
                    .child(
                        icon(Icon::ChevronDown)
                            .size(12.0)
                            .rotate(move || if hours_open.get() { 180.0 } else { 0.0 }),
                    )
                    .into_div()
                    .text_color(move || c.get().fg_muted),
            );
        div()
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .gap(8.0)
            .child(row(
                k,
                "contact-card-hours",
                Icon::Clock,
                |l| l.hours.clone(),
                value,
                None,
            ))
            .child(show(move || hours_open.get(), move || hours_table(k)))
    };
    let body = div()
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(8.0)
        .child(show(
            move || !is_business() && data.with(|p| p.time_zone.is_some()),
            time_row,
        ))
        .child(show(
            move || is_business() && data.with(|p| !p.hours.is_empty()),
            hours_row,
        ))
        .child(show(
            move || data.with(|p| p.email.is_some()),
            move || {
                let v = text_bound(move || data.with(|p| p.email.clone().unwrap_or_default()))
                    .named("contact-card-email-value")
                    .line_clamp(1)
                    .text_color(move || c.get().fg_muted);
                row(
                    k,
                    "contact-card-email",
                    Icon::Mail,
                    |l| l.email.clone(),
                    div().child(v),
                    Some(|p| p.email.clone()),
                )
            },
        ))
        .child(show(
            move || data.with(|p| p.phone.is_some()),
            move || {
                let v = text_bound(move || data.with(|p| p.phone.clone().unwrap_or_default()))
                    .named("contact-card-phone-value")
                    .direction(gui::Direction::Ltr)
                    .text_color(move || c.get().fg_muted);
                row(
                    k,
                    "contact-card-phone",
                    glyphs::phone(),
                    |l| l.phone.clone(),
                    div().child(v),
                    Some(|p| p.phone.clone()),
                )
            },
        ))
        .child(show(
            move || data.with(|p| p.address.is_some()),
            move || {
                let words = move || data.with(|p| p.address.clone().unwrap_or_default());
                let v = dynamic_view(
                    move || data.with(|p| p.address_href.is_some()),
                    move |linked: &bool| {
                        if *linked {
                            link(k, "contact-card-address-link", words, move || {
                                data.with(|p| p.address_href.clone())
                            })
                            .into_element()
                        } else {
                            text_bound(words).text_color(move || c.get().fg_muted).into_element()
                        }
                    },
                );
                row(
                    k,
                    "contact-card-address",
                    glyphs::map_pin(),
                    |l| l.address.clone(),
                    div().child(v),
                    Some(|p| p.address.clone()),
                )
            },
        ))
        .child(show(
            move || data.with(|p| !p.links.is_empty()),
            move || {
                let v = div().display(Display::Flex).flex_wrap(true).gap(14.0).child(each(
                    move || data.with(|p| p.links.iter().cloned().enumerate().collect::<Vec<_>>()),
                    |(i, _): &(usize, ContactLink)| *i,
                    move |r| {
                        link(
                            k,
                            "contact-card-link",
                            move || r.with_item(|(_, l)| l.label.clone()),
                            move || Some(r.with_item(|(_, l)| l.href.clone())),
                        )
                        .child(icon(Icon::ExternalLink).size(10.0).aria_hidden(true))
                    },
                ));
                row(k, "contact-card-links", Icon::Globe, |l| l.links.clone(), v, None)
            },
        ));
    let footer = div()
        .display(Display::Flex)
        .align_items(Align::Center)
        .gap(6.0)
        .padding_x(16.0)
        .padding_y(10.0)
        .border_top(1.0)
        .border_color(move || c.get().border)
        .child(show(
            move || data.with(|p| p.email.is_some()),
            move || {
                button(ButtonVariant::Outline, ButtonSize::Sm)
                    .named("contact-card-email-button")
                    .on_click(move |_| k.email())
                    .child(icon(Icon::Mail).size(13.0))
                    .child(text_bound(move || k.labels(|l| l.email.clone())))
                    .into_div()
            },
        ))
        .child(show(
            move || data.with(|p| p.phone.is_some()),
            move || {
                button(ButtonVariant::Outline, ButtonSize::Sm)
                    .named("contact-card-call")
                    .on_click(move |_| k.call())
                    .child(icon(glyphs::phone()).size(13.0))
                    .child(text_bound(move || k.labels(|l| l.call.clone())))
                    .into_div()
            },
        ))
        .child(div().flex_grow(1.0))
        .child(
            button(ButtonVariant::Ghost, ButtonSize::Sm)
                .named("contact-card-copy")
                .aria_label(move || {
                    Some(if copier.copied() {
                        k.labels(|l| l.copied.clone())
                    } else {
                        k.labels(|l| format!("{} contact", l.copy))
                    })
                })
                .on_click(move |_| copier.copy(k.latest.now(ContactCardProps::copy_text)))
                .child(dynamic_view(
                    move || copier.copied(),
                    |done: &bool| {
                        icon(if *done { Icon::Check } else { Icon::Copy })
                            .size(13.0)
                            .animation(motion::swap_in(0.9))
                            .into_element()
                    },
                ))
                .child(text_bound(move || {
                    if copier.copied() {
                        k.labels(|l| l.copied.clone())
                    } else {
                        k.labels(|l| l.copy.clone())
                    }
                }))
                .into_div()
                .text_color(move || c.get().fg_muted),
        );
    div()
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .child(
            div()
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .gap(16.0)
                .padding(16.0)
                .child(head)
                .child(body),
        )
        .child(footer)
}

/// "1,284".
fn grouped_count(n: u64) -> String {
    super::parts::grouped(f64::from(u32::try_from(n).unwrap_or(u32::MAX)), 0, true)
}

/// The week's hours, today marked.
fn hours_table(k: Card) -> Div {
    let Card { c, data, .. } = k;
    let today = move || {
        let now = k.now.get();
        data.with(|p| {
            let zone = p.time_zone.clone().unwrap_or_default();
            weekday(zone.local_seconds(seconds_of(now)).div_euclid(DAY))
        })
    };
    div()
        .named("contact-card-hours-table")
        .role(Role::Table)
        .aria_label(move || Some(k.labels(|l| l.hours.clone())))
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(2.0)
        .margin_left(26.0)
        .text_size(12.0)
        .children((0..7_u8).map(move |d| {
            // Monday first.
            let day = d.saturating_add(1) % 7;
            let is_today = move || today() == u32::from(day);
            div()
                .named("contact-card-hours-day")
                .role(Role::Row)
                .aria_current(move || is_today().then_some(AriaCurrent::Date))
                .display(Display::Flex)
                .justify_content(Justify::Between)
                .max_width(220.0)
                .font_weight(move || if is_today() { 500 } else { 400 })
                .text_color(move || if is_today() { c.get().fg } else { c.get().fg_muted })
                .child(text_bound(move || {
                    k.labels(|l| l.days.get(usize::from(day)).cloned().unwrap_or_default())
                }))
                .child(
                    text_bound(move || {
                        data.with(|p| {
                            let spans: Vec<String> = p
                                .hours
                                .iter()
                                .filter(|h| h.day == day)
                                .map(|h| format!("{}\u{2013}{}", h.open, h.close))
                                .collect();
                            if spans.is_empty() {
                                p.labels.closed.clone()
                            } else {
                                spans.join(", ")
                            }
                        })
                    })
                    .tabular_nums(true),
                )
        }))
}

fn compact_row(k: Card) -> Div {
    let Card { c, data, .. } = k;
    let copier = use_copy();
    let sub = move || {
        let now = k.now.get();
        data.with(|p| {
            let mut parts = Vec::new();
            let role = p.role_line();
            if !role.is_empty() {
                parts.push(role);
            }
            if p.kind == ContactKind::Person
                && let Some(t) = p.local_time(now)
            {
                parts.push(t);
            }
            parts.join(" \u{b7} ")
        })
    };
    let icon_button = move |name: &'static str, glyph: Icon, label: fn(&ContactCardLabels) -> String, act: fn(Card)| {
        button(ButtonVariant::Ghost, ButtonSize::IconXs)
            .named(name)
            .aria_label(move || Some(k.labels(label)))
            .on_click(move |_| act(k))
            .child(icon(glyph).size(13.0))
            .into_div()
            .hit_slop(6.0)
            .text_color(move || c.get().fg_muted)
    };
    div()
        .named("contact-card-compact")
        .display(Display::Flex)
        .align_items(Align::Center)
        .gap(12.0)
        .padding(12.0)
        .child(avatar(k, 36.0))
        .child(
            div()
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .gap(2.0)
                .flex_grow(1.0)
                .min_width(0.0)
                .child(
                    text_bound(move || data.with(|p| p.name.clone()))
                        .named("contact-card-name")
                        .font_weight(500)
                        .line_clamp(1),
                )
                .child(dynamic_view(
                    move || data.with(|p| p.kind == ContactKind::Business && !p.hours.is_empty()),
                    move |business: &bool| {
                        if *business {
                            open_line(k).text_size(12.0).into_element()
                        } else {
                            text_bound(sub)
                                .text_size(12.0)
                                .line_clamp(1)
                                .text_color(move || c.get().fg_muted)
                                .into_element()
                        }
                    },
                )),
        )
        .child(show(
            move || data.with(|p| p.email.is_some()),
            move || {
                icon_button(
                    "contact-card-email-button",
                    Icon::Mail,
                    |l| l.email.clone(),
                    Card::email,
                )
            },
        ))
        .child(show(
            move || data.with(|p| p.phone.is_some()),
            move || icon_button("contact-card-call", glyphs::phone(), |l| l.call.clone(), Card::call),
        ))
        .child(
            button(ButtonVariant::Ghost, ButtonSize::IconXs)
                .named("contact-card-copy")
                .aria_label(move || {
                    Some(if copier.copied() {
                        k.labels(|l| l.copied.clone())
                    } else {
                        k.labels(|l| format!("{} contact", l.copy))
                    })
                })
                .on_click(move |_| copier.copy(k.latest.now(ContactCardProps::copy_text)))
                .child(dynamic_view(
                    move || copier.copied(),
                    |done: &bool| {
                        icon(if *done { Icon::Check } else { Icon::Copy })
                            .size(13.0)
                            .into_element()
                    },
                ))
                .into_div()
                .hit_slop(6.0)
                .text_color(move || c.get().fg_muted),
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(utc: i64) -> SystemTime {
        crate::composer::zone::time_of(utc)
    }

    #[test]
    fn a_business_is_open_closing_soon_or_closed_with_its_next_opening_past_midnight_included() {
        // 2026-06-15 is a Monday; Lisbon is UTC+1 in June.
        let lisbon = ScheduleZone::eu("Europe/Lisbon", 0);
        let bar = ContactCardProps::new("Bar")
            .kind(ContactKind::Business)
            .time_zone(Some(lisbon))
            .hours(vec![
                ContactHours::new(1, "18:00", "02:00"),
                ContactHours::new(2, "08:00", "19:00"),
            ]);
        let monday = 1_781_481_600; // 2026-06-15T00:00:00Z
        let local = |h: i64, m: i64| at(monday + (h - 1) * 3600 + m * 60);
        assert_eq!(
            bar.open_state(local(17, 0)),
            Some(OpenState::Closed {
                next: Some("18:00".to_owned())
            })
        );
        assert_eq!(
            bar.open_state(local(20, 0)),
            Some(OpenState::Open {
                until: "02:00".to_owned()
            })
        );
        assert_eq!(
            bar.open_state(local(25, 30)),
            Some(OpenState::ClosingSoon {
                until: "02:00".to_owned()
            }),
            "Monday's hours run into Tuesday"
        );
        assert_eq!(
            bar.open_state(local(27, 0)),
            Some(OpenState::Closed {
                next: Some("08:00".to_owned())
            })
        );
        assert_eq!(
            bar.open_state(local(44, 0)),
            Some(OpenState::Closed {
                next: Some("Mon 18:00".to_owned())
            })
        );
    }

    #[test]
    fn a_person_reads_their_local_time_and_the_gap_to_yours() {
        let lagos = ScheduleZone::fixed("Africa/Lagos", 60);
        let la = ScheduleZone::us("America/Los_Angeles", -480);
        let p = ContactCardProps::new("Amara Nwosu")
            .time_zone(Some(lagos))
            .my_time_zone(Some(la));
        let noon = at(1_781_524_800); // 12:00 UTC, June
        assert_eq!(p.local_time(noon).as_deref(), Some("1:00 PM"));
        assert_eq!(p.offset_words(noon).as_deref(), Some("8 h ahead"));
        assert_eq!(p.initials(), "AN");
        let india = p.clone().my_time_zone(Some(ScheduleZone::fixed("Asia/Kolkata", 330)));
        assert_eq!(india.offset_words(noon).as_deref(), Some("4 h 30 min behind"));
    }
}
