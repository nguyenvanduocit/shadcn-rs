//! Show a progress ring with a measured or provider-supplied estimate.

use gui::component::once;
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Computed, Element};

use super::line_draw_reveal::{elapsed, tween, unit, visible};
use crate::agents::parts::arc;
use crate::data::parts::{canvas, stroke};
use crate::observability::parts::{col, row};
use crate::theme::use_chatcn;
use gui::component::show;
use gui::{Callback, Icon, Live, PathBuilder, Role, Signal, div, icon, text_bound};
use shadcn::{ButtonSize, ButtonVariant, button};

/// Provider estimate in milliseconds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WaitEstimate {
    /// One ETA or wait value.
    Exact(u64),
    /// Lower and upper ETA bounds.
    Range(u64, u64),
}
impl WaitEstimate {
    /// Human-readable duration, accurate to a rounded second.
    #[must_use]
    pub fn describe(self) -> String {
        let seconds = |ms: u64| ms.saturating_add(500) / 1_000;
        let format = |s: u64| {
            if s >= 60 {
                format!("{} min {} sec", s / 60, s % 60)
            } else if s == 1 {
                "1 second".into()
            } else {
                format!("{s} seconds")
            }
        };
        match self {
            Self::Exact(ms) => format!("about {}", format(seconds(ms))),
            Self::Range(lo, hi) => {
                let (a, b) = (seconds(lo.min(hi)), seconds(lo.max(hi)));
                if a == b {
                    format!("about {}", format(a))
                } else if b < 60 {
                    format!("about {a} to {b} seconds")
                } else {
                    format!("about {} to {}", format(a), format(b))
                }
            }
        }
    }
}
/// Job state.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ProgressRingStatus {
    /// In progress.
    #[default]
    Running,
    /// Temporarily stopped.
    Paused,
    /// Completed.
    Done,
    /// Failed.
    Error,
}
/// Ring diameter.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ProgressRingSize {
    /// 32 pixels.
    Sm,
    /// 44 pixels.
    #[default]
    Md,
    /// 64 pixels.
    Lg,
}
impl ProgressRingSize {
    fn pixels(self) -> f32 {
        match self {
            Self::Sm => 32.0,
            Self::Md => 44.0,
            Self::Lg => 64.0,
        }
    }
}

/// Inputs to [progress_ring_eta].
#[derive(Clone, PartialEq)]
#[non_exhaustive]
pub struct ProgressRingEtaProps {
    /// value.
    pub value: Option<f32>,
    /// status.
    pub status: ProgressRingStatus,
    /// label.
    pub label: String,
    /// eta.
    pub eta: Option<WaitEstimate>,
    /// elapsed ms.
    pub elapsed_ms: Option<u64>,
    /// job key.
    pub job_key: u64,
    /// error.
    pub error: String,
    /// size.
    pub size: ProgressRingSize,
    /// compact.
    pub compact: bool,
    /// on pause.
    pub on_pause: Option<Callback<bool>>,
    /// on cancel.
    pub on_cancel: Option<Callback<()>>,
}

impl Default for ProgressRingEtaProps {
    fn default() -> Self {
        Self {
            value: Default::default(),
            status: Default::default(),
            label: "Working".into(),
            eta: Default::default(),
            elapsed_ms: Default::default(),
            job_key: Default::default(),
            error: "The job failed. Check the request and try again.".into(),
            size: Default::default(),
            compact: Default::default(),
            on_pause: Default::default(),
            on_cancel: Default::default(),
        }
    }
}

impl ProgressRingEtaProps {
    /// Set value.
    #[must_use]
    pub fn value(mut self, value: Option<f32>) -> Self {
        self.value = value;
        self
    }

    /// Set status.
    #[must_use]
    pub fn status(mut self, value: ProgressRingStatus) -> Self {
        self.status = value;
        self
    }

    /// Set label.
    #[must_use]
    pub fn label(mut self, value: String) -> Self {
        self.label = value;
        self
    }

    /// Set eta.
    #[must_use]
    pub fn eta(mut self, value: Option<WaitEstimate>) -> Self {
        self.eta = value;
        self
    }

    /// Set elapsed ms.
    #[must_use]
    pub fn elapsed_ms(mut self, value: Option<u64>) -> Self {
        self.elapsed_ms = value;
        self
    }

