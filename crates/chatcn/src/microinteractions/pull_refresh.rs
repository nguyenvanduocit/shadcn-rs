//! Pull refresh interaction.

use super::run_check::{button, column, icon_mark, pointer_motion, row};
use super::swipe_reply::{MicrointeractionContent, pixels};
use crate::generative_ui::parts::{ActionReply, Pending, Timer};
use gui::component::once;
use gui::component::{dynamic_view, show};
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Computed, Element};
use gui::{DragPhase, Icon, Role, Signal, div, text_bound};
use std::time::Duration;

/// Configuration and current data.
#[non_exhaustive]
#[derive(Clone, Debug, PartialEq)]
pub struct PullRefreshProps {
    /// threshold setting.
    pub threshold: f32,
    /// at top setting.
    pub at_top: bool,
    /// content setting.
    pub content: Option<MicrointeractionContent>,
    /// on refresh setting.
    pub on_refresh: Option<gui::Callback<ActionReply>>,
}
impl Default for PullRefreshProps {
    fn default() -> Self {
        Self {
            threshold: 72.0,
            at_top: true,
            content: Default::default(),
            on_refresh: None,
        }
    }
}
impl PullRefreshProps {
    setters!(threshold: f32, at_top: bool, content: Option<MicrointeractionContent>);
    /// Install the on refresh callback.
    #[must_use]
    pub fn on_refresh(mut self, f: impl Fn(ActionReply) + 'static) -> Self {
        self.on_refresh = Some(gui::Callback::new(f));
        self
    }
}

/// Build the pull refresh.
pub fn pull_refresh<M>(props: impl IntoValue<PullRefreshProps, M>) -> Element {
    let props = props.into_value();
    once::component(move || {
        let source = crate::agents::parts::Latest::new(props.clone());
        let p = Computed::new(move || crate::read(&props));

        let c = crate::use_chatcn();
        let status = Signal::new(Pending::Idle);
        let attempts = Signal::new(0_u64);
        let receipt = Timer::scoped();
        let start = Signal::new(None::<(f32, f32)>);
        let claimed = Signal::new(false);
        let travel = Signal::new(0.0_f32);
        let threshold = move || p.with(|p| pixels(p.threshold, 72.0));
        let busy = move || status.with(|s| matches!(s, Pending::Busy(_)));
        let _receipt = gui::watch(
            move || status.get(),
            move |new, _| {
                receipt.stop();
                if matches!(new, Pending::Done(_)) {
                    receipt.start(Duration::from_millis(850), move || status.set(Pending::Idle));
                }
            },
        );
        let refresh = move || {
            if busy() {
                return;
            }
            if let Some(f) = source.now(|p| p.on_refresh.clone()) {
                let answer = ActionReply::start(status, attempts);
                if f.call(answer).is_none() {
                    answer.failed("Could not refresh");
                }
            }
        };
        let words = move || {
            status.with(|state| match state {
                Pending::Busy(_) => "Refreshing".into(),
                Pending::Done(_) => "Up to date".into(),
                Pending::Failed(reason) => reason.clone(),
                Pending::Idle if travel.get() >= threshold() => "Release to refresh".into(),
                Pending::Idle => "Pull to refresh".into(),
            })
        };
        column()
            .named("pull-refresh")
            .child(
                row()
                    .child(
                        button("pull-refresh-button", || "Refresh".into(), refresh)
                            .disabled(move || busy() || p.with(|p| p.on_refresh.is_none())),
                    )
                    .child(show(
                        move || status.with(|s| !matches!(s, Pending::Idle)),
                        move || text_bound(words).role(Role::Status).aria_live(gui::Live::Polite),
                    )),
            )
            .child(
                div()
                    .position(Position::Relative)
                    .overflow(Overflow::Hidden)
                    .on_drag(move |e| match e.phase {
                        DragPhase::Start => {
                            start.set((p.with(|p| p.at_top) && !busy() && !e.on_control).then_some((e.x, e.y)));
                            claimed.set(false);
                        }
                        DragPhase::Move => {
                            let Some((x, y)) = start.get_untracked() else {
                                return;
                            };
                            let dy = e.y - y;
                            if !claimed.get_untracked() {
                                if (e.x - x).abs() > primitives::carousel::CLICK_SLOP && (e.x - x).abs() >= dy {
                                    start.set(None);
                                    return;
                                }
                                if dy <= primitives::carousel::CLICK_SLOP || !p.with(|p| p.at_top) {
                                    return;
                                }
                                gui::interact::claim_press();
                                claimed.set(true);
                            }
                            travel.set(dy.max(0.0));
                        }
                        DragPhase::End | DragPhase::Cancel => {
                            let armed = e.phase == DragPhase::End
                                && claimed.get_untracked()
                                && travel.get_untracked() >= threshold();
                            start.set(None);
                            claimed.set(false);
                            travel.set(0.0);
                            if armed {
                                refresh();
                            }
                        }
                    })
                    .child(show(
                        move || travel.get() > 0.0 || busy() || status.with(|s| matches!(s, Pending::Done(_))),
                        move || {
                            row()
                                .height(36.0)
                                .justify_content(Justify::Center)
                                .child(dynamic_view(
                                    move || {
                                        (
                                            busy(),
                                            status.with(|s| matches!(s, Pending::Done(_))),
                                            crate::motion::reduced(),
                                        )
                                    },
                                    |(busy, done, reduced)| {
                                        if *done {
                                            icon_mark(Icon::Check, 18.0)
                                        } else if *busy && !*reduced {
                                            icon_mark(Icon::LoaderCircle, 18.0).animation(gui::Animation::spin())
                                        } else {
                                            icon_mark(Icon::ArrowDown, 18.0)
                                        }
                                    },
                                ))
                                .child(
                                    crate::data::parts::canvas(move || {
                                        let progress = (travel.get() / threshold()).min(1.0);
                                        vec![crate::agents::parts::arc(9.0, 9.0, 7.0, 0.0, progress).stroke(
                                            if progress >= 1.0 {
                                                c.get().accent
                                            } else {
                                                c.get().fg_muted
                                            },
                                            1.5,
                                        )]
                                    })
                                    .size(18.0)
                                    .aria_hidden(true),
                                )
                        },
                    ))
                    .child(
                        div()
                            .min_height(100.0)
                            .padding(10.0)
                            .background(move || c.get().card)
                            .translate_y(move || {
                                gui::style::Calc::px(threshold() * 0.7 * (travel.get() / threshold()).tanh())
                            })
                            .transition(move || {
                                if !claimed.get() && pointer_motion() {
                                    Properties::TRANSFORM
                                } else {
                                    Properties::NONE
                                }
                            })
                            .duration_ms(220.0)
                            .ease(crate::motion::EASE_OUT)
                            .child(dynamic_view(
                                move || p.with(|p| p.content.clone()),
                                |child| {
                                    child
                                        .as_ref()
                                        .map_or_else(|| div().into_element(), MicrointeractionContent::render)
                                },
                            )),
                    ),
            )
            .into_element()
    })
    .into_element()
}
