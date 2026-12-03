//! Agent schedule: when an agent runs on its own. The schedule is written in plain words ("Weekdays at 09:00",
//! "Every 15 minutes", "On day 1 of every month at 06:00") or as cron, beside a time zone and a switch that pauses
//! it, over the next runs worked out in that zone. Plain words cover every 15 minutes, every hour, every N hours,
//! every day, weekdays, weekends or one weekday at a time, and a day of the month at a time; a cron the words cannot
//! say opens in Cron.
//!
//! Under the field a line says what was understood ("Understood as 0 9 * * 1-5") or how to write one that works;
//! Enter applies (taken, so a surrounding form is not sent, and left to an input method while it composes). An entry
//! that does not read marks the field invalid. The caller hears only valid crons.
//!
//! gui has no time-zone database (filed): a zone is a typed rule ([`ScheduleZone`]), its standard offset and
//! its daylight-saving rule (none, the EU's, the US's or Australia's), and runs are local times under the offset in
//! force at each instant. A local time the clock skips (02:30 on the morning it springs forward) runs when the clock
//! has moved on, the gap later; one it repeats runs once, at the first (the "compatible" rule of TC39 Temporal).

use std::time::{Duration, SystemTime};

use gui::component::{each, once, show};
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{
    Bind, Callback, Computed, Element, Icon, Model, NamedKey, Role, Signal, TextField, clock, div, icon, text,
    text_bound,
};
use shadcn::{FormControl, input, native_select, native_select_option, switch};

use crate::agents::parts::use_now;
use crate::composer::ScheduleZone;
use crate::composer::zone::{civil, seconds_of, time_of, weekday};
use crate::theme::{ChatcnHandle, use_chatcn};

/// Local minutes since 1970 on `zone`'s wall clock at `utc` seconds.
fn local_minute(zone: &ScheduleZone, utc: i64) -> i64 {
    zone.local_seconds(utc).div_euclid(60)
}

/// The instant (UTC seconds) `zone`'s wall clock reads local minute `local`.
fn instant(zone: &ScheduleZone, local: i64) -> i64 {
    zone.instant(local.saturating_mul(60))
}

/// A schedule: its cron, its zone's name and whether it runs.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct AgentScheduleValue {
    /// Five fields: minute, hour, day of month, month, weekday.
    pub cron: String,
    /// The zone's name: Europe/Berlin.
    pub time_zone: String,
    /// Runs while on; paused while off.
    pub enabled: bool,
}

impl AgentScheduleValue {
    /// `cron` in `time_zone`, on.
    #[must_use]
    pub fn new(cron: impl Into<String>, time_zone: impl Into<String>) -> Self {
        Self {
            cron: cron.into(),
            time_zone: time_zone.into(),
            enabled: true,
        }
    }

    setters!(cron: String, time_zone: String, enabled: bool);
}

impl Default for AgentScheduleValue {
    fn default() -> Self {
        Self::new("0 9 * * 1-5", "UTC")
    }
}

/// What an agent schedule shows.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct AgentScheduleProps {
    /// The zones offered; a value's zone missing here is offered too, under its rule when it is a common zone,
    /// else at UTC.
    pub time_zones: Vec<ScheduleZone>,
    /// How many runs to show. Default 5.
    pub count: usize,
    /// The moment runs are counted from; `None` is the wall clock, read again each minute.
    pub now: Option<SystemTime>,
    /// The field's name: "When to run".
    pub label: String,
}

impl Default for AgentScheduleProps {
    fn default() -> Self {
        Self {
            time_zones: default_zones(),
            count: 5,
            now: None,
            label: "When to run".to_owned(),
        }
    }
}

impl AgentScheduleProps {
    setters!(time_zones: Vec<ScheduleZone>, count: usize, now: Option<SystemTime>, label: String);
}

/// Common zones, each under its summer-time rule.
fn default_zones() -> Vec<ScheduleZone> {
    ScheduleZone::common()
}

