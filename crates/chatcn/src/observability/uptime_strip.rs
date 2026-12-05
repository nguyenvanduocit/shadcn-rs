//! Uptime strip: a status strip of days, oldest first. Good days rest as a quiet green; degraded and outage days are
//! shorter as well as coloured, so the strip reads without hue. Point at a day, or arrow through the focused strip,
//! for its card (uptime, response time, what happened). Incidents are listed under the strip, newest first, with a
//! status pill; pointing at one lights its day. `Compact` is one line for a list of services; `Bars` sets each day's
//! height by its response time and states the typical one.
//!
//! Every day carries its date and status as its name; the incidents are a list. Nothing moves.

use gui::component::{each, once, show};
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Color, Computed, Element, Key, NamedKey, Role, Signal, div, text_bound};

use crate::observability::parts::{
    Tone, col, fd, format_day, format_span_ms, format_uptime, pill, quiet, row, tone_color,
};
use crate::theme::{ChatcnHandle, use_chatcn};

/// How a day went.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum UptimeStatus {
    /// Up all day.
    #[default]
    Operational,
    /// Up, but slow or partly failing.
    Degraded,
    /// Down for part of the day.
    Outage,
    /// Not measured.
    NoData,
}

impl UptimeStatus {
    /// The status in words.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Operational => "Operational",
            Self::Degraded => "Degraded",
            Self::Outage => "Outage",
            Self::NoData => "No data",
        }
    }

    const fn tone(self) -> Tone {
        match self {
            Self::Operational => Tone::Good,
            Self::Degraded => Tone::Warn,
            Self::Outage => Tone::Bad,
            Self::NoData => Tone::Neutral,
        }
    }

    /// The share of the strip's height a day of this status takes.
    const fn height(self) -> f32 {
        match self {
            Self::Operational | Self::NoData => 1.0,
            Self::Degraded => 0.72,
            Self::Outage => 0.5,
        }
    }
}

/// One day.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct UptimeDay {
    /// Its date, ISO (`2026-10-21`).
    pub day: String,
    /// How it went.
    pub status: UptimeStatus,
    /// The share it was up, in percent.
    pub uptime: Option<f64>,
    /// What happened.
    pub incident: Option<String>,
    /// Its typical response time, ms.
    pub latency: Option<f64>,
}

impl UptimeDay {
    /// `day` in `status`.
    #[must_use]
    pub fn new(day: impl Into<String>, status: UptimeStatus) -> Self {
        Self {
            day: day.into(),
            status,
            ..Self::default()
        }
    }

    /// Up `percent` of the day.
    #[must_use]
    pub const fn uptime(mut self, percent: f64) -> Self {
        self.uptime = Some(percent);
        self
    }

    /// What happened.
    #[must_use]
    pub fn incident(mut self, what: impl Into<String>) -> Self {
        self.incident = Some(what.into());
        self
    }

    /// Its typical response time.
    #[must_use]
    pub const fn latency(mut self, ms: f64) -> Self {
        self.latency = Some(ms);
        self
    }

    /// The share it was up: as given, or 100 for a day that was up and gave none.
    fn up(&self) -> Option<f64> {
        match (self.uptime, self.status) {
            (_, UptimeStatus::NoData) => None,
            (Some(u), _) => Some(u.clamp(0.0, 100.0)),
            (None, UptimeStatus::Operational) => Some(100.0),
            (None, _) => None,
        }
    }

    /// What a reader hears for it: "Aug 13: Degraded, 99.30% up, 1.3 s, Tool calls slowed."
    #[must_use]
    pub fn describe(&self, locale: &str) -> String {
        let mut out = format!("{}: ", format_day(&self.day));
        if self.status == UptimeStatus::NoData {
            out.push_str("No data");
            return out;
        }
        out.push_str(if self.status == UptimeStatus::Operational {
            "No incidents"
        } else {
            self.status.label()
        });
        if let Some(u) = self.up() {
            out.push_str(&format!(", {} up", format_uptime(u, locale)));
        }
        if let Some(l) = self.latency {
            out.push_str(&format!(", {}", format_span_ms(l)));
        }
        if let Some(i) = &self.incident {
            out.push_str(&format!(", {i}"));
        }
        out
    }
}

