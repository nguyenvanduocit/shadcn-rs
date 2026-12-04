//! Weather card: now, the next hours and a week of ranges on one shared scale, like a thermometer laid flat.

use std::cell::Cell;
use std::rc::Rc;

use gui::component::{dynamic_view, each, once, show};
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Callback, Computed, Div, Element, Icon, Role, div, icon, text_bound};
use shadcn::{ButtonSize, ButtonVariant, button};

use super::glyphs;
use super::parts::{block, card_of, quiet_text, title_text, whole};
use crate::agents::parts::{Latest, glyph_layer};
use crate::theme::{ChatcnHandle, use_chatcn};

/// The sky, as one of nine pictures.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum WeatherCondition {
    /// Sun.
    #[default]
    Clear,
    /// A clear night.
    ClearNight,
    /// Sun and cloud.
    PartlyCloudy,
    /// Cloud.
    Cloudy,
    /// Rain.
    Rain,
    /// Thunder.
    Storm,
    /// Snow.
    Snow,
    /// Wind.
    Wind,
    /// Fog.
    Fog,
}

impl WeatherCondition {
    /// The condition a spec names (`partly-cloudy`, `clear_night`), if any.
    #[must_use]
    pub fn from_name(name: &str) -> Option<Self> {
        let loose: String = name
            .chars()
            .filter(|c| !matches!(c, '-' | '_' | ' '))
            .flat_map(char::to_lowercase)
            .collect();
        Some(match loose.as_str() {
            "clear" | "sunny" | "sun" => Self::Clear,
            "clearnight" | "night" => Self::ClearNight,
            "partlycloudy" | "partly" => Self::PartlyCloudy,
            "cloudy" | "clouds" | "overcast" => Self::Cloudy,
            "rain" | "rainy" | "showers" => Self::Rain,
            "storm" | "thunder" | "thunderstorm" => Self::Storm,
            "snow" | "snowy" => Self::Snow,
            "wind" | "windy" => Self::Wind,
            "fog" | "foggy" | "mist" => Self::Fog,
            _ => return None,
        })
    }

    /// Its picture.
    #[must_use]
    pub fn icon(self) -> Icon {
        match self {
            Self::Clear => Icon::Sun,
            Self::ClearNight => glyphs::moon_star(),
            Self::PartlyCloudy => glyphs::cloud_sun(),
            Self::Cloudy => Icon::Cloud,
            Self::Rain => glyphs::cloud_rain(),
            Self::Storm => glyphs::cloud_lightning(),
            Self::Snow => glyphs::cloud_snow(),
            Self::Wind => glyphs::wind(),
            Self::Fog => glyphs::cloud_fog(),
        }
    }

    /// In words: "Partly cloudy".
    #[must_use]
    pub fn words(self) -> &'static str {
        match self {
            Self::Clear => "Clear",
            Self::ClearNight => "Clear night",
            Self::PartlyCloudy => "Partly cloudy",
            Self::Cloudy => "Cloudy",
            Self::Rain => "Rain",
            Self::Storm => "Thunderstorms",
            Self::Snow => "Snow",
            Self::Wind => "Windy",
            Self::Fog => "Fog",
        }
    }
}

/// Celsius or Fahrenheit.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum TempUnit {
    /// Celsius.
    #[default]
    C,
    /// Fahrenheit.
    F,
}

impl TempUnit {
    fn words(self) -> &'static str {
        match self {
            Self::C => "Celsius",
            Self::F => "Fahrenheit",
        }
    }
}

/// One hour of the strip.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct WeatherHour {
    /// "14:00", "Now".
    pub time: String,
    /// Degrees.
    pub temp: f64,
    /// The sky.
    pub condition: Option<WeatherCondition>,
    /// Chance of rain or snow, 0–100; shows from 30.
    pub precip: Option<f64>,
}

// Temperatures are finite readings; a NaN only makes its row draw again.
impl Eq for WeatherHour {}

impl WeatherHour {
    /// `time` at `temp` degrees.
    #[must_use]
    pub fn new(time: impl Into<String>, temp: f64) -> Self {
        Self {
            time: time.into(),
            temp,
            ..Self::default()
        }
    }

