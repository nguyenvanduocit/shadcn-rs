//! Agent wake interaction.

use super::run_check::{column, note, pointer_motion, row};
use gui::component::once;
use gui::component::{dynamic_view, show};
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Computed, Element};
use gui::{Icon, Role, div, text_bound};

/// Configuration and current data.
#[non_exhaustive]
#[derive(Clone, Debug, PartialEq)]
pub struct AgentWakeProps {
    /// name setting.
    pub name: String,
    /// schedule setting.
    pub schedule: String,
    /// awake setting.
    pub awake: bool,
    /// activity setting.
    pub activity: String,
    /// next run setting.
    pub next_run: String,
    /// wake at setting.
    pub wake_at: String,
}
impl Default for AgentWakeProps {
    fn default() -> Self {
        Self {
            name: "Agent".into(),
            schedule: "".into(),
            awake: Default::default(),
            activity: "".into(),
            next_run: "".into(),
            wake_at: "".into(),
        }
    }
}
impl AgentWakeProps {
    setters!(name: String, schedule: String, awake: bool, activity: String, next_run: String, wake_at: String);
}

/// Build the agent wake.
pub fn agent_wake<M>(props: impl IntoValue<AgentWakeProps, M>) -> Element {
    let props = props.into_value();
    once::component(move || {
        let p = Computed::new(move || crate::read(&props));

        let c = crate::use_chatcn();
        let awake = move || p.with(|x| x.awake);
        let timer = crate::hooks::use_elapsed(awake);
        row()
            .named("agent-wake")
            .position(Position::Relative)
            .overflow(Overflow::Hidden)
            .padding(12.0)
            .border(1.0)
            .radius(move || c.get().radius.lg)
            .border_color(move || if awake() { c.get().accent } else { c.get().border })
            .background(move || if awake() { c.get().fill_active } else { c.get().card })
            .child(show(
                move || awake() && pointer_motion(),
                move || {
                    use gui::motion::{Keyframe, Pose};
                    use gui::style::Calc;
                    div()
                        .aria_hidden(true)
                        .inert(true)
                        .position(Position::Absolute)
                        .left(0.0)
                        .top(0.0)
                        .bottom(0.0)
                        .width(pct(60.0))
                        .background(move || c.get().status.amber.bg)
                        .opacity(0.0)
                        .animation(gui::Animation::new(
                            vec![
                                Keyframe::new(
                                    0.0,
                                    Pose::default().translate_x(Some(Calc::px(-180.0))).opacity(Some(0.0)),
                                ),
                                Keyframe::new(0.45, Pose::default().opacity(Some(0.65))),
                                Keyframe::new(
                                    1.0,
                                    Pose::default().translate_x(Some(Calc::px(430.0))).opacity(Some(0.0)),
                                ),
                            ],
                            1.1,
                            crate::motion::EASE_OUT,
                        ))
                },
            ))
            .child(dynamic_view(awake, move |on| {
                use gui::motion::{Keyframe, Pose};
                let eyes = super::run_check::icon_mark(if on { Icon::Eye } else { Icon::Moon }, 18.0);
                let visual = div()
                    .width(34.0)
                    .height(34.0)
                    .display(Display::Flex)
                    .align_items(Align::Center)
                    .justify_content(Justify::Center)
                    .radius(move || c.get().radius.md)
                    .background(move || c.get().inset)
                    .text_color(move || if on { c.get().accent } else { c.get().fg_muted })
                    .child(eyes);
                if on {
                    visual.animation(move || {
                        pointer_motion().then(|| {
                            gui::Animation::new(
                                vec![
                                    Keyframe::new(
                                        0.0,
                                        Pose::default()
                                            .opacity(Some(0.35))
                                            .rotate(Some(-35.0))
                                            .scale(Some(0.86)),
                                    ),
                                    Keyframe::new(
                                        0.55,
                                        Pose::default().opacity(Some(1.0)).rotate(Some(0.0)).scale(Some(1.0)),
                                    ),
                                    Keyframe::new(0.76, Pose::default().opacity(Some(0.45))),
                                    Keyframe::new(1.0, Pose::default().opacity(Some(1.0))),
                                ],
                                1.1,
                                crate::motion::EASE_OUT,
                            )
                        })
                    })
                } else {
                    visual
                }
            }))
            .child(
                column()
                    .gap(2.0)
                    .flex_grow(1.0)
                    .child(text_bound(move || p.with(|x| x.name.clone())).font_weight(650))
                    .child(
                        note(move || {
                            p.with(|x| {
                                if x.awake {
                                    x.activity.clone()
                                } else {
                                    x.schedule.clone()
                                }
                            })
                        })
                        .role(Role::Status)
                        .aria_live(gui::Live::Polite)
                        .aria_label(move || {
                            p.with(|x| {
                                if x.awake {
                                    format!("{} is running. {}", x.name, x.activity)
                                } else {
                                    format!("{} is asleep. {}", x.name, x.schedule)
                                }
                            })
                        }),
                    ),
            )
            .child(
                note(move || {
                    if awake() {
                        let seconds = timer.seconds();
                        format!("{}:{:02}", seconds / 60, seconds % 60)
                    } else {
                        p.with(|x| {
                            if x.next_run.is_empty() {
                                x.wake_at.clone()
                            } else {
                                x.next_run.clone()
                            }
                        })
                    }
                })
                .named("agent-wake-clock"),
            )
            .into_element()
    })
    .into_element()
}