    /// Set job key.
    #[must_use]
    pub fn job_key(mut self, value: u64) -> Self {
        self.job_key = value;
        self
    }

    /// Set error.
    #[must_use]
    pub fn error(mut self, value: String) -> Self {
        self.error = value;
        self
    }

    /// Set size.
    #[must_use]
    pub fn size(mut self, value: ProgressRingSize) -> Self {
        self.size = value;
        self
    }

    /// Set compact.
    #[must_use]
    pub fn compact(mut self, value: bool) -> Self {
        self.compact = value;
        self
    }

    /// Set the on pause callback.
    #[must_use]
    pub fn on_pause(mut self, callback: impl Fn(bool) + 'static) -> Self {
        self.on_pause = Some(Callback::new(callback));
        self
    }

    /// Set the on cancel callback.
    #[must_use]
    pub fn on_cancel(mut self, callback: impl Fn(()) + 'static) -> Self {
        self.on_cancel = Some(Callback::new(callback));
        self
    }
}

/// Show a progress ring with a measured or provider-supplied estimate.
pub fn progress_ring_eta<M>(props: impl IntoValue<ProgressRingEtaProps, M>) -> Element {
    let props: Value<ProgressRingEtaProps> = props.into_value();
    once::component(move || {
        let props = props.clone();
        let source = crate::agents::parts::Latest::new(props.clone());
        let data = Computed::new(move || crate::read(&props));
        let c = use_chatcn();
        let n = move || data.with(|p| p.size.pixels());
        let status = move || data.with(|p| p.status);
        let determinate = move || data.with(|p| p.value.map(unit));
        let spinner = elapsed(
            move || {
                status() == ProgressRingStatus::Running
                    && determinate().is_none()
                    && visible()
                    && !crate::motion::reduced()
            },
            25,
        );
        let time = elapsed(
            move || {
                status() == ProgressRingStatus::Running
                    && visible()
                    && data.with(|p| p.elapsed_ms.is_none() && p.eta.is_none() && p.value.is_some())
            },
            250,
        );
        let baseline = Signal::new(0.0_f32);
        gui::watch(
            move || data.with(|p| p.job_key),
            move |_, _| baseline.set(gui::untrack(time)),
        );
        let current = Signal::new(0.0_f32);
        let from = Signal::new(0.0_f32);
        let epoch = Signal::new(0_u64);
        let phase = tween(move || epoch.get(), || 0.3, false);
        let shown = move || (current.get() - from.get()).mul_add(1.0 - (1.0 - phase()).powi(3), from.get());
        gui::component::on_mounted(move || {
            let initial = gui::untrack(determinate).unwrap_or(0.0);
            current.set(initial);
            from.set(initial);
        });
        gui::watch(determinate, move |next, _| {
            if let Some(value) = *next {
                from.set(gui::untrack(shown));
                current.set(value);
                epoch.update(|n| *n = n.saturating_add(1));
            }
        });
        let estimate = Computed::new(move || {
            data.with(|p| {
                if matches!(p.status, ProgressRingStatus::Done | ProgressRingStatus::Error) {
                    return String::new();
                }
                if let Some(estimate) = p.eta {
                    return format!("{} left", estimate.describe());
                }
                let elapsed = p.elapsed_ms.map_or_else(
                    || f64::from((time() - baseline.get()).max(0.0)),
                    |ms| crate::observability::parts::fd64(ms) / 1_000.0,
                );
                let v = p.value.map(unit).unwrap_or(0.0);
                if elapsed < 2.0 || v <= 0.02 || v >= 1.0 {
                    return String::new();
                }
                let estimate = crate::observability::parts::round_count(elapsed * (1.0 / f64::from(v) - 1.0) * 1_000.0);
                format!("{} left", WaitEstimate::Exact(estimate).describe())
            })
        });
        let value_text = move || {
            let value = determinate();
            let eta = estimate.get();
            let position = match status() {
                ProgressRingStatus::Done => "Done".into(),
                ProgressRingStatus::Error => "Failed".into(),
                ProgressRingStatus::Paused => {
                    value.map_or_else(|| "Paused".into(), |n| format!("Paused at {:.0}%", 100.0 * n))
                }
                ProgressRingStatus::Running => {
                    value.map_or_else(|| "In progress".into(), |n| format!("{:.0}%", 100.0 * n))
                }
            };
            if eta.is_empty() {
                position
            } else {
                format!("{position}, {eta}")
            }
        };
        row(8.0)
            .named("progress-ring-eta")
            .child(
                div()
                    .position(Position::Relative)
                    .role(Role::ProgressIndicator)
                    .width(n)
                    .height(n)
                    .aria_label(move || Some(data.with(|p| p.label.clone())))
                    .aria_value_range(move || {
                        gui::ValueRange::default()
                            .min(0.0)
                            .max(100.0)
                            .now(determinate().map(|n| f64::from(n) * 100.0))
                            .text(Some(value_text()))
                    })
                    .child(
                        canvas(move || {
                            let center = n() * 0.5;
                            let r = center - 3.5;
                            let t = c.get();
                            let (start, end, ink) = match status() {
                                ProgressRingStatus::Done => (0.0, 1.0, t.status.green.fg),
                                ProgressRingStatus::Error => (0.0, 1.0, t.status.red.fg),
                                _ if determinate().is_some() => (0.0, shown(), t.accent),
                                _ => {
                                    let a = (spinner() / 1.4).rem_euclid(1.0);
                                    (a, a + 0.22, t.accent)
                                }
                            };
                            let mut all = vec![stroke(PathBuilder::circle(center, center, r), t.border, 2.6, None)];
                            if end > start {
                                all.push(stroke(arc(center, center, r, start, end.min(1.0)), ink, 3.0, None));
                                if end > 1.0 {
                                    all.push(stroke(arc(center, center, r, 0.0, end - 1.0), ink, 3.0, None));
                                }
                            }
                            all
                        })
                        .width(n)
                        .height(n)
                        .aria_hidden(true),
                    )
                    .child(show(
                        move || matches!(status(), ProgressRingStatus::Done | ProgressRingStatus::Error),
                        move || {
                            gui::component::dynamic_view(
                                move || status() == ProgressRingStatus::Done,
                                move |ok| {
                                    icon(if *ok { Icon::Check } else { Icon::CircleAlert })
                                        .size(16.0)
                                        .position(Position::Absolute)
                                        .top(move || n() * 0.5 - 8.0)
                                        .left(move || n() * 0.5 - 8.0)
                                        .aria_hidden(true)
                                },
                            )
                        },
                    )),
            )
            .child(show(
                move || !data.with(|p| p.compact),
                move || {
                    col(2.0)
                        .child(text_bound(move || data.with(|p| p.label.clone())))
                        .child(text_bound(value_text).text_color(move || c.get().fg_muted))
                        .child(show(
                            move || status() == ProgressRingStatus::Error,
                            move || {
                                div()
                                    .role(Role::Alert)
                                    .child(text_bound(move || data.with(|p| p.error.clone())))
                            },
                        ))
                },
            ))
            .child(
                row(5.0)
                    .child(show(
                        move || {
                            matches!(status(), ProgressRingStatus::Running | ProgressRingStatus::Paused)
                                && data.with(|p| p.on_pause.is_some())
                        },
                        move || {
                            button(ButtonVariant::Outline, ButtonSize::Sm)
                                .named("progress-ring-eta-pause")
                                .child(text_bound(move || {
                                    if status() == ProgressRingStatus::Paused {
                                        "Resume"
                                    } else {
                                        "Pause"
                                    }
                                    .into()
                                }))
                                .on_click(move |_| {
                                    source.now(|p| {
                                        if let Some(call) = &p.on_pause {
                                            call.call(p.status == ProgressRingStatus::Running);
                                        }
                                    })
                                })
                        },
                    ))
                    .child(show(
                        move || {
                            matches!(status(), ProgressRingStatus::Running | ProgressRingStatus::Paused)
                                && data.with(|p| p.on_cancel.is_some())
                        },
                        move || {
                            button(ButtonVariant::Outline, ButtonSize::Sm)
                                .named("progress-ring-eta-cancel")
                                .child("Cancel")
                                .on_click(move |_| {
                                    source.now(|p| {
                                        if let Some(call) = &p.on_cancel {
                                            call.call(());
                                        }
                                    })
                                })
                        },
                    )),
            )
            .child(div().aria_live(Live::Polite).child(text_bound(move || match status() {
                ProgressRingStatus::Done => data.with(|p| format!("{}: done", p.label)),
                ProgressRingStatus::Error => data.with(|p| format!("{}: failed", p.label)),
                _ => String::new(),
            })))
    })
    .into_element()
}
