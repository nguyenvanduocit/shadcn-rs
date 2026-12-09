//! Roll changed digits while retaining the formatted value for reading.

use gui::component::once;
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Computed, Element};

use super::line_draw_reveal::{count_length, tween};
use crate::observability::parts::{comma_locale, row};
use crate::theme::use_chatcn;
use gui::component::each;
use gui::{Live, Signal, clock, div, text_bound};
use std::time::Duration;

/// Presentation of a numeric figure.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum NumberFlowNotation {
    /// Decimal value.
    #[default]
    Decimal,
    /// A fraction shown as a percentage.
    Percent,
    /// Scale thousands, millions and billions.
    Compact,
    /// Prefix a currency symbol or code.
    Currency(String),
}
/// Formatting rules for a streaming figure.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct NumberFlowFormat {
    /// Number of fractional digits.
    pub decimals: u8,
    /// Use grouping separators.
    pub grouping: bool,
    /// Units and scale.
    pub notation: NumberFlowNotation,
}
/// Direction of digit travel.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum NumberFlowTrend {
    /// Follow the sign of the numeric change.
    #[default]
    Auto,
    /// New digits enter from below.
    Up,
    /// New digits enter from above.
    Down,
}

/// Format the value shown and announced by the flow.
pub fn format_number_flow(value: f64, format: &NumberFlowFormat, locale: &str) -> String {
    if !value.is_finite() {
        return "—".into();
    }
    let (scale, suffix) = match format.notation {
        NumberFlowNotation::Percent => (0.01, "%"),
        NumberFlowNotation::Compact if value.abs() >= 1e12 => (1e12, "T"),
        NumberFlowNotation::Compact if value.abs() >= 1e9 => (1e9, "B"),
        NumberFlowNotation::Compact if value.abs() >= 1e6 => (1e6, "M"),
        NumberFlowNotation::Compact if value.abs() >= 1e3 => (1e3, "K"),
        _ => (1.0, ""),
    };
    let scaled = value / scale;
    if !scaled.is_finite() {
        return "—".into();
    }
    let digits = usize::from(format.decimals.min(12));
    let ascii = format!("{:.*}", digits, scaled.abs());
    let (integer, fraction) = ascii.split_once('.').unwrap_or((&ascii, ""));
    let comma = comma_locale(locale);
    let group = if comma { '.' } else { ',' };
    let decimal = if comma { ',' } else { '.' };
    let mut output = String::new();
    if scaled.is_sign_negative() && ascii.chars().any(|c| c.is_ascii_digit() && c != '0') {
        output.push('−');
    }
    if let NumberFlowNotation::Currency(symbol) = &format.notation {
        output.push_str(symbol);
    }
    for (i, ch) in integer.char_indices() {
        if format.grouping && i > 0 && integer.len().saturating_sub(i) % 3 == 0 {
            output.push(group);
        }
        output.push(ch);
    }
    if !fraction.is_empty() {
        output.push(decimal);
        output.push_str(fraction);
    }
    output.push_str(suffix);
    output
}

/// Provide announce latest handling for number flow trend.
pub(super) fn announce_latest(
    value: impl Fn() -> String + Clone + 'static,
    interval: impl Fn() -> Option<u32> + Clone + 'static,
) -> Signal<String> {
    let spoken = Signal::new(String::new());
    let latest = Signal::new(String::new());
    let last = Signal::new(None::<Duration>);
    let timer = Signal::new(None::<clock::TimerId>);
    gui::watch(
        move || (value(), interval()),
        move |(text, interval), _old| {
            latest.set(text.clone());
            let Some(interval) = interval else {
                if let Some(id) = timer.get_untracked() {
                    clock::cancel(id);
                    timer.set(None);
                }
                return;
            };
            let now = clock::current_time();
            let delay = last.get_untracked().map_or(Duration::ZERO, |last| {
                Duration::from_millis(u64::from(*interval)).saturating_sub(now.saturating_sub(last))
            });
            let speak = move || {
                spoken.set(latest.get_untracked());
                last.set(Some(clock::current_time()));
                timer.set(None);
            };
            if delay.is_zero() {
                if let Some(id) = timer.get_untracked() {
                    clock::cancel(id);
                }
                speak();
            } else if timer.get_untracked().is_none() {
                timer.set(Some(clock::after(delay, speak)));
            }
        },
    );
    spoken
}

/// Inputs to [number_flow].
#[derive(Clone, PartialEq)]
#[non_exhaustive]
pub struct NumberFlowProps {
    /// value.
    pub value: f64,
    /// format.
    pub format: NumberFlowFormat,
    /// locale.
    pub locale: String,
    /// prefix.
    pub prefix: String,
    /// suffix.
    pub suffix: String,
    /// trend.
    pub trend: NumberFlowTrend,
    /// animated.
    pub animated: bool,
    /// duration ms.
    pub duration_ms: u16,
    /// announce ms.
    pub announce_ms: Option<u32>,
    /// spoken prefix.
    pub spoken_prefix: String,
}

impl Default for NumberFlowProps {
    fn default() -> Self {
        Self {
            value: Default::default(),
            format: Default::default(),
            locale: Default::default(),
            prefix: Default::default(),
            suffix: Default::default(),
            trend: Default::default(),
            animated: true,
            duration_ms: 300,
            announce_ms: Some(2_000),
            spoken_prefix: Default::default(),
        }
    }
}

impl NumberFlowProps {
    /// Set value.
    #[must_use]
    pub fn value(mut self, value: f64) -> Self {
        self.value = value;
        self
    }

    /// Set format.
    #[must_use]
    pub fn format(mut self, value: NumberFlowFormat) -> Self {
        self.format = value;
        self
    }

    /// Set locale.
    #[must_use]
    pub fn locale(mut self, value: String) -> Self {
        self.locale = value;
        self
    }