// ---------------------------------------------------------------------------------------------------------------
// Cron

/// A parsed cron: the minutes, hours, days, months and weekdays it runs on, as bit sets.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Cron {
    minutes: u64,
    hours: u64,
    days: u64,
    months: u64,
    weekdays: u64,
    /// Day and weekday both restricted: either matches (cron's rule).
    either_day: bool,
}

/// A field of a cron: its name, its range and the names it takes.
struct Field {
    name: &'static str,
    min: u32,
    max: u32,
    names: &'static [&'static str],
}

const FIELDS: [Field; 5] = [
    Field {
        name: "minute",
        min: 0,
        max: 59,
        names: &[],
    },
    Field {
        name: "hour",
        min: 0,
        max: 23,
        names: &[],
    },
    Field {
        name: "day of the month",
        min: 1,
        max: 31,
        names: &[],
    },
    Field {
        name: "month",
        min: 1,
        max: 12,
        names: &[
            "jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec",
        ],
    },
    Field {
        name: "weekday",
        min: 0,
        max: 7,
        names: &["sun", "mon", "tue", "wed", "thu", "fri", "sat"],
    },
];

const HOW_TO_CRON: &str = "Cron takes five fields: minute, hour, day, month, weekday. For example 0 9 * * 1-5.";
const HOW_TO_WORDS: &str =
    "Try \u{201c}every 15 minutes\u{201d}, \u{201c}weekdays at 09:00\u{201d} or \u{201c}every Monday at 17:30\u{201d}.";

fn bit(n: u32) -> u64 {
    1u64.checked_shl(n).unwrap_or(0)
}

fn has(set: u64, n: u32) -> bool {
    set & bit(n) != 0
}

/// One value of `f`: a number, or a name (`mon`, `jan`).
fn value_of(f: &Field, s: &str) -> Result<u32, String> {
    let n = match s.parse::<u32>() {
        Ok(n) => n,
        Err(_) => {
            let lower = s.to_ascii_lowercase();
            let at = f
                .names
                .iter()
                .position(|n| *n == lower)
                .and_then(|i| u32::try_from(i).ok())
                .ok_or_else(|| format!("Can\u{2019}t read \u{201c}{s}\u{201d} as a {}.", f.name))?;
            at.saturating_add(f.min)
        }
    };
    if (f.min..=f.max).contains(&n) {
        Ok(n)
    } else {
        Err(format!("The {} {n} is outside {}\u{2013}{}.", f.name, f.min, f.max))
    }
}

/// The set one field names: lists of `*`, `a`, `a-b`, each with an optional `/step`.
fn parse_field(f: &Field, s: &str) -> Result<u64, String> {
    let mut set = 0u64;
    for part in s.split(',') {
        let (range, step) = match part.split_once('/') {
            Some((r, st)) => {
                let st = st
                    .parse::<u32>()
                    .ok()
                    .filter(|st| *st > 0)
                    .ok_or_else(|| format!("Can\u{2019}t read the step \u{201c}{st}\u{201d}."))?;
                (r, st)
            }
            None => (part, 1),
        };
        let (from, to) = if range == "*" {
            (f.min, f.max)
        } else if let Some((a, b)) = range.split_once('-') {
            let (a, b) = (value_of(f, a)?, value_of(f, b)?);
            if a > b {
                return Err(format!("The {} range {range} runs backwards.", f.name));
            }
            (a, b)
        } else {
            let a = value_of(f, range)?;
            // `5/15` is 5, 20, 35, 50.
            (a, if part.contains('/') { f.max } else { a })
        };
        let mut n = from;
        while n <= to {
            set |= bit(n);
            n = n.saturating_add(step);
            if n == u32::MAX {
                break;
            }
        }
    }
    Ok(set)
}

