//! Show discrete progress segments with named status and scale marks.

use gui::component::once;
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Computed, Element};

use super::braille_progress::ProgressDisplayStatus;
use super::line_draw_reveal::{elapsed, size, unit, visible};
use crate::observability::parts::{col, row};
use crate::theme::use_chatcn;
use gui::component::{each, show};
use gui::{Icon, Role, div, icon, text_bound};

/// Segment height.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SegmentedProgressSize {
    /// Four pixels.
    Sm,
    /// Eight pixels.
    #[default]
    Md,
    /// Sixteen-pixel LCD meter.
    Lg,
}
/// Names for each job status.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SegmentedStatusLabels {
    /// Waiting for a worker.
    pub queued: String,
    /// Working.
    pub running: String,
    /// Temporarily stopped.
    pub paused: String,
    /// Finished.
    pub done: String,
    /// Failed.
    pub failed: String,
}
impl Default for SegmentedStatusLabels {
    fn default() -> Self {
        Self {
            queued: "Queued".into(),
            running: "Running".into(),
            paused: "Paused".into(),
            done: "Done".into(),
            failed: "Failed".into(),
        }
    }
}
impl SegmentedStatusLabels {
    fn label(&self, status: ProgressDisplayStatus) -> &str {
        match status {
            ProgressDisplayStatus::Queued => &self.queued,
            ProgressDisplayStatus::Running => &self.running,
            ProgressDisplayStatus::Paused => &self.paused,
            ProgressDisplayStatus::Done => &self.done,
            ProgressDisplayStatus::Failed => &self.failed,
        }
    }
}

/// Inputs to [segmented_progress].
#[derive(Clone, PartialEq)]
#[non_exhaustive]
pub struct SegmentedProgressProps {
    /// value.
    pub value: f32,
    /// max.
    pub max: f32,
    /// status.
    pub status: Option<ProgressDisplayStatus>,
    /// segments.
    pub segments: u16,
    /// size.
    pub size: SegmentedProgressSize,
    /// label.
    pub label: String,
    /// detail.
    pub detail: Option<String>,
    /// status labels.
    pub status_labels: SegmentedStatusLabels,
    /// show status.
    pub show_status: bool,
    /// show value.
    pub show_value: bool,
    /// ticks.
    pub ticks: bool,
}

impl Default for SegmentedProgressProps {
    fn default() -> Self {
        Self {
            value: Default::default(),
            max: 100.0,
            status: Default::default(),
            segments: 24,
            size: Default::default(),
            label: Default::default(),
            detail: Default::default(),
            status_labels: Default::default(),
            show_status: true,
            show_value: true,
            ticks: Default::default(),
        }
    }
}

impl SegmentedProgressProps {
    /// Set value.
    #[must_use]
    pub fn value(mut self, value: f32) -> Self {
        self.value = value;
        self
    }

    /// Set max.
    #[must_use]
    pub fn max(mut self, value: f32) -> Self {
        self.max = value;
        self
    }

    /// Set status.
    #[must_use]
    pub fn status(mut self, value: Option<ProgressDisplayStatus>) -> Self {
        self.status = value;
        self
    }

    /// Set segments.
    #[must_use]
    pub fn segments(mut self, value: u16) -> Self {
        self.segments = value;
        self
    }

    /// Set size.
    #[must_use]
    pub fn size(mut self, value: SegmentedProgressSize) -> Self {
        self.size = value;
        self
    }

    /// Set label.
    #[must_use]
    pub fn label(mut self, value: String) -> Self {
        self.label = value;
        self
    }

    /// Set detail.
    #[must_use]
    pub fn detail(mut self, value: Option<String>) -> Self {
        self.detail = value;
        self
    }

    /// Set status labels.
    #[must_use]
    pub fn status_labels(mut self, value: SegmentedStatusLabels) -> Self {
        self.status_labels = value;
        self
    }

    /// Set show status.
    #[must_use]
    pub fn show_status(mut self, value: bool) -> Self {
        self.show_status = value;
        self
    }

    /// Set show value.
    #[must_use]
    pub fn show_value(mut self, value: bool) -> Self {
        self.show_value = value;
        self
    }

    /// Set ticks.
    #[must_use]
    pub fn ticks(mut self, value: bool) -> Self {
        self.ticks = value;
        self
    }
}