/// How the strip is drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum UptimeVariant {
    /// The strip with a heading, its card and the incidents.
    #[default]
    Default,
    /// One line: the name, the strip and the uptime.
    Compact,
    /// Each day as tall as its response time.
    Bars,
}

/// What an uptime strip shows.
#[derive(Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub struct UptimeStripProps {
    /// What is measured.
    pub name: String,
    /// The days, oldest first.
    pub days: Vec<UptimeDay>,
    /// How it is drawn.
    pub variant: UptimeVariant,
    /// Date and percent formatting (`en-US` by default).
    pub locale: String,
}

impl UptimeStripProps {
    setters!(name: String, days: Vec<UptimeDay>, variant: UptimeVariant, locale: String);

    /// The strip of `name` over `days`.
    #[must_use]
    pub fn new(name: impl Into<String>, days: Vec<UptimeDay>) -> Self {
        Self {
            name: name.into(),
            days,
            ..Self::default()
        }
    }

    /// The uptime over every measured day, or `None` with none, or when a measured day that was not fully up gave
    /// no share (an outage without a number must not read as 100%).
    #[must_use]
    pub fn uptime(&self) -> Option<f64> {
        let measured = self.days.iter().filter(|d| d.status != UptimeStatus::NoData);
        let ups: Option<Vec<f64>> = measured.map(UptimeDay::up).collect();
        let ups = ups?;
        (!ups.is_empty()).then(|| ups.iter().sum::<f64>() / fd(ups.len()))
    }

    fn measured(&self) -> bool {
        self.days.iter().any(|d| d.status != UptimeStatus::NoData)
    }

    /// The status now: the latest measured day's.
    #[must_use]
    pub fn status(&self) -> UptimeStatus {
        self.days
            .iter()
            .rev()
            .map(|d| d.status)
            .find(|s| *s != UptimeStatus::NoData)
            .unwrap_or(UptimeStatus::NoData)
    }

    /// The days with an incident, newest first, by index.
    #[must_use]
    pub fn incidents(&self) -> Vec<usize> {
        let mut out: Vec<usize> = (0..self.days.len())
            .filter(|i| self.days.get(*i).is_some_and(|d| d.incident.is_some()))
            .collect();
        out.reverse();
        out
    }

    /// The typical response time: the median of the days that have one.
    #[must_use]
    pub fn typical_latency(&self) -> Option<f64> {
        let mut l: Vec<f64> = self
            .days
            .iter()
            .filter_map(|d| d.latency)
            .filter(|l| l.is_finite())
            .collect();
        l.sort_by(f64::total_cmp);
        l.get(l.len() / 2).copied()
    }

    /// The line beside the name: "764 ms typical, 99.94% uptime, 4 incidents".
    #[must_use]
    pub fn summary(&self) -> String {
        if !self.measured() {
            return "No checks yet".to_owned();
        }
        let n = self.incidents().len();
        let incidents = match n {
            0 => "no incidents".to_owned(),
            1 => "1 incident".to_owned(),
            n => format!("{n} incidents"),
        };
        let up = match self.uptime() {
            Some(up) => format!("{} uptime, {incidents}", format_uptime(up, &self.locale)),
            None => format!("Uptime not known, {incidents}"),
        };
        match (self.variant, self.typical_latency()) {
            (UptimeVariant::Bars, Some(l)) => format!("{} typical, {up}", format_span_ms(l)),
            _ => up,
        }
    }

    fn day_key(&self, i: usize) -> Option<String> {
        self.days.get(i).map(|d| d.day.clone())
    }

    fn index_of(&self, key: &str) -> Option<usize> {
        self.days.iter().position(|d| d.day == key)
    }
}

/// The colour of a day's bar.
fn bar_color(c: ChatcnHandle, s: UptimeStatus) -> Color {
    let t = c.get();
    match s {
        UptimeStatus::Operational => t.status.green.fg.opacity(if t.dark { 0.62 } else { 0.72 }),
        UptimeStatus::NoData => t.fill_active,
        s => tone_color(&t, s.tone()),
    }
}