impl Cron {
    fn parse(s: &str) -> Result<Self, String> {
        let parts: Vec<&str> = s.split_whitespace().collect();
        if parts.len() != 5 {
            return Err(HOW_TO_CRON.to_owned());
        }
        let mut sets = [0u64; 5];
        for ((set, f), p) in sets.iter_mut().zip(&FIELDS).zip(&parts) {
            *set = parse_field(f, p)?;
        }
        let [minutes, hours, days, months, mut weekdays] = sets;
        // 7 is Sunday too.
        if has(weekdays, 7) {
            weekdays = (weekdays & !bit(7)) | bit(0);
        }
        let star = |i: usize| parts.get(i).is_some_and(|p| p.starts_with('*'));
        Ok(Self {
            minutes,
            hours,
            days,
            months,
            weekdays,
            either_day: !star(2) && !star(4),
        })
    }

    fn runs_on(&self, day: i64) -> bool {
        let (_, month, dom) = civil(day);
        if !has(self.months, month) {
            return false;
        }
        let (on_day, on_weekday) = (has(self.days, dom), has(self.weekdays, weekday(day)));
        if self.either_day {
            on_day || on_weekday
        } else {
            on_day && on_weekday
        }
    }

    /// The next `count` runs after the minute holding `after`, in `zone`, earliest first.
    ///
    /// The search walks local days and stops at `count` runs, or after a whole Gregorian cycle with none: the
    /// calendar, weekdays included, repeats every 146 097 days (400 years, a whole number of weeks), so a cron with
    /// no day in one cycle has none ever, and one with a day has one in every cycle.
    fn next(&self, after: SystemTime, zone: &ScheduleZone, count: usize) -> Vec<SystemTime> {
        const CYCLE: i64 = 146_097;
        let mut runs: Vec<i64> = Vec::new();
        if count == 0 {
            return Vec::new();
        }
        let after = seconds_of(after);
        let floor = after.div_euclid(60).saturating_mul(60);
        // A day early: the offset can put the first run on the local day before `after`'s.
        let mut day = local_minute(zone, after).div_euclid(1_440).saturating_sub(1);
        let mut quiet = 0i64;
        while runs.len() < count && quiet < CYCLE {
            if self.runs_on(day) {
                quiet = 0;
                let mut today: Vec<i64> = (0..24)
                    .filter(|h| has(self.hours, *h))
                    .flat_map(|h| {
                        (0..60)
                            .filter(|m| has(self.minutes, *m))
                            .map(move |m| i64::from(h.saturating_mul(60).saturating_add(m)))
                    })
                    .map(|minute| instant(zone, day.saturating_mul(1_440).saturating_add(minute)))
                    .filter(|t| *t > floor)
                    .collect();
                // A skipped minute moved on can land on, or past, one the clock does show.
                today.sort_unstable();
                for t in today {
                    if runs.len() < count && runs.last().is_none_or(|last| t > *last) {
                        runs.push(t);
                    }
                }
            } else {
                quiet = quiet.saturating_add(1);
            }
            day = day.saturating_add(1);
        }
        runs.into_iter().map(time_of).collect()
    }
}

/// Whether `cron` reads, and what is wrong with it if not.
pub fn check_cron(cron: &str) -> Result<(), String> {
    Cron::parse(cron).map(|_| ())
}

/// The next `count` runs of `cron` after the minute holding `after`, at local times in `zone`; fewer only when it
/// runs fewer times ever, none when it does not read or never runs.
#[must_use]
pub fn next_runs(cron: &str, after: SystemTime, zone: &ScheduleZone, count: usize) -> Vec<SystemTime> {
    Cron::parse(cron).map_or_else(|_| Vec::new(), |c| c.next(after, zone, count))
}

// ---------------------------------------------------------------------------------------------------------------
// Plain words

const WEEKDAYS: [&str; 7] = [
    "Sunday",
    "Monday",
    "Tuesday",
    "Wednesday",
    "Thursday",
    "Friday",
    "Saturday",
];

