//! Time zones as typed rules, and the calendar arithmetic chatcn's schedulers share (schedule send, agent schedule).
//!
//! gui has no time-zone database (filed): a [`ScheduleZone`] is a name, a standard offset and a [`DaylightRule`].
//! Every local time is read under the offset in force at that instant. A local time the clock skips (02:30 on the
//! morning it springs forward) happens the gap later; one it repeats happens once, at the first. This is the
//! "compatible" rule of TC39 Temporal, the one `java.time` and most cron daemons follow too.

use std::time::{Duration, SystemTime};

/// When a zone keeps summer time.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum DaylightRule {
    /// Never: the standard offset all year.
    None,
    /// The EU's: an hour ahead from the last Sunday of March to the last Sunday of October, both at 01:00 UTC.
    Eu,
    /// The US's: an hour ahead from the second Sunday of March to the first Sunday of November, both at 02:00 local.
    Us,
    /// Australia's (south-east): an hour ahead from the first Sunday of October to the first Sunday of April, at
    /// 02:00 local standard time.
    Au,
}

/// A time zone as a rule: its name, its standard offset and its summer-time rule.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub struct ScheduleZone {
    /// Its name, as shown: Europe/Berlin.
    pub name: String,
    /// Minutes ahead of UTC in standard (winter) time.
    pub standard_minutes: i32,
    /// When it keeps summer time, an hour ahead.
    pub daylight: DaylightRule,
}

/// Seconds in a day.
pub(crate) const DAY: i64 = 86_400;

impl ScheduleZone {
    /// Zone `name`, `standard_minutes` ahead of UTC, under `daylight`.
    #[must_use]
    pub fn new(name: impl Into<String>, standard_minutes: i32, daylight: DaylightRule) -> Self {
        Self {
            name: name.into(),
            standard_minutes,
            daylight,
        }
    }

    /// A zone at one offset all year: UTC, Asia/Kolkata at 330.
    #[must_use]
    pub fn fixed(name: impl Into<String>, minutes: i32) -> Self {
        Self::new(name, minutes, DaylightRule::None)
    }

    /// A zone under the EU's rule: Europe/Berlin at 60.
    #[must_use]
    pub fn eu(name: impl Into<String>, standard_minutes: i32) -> Self {
        Self::new(name, standard_minutes, DaylightRule::Eu)
    }

    /// A zone under the US's rule: America/New_York at -300.
    #[must_use]
    pub fn us(name: impl Into<String>, standard_minutes: i32) -> Self {
        Self::new(name, standard_minutes, DaylightRule::Us)
    }

    /// A zone under Australia's south-east rule: Australia/Sydney at 600.
    #[must_use]
    pub fn au(name: impl Into<String>, standard_minutes: i32) -> Self {
        Self::new(name, standard_minutes, DaylightRule::Au)
    }

    /// Common zones, each under its summer-time rule.
    #[must_use]
    pub fn common() -> Vec<Self> {
        use DaylightRule::{Au, Eu, None, Us};
        [
            ("UTC", 0, None),
            ("Europe/London", 0, Eu),
            ("Europe/Lisbon", 0, Eu),
            ("Europe/Berlin", 60, Eu),
            ("America/New_York", -300, Us),
            ("America/Chicago", -360, Us),
            ("America/Los_Angeles", -480, Us),
            ("Asia/Kolkata", 330, None),
            ("Asia/Singapore", 480, None),
            ("Asia/Tokyo", 540, None),
            ("Australia/Sydney", 600, Au),
        ]
        .into_iter()
        .map(|(n, o, rule)| Self::new(n, o, rule))
        .collect()
    }

    /// Minutes ahead of UTC at `utc`, seconds since 1970.
    #[must_use]
    pub fn offset_at(&self, utc: i64) -> i32 {
        let std = self.standard_minutes;
        // 02:00 local standard time on `day`, in UTC seconds.
        let two_standard = |day: i64| {
            day.saturating_mul(DAY)
                .saturating_add(7_200)
                .saturating_sub(i64::from(std).saturating_mul(60))
        };
        let (year, _, _) = civil(utc.div_euclid(DAY));
        let ahead = match self.daylight {
            DaylightRule::None => false,
            DaylightRule::Eu => {
                let start = last_sunday(year, 3).saturating_mul(DAY).saturating_add(3_600);
                let end = last_sunday(year, 10).saturating_mul(DAY).saturating_add(3_600);
                (start..end).contains(&utc)
            }
            DaylightRule::Us => {
                let start = two_standard(first_sunday(year, 3).saturating_add(7));
                // 02:00 summer time is 01:00 standard.
                let end = two_standard(first_sunday(year, 11)).saturating_sub(3_600);
                (start..end).contains(&utc)
            }
            DaylightRule::Au => {
                // Ends at 03:00 summer time, which is 02:00 standard.
                let end = two_standard(first_sunday(year, 4));
                let start = two_standard(first_sunday(year, 10));
                utc < end || utc >= start
            }
        };
        if ahead { std.saturating_add(60) } else { std }
    }