/// Show discrete progress segments with named status and scale marks.
pub fn segmented_progress<M>(props: impl IntoValue<SegmentedProgressProps, M>) -> Element {
    let props: Value<SegmentedProgressProps> = props.into_value();
    once::component(move || {
        let props = props.clone();

        let data = Computed::new(move || crate::read(&props));
        let c = use_chatcn();
        let max = move || size(data.with(|p| p.max), 100.0);
        let fraction = move || unit(data.with(|p| p.value) / max());
        let status = move || {
            data.with(|p| {
                p.status.unwrap_or_else(|| {
                    if fraction() >= 1.0 {
                        ProgressDisplayStatus::Done
                    } else {
                        ProgressDisplayStatus::Running
                    }
                })
            })
        };
        let n = move || data.with(|p| p.segments.clamp(1, 256));
        let leading = Computed::new(move || {
            let value = fraction() * f32::from(n());
            u16::try_from(super::line_draw_reveal::pixel_count(value.floor())).unwrap_or(0)
        });
        let cursor = elapsed(
            move || {
                status() == ProgressDisplayStatus::Running
                    && leading.get() > 0
                    && leading.get() < n()
                    && visible()
                    && !crate::motion::reduced()
            },
            100,
        );
        let value_text = move || {
            data.with(|p| {
                p.detail
                    .clone()
                    .unwrap_or_else(|| format!("{:.0}%", fraction() * 100.0))
            })
        };
        let word = move || data.with(|p| p.status_labels.label(status()).to_owned());
        let h = move || {
            data.with(|p| match p.size {
                SegmentedProgressSize::Sm => 4.0,
                SegmentedProgressSize::Md => 8.0,
                SegmentedProgressSize::Lg => 16.0,
            })
        };
        col(5.0)
            .named("segmented-progress")
            .role(Role::ProgressIndicator)
            .aria_label(move || {
                Some(data.with(|p| {
                    if p.label.is_empty() {
                        "Progress".into()
                    } else {
                        p.label.clone()
                    }
                }))
            })
            .aria_value_range(move || {
                gui::ValueRange::default()
                    .min(0.0)
                    .max(f64::from(max()))
                    .now((status() != ProgressDisplayStatus::Queued).then(|| f64::from(fraction() * max())))
                    .text(Some(format!("{}, {}", value_text(), word())))
            })
            .child(
                row(6.0)
                    .child(text_bound(move || data.with(|p| p.label.clone())))
                    .child(show(
                        move || data.with(|p| p.show_value),
                        move || text_bound(value_text).font_family(move || c.mono()),
                    ))
                    .child(show(
                        move || data.with(|p| p.show_status),
                        move || {
                            row(3.0)
                                .child(show(
                                    move || status() != ProgressDisplayStatus::Running,
                                    move || {
                                        gui::component::dynamic_view(status, move |s| {
                                            icon(match s {
                                                ProgressDisplayStatus::Done => Icon::Check,
                                                ProgressDisplayStatus::Failed => Icon::CircleAlert,
                                                ProgressDisplayStatus::Paused => Icon::Minus,
                                                _ => Icon::Clock,
                                            })
                                            .size(12.0)
                                            .aria_hidden(true)
                                        })
                                    },
                                ))
                                .child(text_bound(word))
                        },
                    )),
            )
            .child(row(2.0).aria_hidden(true).child(each(
                move || (0..n()).collect::<Vec<_>>(),
                |i| *i,
                move |item| {
                    let at = item.key();
                    div()
                        .flex_grow(1.0)
                        .min_width(2.0)
                        .height(h)
                        .radius(move || c.get().radius.xs)
                        .background(move || {
                            let t = c.get();
                            if at >= leading.get() || status() == ProgressDisplayStatus::Queued {
                                t.fill_active
                            } else {
                                match status() {
                                    ProgressDisplayStatus::Done => t.status.green.fg,
                                    ProgressDisplayStatus::Failed => t.status.red.fg,
                                    ProgressDisplayStatus::Paused => t.status.amber.fg,
                                    _ => t.accent,
                                }
                            }
                        })
                        .transition(Properties::BACKGROUND)
                        .duration_ms(move || if crate::motion::reduced() { 0.0 } else { 150.0 })
                        .opacity(move || {
                            if status() == ProgressDisplayStatus::Running
                                && at.saturating_add(1) == leading.get()
                                && !crate::motion::reduced()
                            {
                                if cursor().rem_euclid(1.2) < 0.6 { 1.0 } else { 0.55 }
                            } else {
                                1.0
                            }
                        })
                },
            )))
            .child(show(
                move || data.with(|p| p.ticks),
                move || {
                    row(4.0).justify_content(Justify::Between).aria_hidden(true).children(
                        ["0", "25", "50", "75", "100"].map(|s| {
                            text_bound(move || s.to_owned())
                                .text_size(10.0)
                                .font_family(move || c.mono())
                        }),
                    )
                },
            ))
    })
    .into_element()
}
