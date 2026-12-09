//! Stop snap interaction.

use super::run_check::{note, phase, row};
use super::send_morph::valid_bounds;
use gui::component::once;
use gui::component::show;
use gui::motion::{Keyframe, Pose};
use gui::prelude::*;
use gui::style::Calc;
use gui::value::IntoValue;
use gui::{Computed, Element};
use gui::{Role, div};
use std::time::Duration;

/// End-of-generation state.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum StopSnapStatus {
    /// Writing is in progress.
    #[default]
    Streaming,
    /// User interrupted it.
    Stopped,
    /// Finished normally.
    Done,
}

/// Configuration and current data.
#[non_exhaustive]
#[derive(Clone, Debug, PartialEq)]
pub struct StopSnapProps {
    /// status setting.
    pub status: StopSnapStatus,
    /// from setting.
    pub from: Option<gui::Bounds>,
    /// label setting.
    pub label: String,
    /// detail setting.
    pub detail: Option<String>,
}
impl Default for StopSnapProps {
    fn default() -> Self {
        Self {
            status: Default::default(),
            from: Default::default(),
            label: "Stopped".into(),
            detail: Default::default(),
        }
    }
}
impl StopSnapProps {
    setters!(status: StopSnapStatus, from: Option<gui::Bounds>, label: String, detail: Option<String>);
}

/// Build the stop snap.
pub fn stop_snap<M>(props: impl IntoValue<StopSnapProps, M>) -> Element {
    let props = props.into_value();
    once::component(move || {
        let p = Computed::new(move || crate::read(&props));

        let c = crate::use_chatcn();
        let state = move || p.with(|p| p.status);
        let (start, tick) = phase(state, Duration::from_millis(820), |old, new| {
            *old == StopSnapStatus::Streaming && *new == StopSnapStatus::Stopped
        });
        let elapsed = move || {
            start
                .get()
                .map_or(1.0, |at| tick.get().saturating_sub(at).as_secs_f32())
        };
        let geometry = move || p.with(|p| p.from.filter(|r| valid_bounds(*r)));
        let flying = move || {
            state() == StopSnapStatus::Stopped
                && start.get().is_some()
                && geometry().is_some()
                && elapsed() < 0.52
                && !crate::motion::reduced()
        };
        let text = move || {
            p.with(|p| {
                p.detail
                    .as_ref()
                    .map_or_else(|| p.label.clone(), |d| format!("{} · {d}", p.label))
            })
        };
        row()
            .named("stop-snap")
            .position(Position::Relative)
            .child(show(
                move || state() == StopSnapStatus::Streaming,
                move || {
                    let square = div()
                        .size(8.0)
                        .radius(1.0)
                        .background(move || c.get().accent)
                        .aria_hidden(true);
                    if gui::untrack(crate::motion::reduced) {
                        square
                    } else {
                        square.animation(crate::motion::blink())
                    }
                },
            ))
            .child(show(flying, move || {
                let (x, y) = gui::untrack(|| {
                    geometry().map_or((0.0, 0.0), |b| (b.x + b.width / 2.0 - 4.0, b.y + b.height / 2.0 - 4.0))
                });
                div()
                    .named("stop-snap-flight")
                    .position(Position::Absolute)
                    .top(0.0)
                    .left(0.0)
                    .size(8.0)
                    .radius(1.0)
                    .background(move || c.get().accent)
                    .aria_hidden(true)
                    .inert(true)
                    .animation(gui::Animation::new(
                        vec![
                            Keyframe::new(
                                0.0,
                                Pose::default()
                                    .translate_x(Some(Calc::px(x)))
                                    .translate_y(Some(Calc::px(y)))
                                    .rotate(Some(-90.0)),
                            ),
                            Keyframe::new(
                                0.55,
                                Pose::default()
                                    .translate_x(Some(Calc::px(x * 0.45)))
                                    .translate_y(Some(Calc::px(y * 0.45 - 16.0)))
                                    .rotate(Some(-30.0)),
                            ),
                            Keyframe::new(
                                1.0,
                                Pose::default()
                                    .translate_x(Some(Calc::px(0.0)))
                                    .translate_y(Some(Calc::px(0.0)))
                                    .rotate(Some(0.0)),
                            ),
                        ],
                        0.52,
                        crate::motion::EASE_OUT,
                    ))
            }))
            .child(show(
                move || state() == StopSnapStatus::Stopped && !flying(),
                move || {
                    let square = div()
                        .size(8.0)
                        .radius(1.0)
                        .background(move || c.get().fg_muted)
                        .aria_hidden(true);
                    row()
                        .child(if gui::untrack(|| start.get().is_some() && !crate::motion::reduced()) {
                            square.animation(gui::Animation::new(
                                vec![
                                    Keyframe::new(0.0, Pose::default().scale(Some(0.74))),
                                    Keyframe::new(0.58, Pose::default().scale(Some(1.09))),
                                ],
                                0.3,
                                crate::motion::EASE_OUT,
                            ))
                        } else {
                            square
                        })
                        .child(note(text).role(Role::Status).aria_live(gui::Live::Polite))
                },
            ))
            .into_element()
    })
    .into_element()
}
