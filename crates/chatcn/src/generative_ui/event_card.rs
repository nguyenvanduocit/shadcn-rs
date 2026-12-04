//! Event card: a calendar event from a tool result. When (in your zone, and in a second one), where, who is coming,
//! a reply that rolls back when it fails, an amber note when it overlaps something else, and Add to calendar for
//! Google, Outlook or an .ics file (the helpers also run on their own: [`build_ics`], [`google_calendar_url`],
//! [`outlook_calendar_url`]).

use std::time::SystemTime;

use gui::component::{dynamic_view, each, once, show};
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Callback, Computed, Div, Element, FocusHandle, Icon, NamedKey, Role, Signal, div, icon, text_bound};
use primitives::{Availability, Keymap, Roving, RovingItem};
use shadcn::{ButtonSize, ButtonVariant, MenuItem, button};

use super::glyphs;
use super::parts::{ActionReply, Pending, block, release_on_change};
use crate::agents::parts::{Latest, announcer};
use crate::composer::ScheduleZone;
use crate::composer::zone::{DAY, civil, seconds_of, weekday};
use crate::primitives::menu::{menu, menu_content, menu_item, menu_trigger};
use crate::theme::{ChatcnHandle, use_chatcn};

/// A reply to an invitation.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Rsvp {
    /// Going.
    Accepted,
    /// Maybe.
    Tentative,
    /// Not going.
    Declined,
}

impl Rsvp {
    const ALL: [Self; 3] = [Self::Accepted, Self::Tentative, Self::Declined];
}

/// The event's own state.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum EventStatus {
    /// On.
    #[default]
    Confirmed,
    /// Pencilled in.
    Tentative,
    /// Off: replies hidden, details dimmed.
    Cancelled,
}

/// A guest.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct EventAttendee {
    /// Their name.
    pub name: String,
    /// Their address.
    pub email: Option<String>,
    /// Their reply, if any.
    pub status: Option<Rsvp>,
    /// They organise it.
    pub organizer: bool,
}

impl EventAttendee {
    /// A guest called `name`.
    #[must_use]
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            ..Self::default()
        }
    }

    setters!(email: Option<String>, status: Option<Rsvp>, organizer: bool);
}

/// Something already in the slot.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct EventConflict {
    /// Its title.
    pub title: String,
    /// When, as written ("14:00 to 15:00").
    pub time: Option<String>,
}

impl EventConflict {
    /// `title` at `time`.
    #[must_use]
    pub fn new(title: impl Into<String>, time: Option<String>) -> Self {
        Self {
            title: title.into(),
            time,
        }
    }
}

/// Where Add to calendar sends the event.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CalendarProvider {
    /// Google Calendar on the web: a link.
    Google,
    /// Outlook on the web: a link.
    Outlook,
    /// An .ics file: its text.
    Ics,
}

/// The whole card, or one agenda row.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum EventLayout {
    /// The card.
    #[default]
    Full,
    /// One row.
    Compact,
}

/// An event as the calendar helpers take it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CalendarEvent {
    /// Its title.
    pub title: String,
    /// When it starts.
    pub start: SystemTime,
    /// When it ends.
    pub end: SystemTime,
    /// Whole days (UTC dates).
    pub all_day: bool,
    /// Where.
    pub location: Option<String>,
    /// What it is about.
    pub description: Option<String>,
    /// A join link.
    pub url: Option<String>,
}

/// Every string the card writes.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct EventCardLabels {
    /// "Going?".
    pub going: String,
    /// "Your reply".
    pub your_reply: String,
    /// Accept, Maybe, Decline.
    pub replies: [String; 3],
    /// How a guest's reply reads: Going, Maybe, Not going.
    pub replied: [String; 3],
    /// "Awaiting reply".
    pub awaiting: String,
    /// "Organizer".
    pub organizer: String,
    /// "guests".
    pub guests: String,
    /// "going".
    pub going_count: String,
    /// "Join".
    pub join: String,
    /// "All day".
    pub all_day: String,
    /// "to".
    pub to: String,
    /// "in" (the second zone's line: "10:00 to 10:45 in New York").
    pub in_zone: String,
    /// "Overlaps with".
    pub overlaps: String,
    /// "Overlap".
    pub overlap: String,
    /// "and {n} more".
    pub more: String,
    /// "Cancelled".
    pub cancelled: String,
    /// "Add to calendar".
    pub add_to_calendar: String,
    /// Google Calendar, Outlook, Download .ics.
    pub providers: [String; 3],
    /// "Couldn't send your reply. Try again."
    pub reply_failed: String,
    /// "Reply sent".
    pub reply_sent: String,
    /// "Calendar unavailable".
    pub unavailable: String,
    /// "Try again".
    pub try_again: String,
    /// "No slot found".
    pub no_slot: String,
    /// Month names, short, from January.
    pub months: [String; 12],
    /// Day names, short, from Sunday.
    pub days: [String; 7],
}

impl Default for EventCardLabels {
    fn default() -> Self {
        let s = |x: &str| x.to_owned();
        Self {
            going: s("Going?"),
            your_reply: s("Your reply"),
            replies: [s("Accept"), s("Maybe"), s("Decline")],
            replied: [s("Going"), s("Maybe"), s("Not going")],
            awaiting: s("Awaiting reply"),
            organizer: s("Organizer"),
            guests: s("guests"),
            going_count: s("going"),
            join: s("Join"),
            all_day: s("All day"),
            to: s("to"),
            in_zone: s("in"),
            overlaps: s("Overlaps with"),
            overlap: s("Overlap"),
            more: s("more"),
            cancelled: s("Cancelled"),
            add_to_calendar: s("Add to calendar"),
            providers: [s("Google Calendar"), s("Outlook"), s("Download .ics")],
            reply_failed: s("Couldn't send your reply. Check your connection and try again."),
            reply_sent: s("Reply sent"),
            unavailable: s("Calendar unavailable"),
            try_again: s("Try again"),
            no_slot: s("No slot found"),
            months: [
                "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
            ]
            .map(s),
            days: ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"].map(s),
        }
    }
}