    setters!(condition: Option<WeatherCondition>, precip: Option<f64>);
}

/// One day of the week.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct WeatherDay {
    /// "Tue".
    pub day: String,
    /// Degrees.
    pub high: f64,
    /// Degrees.
    pub low: f64,
    /// The sky.
    pub condition: Option<WeatherCondition>,
    /// Chance of rain or snow, 0–100; shows from 30.
    pub precip: Option<f64>,
}

// Temperatures are finite readings; a NaN only makes its row draw again.
impl Eq for WeatherDay {}

impl WeatherDay {
    /// `day` from `low` to `high`.
    #[must_use]
    pub fn new(day: impl Into<String>, low: f64, high: f64) -> Self {
        Self {
            day: day.into(),
            high,
            low,
            ..Self::default()
        }
    }

    setters!(condition: Option<WeatherCondition>, precip: Option<f64>);

    /// What a reader hears: "Tue, rain, low 12, high 19 degrees".
    #[must_use]
    pub fn words(&self) -> String {
        let sky = self
            .condition
            .map(|c| format!(", {}", c.words().to_lowercase()))
            .unwrap_or_default();
        let wet = wet(self.precip)
            .map(|p| format!(", {p} chance of rain"))
            .unwrap_or_default();
        format!(
            "{}{sky}{wet}, low {}, high {} degrees",
            self.day,
            whole(self.low),
            whole(self.high)
        )
    }
}

/// A forecast.
#[derive(Clone, PartialEq, Default)]
pub struct WeatherCardProps {
    /// Where.
    pub location: String,
    /// When it was read ("Updated 14:05").
    pub updated: Option<String>,
    /// Degrees now; none while it streams.
    pub temp: Option<f64>,
    /// Today's high.
    pub high: Option<f64>,
    /// Today's low.
    pub low: Option<f64>,
    /// What it feels like.
    pub feels_like: Option<f64>,
    /// The unit.
    pub unit: TempUnit,
    /// The sky now.
    pub condition: Option<WeatherCondition>,
    /// Humidity, 0–100.
    pub humidity: Option<f64>,
    /// Wind, as written ("12 km/h NW").
    pub wind: Option<String>,
    /// The next hours.
    pub hourly: Vec<WeatherHour>,
    /// The week.
    pub daily: Vec<WeatherDay>,
    /// A skeleton in the final shape.
    pub loading: bool,
    /// Still arriving.
    pub streaming: bool,
    /// The lookup failed: what happened.
    pub error: Option<String>,
    /// Try the lookup again.
    pub on_retry: Option<Callback<()>>,
}

impl WeatherCardProps {
    /// A forecast for `location`.
    #[must_use]
    pub fn new(location: impl Into<String>) -> Self {
        Self {
            location: location.into(),
            ..Self::default()
        }
    }

    setters!(
        location: String,
        updated: Option<String>,
        temp: Option<f64>,
        high: Option<f64>,
        low: Option<f64>,
        feels_like: Option<f64>,
        unit: TempUnit,
        condition: Option<WeatherCondition>,
        humidity: Option<f64>,
        wind: Option<String>,
        hourly: Vec<WeatherHour>,
        daily: Vec<WeatherDay>,
        loading: bool,
        streaming: bool,
        error: Option<String>,
    );

    /// Retrying calls `f`.
    #[must_use]
    pub fn on_retry(mut self, f: impl Fn() + 'static) -> Self {
        self.on_retry = Some(Callback::new(move |()| f()));
        self
    }

    /// The temperature now in words: "21 degrees Celsius".
    #[must_use]
    pub fn temp_words(&self) -> Option<String> {
        self.temp
            .filter(|t| t.is_finite())
            .map(|t| format!("{} degrees {}", whole(t), self.unit.words()))
    }

