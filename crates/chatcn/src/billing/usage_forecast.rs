//! Usage forecast.

use super::capability_card::{BillingLabels, BillingLocale, card, provide_billing_text, reading, status_line};
use crate::generative_ui::parts::narrow;
use crate::observability::parts::{Mark, Sketch, sketch};
use gui::component::once;
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Computed, Element, NamedKey, Role, Signal, div};

/// Estimates days of credit from the supplied recent usage window.
#[must_use]
pub fn days_left_at_pace(balance: f64, daily: &[f64]) -> Option<f64> {
    if !balance.is_finite() || daily.is_empty() || daily.iter().any(|day| !day.is_finite() || *day < 0.0) {
        return None;
    }
    let count = u32::try_from(daily.len()).ok()?;
    let pace = daily.iter().sum::<f64>() / f64::from(count);
    (pace > 0.0 && pace.is_finite()).then(|| balance.max(0.0) / pace)
}

/// Inputs and application actions for usage forecast.
#[non_exhaustive]
#[derive(Clone)]
pub struct UsageForecastProps {
    labels: BillingLabels,
    locale: BillingLocale,
    daily: Value<Vec<f64>>,
    limit: Value<f64>,
    unit: Value<String>,
    period_start: Value<i64>,
    period_end: Value<i64>,
    window: Value<usize>,
    action: Option<Element>,
    rtl: Value<bool>,
}

impl Default for UsageForecastProps {
    fn default() -> Self {
        Self {
            labels: BillingLabels::default(),
            locale: BillingLocale::default(),
            daily: Value::Fixed(Vec::new()),
            limit: Value::Fixed(0.0),
            unit: Value::Fixed("credits".to_owned()),
            period_start: Value::Fixed(0),
            period_end: Value::Fixed(0),
            window: Value::Fixed(7),
            action: None,
            rtl: Value::Fixed(false),
        }
    }
}

impl UsageForecastProps {
    /// Overrides the default Billing copy.
    #[must_use]
    pub fn labels(mut self, labels: BillingLabels) -> Self {
        self.labels = labels;
        self
    }

    /// Supplies the application's locale formatters.
    #[must_use]
    pub fn locale(mut self, locale: BillingLocale) -> Self {
        self.locale = locale;
        self
    }

    /// Sets the daily.
    #[must_use]
    pub fn daily<M>(mut self, value: impl IntoValue<Vec<f64>, M>) -> Self {
        self.daily = value.into_value();
        self
    }

    /// Sets the limit.
    #[must_use]
    pub fn limit<M>(mut self, value: impl IntoValue<f64, M>) -> Self {
        self.limit = value.into_value();
        self
    }

    /// Sets the unit.
    #[must_use]
    pub fn unit<M>(mut self, value: impl IntoValue<String, M>) -> Self {
        self.unit = value.into_value();
        self
    }

    /// Sets the period start.
    #[must_use]
    pub fn period_start<M>(mut self, value: impl IntoValue<i64, M>) -> Self {
        self.period_start = value.into_value();
        self
    }

    /// Sets the period end.
    #[must_use]
    pub fn period_end<M>(mut self, value: impl IntoValue<i64, M>) -> Self {
        self.period_end = value.into_value();
        self
    }

    /// Sets the window.
    #[must_use]
    pub fn window<M>(mut self, value: impl IntoValue<usize, M>) -> Self {
        self.window = value.into_value();
        self
    }

    /// Reverse the visual and keyboard day direction.
    #[must_use]
    pub fn rtl<M>(mut self, value: impl IntoValue<bool, M>) -> Self {
        self.rtl = value.into_value();
        self
    }

    /// Sets the action.
    #[must_use]
    pub fn action(mut self, value: Option<Element>) -> Self {
        self.action = value;
        self
    }
}

#[derive(Clone, Debug, PartialEq)]
struct Forecast {
    used: Vec<f64>,
    daily: Vec<f64>,
    pace: Option<f64>,
    range: Option<(f64, f64)>,
    limit: f64,
    start: i64,
    days: usize,
    window: usize,
}