/// An event.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct EventCardProps {
    /// The title; without one the card shows the empty state.
    pub title: String,
    /// When it starts.
    pub start: Option<SystemTime>,
    /// When it ends.
    pub end: Option<SystemTime>,
    /// Whole days.
    pub all_day: bool,
    /// The zone times are written in (the viewer's). UTC when not given.
    pub time_zone: Option<ScheduleZone>,
    /// A second zone the same slot is written in (the organiser's).
    pub secondary_time_zone: Option<ScheduleZone>,
    /// The second zone's name: "New York".
    pub secondary_time_zone_label: Option<String>,
    /// A 12 hour clock. Default 24 hour.
    pub hour12: bool,
    /// Where.
    pub location: Option<String>,
    /// Where the location links (maps).
    pub location_href: Option<String>,
    /// A call link.
    pub video_url: Option<String>,
    /// The call's name: "Google Meet".
    pub video_label: Option<String>,
    /// What it is about, clamped to three lines.
    pub description: Option<String>,
    /// Its calendar: "Work".
    pub calendar: Option<String>,
    /// Who is invited.
    pub attendees: Vec<EventAttendee>,
    /// Avatars before a +N chip. Default 4.
    pub max_avatars: usize,
    /// Confirmed, tentative or cancelled.
    pub status: EventStatus,
    /// Your reply, controlled.
    pub rsvp: Option<Rsvp>,
    /// Your reply to start with, uncontrolled.
    pub default_rsvp: Option<Rsvp>,
    /// A reply was pressed: answer the [`ActionReply`] (`done`, or `failed` to put the previous reply back).
    pub on_rsvp_change: Option<Callback<(Rsvp, ActionReply)>>,
    /// Things already in the slot.
    pub conflicts: Vec<EventConflict>,
    /// Offer Add to calendar. Default on.
    pub add_to_calendar: bool,
    /// Add to calendar: the provider and its link (Google, Outlook) or the .ics text.
    pub on_add_to_calendar: Option<Callback<(CalendarProvider, String)>>,
    /// Join was pressed.
    pub on_join: Option<Callback<String>>,
    /// Opens a link (the location's map).
    pub on_open_url: Option<Callback<String>>,
    /// Full or one row.
    pub layout: EventLayout,
    /// A skeleton in the final shape.
    pub loading: bool,
    /// The calendar failed: what happened.
    pub error: Option<String>,
    /// Try again.
    pub on_retry: Option<Callback<()>>,
    /// What the empty state says.
    pub empty: Option<String>,
    /// Every string.
    pub labels: EventCardLabels,
}

impl Default for EventCardProps {
    fn default() -> Self {
        Self {
            title: String::new(),
            start: None,
            end: None,
            all_day: false,
            time_zone: None,
            secondary_time_zone: None,
            secondary_time_zone_label: None,
            hour12: false,
            location: None,
            location_href: None,
            video_url: None,
            video_label: None,
            description: None,
            calendar: None,
            attendees: Vec::new(),
            max_avatars: 4,
            status: EventStatus::Confirmed,
            rsvp: None,
            default_rsvp: None,
            on_rsvp_change: None,
            conflicts: Vec::new(),
            add_to_calendar: true,
            on_add_to_calendar: None,
            on_join: None,
            on_open_url: None,
            layout: EventLayout::Full,
            loading: false,
            error: None,
            on_retry: None,
            empty: None,
            labels: EventCardLabels::default(),
        }
    }
}

impl EventCardProps {
    /// `title` from `start` to `end`.
    #[must_use]
    pub fn new(title: impl Into<String>, start: SystemTime, end: SystemTime) -> Self {
        Self {
            title: title.into(),
            start: Some(start),
            end: Some(end),
            ..Self::default()
        }
    }

    setters!(
        title: String,
        start: Option<SystemTime>,
        end: Option<SystemTime>,
        all_day: bool,
        time_zone: Option<ScheduleZone>,
        secondary_time_zone: Option<ScheduleZone>,
        secondary_time_zone_label: Option<String>,
        hour12: bool,
        location: Option<String>,
        location_href: Option<String>,
        video_url: Option<String>,
        video_label: Option<String>,
        description: Option<String>,
        calendar: Option<String>,
        attendees: Vec<EventAttendee>,
        max_avatars: usize,
        status: EventStatus,
        rsvp: Option<Rsvp>,
        default_rsvp: Option<Rsvp>,
        conflicts: Vec<EventConflict>,
        add_to_calendar: bool,
        layout: EventLayout,
        loading: bool,
        error: Option<String>,
        empty: Option<String>,
        labels: EventCardLabels,
    );

    /// A reply calls `f` with it and the reply to answer.
    #[must_use]
    pub fn on_rsvp_change(mut self, f: impl Fn(Rsvp, ActionReply) + 'static) -> Self {
        self.on_rsvp_change = Some(Callback::new(move |(r, a)| f(r, a)));
        self
    }

    /// Add to calendar calls `f` with the provider and its link or .ics text.
    #[must_use]
    pub fn on_add_to_calendar(mut self, f: impl Fn(CalendarProvider, String) + 'static) -> Self {
        self.on_add_to_calendar = Some(Callback::new(move |(p, s)| f(p, s)));
        self
    }