/// An uptime strip showing `props` (a value, or a closure that reads the days).
#[must_use]
pub fn uptime_strip<M>(props: impl IntoValue<UptimeStripProps, M>) -> Element {
    let props = props.into_value();
    once::component(move || {
        let c = use_chatcn();
        let data = Computed::new(move || crate::read(&props));
        // The day pointed at or arrowed to, and the one an incident lights: by date, so new days keep them.
        let active: Signal<Option<String>> = Signal::new(None);
        let lit: Signal<Option<String>> = Signal::new(None);
        let variant = Computed::new(move || data.with(|p| p.variant));
        let compact = move || variant.get() == UptimeVariant::Compact;
        let status = Computed::new(move || data.with(UptimeStripProps::status));
        let dot = move || {
            div()
                .aria_hidden(true)
                .size(8.0)
                .radius(999.0)
                .flex_shrink(0.0)
                .background(move || tone_color(&c.get(), status.get().tone()))
        };
        div()
            .named("uptime-strip")
            .role(Role::Group)
            .aria_label(move || {
                Some(data.with(|p| {
                    if compact() {
                        format!("{}: {}", p.name, p.summary())
                    } else {
                        p.name.clone()
                    }
                }))
            })
            .display(Display::Flex)
            .flex_direction(move || {
                if compact() {
                    FlexDirection::Row
                } else {
                    FlexDirection::Column
                }
            })
            .align_items(move || if compact() { Align::Center } else { Align::Stretch })
            .gap(move || if compact() { 12.0 } else { 10.0 })
            .height(move || if compact() { Length::Px(40.0) } else { Length::Auto })
            .text_size(13.0)
            .text_color(move || c.get().fg)
            .child(show(compact, move || {
                row(8.0).width(168.0).flex_shrink(0.0).child(dot()).child(
                    text_bound(move || data.with(|p| p.name.clone()))
                        .font_weight(500)
                        .truncate(true),
                )
            }))
            .child(show(
                move || !compact(),
                move || {
                    row(8.0)
                        .child(text_bound(move || data.with(|p| p.name.clone())).font_weight(500))
                        .child(pill(
                            c,
                            move || status.get().tone(),
                            move || status.get().label().to_owned(),
                        ))
                        .child(div().flex_grow(1.0))
                        .child(quiet(c, move || data.with(UptimeStripProps::summary)).named("uptime-strip-summary"))
                },
            ))
            .child(strip(c, data, active, lit).flex_grow(move || if compact() { 1.0 } else { 0.0 }))
            .child(show(compact, move || {
                text_bound(move || {
                    data.with(|p| {
                        p.uptime().map_or_else(
                            || if p.measured() { "Unknown" } else { "No data" }.to_owned(),
                            |u| format_uptime(u, &p.locale),
                        )
                    })
                })
                .named("uptime-strip-percent")
                .width(72.0)
                .flex_shrink(0.0)
                .text_align(TextAlign::Right)
                .font_weight(500)
                .tabular_nums(true)
            }))
            .child(show(
                move || !compact(),
                move || {
                    col(10.0)
                        .child(
                            row(8.0)
                                .aria_hidden(true)
                                .child(quiet(c, move || {
                                    data.with(|p| p.days.first().map(|d| format_day(&d.day)).unwrap_or_default())
                                }))
                                .child(div().flex_grow(1.0))
                                .child(quiet(c, || "Today".to_owned())),
                        )
                        .child(incidents(c, data, lit))
                },
            ))
    })
    .into_element()
}