impl Forecast {
    fn new(daily: Vec<f64>, limit: f64, start: i64, end: i64, window: usize) -> Self {
        let usable = daily.iter().all(|day| day.is_finite() && *day >= 0.0);
        let used = if usable {
            daily
                .iter()
                .scan(0.0_f64, |sum, day| {
                    *sum += day;
                    Some(*sum)
                })
                .collect::<Vec<_>>()
        } else {
            Vec::new()
        };
        let used = if used.last().is_some_and(|total| !total.is_finite()) {
            Vec::new()
        } else {
            used
        };
        let days = usize::try_from(end.saturating_sub(start))
            .unwrap_or_default()
            .max(used.len());
        let recent = daily.get(daily.len().saturating_sub(window)..).unwrap_or_default();
        let pace = if used.len() < 3 || recent.is_empty() {
            None
        } else {
            let count = day_number(recent.len());
            let pace = recent.iter().sum::<f64>() / count;
            (pace.is_finite() && pace > 0.0).then_some(pace)
        };
        let range = pace.map(|pace| {
            recent
                .iter()
                .copied()
                .fold((pace, pace), |(min, max), day| (min.min(day), max.max(day)))
        });
        Self {
            used,
            daily,
            pace,
            range,
            limit,
            start,
            days,
            window,
        }
    }

    fn total(&self) -> f64 {
        self.used.last().copied().unwrap_or(0.0)
    }

    fn has_limit(&self) -> bool {
        self.limit.is_finite() && self.limit > 0.0
    }

    fn end_at_pace(&self, rate: f64) -> Option<usize> {
        if !self.has_limit() || rate <= 0.0 {
            return None;
        }
        let left = (self.limit - self.total()).max(0.0) / rate;
        let remaining = self.days.saturating_sub(self.used.len());
        if !left.is_finite() || left.ceil() > day_number(remaining) {
            return None;
        }
        let elapsed = format!("{:.0}", left.ceil()).parse::<usize>().ok()?;
        Some(self.used.len().saturating_add(elapsed).saturating_sub(1))
    }

    fn limit_day(&self) -> Option<usize> {
        if !self.has_limit() {
            return None;
        }
        self.used
            .iter()
            .position(|used| *used >= self.limit)
            .or_else(|| self.pace.and_then(|rate| self.end_at_pace(rate)))
    }

    fn last_readable(&self) -> usize {
        self.limit_day().unwrap_or_else(|| {
            if self.pace.is_some() {
                self.days.saturating_sub(1)
            } else {
                self.used.len().saturating_sub(1)
            }
        })
    }

    fn date(&self, index: usize, words: super::capability_card::BillingText) -> String {
        i64::try_from(index)
            .ok()
            .and_then(|index| self.start.checked_add(index))
            .and_then(|date| words.date(date))
            .unwrap_or_else(|| {
                words.message(
                    "Day {day}",
                    &[("day", words.number(day_number(index.saturating_add(1)), 0))],
                )
            })
    }

    fn through(&self, at: usize, rate: f64) -> f64 {
        self.used
            .get(at)
            .copied()
            .unwrap_or_else(|| self.total() + day_number(at.saturating_add(1).saturating_sub(self.used.len())) * rate)
    }

    fn title(&self, unit: &str, words: super::capability_card::BillingText) -> String {
        if !self.has_limit() {
            return "No positive usage limit".to_owned();
        }
        if let Some(day) = self.used.iter().position(|used| *used >= self.limit) {
            return words.message("Usage limit reached on {date}", &[("date", self.date(day, words))]);
        }
        if self.used.len() < 3 {
            return "Too early to forecast".to_owned();
        }
        if let Some(day) = self.limit_day() {
            return words.message(
                "At this pace, you reach the limit on {date}",
                &[("date", self.date(day, words))],
            );
        }
        match self.pace {
            Some(rate) => words.message(
                "On track to use {amount} {unit}",
                &[
                    (
                        "amount",
                        words.number(self.through(self.days.saturating_sub(1), rate), 0),
                    ),
                    ("unit", unit.to_owned()),
                ],
            ),
            None => "No forecast at the current pace".to_owned(),
        }
    }