/// The plain words for `cron`, when it is one plain words can say: `0 9 * * 1-5` is "Weekdays at 09:00". Words are
/// given only when [`parse_schedule_words`] reads them back to the same schedule; otherwise it stays in cron.
#[must_use]
pub fn schedule_words(cron: &str) -> Option<String> {
    let want = Cron::parse(cron).ok()?;
    let words = words_for(cron)?;
    let back = parse_schedule_words(&words).and_then(|c| Cron::parse(&c).ok())?;
    (back == want).then_some(words)
}

/// The plain words `cron` looks like, unchecked.
fn words_for(cron: &str) -> Option<String> {
    let f: Vec<&str> = cron.split_whitespace().collect();
    let [mi, h, dom, mon, dow] = f.as_slice() else {
        return None;
    };
    let plain = |s: &str| s.parse::<u32>().ok();
    let rest_any = *dom == "*" && *mon == "*" && *dow == "*";
    if rest_any && *h == "*" {
        if *mi == "*" {
            return Some("Every minute".to_owned());
        }
        if *mi == "0" {
            return Some("Every hour".to_owned());
        }
        let n = mi.strip_prefix("*/").and_then(plain)?;
        return Some(if n == 1 {
            "Every minute".to_owned()
        } else {
            format!("Every {n} minutes")
        });
    }
    if rest_any
        && *mi == "0"
        && let Some(n) = h.strip_prefix("*/").and_then(plain)
    {
        return Some(if n == 1 {
            "Every hour".to_owned()
        } else {
            format!("Every {n} hours")
        });
    }
    let at = format!("{:02}:{:02}", plain(h)?, plain(mi)?);
    if *mon != "*" {
        return None;
    }
    match (*dom, *dow) {
        ("*", "*") => Some(format!("Every day at {at}")),
        ("*", "1-5") => Some(format!("Weekdays at {at}")),
        ("*", "0,6" | "6,0") => Some(format!("Weekends at {at}")),
        ("*", d) => {
            let d = usize::try_from(plain(d)?).ok()?;
            Some(format!("Every {} at {at}", WEEKDAYS.get(d % 7)?))
        }
        (d, "*") => Some(format!("On day {} of every month at {at}", plain(d)?)),
        _ => None,
    }
}

/// A time of day: `09:00`, `9`, `9am`, `5:30 pm`, `noon`, `midnight`.
fn parse_time(s: &str) -> Option<(u32, u32)> {
    match s {
        "noon" => return Some((12, 0)),
        "midnight" => return Some((0, 0)),
        _ => {}
    }
    let s = s.replace('.', "");
    let (clock, half) = if let Some(c) = s.strip_suffix("am") {
        (c.trim(), Some(false))
    } else if let Some(c) = s.strip_suffix("pm") {
        (c.trim(), Some(true))
    } else {
        (s.trim(), None)
    };
    let (h, m) = match clock.split_once(':') {
        Some((h, m)) if m.len() == 2 => (h.parse::<u32>().ok()?, m.parse::<u32>().ok()?),
        Some(_) => return None,
        None => (clock.parse::<u32>().ok()?, 0),
    };
    let h = match half {
        Some(pm) if (1..=12).contains(&h) => (h % 12).saturating_add(if pm { 12 } else { 0 }),
        Some(_) => return None,
        None => h,
    };
    (h < 24 && m < 60).then_some((h, m))
}

/// A day of the month: `1`, `1st`, `22nd`.
fn parse_day(s: &str) -> Option<u32> {
    let n = s.trim_end_matches(|c: char| c.is_ascii_alphabetic());
    n.parse::<u32>().ok().filter(|d| (1..=31).contains(d))
}

/// A weekday's number from its name: `monday`, `mondays`, `mon`.
fn parse_weekday(s: &str) -> Option<usize> {
    let s = s.strip_suffix('s').unwrap_or(s);
    WEEKDAYS.iter().position(|d| {
        let d = d.to_ascii_lowercase();
        d == s || d.get(..3) == Some(s)
    })
}