/// The strip: one bar per day, focusable, with the active day's card.
fn strip(
    c: ChatcnHandle,
    data: Computed<UptimeStripProps>,
    active: Signal<Option<String>>,
    lit: Signal<Option<String>>,
) -> gui::Div {
    let compact = move || data.with(|p| p.variant == UptimeVariant::Compact);
    let height = move || if compact() { 20.0 } else { 32.0 };
    let max_latency =
        Computed::new(move || data.with(|p| p.days.iter().filter_map(|d| d.latency).fold(0.0_f64, f64::max)));
    // The day under the pointer wins over the one the keys reached; leaving the strip lets the keyed one show
    // again. Both by date.
    let pointer: Signal<Option<String>> = Signal::new(None);
    let shown = Computed::new(move || pointer.get().or_else(|| active.get()));
    let active_index = Computed::new(move || {
        let key = shown.get()?;
        data.with(|p| p.index_of(&key))
    });
    let step = move |to: Option<usize>| {
        let key = to.and_then(|i| gui::untrack(|| data.with(|p| p.day_key(i))));
        if key.is_some() {
            pointer.set(None);
            active.set(key);
        }
    };
    div()
        .named("uptime-strip-days")
        .role(Role::Group)
        .aria_label(move || Some(data.with(|p| format!("{} days of {}", p.days.len(), p.name))))
        .aria_description(move || {
            active_index
                .get()
                .and_then(|i| data.with(|p| p.days.get(i).map(|d| d.describe(&p.locale))))
                .unwrap_or_default()
        })
        .focusable()
        .position(Position::Relative)
        .display(Display::Flex)
        .align_items(Align::End)
        .gap(move || if compact() { 2.0 } else { 3.0 })
        .height(height)
        .min_width(0.0)
        .radius(4.0)
        .with_interaction(|d, i| d.ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent))))
        .on_hover(move |on| {
            if !on {
                pointer.set(None);
            }
        })
        .on_key_down(move |ev| {
            let n = gui::untrack(|| data.with(|p| p.days.len()));
            if n == 0 {
                return false;
            }
            let last = n.saturating_sub(1);
            let at = gui::untrack(|| active_index.get());
            let to = match ev.key {
                Key::Named(NamedKey::ArrowRight) => Some(at.map_or(last, |a| a.saturating_add(1).min(last))),
                Key::Named(NamedKey::ArrowLeft) => Some(at.map_or(last, |a| a.saturating_sub(1))),
                Key::Named(NamedKey::Home) => Some(0),
                Key::Named(NamedKey::End) => Some(last),
                Key::Named(NamedKey::Escape) if at.is_some() => {
                    active.set(None);
                    pointer.set(None);
                    return true;
                }
                _ => return false,
            };
            step(to);
            true
        })
        .child(each(
            move || {
                data.with(|p| {
                    p.days
                        .iter()
                        .enumerate()
                        .map(|(index, day)| (index, day.day.clone()))
                        .collect::<Vec<_>>()
                })
            },
            |(_, d): &(usize, String)| d.clone(),
            move |r| {
                let r2 = r;
                let day = Computed::new(move || {
                    let i = r2.with_item(|(i, _)| *i);
                    data.with(|p| p.days.get(i).cloned().unwrap_or_default())
                });
                let key = Computed::new(move || day.with(|d| d.day.clone()));
                let on = move || {
                    let k = key.get();
                    shown.get().as_ref() == Some(&k) || lit.get().as_ref() == Some(&k)
                };
                let share = move || {
                    day.with(|d| {
                        if data.with(|p| p.variant) == UptimeVariant::Bars && d.status != UptimeStatus::NoData {
                            let max = max_latency.get();
                            d.latency.map_or(1.0, |l| {
                                crate::observability::parts::narrow((l / max.max(1.0)).clamp(0.12, 1.0))
                            })
                        } else {
                            d.status.height()
                        }
                    })
                };
                div()
                    .named("uptime-strip-day")
                    .role(Role::Image)
                    .aria_label(move || Some(day.with(|d| d.describe(&data.with(|p| p.locale.clone())))))
                    .flex_grow(1.0)
                    .flex_basis(0.0)
                    .min_width(1.0)
                    .height(move || pct(share() * 100.0))
                    .radius(2.0)
                    .background(move || {
                        let col = bar_color(c, day.with(|d| d.status));
                        if (shown.get().is_some() || lit.get().is_some()) && !on() {
                            col.opacity(0.45)
                        } else {
                            col
                        }
                    })
                    .on_hover(move |inside| {
                        if inside {
                            pointer.set(Some(gui::untrack(|| key.get())));
                        }
                    })
            },
        ))
        .child(show(
            move || active_index.get().is_some() && !compact(),
            move || card(c, data, active_index),
        ))
}

