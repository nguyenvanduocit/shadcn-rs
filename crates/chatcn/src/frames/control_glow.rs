//! An overlay that reports who has control of a frame.
use super::plain_screen::{button, inset, row};
use crate::{read, use_chatcn};
use gui::component::{dynamic_view, once::component, show};
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Callback, Computed, Element, Role, Signal, clock, div, text_bound};
use std::time::Duration;

/// Driver state of the underlying screen.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ControlGlowState {
    /// No control indicator.
    #[default]
    Off,
    /// The agent drives.
    Agent,
    /// Waiting for input.
    Paused,
    /// The viewer took over.
    User,
}
/// Configuration for ControlGlow.
#[derive(Clone, PartialEq)]
#[non_exhaustive]
pub struct ControlGlowProps {
    /// The state.
    pub state: ControlGlowState,
    /// The name.
    pub name: String,
    /// The tone.
    pub tone: Option<gui::Color>,
    /// The radius.
    pub radius: f32,
    /// The badge.
    pub badge: bool,
    /// The notice duration.
    pub notice_duration: Duration,
    /// The on stop.
    pub on_stop: Option<Callback<()>>,
    /// The on resume.
    pub on_resume: Option<Callback<()>>,
}
impl Default for ControlGlowProps {
    fn default() -> Self {
        Self {
            state: Default::default(),
            name: "Agent".into(),
            tone: Default::default(),
            radius: 12.0,
            badge: true,
            notice_duration: Duration::from_millis(1600),
            on_stop: Default::default(),
            on_resume: Default::default(),
        }
    }
}
impl ControlGlowProps {
    setters!(state: ControlGlowState, name: String, tone: Option<gui::Color>, radius: f32, badge: bool, notice_duration: Duration, on_stop: Option<Callback<()>>, on_resume: Option<Callback<()>>);
}

/// Paint the control overlay without blocking interaction with the screen.
pub fn control_glow<M>(props: impl IntoValue<ControlGlowProps, M>) -> Element {
    let props = props.into_value();
    component(move || {
        let latest = crate::agents::parts::Latest::new(props.clone());
        let data = Computed::new(move || read(&props));
        let c = use_chatcn();
        let safe = inset();
        let state = move || data.with(|p| p.state);
        let notice = Signal::new(false);
        let timer = std::rc::Rc::new(std::cell::Cell::new(None));
        let cancel = timer.clone();
        gui::on_unmounted(move || {
            if let Some(id) = cancel.take() {
                clock::cancel(id);
            }
        });
        let _notice = gui::Effect::new(move || {
            let user = state() == ControlGlowState::User;
            let duration = data.with(|p| p.notice_duration);
            if let Some(id) = timer.take() {
                clock::cancel(id);
            }
            notice.set(user && !duration.is_zero());
            if user && !duration.is_zero() {
                timer.set(Some(clock::after(duration, move || notice.set(false))));
            }
        });
        let tone = move || data.with(|p| p.tone).unwrap_or_else(|| c.get().primary);
        let reduced = crate::motion::reduced();
        let guard = crate::evals::scores_parts::OnePress::new(state);
        div()
            .position(Position::Absolute)
            .inset(0.0)
            .pass_through()
            .child(dynamic_view(state, move |state| {
                if *state == ControlGlowState::Off {
                    return Element::Empty;
                }
                let edge = div()
                    .named("control-glow-edge")
                    .position(Position::Absolute)
                    .inset(0.0)
                    .aria_hidden(true)
                    .pass_through()
                    .radius(move || data.with(|p| p.radius))
                    .border(3.0)
                    .border_color(tone)
                    .opacity(match state {
                        ControlGlowState::Agent => 1.0,
                        ControlGlowState::Paused => 0.6,
                        _ => 0.0,
                    });
                match state {
                    ControlGlowState::Agent if !reduced => edge.animation(
                        Animation::new(
                            vec![gui::motion::Keyframe::new(
                                0.5,
                                gui::motion::Pose::default().opacity(Some(0.55)),
                            )],
                            2.4,
                            crate::motion::EASE_IN_OUT,
                        )
                        .infinite(),
                    ),
                    ControlGlowState::User if !reduced => edge.animation(Animation::new(
                        vec![gui::motion::Keyframe::new(
                            0.0,
                            gui::motion::Pose::default().opacity(Some(0.8)),
                        )],
                        0.3,
                        crate::motion::EASE_OUT,
                    )),
                    _ => edge,
                }
                .into_element()
            }))
            .child(show(
                move || {
                    data.with(|p| p.badge)
                        && match state() {
                            ControlGlowState::Off => false,
                            ControlGlowState::User => notice.get(),
                            _ => true,
                        }
                },
                move || {
                    row(7.0)
                        .named("control-glow-badge")
                        .role(Role::Status)
                        .aria_live(gui::Live::Polite)
                        .position(Position::Absolute)
                        .top(move || safe().top + 8.0)
                        .left(Length::Fraction(0.5))
                        .translate_x(Calc::fraction(-0.5))
                        .padding_x(10.0)
                        .padding_y(4.0)
                        .radius(22.0)
                        .background(move || c.get().card)
                        .border(1.0)
                        .border_color(tone)
                        .child(show(
                            move || state() == ControlGlowState::Agent,
                            || shadcn::spinner().size(12.0),
                        ))
                        .child(text_bound(move || match state() {
                            ControlGlowState::Agent => format!("{} is in control", data.with(|p| p.name.clone())),
                            ControlGlowState::Paused => "Waiting for you".into(),
                            ControlGlowState::User => "You have control".into(),
                            _ => String::new(),
                        }))
                        .child(show(
                            move || match state() {
                                ControlGlowState::Agent => data.with(|p| p.on_stop.is_some()),
                                ControlGlowState::Paused => data.with(|p| p.on_resume.is_some()),
                                _ => false,
                            },
                            move || {
                                button(
                                    "control-glow-action",
                                    move || {
                                        if state() == ControlGlowState::Agent {
                                            "Stop"
                                        } else {
                                            "Resume"
                                        }
                                        .into()
                                    },
                                    move || guard.held(),
                                    move || {
                                        let cb = latest.now(|p| match p.state {
                                            ControlGlowState::Agent => p.on_stop.clone(),
                                            ControlGlowState::Paused => p.on_resume.clone(),
                                            _ => None,
                                        });
                                        if let Some(cb) = cb
                                            && guard.take()
                                        {
                                            cb.call(());
                                        }
                                    },
                                )
                            },
                        ))
                },
            ))
    })
    .into_element()
}