/// The cron plain words mean: "weekdays at 09:00" is `0 9 * * 1-5`; `None` when they do not read.
#[must_use]
pub fn parse_schedule_words(words: &str) -> Option<String> {
    let s = words
        .trim()
        .trim_end_matches('.')
        .to_lowercase()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    let s = s.strip_prefix("run ").unwrap_or(&s);
    match s {
        "every minute" => return Some("* * * * *".to_owned()),
        "every hour" | "hourly" => return Some("0 * * * *".to_owned()),
        _ => {}
    }
    if let Some(rest) = s.strip_prefix("every ")
        && let Some((n, unit)) = rest.split_once(' ')
        && let Ok(n) = n.parse::<u32>()
    {
        return match unit {
            "minute" | "minutes" | "min" | "mins" if (1..=59).contains(&n) => Some(if n == 1 {
                "* * * * *".to_owned()
            } else {
                format!("*/{n} * * * *")
            }),
            "hour" | "hours" if (1..=23).contains(&n) => Some(if n == 1 {
                "0 * * * *".to_owned()
            } else {
                format!("0 */{n} * * *")
            }),
            _ => None,
        };
    }
    let (when, time) = s.rsplit_once(" at ")?;
    let (h, m) = parse_time(time.trim())?;
    let days = match when {
        "every day" | "daily" | "each day" => "* * *".to_owned(),
        "weekdays" | "every weekday" | "on weekdays" | "each weekday" => "* * 1-5".to_owned(),
        "weekends" | "every weekend" | "on weekends" => "* * 0,6".to_owned(),
        other => {
            let day = [
                "on day ",
                "on the ",
                "monthly on the ",
                "every month on the ",
                "every month on day ",
            ]
            .iter()
            .find_map(|p| other.strip_prefix(p))
            .map(|d| {
                let d = ["of every month", "of each month", "of the month"]
                    .iter()
                    .find_map(|t| d.strip_suffix(t))
                    .unwrap_or(d);
                d.trim()
            });
            if let Some(d) = day {
                format!("{} * *", parse_day(d)?)
            } else {
                let name = ["every ", "on ", "each "]
                    .iter()
                    .find_map(|p| other.strip_prefix(p))
                    .unwrap_or(other);
                format!("* * {}", parse_weekday(name)?)
            }
        }
    };
    Some(format!("{m} {h} {days}"))
}

// ---------------------------------------------------------------------------------------------------------------
// Calendar

const MONTHS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

/// A run as the list says it, in `zone` under the offset in force then: "Fri, Oct 30, 09:00 AM".
#[must_use]
pub fn format_run(t: SystemTime, zone: &ScheduleZone) -> String {
    let local = local_minute(zone, seconds_of(t));
    let (day, minute) = (local.div_euclid(1440), local.rem_euclid(1440));
    let (_, month, dom) = civil(day);
    let (h, m) = (minute.div_euclid(60), minute.rem_euclid(60));
    let h12 = match h.rem_euclid(12) {
        0 => 12,
        h => h,
    };
    let wd = WEEKDAYS
        .get(usize::try_from(weekday(day)).unwrap_or(0))
        .and_then(|d| d.get(..3))
        .unwrap_or("");
    let mon = MONTHS
        .get(usize::try_from(month.saturating_sub(1)).unwrap_or(0))
        .copied()
        .unwrap_or("");
    format!(
        "{wd}, {mon} {dom}, {h12:02}:{m:02} {}",
        if h < 12 { "AM" } else { "PM" }
    )
}

// ---------------------------------------------------------------------------------------------------------------
// The element

/// How the schedule is written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Mode {
    Words,
    Cron,
}

/// The draft as `mode` reads it: a cron, or what is wrong.
fn read(mode: Mode, draft: &str) -> Result<String, String> {
    match mode {
        Mode::Cron => {
            let cron = draft.split_whitespace().collect::<Vec<_>>().join(" ");
            Cron::parse(&cron).map(|_| cron)
        }
        Mode::Words => parse_schedule_words(draft).ok_or_else(|| HOW_TO_WORDS.to_owned()),
    }
}