    /// The week's shared scale: the lowest low and the highest high (a one-degree span at least).
    #[must_use]
    pub fn week_scale(&self) -> (f64, f64) {
        let lo = self
            .daily
            .iter()
            .map(|d| d.low)
            .filter(|v| v.is_finite())
            .fold(f64::INFINITY, f64::min);
        let hi = self
            .daily
            .iter()
            .map(|d| d.high)
            .filter(|v| v.is_finite())
            .fold(f64::NEG_INFINITY, f64::max);
        if lo.is_finite() && hi.is_finite() {
            (lo, hi.max(lo + 1.0))
        } else {
            (0.0, 1.0)
        }
    }
}

/// A chance worth showing: from 30%, as "60%".
fn wet(precip: Option<f64>) -> Option<String> {
    precip
        .filter(|p| p.is_finite() && *p >= 30.0)
        .map(|p| format!("{}%", whole(p.min(100.0))))
}

fn degrees(t: f64) -> String {
    format!("{}\u{b0}", whole(t))
}

/// A weather card showing `props` (a value, or a closure).
pub fn weather_card<M>(props: impl IntoValue<WeatherCardProps, M>) -> Element {
    let props = props.into_value();
    once::component(move || {
        let c = use_chatcn();
        let latest = Latest::new(props.clone());
        let data = Computed::new(move || crate::read(&props));
        let state = move || {
            data.with(|p| {
                if p.error.is_some() {
                    2_u8
                } else if p.loading {
                    1
                } else {
                    0
                }
            })
        };
        card_of(c, "weather-card", || false, 16.0)
            .gap(16.0)
            .width(pct(100.0))
            .max_width(420.0)
            .aria_label(move || data.with(|p| Some(format!("Weather in {}", p.location))))
            .child(dynamic_view(state, move |s: &u8| match s {
                2 => failed(c, data, latest).into_element(),
                1 => skeleton(c).into_element(),
                _ => forecast(c, data).into_element(),
            }))
    })
    .into_element()
}

fn skeleton(c: ChatcnHandle) -> Div {
    div()
        .named("weather-card-loading")
        .aria_label("Loading")
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(16.0)
        .child(block(c, Some(140.0), 14.0))
        .child(block(c, Some(110.0), 44.0))
        .child(block(c, None, 64.0))
        .child(block(c, None, 120.0))
}

fn failed(c: ChatcnHandle, data: Computed<WeatherCardProps>, latest: Latest<WeatherCardProps>) -> Div {
    div()
        .named("weather-card-error")
        .role(Role::Alert)
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(10.0)
        .child(title_text(c, "weather-card-location", move || {
            data.with(|p| p.location.clone())
        }))
        .child(
            div()
                .display(Display::Flex)
                .gap(8.0)
                .align_items(Align::Center)
                .text_size(13.0)
                .text_color(move || c.get().status.red.fg)
                .child(icon(Icon::CircleAlert).size(14.0).aria_hidden(true))
                .child(text_bound(move || data.with(|p| p.error.clone().unwrap_or_default()))),
        )
        .child(show(
            move || data.with(|p| p.on_retry.is_some()),
            move || {
                div().display(Display::Flex).child(
                    button(ButtonVariant::Outline, ButtonSize::Sm)
                        .named("weather-card-retry")
                        .into_div()
                        .aria_label("Try again")
                        .gap(6.0)
                        .child(icon(Icon::RotateCw).size(14.0).aria_hidden(true))
                        .child(gui::text("Try again"))
                        .on_click(move |_| {
                            if let Some(cb) = latest.now(|p| p.on_retry.clone()) {
                                let _ = cb.call(());
                            }
                        }),
                )
            },
        ))
}