    fn band(&self, words: super::capability_card::BillingText) -> String {
        let Some((slow, fast)) = self.range else {
            return String::new();
        };
        match (self.end_at_pace(fast), self.end_at_pace(slow)) {
            (Some(first), Some(last)) if first != last => words.message(
                "Recent pace range: {first} to {last}",
                &[("first", self.date(first, words)), ("last", self.date(last, words))],
            ),
            (Some(first), None) => words.message(
                "At the busiest recent pace: {date}",
                &[("date", self.date(first, words))],
            ),
            _ => String::new(),
        }
    }

    fn readout(&self, day: usize, unit: &str, words: super::capability_card::BillingText) -> String {
        if self.used.is_empty() {
            return "No usage data".to_owned();
        }
        let amount = self.through(day, self.pace.unwrap_or_default());
        if day < self.used.len() {
            return words.message(
                "{date} · {amount} {unit} used",
                &[
                    ("date", self.date(day, words)),
                    ("amount", words.number(amount, 0)),
                    ("unit", unit.to_owned()),
                ],
            );
        }
        let projected = if self.has_limit() {
            amount.min(self.limit)
        } else {
            amount
        };
        words.message(
            "{date} · {amount} {unit} projected",
            &[
                ("date", self.date(day, words)),
                ("amount", words.number(projected, 0)),
                ("unit", unit.to_owned()),
            ],
        )
    }

    fn draw(&self, colors: crate::theme::ChatcnTokens, selected: usize, rtl: bool) -> Sketch {
        let mut marks = Vec::new();
        let Some(last) = self.used.len().checked_sub(1) else {
            return Sketch { marks, relative: true };
        };
        let tail = self.last_readable().max(last);
        let domain = self.days.saturating_sub(1).max(1);
        let ceiling = if self.has_limit() {
            self.limit.max(self.total())
        } else {
            self.total()
        }
        .max(1.0);
        let x = |day: usize| {
            let fraction = narrow(day_number(day) / day_number(domain));
            if rtl { 1.0 - fraction } else { fraction }
        };
        let point = |day: usize, amount: f64| (x(day), narrow(0.68 - 0.62 * (amount / ceiling).clamp(0.0, 1.0)));
        if self.has_limit() {
            marks.push(Mark::Line {
                pts: vec![point(0, self.limit), point(domain, self.limit)],
                color: colors.border_strong,
                width: 1.0,
                dash: None,
            });
        }
        let peak = self.daily.iter().copied().fold(1.0, f64::max);
        let half = narrow(0.32 / day_number(self.days.max(1)));
        for (day, amount) in self.daily.iter().copied().enumerate() {
            let x = x(day);
            let bottom = 0.98;
            let top = bottom - narrow(0.22 * amount / peak);
            marks.push(Mark::Fill {
                pts: vec![
                    ((x - half).max(0.0), bottom),
                    ((x - half).max(0.0), top),
                    ((x + half).min(1.0), top),
                    ((x + half).min(1.0), bottom),
                ],
                color: if day >= self.daily.len().saturating_sub(self.window) {
                    colors.fg_muted
                } else {
                    colors.border_strong
                },
            });
        }
        if let Some((slow, fast)) = self.range.filter(|_| tail > last) {
            marks.push(Mark::Fill {
                pts: vec![
                    point(last, self.total()),
                    point(tail, self.through(tail, slow)),
                    point(tail, self.through(tail, fast)),
                ],
                color: colors.primary.opacity(0.18),
            });
        }
        marks.push(Mark::Line {
            pts: self
                .used
                .iter()
                .enumerate()
                .map(|(day, amount)| point(day, *amount))
                .collect(),
            color: colors.primary,
            width: 2.0,
            dash: None,
        });
        if let Some(rate) = self.pace.filter(|_| tail > last) {
            marks.push(Mark::Line {
                pts: vec![point(last, self.total()), point(tail, self.through(tail, rate))],
                color: colors.primary,
                width: 2.0,
                dash: Some((5.0, 4.0)),
            });
        }
        if let Some(day) = self.limit_day() {
            let color = if day <= last {
                colors.status.red.fg
            } else {
                colors.status.amber.fg
            };
            marks.push(Mark::Dot {
                at: point(day, self.limit),
                r: 4.0,
                color,
            });
        }
        marks.push(Mark::Line {
            pts: vec![(x(selected), 0.03), (x(selected), 0.98)],
            color: colors.fg_muted,
            width: 1.0,
            dash: Some((2.0, 2.0)),
        });
        Sketch { marks, relative: true }
    }
}