    /// Set prefix.
    #[must_use]
    pub fn prefix(mut self, value: String) -> Self {
        self.prefix = value;
        self
    }

    /// Set suffix.
    #[must_use]
    pub fn suffix(mut self, value: String) -> Self {
        self.suffix = value;
        self
    }

    /// Set trend.
    #[must_use]
    pub fn trend(mut self, value: NumberFlowTrend) -> Self {
        self.trend = value;
        self
    }

    /// Set animated.
    #[must_use]
    pub fn animated(mut self, value: bool) -> Self {
        self.animated = value;
        self
    }

    /// Set duration ms.
    #[must_use]
    pub fn duration_ms(mut self, value: u16) -> Self {
        self.duration_ms = value;
        self
    }

    /// Set announce ms.
    #[must_use]
    pub fn announce_ms(mut self, value: Option<u32>) -> Self {
        self.announce_ms = value;
        self
    }

    /// Set spoken prefix.
    #[must_use]
    pub fn spoken_prefix(mut self, value: String) -> Self {
        self.spoken_prefix = value;
        self
    }
}

/// Roll changed digits while retaining the formatted value for reading.
pub fn number_flow<M>(props: impl IntoValue<NumberFlowProps, M>) -> Element {
    let props: Value<NumberFlowProps> = props.into_value();
    once::component(move || {
        let props = props.clone();

        let data = Computed::new(move || crate::read(&props));
        let c = use_chatcn();
        let value = move || data.with(|p| p.value);
        let formatted = Computed::new(move || data.with(|p| format_number_flow(p.value, &p.format, &p.locale)));
        let spoken = announce_latest(
            move || data.with(|p| format!("{}{}{}{}", p.spoken_prefix, p.prefix, formatted.get(), p.suffix)),
            move || data.with(|p| p.announce_ms),
        );
        let was = Signal::new(String::new());
        let upward = Signal::new(true);
        let t = tween(
            move || formatted.get(),
            move || {
                data.with(|p| {
                    if p.animated {
                        f32::from(p.duration_ms) / 1_000.0
                    } else {
                        0.0
                    }
                })
            },
            false,
        );
        gui::watch(
            move || (value(), formatted.get()),
            move |(next, _), (old, label)| {
                was.set(label.clone());
                upward.set(data.with_untracked(|p| match p.trend {
                    NumberFlowTrend::Auto => next >= old,
                    NumberFlowTrend::Up => true,
                    NumberFlowTrend::Down => false,
                }));
            },
        );
        let ease = move || 1.0 - (1.0 - t()).powi(3);
        let glyphs = Computed::new(move || formatted.with(|s| s.chars().collect::<Vec<_>>()));
        row(0.0)
            .named("number-flow")
            .child(text_bound(move || data.with(|p| p.prefix.clone())))
            .child(
                div()
                    .position(Position::Relative)
                    .font_family(move || c.mono())
                    .child(text_bound(move || formatted.get()).text_color(gui::Color::TRANSPARENT))
                    .child(
                        div()
                            .position(Position::Absolute)
                            .top(0.0)
                            .left(0.0)
                            .display(Display::Flex)
                            .aria_hidden(true)
                            .overflow(Overflow::Hidden)
                            .child(each(
                                move || {
                                    let n = glyphs.with(Vec::len);
                                    (0..n).rev().collect::<Vec<_>>()
                                },
                                |i| *i,
                                move |item| {
                                    let from_right = item.key();
                                    let next =
                                        move || glyphs.with(|s| s.iter().rev().nth(from_right).copied().unwrap_or(' '));
                                    let previous =
                                        move || was.with(|s| s.chars().rev().nth(from_right).unwrap_or_else(next));
                                    let rolling = move || {
                                        next().is_ascii_digit()
                                            && previous().is_ascii_digit()
                                            && next() != previous()
                                            && t() < 1.0
                                    };
                                    let step = move || {
                                        let a = previous().to_digit(10).unwrap_or(0);
                                        let b = next().to_digit(10).unwrap_or(a);
                                        let distance = if upward.get() {
                                            b.saturating_add(10).saturating_sub(a) % 10
                                        } else {
                                            a.saturating_add(10).saturating_sub(b) % 10
                                        };
                                        count_length(usize::try_from(distance).unwrap_or(0))
                                    };
                                    div()
                                        .position(Position::Relative)
                                        .width(8.2)
                                        .height(18.0)
                                        .overflow(Overflow::Hidden)
                                        .child(
                                            text_bound(move || next().to_string())
                                                .opacity(move || if rolling() { 0.0 } else { 1.0 }),
                                        )
                                        .child(gui::component::show(rolling, move || {
                                            div()
                                                .position(Position::Absolute)
                                                .top(0.0)
                                                .left(0.0)
                                                .translate_y(move || Calc::px(-18.0 * step() * ease()))
                                                .child(each(
                                                    || (0_u32..10).collect::<Vec<_>>(),
                                                    |i| *i,
                                                    move |slot| {
                                                        let at = slot.key();
                                                        div().height(18.0).child(text_bound(move || {
                                                            let start = previous().to_digit(10).unwrap_or(0);
                                                            let n = if upward.get() {
                                                                start.saturating_add(at) % 10
                                                            } else {
                                                                start.saturating_add(10).saturating_sub(at) % 10
                                                            };
                                                            n.to_string()
                                                        }))
                                                    },
                                                ))
                                        }))
                                },
                            )),
                    ),
            )
            .child(text_bound(move || data.with(|p| p.suffix.clone())))
            .child(
                div()
                    .aria_live(Live::Polite)
                    .child(text_bound(move || spoken.get()).opacity(0.0).width(0.0).height(0.0)),
            )
    })
    .into_element()
}