fn forecast(c: ChatcnHandle, data: Computed<WeatherCardProps>) -> Div {
    // The condition icon crossfades when it changes on screen; the first one mounts still.
    let mounted = Rc::new(Cell::new(false));
    let now = div()
        .display(Display::Flex)
        .justify_content(Justify::Between)
        .align_items(Align::Start)
        .child(
            div()
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .gap(2.0)
                .child(title_text(c, "weather-card-location", move || {
                    data.with(|p| p.location.clone())
                }))
                .child(show(
                    move || data.with(|p| p.updated.is_some()),
                    move || {
                        quiet_text(c, "weather-card-updated", move || {
                            data.with(|p| p.updated.clone().unwrap_or_default())
                        })
                    },
                ))
                .child(show(
                    move || data.with(|p| p.temp.is_none()),
                    move || block(c, Some(96.0), 44.0).named("weather-card-temp-skeleton"),
                ))
                .child(show(
                    move || data.with(|p| p.temp.is_some()),
                    move || {
                        text_bound(move || data.with(|p| p.temp.map(degrees).unwrap_or_default()))
                            .named("weather-card-temp")
                            .role(Role::Label)
                            .aria_label(move || data.with(WeatherCardProps::temp_words))
                            .text_size(44.0)
                            .font_weight(300)
                            .line_height(1.1)
                    },
                ))
                .child(quiet_text(c, "weather-card-summary", move || {
                    data.with(|p| {
                        let mut parts = Vec::new();
                        if let Some(sky) = p.condition {
                            parts.push(sky.words().to_owned());
                        }
                        if let (Some(h), Some(l)) = (p.high, p.low) {
                            parts.push(format!("H {} L {}", degrees(h), degrees(l)));
                        }
                        parts.join(" \u{b7} ")
                    })
                })),
        )
        .child(
            div()
                .position(Position::Relative)
                .width(44.0)
                .height(44.0)
                .flex_shrink(0.0)
                .aria_hidden(true)
                .child(dynamic_view(
                    move || data.with(|p| p.condition),
                    move |sky: &Option<WeatherCondition>| {
                        let animate = mounted.replace(true);
                        match sky {
                            Some(sky) => glyph_layer("weather-card-icon", animate)
                                .text_color(move || c.get().fg_muted)
                                .child(icon(sky.icon()).size(40.0))
                                .into_element(),
                            None => div().into_element(),
                        }
                    },
                )),
        );
    let facts = div()
        .named("weather-card-facts")
        .display(Display::Flex)
        .flex_wrap(true)
        .gap(14.0)
        .text_size(12.0)
        .text_color(move || c.get().fg_muted)
        .child(text_bound(move || {
            data.with(|p| {
                let mut out = Vec::new();
                if let Some(f) = p.feels_like {
                    out.push(format!("Feels like {}", degrees(f)));
                }
                if let Some(h) = p.humidity.filter(|h| h.is_finite()) {
                    out.push(format!("Humidity {}%", whole(h)));
                }
                if let Some(w) = &p.wind {
                    out.push(format!("Wind {w}"));
                }
                out.join("   ")
            })
        }));
    let hours = move || {
        div()
            .named("weather-card-hourly")
            .role(Role::List)
            .aria_label("Next hours")
            .display(Display::Flex)
            .justify_content(Justify::Between)
            .gap(4.0)
            .padding_top(12.0)
            .border_top(1.0)
            .border_color(move || c.get().border)
            .child(each(
                move || data.with(|p| p.hourly.iter().cloned().enumerate().collect::<Vec<_>>()),
                |(i, _): &(usize, WeatherHour)| *i,
                move |row| hour(c, row),
            ))
    };
    let days = move || {
        div()
            .named("weather-card-daily")
            .role(Role::List)
            .aria_label("This week")
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .gap(6.0)
            .padding_top(12.0)
            .border_top(1.0)
            .border_color(move || c.get().border)
            .child(each(
                move || data.with(|p| p.daily.iter().cloned().enumerate().collect::<Vec<_>>()),
                |(i, _): &(usize, WeatherDay)| *i,
                move |row| day(c, data, row),
            ))
    };
    div()
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(14.0)
        .child(now)
        .child(facts)
        .child(show(move || data.with(|p| !p.hourly.is_empty()), hours))
        .child(show(move || data.with(|p| !p.daily.is_empty()), days))
}