/// An agent schedule being built: the schedule is the caller's (`value`, `model`) or its own (`default_value`).
#[must_use]
pub struct AgentSchedule {
    props: gui::value::Value<AgentScheduleProps>,
    value: Bind<AgentScheduleValue>,
}

/// An agent schedule over `props` (a value, or a closure).
pub fn agent_schedule<M>(props: impl IntoValue<AgentScheduleProps, M>) -> AgentSchedule {
    AgentSchedule {
        props: props.into_value(),
        value: Bind::default(),
    }
}

impl AgentSchedule {
    /// The schedule is the caller's, both ways.
    pub fn model(mut self, model: impl Into<Model<AgentScheduleValue>>) -> Self {
        self.value = self.value.with_model(model);
        self
    }

    /// The schedule is the caller's, read from `value`; changes go to [`Self::on_value_change`].
    pub fn value<M>(mut self, value: impl IntoValue<AgentScheduleValue, M>) -> Self {
        let value = value.into_value();
        self.value = self.value.with_value(move || crate::read(&value));
        self
    }

    /// The schedule starts at `value`, kept by the element.
    pub fn default_value(mut self, value: AgentScheduleValue) -> Self {
        self.value = self.value.with_default(value);
        self
    }

    /// Hears every change; its cron always reads.
    pub fn on_value_change(mut self, f: impl Into<Callback<AgentScheduleValue>>) -> Self {
        self.value = self.value.on_change(f);
        self
    }
}