/// The card of the active day, over the strip at its place.
fn card(c: ChatcnHandle, data: Computed<UptimeStripProps>, at: Computed<Option<usize>>) -> gui::Div {
    let day = Computed::new(move || {
        at.get()
            .and_then(|i| data.with(|p| p.days.get(i).cloned()))
            .unwrap_or_default()
    });
    let left = move || {
        let n = data.with(|p| p.days.len()).max(1);
        let i = at.get().unwrap_or(0);
        crate::observability::parts::narrow(fd(i) / fd(n)).clamp(0.0, 0.7) * 100.0
    };
    col(4.0)
        .named("uptime-strip-card")
        .aria_hidden(true)
        .pass_through()
        .position(Position::Absolute)
        .bottom(pct(100.0))
        .margin_bottom(8.0)
        .left(move || pct(left()))
        .width(240.0)
        .padding(10.0)
        .radius(move || c.get().radius.md)
        .border(1.0)
        .border_color(move || c.get().border)
        .background(move || c.get().surface)
        .shadow(move || c.shadcn().shadow(shadcn::theme::ShadowStep::Md))
        .text_size(12.0)
        .child(
            row(6.0)
                .child(text_bound(move || day.with(|d| format_day(&d.day))).font_weight(600))
                .child(div().flex_grow(1.0))
                .child(
                    text_bound(move || day.with(|d| d.status.label().to_owned()))
                        .text_color(move || tone_color(&c.get(), day.with(|d| d.status.tone()))),
                ),
        )
        .child(quiet(c, move || {
            let locale = data.with(|p| p.locale.clone());
            day.with(|d| {
                let mut parts = Vec::new();
                if let Some(u) = d.up() {
                    parts.push(format!("{} up", format_uptime(u, &locale)));
                }
                if let Some(l) = d.latency {
                    parts.push(format_span_ms(l));
                }
                if parts.is_empty() {
                    "No checks".to_owned()
                } else {
                    parts.join(" \u{b7} ")
                }
            })
        }))
        .child(show(
            move || day.with(|d| d.incident.is_some()),
            move || text_bound(move || day.with(|d| d.incident.clone().unwrap_or_default())).line_clamp(3),
        ))
}

/// The incidents, newest first: a pill, the date, what happened and the day's uptime. Pointing lights the day.
fn incidents(c: ChatcnHandle, data: Computed<UptimeStripProps>, lit: Signal<Option<String>>) -> gui::Div {
    col(0.0)
        .named("uptime-strip-incidents")
        .role(Role::List)
        .aria_label("Incidents")
        .padding_top(move || {
            if data.with(|p| p.incidents().is_empty()) {
                0.0
            } else {
                8.0
            }
        })
        .border_top(move || {
            if data.with(|p| p.incidents().is_empty()) {
                0.0
            } else {
                1.0
            }
        })
        .border_color(move || c.get().border)
        .child(each(
            move || {
                data.with(|p| {
                    p.incidents()
                        .into_iter()
                        .filter_map(|i| p.days.get(i).map(|d| (i, d.day.clone())))
                        .collect::<Vec<_>>()
                })
            },
            |(_, d): &(usize, String)| d.clone(),
            move |r| {
                let r2 = r;
                let day = Computed::new(move || {
                    let i = r2.with_item(|(i, _)| *i);
                    data.with(|p| p.days.get(i).cloned().unwrap_or_default())
                });
                row(12.0)
                    .named("uptime-strip-incident")
                    .role(Role::ListItem)
                    .min_height(32.0)
                    .on_hover(move |on| lit.set(on.then(|| gui::untrack(|| day.with(|d| d.day.clone())))))
                    .child(div().width(88.0).flex_shrink(0.0).child(pill(
                        c,
                        move || day.with(|d| d.status.tone()),
                        move || day.with(|d| d.status.label().to_owned()),
                    )))
                    .child(
                        quiet(c, move || day.with(|d| format_day(&d.day)))
                            .width(56.0)
                            .flex_shrink(0.0),
                    )
                    .child(
                        text_bound(move || day.with(|d| d.incident.clone().unwrap_or_default()))
                            .flex_grow(1.0)
                            .min_width(0.0)
                            .truncate(true),
                    )
                    .child(quiet(c, move || {
                        let locale = data.with(|p| p.locale.clone());
                        day.with(|d| d.up().map(|u| format_uptime(u, &locale)).unwrap_or_default())
                    }))
            },
        ))
}