fn hour(c: ChatcnHandle, row: gui::component::Row<(usize, WeatherHour), usize>) -> Div {
    let item = move |f: fn(&WeatherHour) -> String| move || row.with_item(|(_, h)| f(h));
    div()
        .named("weather-card-hour")
        .role(Role::ListItem)
        .aria_label(move || {
            row.with_item(|(_, h)| {
                let sky = h
                    .condition
                    .map(|s| format!(", {}", s.words().to_lowercase()))
                    .unwrap_or_default();
                let rain = wet(h.precip)
                    .map(|p| format!(", {p} chance of rain"))
                    .unwrap_or_default();
                Some(format!("{}{sky}, {} degrees{rain}", h.time, whole(h.temp)))
            })
        })
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .align_items(Align::Center)
        .gap(4.0)
        .min_width(36.0)
        .text_size(12.0)
        .child(text_bound(item(|h| h.time.clone())).text_color(move || c.get().fg_muted))
        .child(
            div()
                .height(18.0)
                .aria_hidden(true)
                .text_color(move || c.get().fg_muted)
                .child(dynamic_view(
                    move || row.with_item(|(_, h)| h.condition),
                    |sky: &Option<WeatherCondition>| match sky {
                        Some(s) => icon(s.icon()).size(18.0).into_element(),
                        None => div().into_element(),
                    },
                )),
        )
        .child(text_bound(item(|h| degrees(h.temp))).font_weight(500))
        .child(
            text_bound(item(|h| wet(h.precip).unwrap_or_default()))
                .text_size(11.0)
                .text_color(move || c.get().status.blue.fg),
        )
}

fn day(c: ChatcnHandle, data: Computed<WeatherCardProps>, row: gui::component::Row<(usize, WeatherDay), usize>) -> Div {
    // Where the day's range sits on the week's scale, as fractions of the track.
    let span = move || {
        let (lo, hi) = data.with(WeatherCardProps::week_scale);
        row.with_item(|(_, d)| {
            let w = hi - lo;
            let from = ((d.low - lo) / w).clamp(0.0, 1.0);
            let to = ((d.high - lo) / w).clamp(from, 1.0);
            (from, to)
        })
    };
    div()
        .named("weather-card-day")
        .role(Role::ListItem)
        .aria_label(move || row.with_item(|(_, d)| Some(d.words())))
        .display(Display::Flex)
        .align_items(Align::Center)
        .gap(10.0)
        .text_size(13.0)
        .child(
            text_bound(move || row.with_item(|(_, d)| d.day.clone()))
                .width(40.0)
                .aria_hidden(true),
        )
        .child(
            div()
                .width(18.0)
                .height(18.0)
                .aria_hidden(true)
                .text_color(move || c.get().fg_muted)
                .child(dynamic_view(
                    move || row.with_item(|(_, d)| d.condition),
                    |sky: &Option<WeatherCondition>| match sky {
                        Some(s) => icon(s.icon()).size(18.0).into_element(),
                        None => div().into_element(),
                    },
                )),
        )
        .child(
            text_bound(move || row.with_item(|(_, d)| wet(d.precip).unwrap_or_default()))
                .width(34.0)
                .aria_hidden(true)
                .text_size(11.0)
                .text_color(move || c.get().status.blue.fg),
        )
        .child(
            text_bound(move || row.with_item(|(_, d)| degrees(d.low)))
                .width(34.0)
                .aria_hidden(true)
                .text_align(TextAlign::Right)
                .text_color(move || c.get().fg_muted),
        )
        .child(
            div()
                .named("weather-card-range")
                .aria_hidden(true)
                .position(Position::Relative)
                .flex_grow(1.0)
                .height(4.0)
                .radius(2.0)
                .background(move || c.get().fill_hover)
                .child(
                    div()
                        .named("weather-card-range-fill")
                        .position(Position::Absolute)
                        .top(0.0)
                        .bottom(0.0)
                        .radius(2.0)
                        .left(move || pct(super::parts::narrow(span().0 * 100.0)))
                        .width(move || pct(super::parts::narrow((span().1 - span().0) * 100.0)))
                        .background(move || c.get().status.amber.fg),
                ),
        )
        .child(
            text_bound(move || row.with_item(|(_, d)| degrees(d.high)))
                .width(34.0)
                .aria_hidden(true)
                .font_weight(500),
        )
}