impl IntoElement for AgentSchedule {
    fn into_element(self) -> Element {
        let Self { props, value } = self;
        once::component(move || {
            let c = use_chatcn();
            let data = Computed::new(move || crate::read(&props));
            let value = once::use_model(value);
            let applied = move || value.with(|v| v.cron.clone()).unwrap_or_default();
            let first = gui::untrack(applied);
            let first_words = schedule_words(&first);
            let mode = Signal::new(if first_words.is_some() { Mode::Words } else { Mode::Cron });
            let draft = Signal::new(first_words.unwrap_or(first));
            // An Enter found the draft unreadable: the field is marked until it reads.
            let tried = Signal::new(false);
            let field = TextField::new(draft.get_untracked());
            let reading = Computed::new(move || draft.with(|d| read(mode.get(), d)));
            let invalid = move || tried.get() && reading.with(Result::is_err);
            // A schedule set from outside replaces the draft.
            gui::watch(applied, move |cron, _| {
                let shown = reading.with_untracked(|r| r.as_ref().ok().cloned());
                if shown.as_deref() == Some(cron.as_str()) {
                    return;
                }
                let words = schedule_words(cron);
                if words.is_none() {
                    mode.set(Mode::Cron);
                }
                draft.set(match mode.get_untracked() {
                    Mode::Words => words.unwrap_or_default(),
                    Mode::Cron => cron.clone(),
                });
                tried.set(false);
            });
            let switch_to = move |to: Mode| {
                if mode.get_untracked() == to {
                    return;
                }
                let cron = reading
                    .with_untracked(|r| r.as_ref().ok().cloned())
                    .unwrap_or_else(|| gui::untrack(applied));
                draft.set(match to {
                    Mode::Words => schedule_words(&cron).unwrap_or_default(),
                    Mode::Cron => cron,
                });
                mode.set(to);
                tried.set(false);
            };
            let apply = move || match reading.get_untracked() {
                Ok(cron) => {
                    tried.set(false);
                    value.update(|v| v.cron = cron);
                }
                Err(_) => tried.set(true),
            };
            let hint = move || match reading.get() {
                Ok(cron) => match mode.get() {
                    Mode::Words => format!("Understood as {cron}"),
                    Mode::Cron => schedule_words(&cron).unwrap_or_else(|| "A custom schedule".to_owned()),
                },
                Err(how) => how,
            };
            let zone = Computed::new(move || {
                let name = value.with(|v| v.time_zone.clone()).unwrap_or_default();
                data.with(|p| p.time_zones.iter().find(|z| z.name == name).cloned())
                    .or_else(|| default_zones().into_iter().find(|z| z.name == name))
                    .unwrap_or_else(|| ScheduleZone::fixed(name, 0))
            });
            let enabled = Computed::new(move || value.with(|v| v.enabled).unwrap_or(false));
            let fixed_now = Computed::new(move || data.with(|p| p.now));
            let start = gui::clock::current_time();
            let wall = clock::wall_time();
            let tick = use_now(Duration::from_secs(30), move || {
                enabled.get() && fixed_now.get().is_none()
            });
            let now = Computed::new(move || match fixed_now.get() {
                Some(t) => t,
                None => wall.checked_add(tick.get().saturating_sub(start)).unwrap_or(wall),
            });
            // The schedule in force; a draft counts once Enter applies it.
            let runs = Computed::new(move || {
                let count = data.with(|p| p.count);
                zone.with(|z| next_runs(&applied(), now.get(), z, count))
            });
            // Read straight from the value, not through `enabled`: a show whose condition is a computed of the
            // signal the list below also reads loses the list's update (filed).
            let on = move || value.with(|v| v.enabled).unwrap_or(false);
            let zones = move || {
                let mut names: Vec<String> = data.with(|p| p.time_zones.iter().map(|z| z.name.clone()).collect());
                let own = zone.with(|z| z.name.clone());
                if !names.contains(&own) {
                    names.push(own);
                }
                names.iter().map(|n| native_select_option(n, n)).collect::<Vec<_>>()
            };
            let label = move || data.with(|p| p.label.clone());
            div()
                .named("agent-schedule")
                .role(Role::Group)
                .aria_label(move || Some(label()))
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .gap(8.0)
                .width(Length::Fraction(1.0))
                .child(
                    div()
                        .display(Display::Flex)
                        .align_items(Align::Center)
                        .justify_content(Justify::Between)
                        .gap(8.0)
                        .child(
                            text_bound(label)
                                .text_size(13.0)
                                .font_weight(500)
                                .text_color(move || c.get().fg),
                        )
                        .child(
                            div()
                                .named("agent-schedule-modes")
                                .role(Role::Group)
                                .aria_label("Write as")
                                .display(Display::Flex)
                                .padding(2.0)
                                .gap(2.0)
                                .radius(move || c.get().radius.md)
                                .background(move || c.get().fill)
                                .child(mode_button(c, "Plain words", Mode::Words, mode, switch_to))
                                .child(mode_button(c, "Cron", Mode::Cron, mode, switch_to)),
                        ),
                )
                .child(
                    input()
                        .named("agent-schedule-input")
                        .field(field)
                        .model(draft)
                        .invalid(invalid)
                        .placeholder(move || match mode.get() {
                            Mode::Words => "Weekdays at 09:00".to_owned(),
                            Mode::Cron => "0 9 * * 1-5".to_owned(),
                        })
                        .map(move |t| {
                            t.aria_label(move || Some(label()))
                                .aria_description(hint)
                                .on_key_down(move |ev| {
                                    if !ev.is(NamedKey::Enter) {
                                        return false;
                                    }
                                    // Enter picks the input method's candidate while it composes.
                                    if field.edit.with_untracked(|e| e.preedit().is_none()) {
                                        apply();
                                    }
                                    true
                                })
                        }),
                )
                .child(
                    text_bound(hint)
                        .named("agent-schedule-hint")
                        .text_size(12.0)
                        .text_color(move || {
                            if invalid() {
                                c.get().status.red.fg
                            } else {
                                c.get().fg_subtle
                            }
                        }),
                )
                .child(
                    div()
                        .display(Display::Flex)
                        .align_items(Align::Center)
                        .justify_content(Justify::Between)
                        .flex_wrap(true)
                        .gap(12.0)
                        .padding_top(8.0)
                        .child(
                            div()
                                .display(Display::Flex)
                                .align_items(Align::Center)
                                .gap(8.0)
                                .child(text("Time zone").text_size(13.0).text_color(move || c.get().fg_muted))
                                .child(
                                    native_select(zones)
                                        .value(move || zone.with(|z| z.name.clone()))
                                        .on_change(move |name: String| value.update(|v| v.time_zone = name))
                                        .class(|d, chevron| {
                                            (d.named("agent-schedule-zone").aria_label("Time zone"), chevron)
                                        }),
                                ),
                        )
                        .child(
                            div()
                                .display(Display::Flex)
                                .align_items(Align::Center)
                                .gap(8.0)
                                .child(text("Run on schedule").text_size(13.0).text_color(move || c.get().fg))
                                .child(
                                    switch()
                                        .checked(move || enabled.get())
                                        .on_change(move |on: bool| value.update(|v| v.enabled = on))
                                        .class(|d| d.named("agent-schedule-enabled").aria_label("Run on schedule")),
                                ),
                        ),
                )
                .child(
                    text("Next runs")
                        .text_size(12.0)
                        .font_weight(500)
                        .padding_top(8.0)
                        .text_color(move || c.get().fg_muted),
                )
                .child(show(on, move || run_list(c, runs, zone)))
                .child(show(
                    move || !on(),
                    move || {
                        text("Paused. Turn the schedule on to queue runs.")
                            .named("agent-schedule-paused")
                            .text_size(13.0)
                            .text_color(move || c.get().fg_muted)
                    },
                ))
        })
        .into_element()
    }
}