fn day_number(day: usize) -> f64 {
    day.to_string().parse().unwrap_or_default()
}

/// Mounts usage forecast.
#[must_use]
pub fn usage_forecast(props: UsageForecastProps) -> Element {
    once::component(move || {
        let words = provide_billing_text(props.labels, props.locale);
        let unit = Computed::new(move || crate::read(&props.unit));
        let rtl = Computed::new(move || crate::read(&props.rtl));
        let forecast = Computed::new(move || {
            Forecast::new(
                crate::read(&props.daily),
                crate::read(&props.limit),
                crate::read(&props.period_start),
                crate::read(&props.period_end),
                crate::read(&props.window),
            )
        });
        let selected = Signal::new(None::<i64>);
        let index = move || {
            forecast.with(|forecast| {
                selected
                    .get()
                    .and_then(|day| day.checked_sub(forecast.start))
                    .and_then(|offset| usize::try_from(offset).ok())
                    .unwrap_or_default()
                    .min(forecast.last_readable())
            })
        };
        let select = move |index: usize| {
            selected.set(forecast.with(|forecast| {
                i64::try_from(index)
                    .ok()
                    .and_then(|index| forecast.start.checked_add(index))
            }));
        };
        let summary = move || forecast.with(|forecast| words.label(&forecast.title(&unit.get(), words)));
        let readout = move || forecast.with(|forecast| words.label(&forecast.readout(index(), &unit.get(), words)));
        let theme = crate::theme::use_chatcn();
        card("usage-forecast")
            .max_width(620.0)
            .child(status_line(summary).font_weight(600))
            .child(reading(move || forecast.with(|forecast| forecast.band(words))))
            .child(
                div()
                    .named("usage-forecast-day")
                    .role(Role::Slider)
                    .focusable()
                    .aria_label(move || Some(summary()))
                    .aria_value_range(move || {
                        gui::ValueRange::default()
                            .min(0.0)
                            .max(day_number(forecast.with(Forecast::last_readable)))
                            .now(Some(day_number(index())))
                            .text(Some(readout()))
                    })
                    .on_pointer_move(move |event| {
                        if event.bounds.width <= 0.0 {
                            return;
                        }
                        let fraction = ((event.x - event.bounds.x) / event.bounds.width).clamp(0.0, 1.0);
                        let fraction = if rtl.get() { 1.0 - fraction } else { fraction };
                        let (span, last) =
                            forecast.with(|forecast| (forecast.days.saturating_sub(1), forecast.last_readable()));
                        let raw = f64::from(fraction) * day_number(span);
                        if let Ok(day) = format!("{raw:.0}").parse::<usize>() {
                            select(day.min(last));
                        }
                    })
                    .on_key_down(move |event| {
                        let last = forecast.with(Forecast::last_readable);
                        let current = index();
                        let right = event.is(NamedKey::ArrowRight);
                        let left = event.is(NamedKey::ArrowLeft);
                        let next = if event.is(NamedKey::Home) {
                            0
                        } else if event.is(NamedKey::End) {
                            last
                        } else if right || left {
                            if right != rtl.get() {
                                current.saturating_add(1).min(last)
                            } else {
                                current.saturating_sub(1)
                            }
                        } else {
                            return false;
                        };
                        select(next);
                        true
                    })
                    .child(
                        sketch(move || forecast.with(|forecast| forecast.draw(theme.get(), index(), rtl.get())))
                            .height(176.0)
                            .width(pct(100.0)),
                    ),
            )
            .child(status_line(readout))
            .child(props.action)
    })
    .into_element()
}