    /// Wall-clock seconds since 1970 in this zone at `utc` seconds.
    #[must_use]
    pub(crate) fn local_seconds(&self, utc: i64) -> i64 {
        utc.saturating_add(i64::from(self.offset_at(utc)).saturating_mul(60))
    }

    /// The instant (UTC seconds) wall-clock second `local` happens: once the offset in force then agrees. A skipped
    /// one happens the gap later; a repeated one, at the first.
    #[must_use]
    pub(crate) fn instant(&self, local: i64) -> i64 {
        let at = |offset: i32| local.saturating_sub(i64::from(offset).saturating_mul(60));
        let std = self.standard_minutes;
        if self.daylight == DaylightRule::None {
            return at(std);
        }
        // The earlier instant is the one under the larger offset.
        [std.saturating_add(60), std]
            .into_iter()
            .map(|offset| (offset, at(offset)))
            .find(|(offset, t)| self.offset_at(*t) == *offset)
            // Skipped: read under the offset before the jump (standard; summer time is never skipped into
            // standard), so it lands the gap after.
            .map_or_else(|| at(std), |(_, t)| t)
    }
}

impl Default for ScheduleZone {
    fn default() -> Self {
        Self::fixed("UTC", 0)
    }
}

/// Seconds since 1970 of `t` (negative before).
pub(crate) fn seconds_of(t: SystemTime) -> i64 {
    match t.duration_since(SystemTime::UNIX_EPOCH) {
        Ok(d) => i64::try_from(d.as_secs()).unwrap_or(i64::MAX),
        Err(e) => i64::try_from(e.duration().as_secs())
            .ok()
            .and_then(i64::checked_neg)
            .unwrap_or(i64::MIN),
    }
}

/// The moment `seconds` since 1970 (the epoch where it does not fit).
pub(crate) fn time_of(seconds: i64) -> SystemTime {
    let epoch = SystemTime::UNIX_EPOCH;
    let d = Duration::from_secs(seconds.unsigned_abs());
    if seconds >= 0 {
        epoch.checked_add(d)
    } else {
        epoch.checked_sub(d)
    }
    .unwrap_or(epoch)
}

/// The year, month and day of `days` since 1970-01-01 (proleptic Gregorian; Howard Hinnant's algorithm).
#[expect(
    clippy::arithmetic_side_effects,
    reason = "the civil-from-days algorithm on a day count from a SystemTime (|days| < 2^37): far from i64's ends"
)]
pub(crate) fn civil(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    (y, u32::try_from(m).unwrap_or(1), u32::try_from(d).unwrap_or(1))
}

/// Days since 1970-01-01 of `year`-`month`-`day` (proleptic Gregorian; Hinnant's inverse).
#[expect(
    clippy::arithmetic_side_effects,
    reason = "the days-from-civil algorithm on a year from a SystemTime or a four digit field: far from i64's ends"
)]
pub(crate) fn days_from_civil(year: i64, month: u32, day: u32) -> i64 {
    let (m, d) = (i64::from(month), i64::from(day));
    let y = if m <= 2 { year - 1 } else { year };
    let era = y.div_euclid(400);
    let yoe = y.rem_euclid(400);
    let mp = if m > 2 { m - 3 } else { m + 9 };
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// The weekday of `days` since 1970, 0 for Sunday.
pub(crate) fn weekday(days: i64) -> u32 {
    u32::try_from(days.saturating_add(4).rem_euclid(7)).unwrap_or(0)
}

/// The first Sunday of `month` in `year`, in days since 1970.
fn first_sunday(year: i64, month: u32) -> i64 {
    let first = days_from_civil(year, month, 1);
    first.saturating_add(i64::from(7u32.saturating_sub(weekday(first)) % 7))
}

/// The last Sunday of `month` in `year`, in days since 1970.
fn last_sunday(year: i64, month: u32) -> i64 {
    let next = if month == 12 {
        days_from_civil(year.saturating_add(1), 1, 1)
    } else {
        days_from_civil(year, month.saturating_add(1), 1)
    };
    let last = next.saturating_sub(1);
    last.saturating_sub(i64::from(weekday(last)))
}