/// One of the two ways to write the schedule.
fn mode_button(
    c: ChatcnHandle,
    label: &'static str,
    to: Mode,
    mode: Signal<Mode>,
    switch_to: impl Fn(Mode) + Copy + 'static,
) -> impl IntoElement {
    let i = Interaction::new();
    let on = move || mode.get() == to;
    div()
        .named("agent-schedule-mode")
        .role(Role::Button)
        .focusable()
        .interaction(i)
        .aria_label(label)
        .aria_pressed(move || Some(gui::Toggled::from(on())))
        .padding_x(8.0)
        .padding_y(3.0)
        .radius(move || c.get().radius.sm)
        .text_size(12.0)
        .font_weight(500)
        .cursor(Cursor::Pointer)
        .background(move || on().then(|| c.get().bg))
        .border(1.0)
        .border_color(move || if on() { c.get().border } else { gui::Color::TRANSPARENT })
        .text_color(move || if on() { c.get().fg } else { c.get().fg_subtle })
        .ring(move || i.focus_visible().then(|| gui::Ring::new(2.0, c.get().accent)))
        .on_click(move |_| switch_to(to))
        .on_key_down(move |ev| {
            let hit = ev.is(NamedKey::Enter) || ev.is(NamedKey::Space);
            if hit {
                switch_to(to);
            }
            hit
        })
        .child(text(label))
}

/// The next runs, the first one stronger.
fn run_list(c: ChatcnHandle, runs: Computed<Vec<SystemTime>>, zone: Computed<ScheduleZone>) -> impl IntoElement {
    div()
        .named("agent-schedule-runs")
        .role(Role::List)
        .aria_label("Next runs")
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(4.0)
        .child(each(
            move || runs.get(),
            |t: &SystemTime| *t,
            move |row| {
                let first = move || row.index() == 0;
                div()
                    .named("agent-schedule-run")
                    .role(Role::ListItem)
                    .display(Display::Flex)
                    .align_items(Align::Center)
                    .gap(10.0)
                    .padding_y(4.0)
                    .child(
                        div()
                            .icon_size(14.0)
                            .text_color(move || c.get().fg_subtle)
                            .child(icon(Icon::Calendar)),
                    )
                    .child(
                        text_bound(move || zone.with(|z| format_run(row.item(), z)))
                            .text_size(13.0)
                            .font_weight(move || if first() { 500 } else { 400 })
                            .text_color(move || if first() { c.get().fg } else { c.get().fg_muted }),
                    )
            },
        ))
}
