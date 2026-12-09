//! Sample a token stream and report its final throughput.

use gui::component::once;
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Computed, Element};

use super::line_draw_reveal::{moved_path, size};
use crate::data::parts::{canvas, stroke};
use crate::observability::parts::{col, fd64, narrow, row};
use crate::theme::use_chatcn;
use gui::component::show;
use gui::{Live, PathBuilder, Role, Signal, clock, div, text_bound};
use std::time::Duration;

/// Run state reported by the caller.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TokenRateStatus {
    /// Awaiting tokens.
    Waiting,
    /// Receiving output.
    #[default]
    Streaming,
    /// Completed.
    Done,
    /// Failed.
    Error,
}
/// Meter arrangement.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TokenRateVariant {
    /// Figure and sparkline on a card.
    #[default]
    Panel,
    /// Figure in a footer.
    Inline,
}
/// Strings used by the meter.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TokenRateLabels {
    /// Waiting message.
    pub waiting: String,
    /// Unit for a rate.
    pub per_second: String,
    /// Unit for the final total.
    pub tokens: String,
    /// Error label.
    pub error: String,
    /// Accessible graph label.
    pub history: String,
}
impl Default for TokenRateLabels {
    fn default() -> Self {
        Self {
            waiting: "Waiting for tokens".into(),
            per_second: "tokens/s".into(),
            tokens: "tokens".into(),
            error: "Stream ended with an error".into(),
            history: "Token rate history".into(),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
struct Stats {
    began: Duration,
    at: Duration,
    tokens: u64,
    average: f64,
    rate: f64,
    history: Vec<(Duration, f64)>,
}

fn sample(stats: &mut Stats, tokens: u64, now: Duration, window: f32, terminal: bool) {
    if tokens < stats.tokens {
        *stats = Stats {
            began: now,
            at: now,
            ..Stats::default()
        };
    }
    let seconds = now.saturating_sub(stats.at).as_secs_f64();
    let age = now.saturating_sub(stats.began).as_secs_f64();
    if seconds > 0.0001 {
        let instant = fd64(tokens.saturating_sub(stats.tokens)) / seconds;
        let alpha = 1.0 - (-seconds / 0.9).exp();
        stats.rate = (instant - stats.rate).mul_add(alpha, stats.rate);
        stats.history.push((now, stats.rate));
        stats.at = now;
        stats.tokens = tokens;
    }
    if terminal {
        stats.average = if age > 0.0 { fd64(tokens) / age } else { 0.0 };
        stats.tokens = tokens;
    }
    let age = size(window, 30.0);
    stats
        .history
        .retain(|(at, _)| now.saturating_sub(*at).as_secs_f32() <= age);
    let overflow = stats.history.len().saturating_sub(3_000);
    if overflow > 0 {
        stats.history.drain(..overflow);
    }
}

/// Inputs to [token_rate_meter].
#[derive(Clone, PartialEq)]
#[non_exhaustive]
pub struct TokenRateMeterProps {
    /// tokens.
    pub tokens: u64,
    /// status.
    pub status: TokenRateStatus,
    /// window seconds.
    pub window_seconds: f32,
    /// sample ms.
    pub sample_ms: u16,
    /// variant.
    pub variant: TokenRateVariant,
    /// locale.
    pub locale: String,
    /// labels.
    pub labels: TokenRateLabels,
}

impl Default for TokenRateMeterProps {
    fn default() -> Self {
        Self {
            tokens: Default::default(),
            status: Default::default(),
            window_seconds: 30.0,
            sample_ms: 250,
            variant: Default::default(),
            locale: Default::default(),
            labels: Default::default(),
        }
    }
}

impl TokenRateMeterProps {
    /// Set tokens.
    #[must_use]
    pub fn tokens(mut self, value: u64) -> Self {
        self.tokens = value;
        self
    }

    /// Set status.
    #[must_use]
    pub fn status(mut self, value: TokenRateStatus) -> Self {
        self.status = value;
        self
    }

    /// Set window seconds.
    #[must_use]
    pub fn window_seconds(mut self, value: f32) -> Self {
        self.window_seconds = value;
        self
    }

    /// Set sample ms.
    #[must_use]
    pub fn sample_ms(mut self, value: u16) -> Self {
        self.sample_ms = value;
        self
    }

    /// Set variant.
    #[must_use]
    pub fn variant(mut self, value: TokenRateVariant) -> Self {
        self.variant = value;
        self
    }

    /// Set locale.
    #[must_use]
    pub fn locale(mut self, value: String) -> Self {
        self.locale = value;
        self
    }

    /// Set labels.
    #[must_use]
    pub fn labels(mut self, value: TokenRateLabels) -> Self {
        self.labels = value;
        self
    }
}

/// Sample a token stream and report its final throughput.
pub fn token_rate_meter<M>(props: impl IntoValue<TokenRateMeterProps, M>) -> Element {
    let props: Value<TokenRateMeterProps> = props.into_value();
    once::component(move || {
        let props = props.clone();

        let data = Computed::new(move || crate::read(&props));
        let c = use_chatcn();
        let stats = Signal::new(Stats::default());
        let ended = Signal::new(String::new());
        let is_stream = move || data.with(|p| p.status == TokenRateStatus::Streaming);
        let now = crate::agents::parts::use_now(Duration::from_millis(25), move || {
            is_stream() && super::line_draw_reveal::visible()
        });
        let sampled = move |at: Duration, terminal: bool| {
            data.with_untracked(|p| stats.update(|s| sample(s, p.tokens, at, p.window_seconds, terminal)));
        };
        let begin = move || {
            let at = clock::current_time();
            let initial = data.with_untracked(|p| p.tokens);
            stats.set(Stats {
                began: at,
                at,
                tokens: initial,
                ..Stats::default()
            });
            ended.set(String::new());
        };
        gui::component::on_mounted(move || {
            begin();
            if data.with_untracked(|p| matches!(p.status, TokenRateStatus::Done | TokenRateStatus::Error)) {
                sampled(clock::current_time(), true);
            }
        });
        gui::watch(
            move || now.get(),
            move |now, _| {
                let elapsed = now.saturating_sub(stats.with_untracked(|s| s.at));
                if elapsed >= Duration::from_millis(u64::from(data.with_untracked(|p| p.sample_ms.max(25)))) {
                    sampled(*now, false);
                }
            },
        );
        gui::watch(
            move || data.with(|p| p.status),
            move |status, old| {
                if *status == TokenRateStatus::Waiting
                    || *status == TokenRateStatus::Streaming && *old != TokenRateStatus::Waiting
                {
                    begin();
                }
                if matches!(status, TokenRateStatus::Done | TokenRateStatus::Error) {
                    sampled(clock::current_time(), true);
                    let report = stats.get_untracked();
                    let time = clock::current_time().saturating_sub(report.began).as_secs_f64();
                    ended.set(data.with_untracked(|p| {
                        format!(
                            "{} {} in {time:.1} seconds, {:.1} {}{}",
                            p.tokens,
                            p.labels.tokens,
                            report.average,
                            p.labels.per_second,
                            if *status == TokenRateStatus::Error {
                                format!(". {}", p.labels.error)
                            } else {
                                String::new()
                            }
                        )
                    }));
                }
            },
        );
        let rate = move || {
            stats.with(|s| {
                if data.with(|p| matches!(p.status, TokenRateStatus::Done | TokenRateStatus::Error)) {
                    s.average
                } else {
                    s.rate
                }
            })
        };
        let panel = move || data.with(|p| p.variant == TokenRateVariant::Panel);
        col(6.0)
            .named("token-rate-meter")
            .padding(move || if panel() { 10.0 } else { 0.0 })
            .radius(move || c.get().radius.md)
            .background(move || if panel() { c.get().card } else { gui::Color::TRANSPARENT })
            .child(
                row(8.0).child(
                    text_bound(move || {
                        data.with(|p| {
                            if p.status == TokenRateStatus::Waiting {
                                return p.labels.waiting.clone();
                            }
                            if matches!(p.status, TokenRateStatus::Done | TokenRateStatus::Error) && rate() <= 0.0 {
                                return format!("{} {}", p.tokens, p.labels.tokens);
                            }
                            let value = format!("{:.1}", rate());
                            let value = if crate::observability::parts::comma_locale(&p.locale) {
                                value.replace('.', ",")
                            } else {
                                value
                            };
                            format!("{value} {}", p.labels.per_second)
                        })
                    })
                    .font_family(move || c.mono()),
                ),
            )
            .child(show(panel, move || {
                div()
                    .role(Role::Image)
                    .aria_label(move || {
                        Some(data.with(|p| format!("{}, {:.0} seconds", p.labels.history, p.window_seconds)))
                    })
                    .child(
                        canvas(move || {
                            stats.with(|s| {
                                let scale = s.history.iter().fold(1.0_f64, |max, (_, r)| max.max(*r));
                                let window = data.with(|p| size(p.window_seconds, 30.0));
                                let point = |(at, r): (Duration, f64)| {
                                    let t = s.at.saturating_sub(at).as_secs_f32();
                                    (174.0 * (1.0 - t / window).max(0.0), 44.0 * (1.0 - narrow(r / scale)))
                                };
                                let mut figures = moved_path(s.history.iter().copied().map(point))
                                    .map(|path| stroke(path, c.get().accent, 1.6, None))
                                    .into_iter()
                                    .collect::<Vec<_>>();
                                if is_stream()
                                    && let Some(last) = s.history.last().copied()
                                {
                                    let (x, y) = point(last);
                                    figures.push(PathBuilder::rect(x - 2.0, y - 2.0, 4.0, 4.0).fill(c.get().accent));
                                }
                                figures
                            })
                        })
                        .width(176.0)
                        .height(48.0)
                        .aria_hidden(true),
                    )
            }))
            .child(div().aria_live(Live::Polite).child(text_bound(move || ended.get())))
    })
    .into_element()
}
