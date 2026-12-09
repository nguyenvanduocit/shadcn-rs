//! Fan out merge interaction.

use super::run_check::{RunCheckProps, RunCheckStatus, column, note, phase, row, run_check};
use gui::component::each;
use gui::component::once;
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Bounds, Role, Signal, div, text_bound};
use gui::{Computed, Element};
use std::time::Duration;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
/// A branch of an agent call.
pub struct FanOutLane {
    /// Stable id.
    pub id: String,
    /// Task label.
    pub label: String,
    /// Secondary information.
    pub detail: Option<String>,
    /// Task state.
    pub status: RunCheckStatus,
}
impl FanOutLane {
    /// Create a branch.
    pub fn new(id: impl Into<String>, label: impl Into<String>, status: RunCheckStatus) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            detail: None,
            status,
        }
    }
}

/// Configuration and current data.
#[non_exhaustive]
#[derive(Clone, Debug, PartialEq)]
pub struct FanOutMergeProps {
    /// title setting.
    pub title: String,
    /// lanes setting.
    pub lanes: Vec<FanOutLane>,
    /// result setting.
    pub result: String,
}
impl Default for FanOutMergeProps {
    fn default() -> Self {
        Self {
            title: "Parallel work".into(),
            lanes: Default::default(),
            result: "".into(),
        }
    }
}
impl FanOutMergeProps {
    setters!(title: String, lanes: Vec<FanOutLane>, result: String);
}

/// Build the fan out merge.
pub fn fan_out_merge<M>(props: impl IntoValue<FanOutMergeProps, M>) -> Element {
    let props = props.into_value();
    once::component(move || {
        let p = Computed::new(move || crate::read(&props));

        let c = crate::use_chatcn();
        let lanes = Computed::new(move || {
            p.with(|x| {
                let mut ids = std::collections::HashSet::new();
                x.lanes
                    .iter()
                    .rev()
                    .filter(|l| ids.insert(l.id.as_str()))
                    .cloned()
                    .collect::<Vec<_>>()
                    .into_iter()
                    .rev()
                    .collect::<Vec<_>>()
            })
        });
        let totals = Computed::new(move || {
            lanes.with(|x| {
                let remaining = x
                    .iter()
                    .filter(|l| matches!(l.status, RunCheckStatus::Queued | RunCheckStatus::Running))
                    .count();
                let failures = x.iter().filter(|l| l.status == RunCheckStatus::Error).count();
                (x.len(), remaining, failures)
            })
        });
        let root = Signal::new(None::<Bounds>);
        column()
            .named("fan-out-merge")
            .align_items(Align::Center)
            .gap(0.0)
            .child(
                text_bound(move || p.with(|x| x.title.clone()))
                    .font_weight(650)
                    .padding(8.0),
            )
            .child(
                row()
                    .align_items(Align::Start)
                    .gap(10.0)
                    .width(pct(100.0))
                    .on_measured(move |gui::Placed { bounds: b, .. }| root.set(Some(*b)))
                    .child(each(
                        move || lanes.get(),
                        |lane| lane.id.clone(),
                        move |lane| {
                            let state = move || lane.with_item(|l| l.status);
                            let (at, tick) = phase(state, Duration::from_millis(420), |_, next| {
                                *next != RunCheckStatus::Queued
                            });
                            let lane_bounds = Signal::new(None::<Bounds>);
                            let geometry = move || {
                                root.get()
                                    .zip(lane_bounds.get())
                                    .map_or((0.0, 1.0, 0.5), |(root, lane)| {
                                        let left = root.x - lane.x;
                                        (left, root.width, lane.x + lane.width * 0.5 - root.x)
                                    })
                            };
                            let line = move |out: bool| {
                                let ink = move || {
                                    let complete = matches!(state(), RunCheckStatus::Done | RunCheckStatus::Error);
                                    if state() == RunCheckStatus::Queued || (out && !complete) {
                                        return 0.0;
                                    }
                                    if !out && complete {
                                        return 1.0;
                                    }
                                    at.get().filter(|_| !crate::motion::reduced()).map_or(1.0, |at| {
                                        (tick.get().saturating_sub(at).as_secs_f32() / 0.42).clamp(0.0, 1.0)
                                    })
                                };
                                div()
                                    .aria_hidden(true)
                                    .inert(true)
                                    .width(pct(100.0))
                                    .height(20.0)
                                    .position(Position::Relative)
                                    .child(
                                        crate::data::parts::canvas(move || {
                                            let (_, width, lane) = geometry();
                                            let centre = width * 0.5;
                                            let (from, to) = if out { (lane, centre) } else { (centre, lane) };
                                            let mut edges = vec![branch_curve(from, to, 1.0, c.get().border)];
                                            let amount = ink();
                                            if amount > 0.0 {
                                                let color = match state() {
                                                    RunCheckStatus::Done => c.get().status.green.fg,
                                                    RunCheckStatus::Error => c.get().status.red.fg,
                                                    _ => c.get().accent,
                                                };
                                                edges.push(branch_curve(from, to, amount, color));
                                            }
                                            edges
                                        })
                                        .position(Position::Absolute)
                                        .left(move || geometry().0)
                                        .top(0.0)
                                        .width(move || geometry().1)
                                        .height(20.0),
                                    )
                            };
                            column()
                                .gap(0.0)
                                .align_items(Align::Center)
                                .flex_grow(1.0)
                                .on_measured(move |gui::Placed { bounds: b, .. }| lane_bounds.set(Some(*b)))
                                .child(line(false))
                                .child(
                                    row()
                                        .named("fan-out-merge-lane")
                                        .padding(8.0)
                                        .border(1.0)
                                        .border_color(move || c.get().border)
                                        .radius(move || c.get().radius.md)
                                        .background(move || c.get().card)
                                        .child(run_check(move || RunCheckProps::default().status(state())))
                                        .child(
                                            column()
                                                .gap(2.0)
                                                .child(
                                                    text_bound(move || lane.with_item(|l| l.label.clone()))
                                                        .font_weight(600),
                                                )
                                                .child(note(move || {
                                                    lane.with_item(|l| l.detail.clone().unwrap_or_default())
                                                })),
                                        ),
                                )
                                .child(line(true))
                        },
                    )),
            )
            .child(
                note(move || {
                    totals.with(|(count, left, failed)| {
                        if *count == 0 {
                            "No tasks".into()
                        } else if *left != 0 {
                            format!("Waiting for {left} of {count}")
                        } else if *failed != 0 {
                            format!("{failed} of {count} tasks failed")
                        } else {
                            p.with(|x| {
                                if x.result.is_empty() {
                                    format!("All {count} tasks finished")
                                } else {
                                    x.result.clone()
                                }
                            })
                        }
                    })
                })
                .named("fan-out-merge-result")
                .role(Role::Status)
                .aria_live(gui::Live::Polite)
                .padding(8.0),
            )
            .into_element()
    })
    .into_element()
}
fn branch_curve(from: f32, to: f32, amount: f32, ink: gui::Color) -> gui::Figure {
    let mut path = gui::Path::builder().move_to(from, 0.0);
    for step in 1_u16..=16 {
        let t = amount * f32::from(step) / 16.0;
        let blend = t * t * (3.0 - 2.0 * t);
        path = path.line_to(from + (to - from) * blend, 20.0 * t);
    }
    crate::data::parts::stroke(path, ink, 1.5, None)
}
