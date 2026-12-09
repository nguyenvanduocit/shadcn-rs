//! Trace outline interaction.

use super::run_check::{RunCheckProps, RunCheckStatus, run_check};
use super::run_check::{note, row};
use super::swipe_reply::{MicrointeractionContent, fraction, pixels};
use gui::component::dynamic_view;
use gui::component::once;
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Color, Figure, Role, Signal, div, text_bound};
use gui::{Computed, Element};
use std::time::Duration;

/// Status copy for the trailing live region.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TraceOutlineLabels {
    /// Before work begins.
    pub queued: String,
    /// Work in progress.
    pub running: String,
    /// Work completed.
    pub done: String,
    /// Work stopped in error.
    pub error: String,
}
impl Default for TraceOutlineLabels {
    fn default() -> Self {
        Self {
            queued: "Queued".into(),
            running: "Building".into(),
            done: "Live".into(),
            error: "Build failed".into(),
        }
    }
}

/// Provide outline handling for trace outline labels.
pub(super) fn outline(w: f32, h: f32, start: f32, end: f32, color: Color) -> Figure {
    let w = w.max(4.0) - 1.0;
    let h = h.max(4.0) - 1.0;
    let coords = [(1.0, h / 2.0), (1.0, 1.0), (w, 1.0), (w, h), (1.0, h), (1.0, h / 2.0)];
    let perimeter = 2.0 * (w + h - 2.0);
    let from = perimeter * start.clamp(0.0, 1.0);
    let to = perimeter * end.clamp(start, 1.0);
    let mut walk = 0.0;
    let mut pen = gui::Path::builder();
    let mut started = false;
    for (&(x1, y1), &(x2, y2)) in coords.iter().zip(coords.iter().skip(1)) {
        let length = (x2 - x1).abs() + (y2 - y1).abs();
        let local_from = (from - walk).clamp(0.0, length);
        let local_to = (to - walk).clamp(0.0, length);
        walk += length;
        if local_to <= local_from || length <= 0.0 {
            continue;
        }
        let point = |s| (x1 + (x2 - x1) * s / length, y1 + (y2 - y1) * s / length);
        if !started {
            let (x, y) = point(local_from);
            pen = pen.move_to(x, y);
            started = true;
        }
        let (x, y) = point(local_to);
        pen = pen.line_to(x, y);
    }
    pen.stroke(color, 1.5)
}

/// Configuration and current data.
#[non_exhaustive]
#[derive(Clone, Debug, PartialEq)]
pub struct TraceOutlineProps {
    /// status setting.
    pub status: RunCheckStatus,
    /// progress setting.
    pub progress: Option<f64>,
    /// labels setting.
    pub labels: TraceOutlineLabels,
    /// content setting.
    pub content: Option<MicrointeractionContent>,
    /// label setting.
    pub label: String,
    /// width setting.
    pub width: f32,
}
impl Default for TraceOutlineProps {
    fn default() -> Self {
        Self {
            status: Default::default(),
            progress: Default::default(),
            labels: Default::default(),
            content: Default::default(),
            label: "Work".into(),
            width: 320.0,
        }
    }
}
impl TraceOutlineProps {
    setters!(status: RunCheckStatus, progress: Option<f64>, labels: TraceOutlineLabels, content: Option<MicrointeractionContent>, label: String, width: f32);
}

/// Build the trace outline.
pub fn trace_outline<M>(props: impl IntoValue<TraceOutlineProps, M>) -> Element {
    let props = props.into_value();
    once::component(move || {
        let p = Computed::new(move || crate::read(&props));

        let c = crate::use_chatcn();
        let status = move || p.with(|p| p.status);
        let projected = move || p.with(|p| p.progress.map(fraction));
        let known = Signal::new(gui::untrack(|| projected().unwrap_or(0.0)));
        let _known = gui::watch(projected, move |next, _| {
            if let Some(progress) = next {
                known.set(*progress);
            }
        });
        let width = move || p.with(|p| pixels(p.width, 320.0).max(80.0));
        let unknown = move || status() == RunCheckStatus::Running && projected().is_none();
        let tick = crate::agents::parts::use_now(Duration::from_millis(16), move || {
            unknown() && !crate::motion::reduced()
        });
        let words = move || {
            p.with(|p| match p.status {
                RunCheckStatus::Queued => p.labels.queued.clone(),
                RunCheckStatus::Running => projected().map_or_else(
                    || p.labels.running.clone(),
                    |value| format!("{} · {:.0}%", p.labels.running, 100.0 * value),
                ),
                RunCheckStatus::Done => p.labels.done.clone(),
                RunCheckStatus::Error => p.labels.error.clone(),
            })
        };
        div()
            .named("trace-outline")
            .width(width)
            .height(44.0)
            .position(Position::Relative)
            .radius(move || c.get().radius.md)
            .background(move || c.get().card)
            .child(
                crate::data::parts::canvas(move || {
                    let ink = c.get();
                    let width = width();
                    match status() {
                        RunCheckStatus::Queued => (0..18_u8)
                            .map(|i| {
                                let start = f32::from(i) / 18.0;
                                outline(width, 44.0, start, start + 0.031, ink.border)
                            })
                            .collect(),
                        RunCheckStatus::Running if unknown() => {
                            let start = if crate::motion::reduced() {
                                0.0
                            } else {
                                (tick.get().as_secs_f32() / 1.35).fract()
                            };
                            let end = start + 0.22;
                            let mut out = vec![outline(width, 44.0, start, end.min(1.0), ink.accent)];
                            if end > 1.0 {
                                out.push(outline(width, 44.0, 0.0, end - 1.0, ink.accent));
                            }
                            out
                        }
                        RunCheckStatus::Running => {
                            vec![outline(width, 44.0, 0.0, projected().unwrap_or(0.0), ink.accent)]
                        }
                        RunCheckStatus::Done => vec![outline(width, 44.0, 0.0, 1.0, ink.status.green.fg)],
                        RunCheckStatus::Error => vec![outline(width, 44.0, 0.0, known.get(), ink.status.red.fg)],
                    }
                })
                .position(Position::Absolute)
                .size(pct(100.0))
                .aria_hidden(true)
                .inert(true),
            )
            .child(
                row()
                    .height(44.0)
                    .padding_x(10.0)
                    .justify_content(Justify::Between)
                    .child(dynamic_view(
                        move || p.with(|p| p.content.clone()),
                        move |child| {
                            child.as_ref().map_or_else(
                                || text_bound(move || p.with(|p| p.label.clone())).into_element(),
                                MicrointeractionContent::render,
                            )
                        },
                    ))
                    .child(
                        row()
                            .child(run_check(move || RunCheckProps::default().status(status())))
                            .child(note(words).role(Role::Status).aria_live(gui::Live::Polite)),
                    ),
            )
            .into_element()
    })
    .into_element()
}