    /// Join calls `f` with the call link.
    #[must_use]
    pub fn on_join(mut self, f: impl Fn(String) + 'static) -> Self {
        self.on_join = Some(Callback::new(f));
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

    fn zone(&self) -> ScheduleZone {
        self.time_zone.clone().unwrap_or_default()
    }

    fn local(zone: &ScheduleZone, t: SystemTime) -> (i64, i64) {
        let s = zone.local_seconds(seconds_of(t));
        (s.div_euclid(DAY), s.rem_euclid(DAY))
    }

    fn clock(&self, secs: i64) -> String {
        let (h, m) = (secs / 3600, (secs % 3600) / 60);
        if self.hour12 {
            let (h12, half) = match h {
                0 => (12, "AM"),
                1..=11 => (h, "AM"),
                12 => (12, "PM"),
                _ => (h.saturating_sub(12), "PM"),
            };
            format!("{h12}:{m:02} {half}")
        } else {
            format!("{h:02}:{m:02}")
        }
    }

    fn date(&self, day: i64) -> String {
        let (_, month, d) = civil(day);
        let l = &self.labels;
        let wd = usize::try_from(weekday(day))
            .ok()
            .and_then(|i| l.days.get(i))
            .cloned()
            .unwrap_or_default();
        let mon = usize::try_from(month.saturating_sub(1))
            .ok()
            .and_then(|i| l.months.get(i))
            .cloned()
            .unwrap_or_default();
        format!("{wd} {d} {mon}")
    }

    /// The date leaf: ("Oct", "29").
    #[must_use]
    pub fn leaf(&self) -> Option<(String, String)> {
        let (day, _) = Self::local(&self.zone(), self.start?);
        let (_, month, d) = civil(day);
        let mon = usize::try_from(month.saturating_sub(1))
            .ok()
            .and_then(|i| self.labels.months.get(i))
            .cloned()
            .unwrap_or_default();
        Some((mon, d.to_string()))
    }

    /// How long: "45 min", "1 h", "1 h 30 min".
    #[must_use]
    pub fn duration_text(&self) -> Option<String> {
        let mins = seconds_of(self.end?).saturating_sub(seconds_of(self.start?)) / 60;
        Some(match (mins / 60, mins % 60) {
            (0, m) => format!("{m} min"),
            (h, 0) => format!("{h} h"),
            (h, m) => format!("{h} h {m} min"),
        })
    }

    /// The zone's offset as written: "UTC", "UTC+1", "UTC-4", "UTC+5:30".
    fn offset_name(zone: &ScheduleZone, at: SystemTime) -> String {
        let m = zone.offset_at(seconds_of(at));
        if m == 0 {
            return "UTC".to_owned();
        }
        let sign = if m < 0 { '-' } else { '+' };
        let (h, r) = (m.unsigned_abs() / 60, m.unsigned_abs() % 60);
        if r == 0 {
            format!("UTC{sign}{h}")
        } else {
            format!("UTC{sign}{h}:{r:02}")
        }
    }

    /// The time line: "Thu 29 Oct · 14:00 to 14:45 (45 min) UTC+1", or "Mon 9 Nov · All day, to Thu 12 Nov".
    #[must_use]
    pub fn when_text(&self) -> Option<String> {
        let (start, end) = (self.start?, self.end.unwrap_or(self.start?));
        let zone = self.zone();
        let l = &self.labels;
        let (d0, s0) = Self::local(&zone, start);
        // An end at midnight closes the day before.
        let (d1, s1) = Self::local(&zone, end);
        if self.all_day {
            let last = if s1 == 0 && d1 > d0 { d1.saturating_sub(1) } else { d1 };
            return Some(if last > d0 {
                format!("{} \u{b7} {}, {} {}", self.date(d0), l.all_day, l.to, self.date(last))
            } else {
                format!("{} \u{b7} {}", self.date(d0), l.all_day)
            });
        }
        let to_day = if d1 != d0 {
            format!("{} ", self.date(d1))
        } else {
            String::new()
        };
        let dur = self.duration_text().map(|d| format!(" ({d})")).unwrap_or_default();
        Some(format!(
            "{} \u{b7} {} {} {to_day}{}{dur} {}",
            self.date(d0),
            self.clock(s0),
            l.to,
            self.clock(s1),
            Self::offset_name(&zone, start)
        ))
    }

    /// The same slot in the second zone: "10:00 to 10:45 in New York".
    #[must_use]
    pub fn secondary_text(&self) -> Option<String> {
        let zone = self.secondary_time_zone.as_ref()?;
        if self.all_day {
            return None;
        }
        let (start, end) = (self.start?, self.end?);
        let (d0, s0) = Self::local(zone, start);
        let (d1, s1) = Self::local(zone, end);
        let name = self
            .secondary_time_zone_label
            .clone()
            .unwrap_or_else(|| zone.name.clone());
        let l = &self.labels;
        let day = if d0 == Self::local(&self.zone(), start).0 {
            String::new()
        } else {
            format!("{} ", self.date(d0))
        };
        let end_day = if d1 == d0 {
            String::new()
        } else {
            format!("{} ", self.date(d1))
        };
        Some(format!(
            "{day}{} {} {end_day}{} {} {name}",
            self.clock(s0),
            l.to,
            self.clock(s1),
            l.in_zone
        ))
    }

    /// The guests line: "7 guests, 3 going".
    #[must_use]
    pub fn guests_text(&self) -> String {
        let going = self
            .attendees
            .iter()
            .filter(|a| a.status == Some(Rsvp::Accepted))
            .count();
        format!(
            "{} {}, {going} {}",
            self.attendees.len(),
            self.labels.guests,
            self.labels.going_count
        )
    }

    /// The overlap note: "Overlaps with Design sync (14:00 to 15:00) and 1 more".
    #[must_use]
    pub fn conflict_text(&self) -> Option<String> {
        let first = self.conflicts.first()?;
        let l = &self.labels;
        let time = first.time.as_ref().map(|t| format!(" ({t})")).unwrap_or_default();
        let rest = self.conflicts.len().saturating_sub(1);
        let more = if rest > 0 {
            format!(" and {rest} {}", l.more)
        } else {
            String::new()
        };
        Some(format!("{} {}{time}{more}", l.overlaps, first.title))
    }

    /// The event for the calendar helpers.
    #[must_use]
    pub fn calendar_event(&self) -> Option<CalendarEvent> {
        let start = self.start?;
        Some(CalendarEvent {
            title: self.title.clone(),
            start,
            end: self.end.unwrap_or(start),
            all_day: self.all_day,
            location: self.location.clone(),
            description: self.description.clone(),
            url: self.video_url.clone(),
        })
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

// ---------------------------------------------------------------- calendar helpers

/// `t` as `YYYYMMDDTHHMMSSZ`, or `YYYYMMDD` for a date.
fn stamp(t: SystemTime, date_only: bool) -> String {
    let s = seconds_of(t);
    let (y, m, d) = civil(s.div_euclid(DAY));
    if date_only {
        return format!("{y:04}{m:02}{d:02}");
    }
    let r = s.rem_euclid(DAY);
    format!("{y:04}{m:02}{d:02}T{:02}{:02}{:02}Z", r / 3600, (r % 3600) / 60, r % 60)
}

/// `t` as ISO 8601 in UTC: `2026-10-29T14:00:00Z`.
fn iso(t: SystemTime) -> String {
    let s = seconds_of(t);
    let (y, m, d) = civil(s.div_euclid(DAY));
    let r = s.rem_euclid(DAY);
    format!(
        "{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}Z",
        r / 3600,
        (r % 3600) / 60,
        r % 60
    )
}

/// Percent-encoding for a query value (RFC 3986 unreserved kept).
fn encode(v: &str) -> String {
    let mut out = String::new();
    for b in v.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(char::from(b));
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

/// An all-day event's end date: the day after its last (exclusive), as calendars want.
fn day_after(e: &CalendarEvent) -> SystemTime {
    let end = seconds_of(e.end);
    let last = if end.rem_euclid(DAY) == 0 && end > seconds_of(e.start) {
        end.saturating_sub(1)
    } else {
        end
    };
    crate::composer::zone::time_of(last.div_euclid(DAY).saturating_add(1).saturating_mul(DAY))
}

/// A Google Calendar link with every field filled in.
#[must_use]
pub fn google_calendar_url(e: &CalendarEvent) -> String {
    let dates = if e.all_day {
        format!("{}/{}", stamp(e.start, true), stamp(day_after(e), true))
    } else {
        format!("{}/{}", stamp(e.start, false), stamp(e.end, false))
    };
    let mut url = format!(
        "https://calendar.google.com/calendar/render?action=TEMPLATE&text={}&dates={dates}",
        encode(&e.title)
    );
    let details = [e.description.clone(), e.url.clone()]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join("\n\n");
    if !details.is_empty() {
        url.push_str(&format!("&details={}", encode(&details)));
    }
    if let Some(l) = &e.location {
        url.push_str(&format!("&location={}", encode(l)));
    }
    url
}

/// An Outlook on the web link with every field filled in.
#[must_use]
pub fn outlook_calendar_url(e: &CalendarEvent) -> String {
    let (start, end) = if e.all_day {
        (iso(e.start), iso(day_after(e)))
    } else {
        (iso(e.start), iso(e.end))
    };
    let mut url = format!(
        "https://outlook.live.com/calendar/0/deeplink/compose?path=%2Fcalendar%2Faction%2Fcompose&rru=addevent&subject={}&startdt={}&enddt={}",
        encode(&e.title),
        encode(&start),
        encode(&end)
    );
    if e.all_day {
        url.push_str("&allday=true");
    }
    let body = [e.description.clone(), e.url.clone()]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join("\n\n");
    if !body.is_empty() {
        url.push_str(&format!("&body={}", encode(&body)));
    }
    if let Some(l) = &e.location {
        url.push_str(&format!("&location={}", encode(l)));
    }
    url
}

/// Text escaped for an iCalendar value (RFC 5545 3.3.11).
fn ics_text(v: &str) -> String {
    let mut out = String::new();
    for ch in v.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            ';' => out.push_str("\\;"),
            ',' => out.push_str("\\,"),
            '\n' => out.push_str("\\n"),
            '\r' => {}
            c => out.push(c),
        }
    }
    out
}

/// A URI value (RFC 5545 3.3.13): written as is, since TEXT escaping would change the address (`,` and `;` are
/// legal in it). A URI has no control characters, so any (a line break could start a new property) are left out.
fn ics_uri(v: &str) -> String {
    v.chars().filter(|c| !c.is_control()).collect()
}

/// A content line folded at 75 octets (RFC 5545 3.1), never inside a character.
fn fold(line: &str) -> String {
    let mut out = String::new();
    let mut used = 0_usize;
    for ch in line.chars() {
        let n = ch.len_utf8();
        if used.saturating_add(n) > 75 {
            out.push_str("\r\n ");
            used = 1;
        }
        out.push(ch);
        used = used.saturating_add(n);
    }
    out
}

/// An .ics file for `e`: escaped, folded at 75 octets, with a UID stable for the same event.
#[must_use]
pub fn build_ics(e: &CalendarEvent) -> String {
    let key = format!("{}|{}|{}", e.title, iso(e.start), iso(e.end));
    let uid = key.bytes().fold(0xcbf2_9ce4_8422_2325_u64, |h, b| {
        (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
    });
    let mut lines = vec![
        "BEGIN:VCALENDAR".to_owned(),
        "VERSION:2.0".to_owned(),
        "PRODID:-//chatcn-rs//event-card//EN".to_owned(),
        "CALSCALE:GREGORIAN".to_owned(),
        "BEGIN:VEVENT".to_owned(),
        format!("UID:{uid:016x}@chatcn"),
        format!("DTSTAMP:{}", stamp(e.start, false)),
    ];
    if e.all_day {
        lines.push(format!("DTSTART;VALUE=DATE:{}", stamp(e.start, true)));
        lines.push(format!("DTEND;VALUE=DATE:{}", stamp(day_after(e), true)));
    } else {
        lines.push(format!("DTSTART:{}", stamp(e.start, false)));
        lines.push(format!("DTEND:{}", stamp(e.end, false)));
    }
    lines.push(format!("SUMMARY:{}", ics_text(&e.title)));
    if let Some(l) = &e.location {
        lines.push(format!("LOCATION:{}", ics_text(l)));
    }
    if let Some(d) = &e.description {
        lines.push(format!("DESCRIPTION:{}", ics_text(d)));
    }
    if let Some(u) = &e.url {
        lines.push(format!("URL:{}", ics_uri(u)));
    }
    lines.push("END:VEVENT".to_owned());
    lines.push("END:VCALENDAR".to_owned());
    let mut out = lines.iter().map(|l| fold(l)).collect::<Vec<_>>().join("\r\n");
    out.push_str("\r\n");
    out
}

// ---------------------------------------------------------------- the card

/// What the parts share.
#[derive(Clone, Copy)]
struct Event {
    c: ChatcnHandle,
    data: Computed<EventCardProps>,
    latest: Latest<EventCardProps>,
    /// The reply kept here when the caller does not control it.
    local: Signal<Option<Rsvp>>,
    /// The reply being sent, while it is.
    sending: Signal<Option<Rsvp>>,
    pending: Signal<Pending>,
    attempts: Signal<u64>,
    /// Why the last reply failed.
    failure: Signal<Option<String>>,
    said: Signal<String>,
    guests_open: Signal<bool>,
}

impl Event {
    /// The reply shown: the one being sent, else the owner's, else the one kept here.
    fn rsvp(self) -> Option<Rsvp> {
        if matches!(self.pending.get(), Pending::Busy(_)) {
            return self.sending.get();
        }
        self.data.with(|p| p.rsvp).or_else(|| self.local.get())
    }

    fn cancelled(self) -> bool {
        self.data.with(|p| p.status == EventStatus::Cancelled)
    }

    fn reply(self, r: Rsvp) {
        // One reply in flight at a time, even when the caller controls the reply.
        if gui::untrack(|| self.rsvp()) == Some(r)
            || gui::untrack(|| self.cancelled())
            || matches!(self.pending.get_untracked(), Pending::Busy(_))
        {
            return;
        }
        self.failure.set(None);
        match self.latest.now(|p| p.on_rsvp_change.clone()) {
            Some(cb) => {
                self.sending.set(Some(r));
                let answer = ActionReply::start(self.pending, self.attempts);
                let _ = cb.call((r, answer));
            }
            None => {
                self.local.set(Some(r));
                self.announce_sent(r);
            }
        }
    }

    fn announce_sent(self, r: Rsvp) {
        let words = self.latest.now(|p| {
            let i = Rsvp::ALL.iter().position(|x| *x == r).unwrap_or(0);
            format!(
                "{}: {}",
                p.labels.reply_sent,
                p.labels.replied.get(i).cloned().unwrap_or_default()
            )
        });
        self.said.set(words);
    }

    fn open(self, url: String) {
        if let Some(cb) = self.latest.now(|p| p.on_open_url.clone()) {
            let _ = cb.call(url);
        }
    }

    fn join(self) {
        if let (Some(url), Some(cb)) = (
            self.latest.now(|p| p.video_url.clone()),
            self.latest.now(|p| p.on_join.clone()),
        ) {
            let _ = cb.call(url);
        }
    }

    fn add(self, provider: CalendarProvider) {
        let Some(e) = self.latest.now(EventCardProps::calendar_event) else {
            return;
        };
        let what = match provider {
            CalendarProvider::Google => google_calendar_url(&e),
            CalendarProvider::Outlook => outlook_calendar_url(&e),
            CalendarProvider::Ics => build_ics(&e),
        };
        match self.latest.now(|p| p.on_add_to_calendar.clone()) {
            Some(cb) => {
                let _ = cb.call((provider, what));
            }
            None if provider != CalendarProvider::Ics => self.open(what),
            None => {}
        }
    }
}

/// An event card showing `props` (a value, or a closure).
pub fn event_card<M>(props: impl IntoValue<EventCardProps, M>) -> Element {
    let props = props.into_value();
    once::component(move || {
        let c = use_chatcn();
        let latest = Latest::new(props.clone());
        let data = Computed::new(move || crate::read(&props));
        let k = Event {
            c,
            data,
            latest,
            local: Signal::new(gui::untrack(|| data.with(|p| p.default_rsvp))),
            sending: Signal::new(None),
            pending: Signal::new(Pending::Idle),
            attempts: Signal::new(0),
            failure: Signal::new(None),
            said: Signal::new(String::new()),
            guests_open: Signal::new(false),
        };
        // The answer to a sent reply: done keeps it, failed puts the previous one back and says what to do.
        gui::watch(
            move || k.pending.get(),
            move |p: &Pending, _| match p {
                Pending::Done(_) => {
                    let r = k.sending.get_untracked();
                    k.local.set(r);
                    k.sending.set(None);
                    if let Some(r) = r {
                        k.announce_sent(r);
                    }
                }
                Pending::Failed(msg) => {
                    k.sending.set(None);
                    let fallback = k.latest.now(|p| p.labels.reply_failed.clone());
                    let msg = if msg.is_empty() { fallback } else { msg.clone() };
                    k.failure.set(Some(msg.clone()));
                    k.said.set(msg);
                }
                // Let go because the controlled reply changed: that reply shows.
                Pending::Idle => k.sending.set(None),
                Pending::Busy(_) => {}
            },
        );
        release_on_change(move || data.with(|p| p.rsvp), k.pending);
        let compact = move || data.with(|p| p.layout == EventLayout::Compact);
        div()
            .named("event-card")
            .aria_label(move || data.with(|p| (!p.title.is_empty()).then(|| p.title.clone())))
            .position(Position::Relative)
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .width(pct(100.0))
            .max_width(move || if compact() { 520.0 } else { 460.0 })
            .radius(move || c.get().radius.xl)
            .border(1.0)
            .border_color(move || c.get().border)
            .background(move || c.get().card)
            .text_color(move || c.get().fg)
            .text_size(13.0)
            .child(announcer("event-card-status", move || {
                let s = k.said.get();
                (!s.is_empty()).then_some(s)
            }))
            .child(dynamic_view(
                move || (data.with(EventCardProps::state), compact()),
                move |s: &(u8, bool)| match *s {
                    (3, _) => failed(k).into_element(),
                    (2, compact) => skeleton(c, compact).into_element(),
                    (1, _) => empty(k).into_element(),
                    (_, true) => compact_row(k).into_element(),
                    _ => full(k).into_element(),
                },
            ))
    })
    .into_element()
}

fn skeleton(c: ChatcnHandle, compact: bool) -> Div {
    let d = div()
        .named("event-card-loading")
        .aria_label("Loading")
        .display(Display::Flex)
        .gap(12.0)
        .padding(16.0)
        .child(block(c, Some(44.0), 48.0))
        .child(
            div()
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .gap(8.0)
                .flex_grow(1.0)
                .child(block(c, Some(200.0), 14.0))
                .child(block(c, Some(260.0), 10.0)),
        );
    if compact {
        return d.padding(12.0);
    }
    div()
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .child(d)
        .child(
            div()
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .gap(12.0)
                .padding_x(16.0)
                .padding_bottom(16.0)
                .padding_left(72.0)
                .child(block(c, Some(220.0), 10.0))
                .child(block(c, Some(180.0), 10.0))
                .child(block(c, Some(140.0), 22.0)),
        )
}

fn failed(k: Event) -> Div {
    let Event { c, data, latest, .. } = k;
    div()
        .named("event-card-error")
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
                                .named("event-card-retry")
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

fn empty(k: Event) -> Div {
    let Event { c, data, .. } = k;
    div()
        .named("event-card-empty")
        .role(Role::Status)
        .display(Display::Flex)
        .gap(10.0)
        .padding(16.0)
        .child(
            icon(Icon::CalendarDays)
                .size(15.0)
                .aria_hidden(true)
                .text_color(move || c.get().fg_muted),
        )
        .child(
            div()
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .gap(4.0)
                .child(text_bound(move || data.with(|p| p.labels.no_slot.clone())).font_weight(500))
                .child(
                    text_bound(move || data.with(|p| p.empty.clone().unwrap_or_default()))
                        .text_color(move || c.get().fg_muted),
                ),
        )
}

/// The date leaf: month over day. Decorative: the time line says the date in full.
fn leaf(k: Event, size: f32) -> Div {
    let Event { c, data, .. } = k;
    div()
        .named("event-card-leaf")
        .aria_hidden(true)
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .align_items(Align::Center)
        .justify_content(Justify::Center)
        .width(size)
        .height(size * 1.1)
        .flex_shrink(0.0)
        .radius(move || c.get().radius.md)
        .background(move || c.get().fill)
        .child(
            text_bound(move || data.with(|p| p.leaf().map(|l| l.0).unwrap_or_default()))
                .text_size(11.0)
                .text_color(move || c.get().fg_muted),
        )
        .child(
            text_bound(move || data.with(|p| p.leaf().map(|l| l.1).unwrap_or_default()))
                .text_size(size * 0.36)
                .font_weight(600)
                .tabular_nums(true),
        )
}

fn conflict_note(k: Event) -> Div {
    let Event { c, data, .. } = k;
    div()
        .named("event-card-conflict")
        .role(Role::Note)
        .display(Display::Flex)
        .align_items(Align::Start)
        .gap(8.0)
        .padding(8.0)
        .radius(move || c.get().radius.md)
        .background(move || c.get().status.amber.bg)
        .text_color(move || c.get().status.amber.fg)
        .text_size(12.0)
        .child(icon(Icon::TriangleAlert).size(13.0).aria_hidden(true))
        .child(text_bound(move || data.with(|p| p.conflict_text().unwrap_or_default())))
}

/// A detail row: its icon, then its content.
fn detail(c: ChatcnHandle, name: &'static str, glyph: Icon, content: impl IntoElement) -> Div {
    div()
        .named(name)
        .display(Display::Flex)
        .align_items(Align::Center)
        .gap(14.0)
        .min_height(24.0)
        .child(
            div()
                .width(44.0)
                .flex_shrink(0.0)
                .display(Display::Flex)
                .justify_content(Justify::Center)
                .aria_hidden(true)
                .text_color(move || c.get().fg_subtle)
                .child(icon(glyph).size(14.0)),
        )
        .child(div().flex_grow(1.0).min_width(0.0).child(content))
}

fn initials(name: &str) -> String {
    name.split_whitespace()
        .filter_map(|w| w.chars().find(|c| c.is_alphanumeric()))
        .take(2)
        .flat_map(char::to_uppercase)
        .collect()
}

/// The guests: avatars, a +N chip and the count, which opens the list (Escape closes it).
fn guests(k: Event) -> Div {
    let Event {
        c, data, guests_open, ..
    } = k;
    let chip = move |words: Box<dyn Fn() -> String>| {
        div()
            .size(22.0)
            .radius(999.0)
            .margin_right(-4.0)
            .border(1.0)
            .border_color(move || c.get().card)
            .background(move || c.get().fill_active)
            .display(Display::Flex)
            .align_items(Align::Center)
            .justify_content(Justify::Center)
            .text_size(9.0)
            .font_weight(500)
            .text_color(move || c.get().fg_muted)
            .child(text_bound(words))
    };
    let toggle = button(ButtonVariant::Ghost, ButtonSize::Xs)
        .named("event-card-guests-toggle")
        .aria_expanded(move || Some(guests_open.get()))
        .on_click(move |_| guests_open.set(!guests_open.get_untracked()))
        .child(
            div()
                .aria_hidden(true)
                .display(Display::Flex)
                .margin_right(8.0)
                .child(each(
                    move || {
                        data.with(|p| {
                            p.attendees
                                .iter()
                                .take(p.max_avatars)
                                .map(|a| a.name.clone())
                                .enumerate()
                                .collect::<Vec<_>>()
                        })
                    },
                    |(i, _): &(usize, String)| *i,
                    move |row| chip(Box::new(move || row.with_item(|(_, n)| initials(n)))),
                ))
                .child(show(
                    move || data.with(|p| p.attendees.len() > p.max_avatars),
                    move || {
                        chip(Box::new(move || {
                            data.with(|p| format!("+{}", p.attendees.len().saturating_sub(p.max_avatars)))
                        }))
                    },
                )),
        )
        .child(text_bound(move || data.with(EventCardProps::guests_text)))
        .into_div()
        .padding_left(0.0)
        .text_color(move || c.get().fg_muted)
        .on_key_down(move |ev| {
            if ev.is(NamedKey::Escape) && guests_open.get_untracked() {
                guests_open.set(false);
                true
            } else {
                false
            }
        });
    div()
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(6.0)
        .child(div().display(Display::Flex).child(toggle))
        .child(show(move || guests_open.get(), move || guest_list(k)))
}

fn guest_list(k: Event) -> Div {
    let Event {
        c, data, guests_open, ..
    } = k;
    div()
        .named("event-card-guest-list")
        .role(Role::List)
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(4.0)
        .text_size(12.0)
        .on_key_down(move |ev| {
            if ev.is(NamedKey::Escape) {
                guests_open.set(false);
                true
            } else {
                false
            }
        })
        .child(each(
            move || data.with(|p| p.attendees.iter().cloned().enumerate().collect::<Vec<_>>()),
            |(i, _): &(usize, EventAttendee)| *i,
            move |row| {
                let words = move || {
                    row.with_item(|(_, a)| {
                        data.with(|p| {
                            let l = &p.labels;
                            match a.status {
                                Some(r) => {
                                    let i = Rsvp::ALL.iter().position(|x| *x == r).unwrap_or(0);
                                    l.replied.get(i).cloned().unwrap_or_default()
                                }
                                None => l.awaiting.clone(),
                            }
                        })
                    })
                };
                let tone = move || {
                    let t = c.get();
                    match row.with_item(|(_, a)| a.status) {
                        Some(Rsvp::Accepted) => t.status.green.fg,
                        Some(Rsvp::Tentative) => t.status.amber.fg,
                        Some(Rsvp::Declined) => t.status.red.fg,
                        None => t.fg_subtle,
                    }
                };
                div()
                    .named("event-card-guest")
                    .role(Role::ListItem)
                    .display(Display::Flex)
                    .align_items(Align::Center)
                    .gap(8.0)
                    .child(text_bound(move || {
                        row.with_item(|(_, a)| {
                            if a.organizer {
                                format!("{} ({})", a.name, data.with(|p| p.labels.organizer.clone()))
                            } else {
                                a.name.clone()
                            }
                        })
                    }))
                    .child(
                        div()
                            .display(Display::Flex)
                            .align_items(Align::Center)
                            .gap(4.0)
                            .text_color(tone)
                            .child(dynamic_view(
                                move || row.with_item(|(_, a)| a.status),
                                |s: &Option<Rsvp>| {
                                    let g = match s {
                                        Some(Rsvp::Accepted) => Icon::Check,
                                        Some(Rsvp::Tentative) => Icon::CircleHelp,
                                        Some(Rsvp::Declined) => Icon::X,
                                        None => Icon::Clock,
                                    };
                                    icon(g).size(11.0).aria_hidden(true).into_element()
                                },
                            ))
                            .child(text_bound(words)),
                    )
            },
        ))
}

/// Accept, Maybe and Decline: a toggle group named Your reply, one Tab stop, the arrows move.
fn replies(k: Event) -> Div {
    let Event { c, data, pending, .. } = k;
    let roving: Roving<Rsvp> = Roving::new(Keymap::RADIO_GROUP, primitives::use_direction(None));
    let item = move |r: Rsvp, i: usize| {
        let focus = FocusHandle::new();
        let on = move || k.rsvp() == Some(r);
        let busy = move || on() && matches!(pending.get(), Pending::Busy(_));
        let glyph = match r {
            Rsvp::Accepted => Icon::Check,
            Rsvp::Tentative => Icon::CircleHelp,
            Rsvp::Declined => Icon::X,
        };
        let d = button(ButtonVariant::Ghost, ButtonSize::Sm)
            .named("event-card-reply")
            .on_click(move |_| k.reply(r))
            .child(dynamic_view(busy, move |b: &bool| {
                if *b {
                    shadcn::spinner().size(13.0).into_element()
                } else {
                    icon(glyph).size(13.0).into_element()
                }
            }))
            .child(text_bound(move || {
                data.with(|p| p.labels.replies.get(i).cloned().unwrap_or_default())
            }))
            .into_div()
            .aria_pressed(move || Some(gui::Toggled::from(on())))
            .transition(Properties::COLORS)
            .duration_ms(150.0)
            .background(move || on().then(|| c.get().card))
            .text_color(move || {
                let t = c.get();
                match (on(), r) {
                    (true, Rsvp::Accepted) => t.status.green.fg,
                    (true, Rsvp::Tentative) => t.status.amber.fg,
                    (true, Rsvp::Declined) => t.status.red.fg,
                    (false, _) => t.fg_muted,
                }
            })
            .on_key_down(move |ev| roving.key(focus, ev).consumed());
        roving.member_bound(d, focus, move || {
            RovingItem::new(r, focus)
                .availability(Availability::Enabled)
                .active(on())
        })
    };
    div()
        .named("event-card-replies")
        .role(Role::Group)
        .aria_label(move || Some(data.with(|p| p.labels.your_reply.clone())))
        .display(Display::Flex)
        .gap(2.0)
        .padding(2.0)
        .radius(move || c.get().radius.md)
        .background(move || c.get().inset)
        .children(Rsvp::ALL.iter().enumerate().map(move |(i, r)| item(*r, i)))
}

/// The Add to calendar menu: Google, Outlook, an .ics file.
fn calendar_menu(k: Event, compact: bool) -> Div {
    let Event { c, data, .. } = k;
    let trigger = button(
        ButtonVariant::Outline,
        if compact { ButtonSize::IconXs } else { ButtonSize::Sm },
    )
    .named("event-card-calendar")
    .into_div()
    .aria_label(move || Some(data.with(|p| p.labels.add_to_calendar.clone())))
    .text_color(move || c.get().fg_muted)
    .child(icon(Icon::CalendarPlus).size(13.0));
    let trigger = if compact {
        trigger
    } else {
        trigger.child(icon(Icon::ChevronDown).size(12.0))
    };
    let providers = [
        CalendarProvider::Google,
        CalendarProvider::Outlook,
        CalendarProvider::Ics,
    ];
    let ids = ["google", "outlook", "ics"];
    let content = providers
        .iter()
        .zip(ids)
        .enumerate()
        .fold(menu_content(), move |m, (i, (p, id))| {
            let p = *p;
            m.child(
                menu_item(id, MenuItem::default())
                    .on_select(move |_| k.add(p))
                    .child(text_bound(move || {
                        data.with(|d| d.labels.providers.get(i).cloned().unwrap_or_default())
                    })),
            )
        });
    div().child(menu().child(menu_trigger(trigger)).child(content))
}

fn full(k: Event) -> Div {
    let Event { c, data, .. } = k;
    let dim = move || if k.cancelled() { 0.55 } else { 1.0 };
    let head = div().display(Display::Flex).gap(14.0).child(leaf(k, 44.0)).child(
        div()
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .gap(3.0)
            .min_width(0.0)
            .child(
                div()
                    .display(Display::Flex)
                    .align_items(Align::Center)
                    .gap(8.0)
                    .child(
                        text_bound(move || data.with(|p| p.title.clone()))
                            .named("event-card-title")
                            .role(Role::Heading)
                            .aria_level(3)
                            .text_size(14.0)
                            .font_weight(500)
                            .line_clamp(2)
                            .line_through(move || k.cancelled()),
                    )
                    .child(show(
                        move || k.cancelled(),
                        move || {
                            text_bound(move || data.with(|p| p.labels.cancelled.clone()))
                                .named("event-card-cancelled")
                                .padding_x(6.0)
                                .radius(999.0)
                                .text_size(11.0)
                                .background(move || c.get().status.red.bg)
                                .text_color(move || c.get().status.red.fg)
                        },
                    )),
            )
            .child(
                text_bound(move || data.with(|p| p.when_text().unwrap_or_default()))
                    .named("event-card-when")
                    .text_color(move || c.get().fg_muted),
            )
            .child(show(
                move || data.with(|p| p.secondary_text().is_some()),
                move || {
                    text_bound(move || data.with(|p| p.secondary_text().unwrap_or_default()))
                        .named("event-card-when-secondary")
                        .text_size(12.0)
                        .text_color(move || c.get().fg_subtle)
                },
            )),
    );
    let details = div()
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(8.0)
        .opacity(dim)
        .child(show(
            move || data.with(|p| p.video_url.is_some()),
            move || {
                let words = text_bound(move || {
                    data.with(|p| {
                        let url = p.video_url.clone().unwrap_or_default();
                        let shown = url
                            .trim_start_matches("https://")
                            .trim_start_matches("http://")
                            .to_owned();
                        match &p.video_label {
                            Some(l) => format!("{l} \u{b7} {shown}"),
                            None => shown,
                        }
                    })
                })
                .line_clamp(1)
                .text_color(move || c.get().fg_muted);
                detail(
                    c,
                    "event-card-video",
                    glyphs::video(),
                    div()
                        .display(Display::Flex)
                        .align_items(Align::Center)
                        .justify_content(Justify::Between)
                        .gap(8.0)
                        .child(words)
                        .child(show(
                            move || !k.cancelled(),
                            move || {
                                button(ButtonVariant::Secondary, ButtonSize::Xs)
                                    .named("event-card-join")
                                    .on_click(move |_| k.join())
                                    .child(text_bound(move || data.with(|p| p.labels.join.clone())))
                                    .into_div()
                            },
                        )),
                )
            },
        ))
        .child(show(
            move || data.with(|p| p.location.is_some()),
            move || {
                let words = move || data.with(|p| p.location.clone().unwrap_or_default());
                let content = dynamic_view(
                    move || data.with(|p| p.location_href.is_some()),
                    move |linked: &bool| {
                        let t = text_bound(words).text_color(move || c.get().fg_muted);
                        if *linked {
                            let i = gui::Interaction::new();
                            div()
                                .named("event-card-location-link")
                                .role(Role::Link)
                                .focusable()
                                .interaction(i)
                                .cursor(Cursor::Pointer)
                                .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
                                .on_click(move |_| {
                                    if let Some(h) = k.latest.now(|p| p.location_href.clone()) {
                                        k.open(h);
                                    }
                                })
                                .child(t)
                                .into_element()
                        } else {
                            t.into_element()
                        }
                    },
                );
                detail(c, "event-card-location", glyphs::map_pin(), content)
            },
        ))
        .child(show(
            move || data.with(|p| !p.attendees.is_empty()),
            move || detail(c, "event-card-guests", glyphs::users(), guests(k)),
        ))
        .child(show(
            move || data.with(|p| p.calendar.is_some()),
            move || {
                detail(
                    c,
                    "event-card-calendar-name",
                    Icon::Square,
                    text_bound(move || data.with(|p| p.calendar.clone().unwrap_or_default()))
                        .text_color(move || c.get().fg_muted),
                )
            },
        ))
        .child(show(
            move || data.with(|p| p.description.is_some()),
            move || {
                div().padding_left(58.0).child(
                    text_bound(move || data.with(|p| p.description.clone().unwrap_or_default()))
                        .named("event-card-description")
                        .line_clamp(3)
                        .text_color(move || c.get().fg_muted),
                )
            },
        ));
    let footer = div()
        .display(Display::Flex)
        .align_items(Align::Center)
        .gap(10.0)
        .padding_x(16.0)
        .padding_y(10.0)
        .border_top(1.0)
        .border_color(move || c.get().border)
        .child(show(
            move || !k.cancelled(),
            move || {
                div()
                    .display(Display::Flex)
                    .align_items(Align::Center)
                    .gap(10.0)
                    .child(
                        text_bound(move || data.with(|p| p.labels.going.clone()))
                            .aria_hidden(true)
                            .text_color(move || c.get().fg_muted),
                    )
                    .child(replies(k))
            },
        ))
        .child(div().flex_grow(1.0))
        .child(show(
            move || data.with(|p| p.add_to_calendar) && !k.cancelled(),
            move || calendar_menu(k, false),
        ));
    div()
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .child(
            div()
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .gap(14.0)
                .padding(16.0)
                .child(head)
                .child(show(
                    move || data.with(|p| !p.conflicts.is_empty()) && !k.cancelled(),
                    move || conflict_note(k),
                ))
                .child(details),
        )
        .child(show(
            move || k.failure.get().is_some(),
            move || {
                div()
                    .named("event-card-reply-error")
                    .role(Role::Alert)
                    .padding_x(16.0)
                    .padding_bottom(10.0)
                    .text_size(12.0)
                    .text_color(move || c.get().status.red.fg)
                    .child(text_bound(move || k.failure.get().unwrap_or_default()))
            },
        ))
        .child(footer)
}

fn compact_row(k: Event) -> Div {
    let Event { c, data, .. } = k;
    div()
        .named("event-card-compact")
        .display(Display::Flex)
        .align_items(Align::Center)
        .gap(12.0)
        .padding(12.0)
        .child(leaf(k, 38.0))
        .child(
            div()
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .gap(3.0)
                .flex_grow(1.0)
                .min_width(0.0)
                .child(
                    div()
                        .display(Display::Flex)
                        .align_items(Align::Center)
                        .gap(8.0)
                        .child(
                            text_bound(move || data.with(|p| p.title.clone()))
                                .named("event-card-title")
                                .font_weight(500)
                                .line_clamp(1)
                                .line_through(move || k.cancelled()),
                        )
                        .child(show(
                            move || data.with(|p| !p.conflicts.is_empty()) && !k.cancelled(),
                            move || {
                                div()
                                    .named("event-card-overlap")
                                    .role(Role::Note)
                                    .aria_label(move || data.with(EventCardProps::conflict_text))
                                    .display(Display::Flex)
                                    .align_items(Align::Center)
                                    .gap(4.0)
                                    .text_size(11.0)
                                    .text_color(move || c.get().status.amber.fg)
                                    .child(icon(Icon::TriangleAlert).size(11.0).aria_hidden(true))
                                    .child(
                                        text_bound(move || data.with(|p| p.labels.overlap.clone())).aria_hidden(true),
                                    )
                            },
                        )),
                )
                .child(
                    text_bound(move || {
                        data.with(|p| {
                            let mut s = p.when_text().unwrap_or_default();
                            if let Some(l) = &p.location {
                                s.push_str(&format!(" \u{b7} {l}"));
                            }
                            s
                        })
                    })
                    .named("event-card-when")
                    .text_size(12.0)
                    .line_clamp(1)
                    .text_color(move || c.get().fg_muted),
                ),
        )
        .child(show(
            move || k.rsvp().is_some() && !k.cancelled(),
            move || {
                div()
                    .named("event-card-my-reply")
                    .display(Display::Flex)
                    .align_items(Align::Center)
                    .gap(4.0)
                    .text_size(12.0)
                    .text_color(move || c.get().fg_muted)
                    .child(icon(Icon::Check).size(12.0).aria_hidden(true))
                    .child(text_bound(move || {
                        let i = k
                            .rsvp()
                            .and_then(|r| Rsvp::ALL.iter().position(|x| *x == r))
                            .unwrap_or(0);
                        data.with(|p| p.labels.replied.get(i).cloned().unwrap_or_default())
                    }))
            },
        ))
        .child(show(
            move || data.with(|p| p.video_url.is_some()) && !k.cancelled(),
            move || {
                button(ButtonVariant::Secondary, ButtonSize::Xs)
                    .named("event-card-join")
                    .on_click(move |_| k.join())
                    .child(icon(glyphs::video()).size(12.0))
                    .child(text_bound(move || data.with(|p| p.labels.join.clone())))
                    .into_div()
            },
        ))
        .child(show(
            move || data.with(|p| p.add_to_calendar) && !k.cancelled(),
            move || calendar_menu(k, true),
        ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::composer::zone::time_of;

    fn review() -> CalendarEvent {
        // 2026-10-29T14:00:00Z to 14:45.
        let start = time_of(1_793_282_400);
        CalendarEvent {
            title: "Checkout redesign review; v2, final".to_owned(),
            start,
            end: time_of(1_793_285_100),
            all_day: false,
            location: Some("Room 3B".to_owned()),
            description: Some("Walk through\nthe new step".to_owned()),
            url: None,
        }
    }

    #[test]
    fn ics_escapes_folds_at_75_octets_and_keeps_a_stable_uid() {
        let e = review();
        let ics = build_ics(&e);
        assert!(ics.contains("DTSTART:20261029T140000Z\r\nDTEND:20261029T144500Z"));
        assert!(ics.contains("SUMMARY:Checkout redesign review\\; v2\\, final"));
        assert!(ics.contains("DESCRIPTION:Walk through\\nthe new step"));
        assert_eq!(build_ics(&e), ics, "the same event, the same UID");
        let long = CalendarEvent {
            description: Some("\u{e9}".repeat(80)),
            ..e
        };
        for line in build_ics(&long).split("\r\n") {
            assert!(line.len() <= 75, "{line}");
        }
    }

    #[test]
    fn calendar_links_carry_every_field() {
        let g = google_calendar_url(&review());
        assert!(g.starts_with("https://calendar.google.com/calendar/render?action=TEMPLATE&text=Checkout%20redesign"));
        assert!(g.contains("&dates=20261029T140000Z/20261029T144500Z") && g.contains("&location=Room%203B"));
        let o = outlook_calendar_url(&review());
        assert!(o.contains("startdt=2026-10-29T14%3A00%3A00Z"));
    }

    #[test]
    fn the_time_line_reads_in_the_zone_and_the_second_zone() {
        let p = EventCardProps::new("Review", time_of(1_793_282_400), time_of(1_793_285_100))
            .time_zone(Some(ScheduleZone::eu("Europe/Lisbon", 0)))
            .secondary_time_zone(Some(ScheduleZone::us("America/New_York", -300)))
            .secondary_time_zone_label(Some("New York".to_owned()));
        // 29 Oct 2026: Lisbon is back on UTC (EU ends the last Sunday of October); New York is still on summer time.
        assert_eq!(
            p.when_text().as_deref(),
            Some("Thu 29 Oct \u{b7} 14:00 to 14:45 (45 min) UTC")
        );
        assert_eq!(p.secondary_text().as_deref(), Some("10:00 to 10:45 in New York"));
        let summit = EventCardProps::new("Web Summit", time_of(1_794_182_400), time_of(1_794_528_000)).all_day(true);
        assert_eq!(
            summit.when_text().as_deref(),
            Some("Mon 9 Nov \u{b7} All day, to Thu 12 Nov")
        );
    }
}
