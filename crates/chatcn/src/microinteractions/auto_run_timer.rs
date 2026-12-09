//! Auto run timer interaction.

use super::run_check::{RunCheckProps, RunCheckStatus, run_check};
use super::run_check::{button, column, icon_mark, note, row};
use super::trace_outline::outline;
use gui::component::once;
use gui::component::{dynamic_view, show};
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Computed, Element};
use gui::{Icon, Role, Signal, div, text_bound};
use std::time::Duration;

/// Current state of the scheduled action.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AutoRunTimerStatus {
    /// Waiting for the deadline.
    #[default]
    Counting,
    /// The action is executing.
    Running,
    /// The action completed.
    Done,
    /// The action was cancelled.
    Cancelled,
}

/// Configuration and current data.
#[non_exhaustive]
#[derive(Clone, Debug, PartialEq)]
pub struct AutoRunTimerProps {
    /// action setting.
    pub action: String,
    /// status setting.
    pub status: AutoRunTimerStatus,
    /// seconds setting.
    pub seconds: u64,
    /// on run setting.
    pub on_run: Option<gui::Callback<()>>,
    /// on cancel setting.
    pub on_cancel: Option<gui::Callback<()>>,
    /// on run now setting.
    pub on_run_now: Option<gui::Callback<()>>,
    /// icon setting.
    pub icon: Option<gui::Icon>,
}
impl Default for AutoRunTimerProps {
    fn default() -> Self {
        Self {
            action: "Run the next step".into(),
            status: Default::default(),
            seconds: 5,
            on_run: None,
            on_cancel: None,
            on_run_now: None,
            icon: Default::default(),
        }
    }
}
impl AutoRunTimerProps {
    setters!(action: String, status: AutoRunTimerStatus, seconds: u64, icon: Option<gui::Icon>);
    /// Install the on run callback.
    #[must_use]
    pub fn on_run(mut self, f: impl Fn() + 'static) -> Self {
        self.on_run = Some(gui::Callback::new(move |()| f()));
        self
    }
    /// Install the on cancel callback.
    #[must_use]
    pub fn on_cancel(mut self, f: impl Fn() + 'static) -> Self {
        self.on_cancel = Some(gui::Callback::new(move |()| f()));
        self
    }
    /// Install the on run now callback.
    #[must_use]
    pub fn on_run_now(mut self, f: impl Fn() + 'static) -> Self {
        self.on_run_now = Some(gui::Callback::new(move |()| f()));
        self
    }
}

/// Build the auto run timer.
pub fn auto_run_timer<M>(props: impl IntoValue<AutoRunTimerProps, M>) -> Element {
    let props = props.into_value();
    once::component(move || {
        let source = crate::agents::parts::Latest::new(props.clone());
        let p = Computed::new(move || crate::read(&props));

        let c = crate::use_chatcn();
        let focus = gui::Interaction::new();
        let hover = Signal::new(false);
        let held = move || hover.get() || focus.focus_within();
        let status = move || p.with(|p| p.status);
        let initial = gui::untrack(|| p.with(|p| Duration::from_secs(p.seconds)));
        let remaining = Signal::new(initial);
        let deadline = Signal::new(None::<Duration>);
        let executed = Signal::new(false);
        let cancelled = Signal::new(false);
        let timer = crate::generative_ui::parts::Timer::scoped();
        let finish = move || {
            if executed.get_untracked()
                || cancelled.get_untracked()
                || held()
                || status() != AutoRunTimerStatus::Counting
            {
                return;
            }
            if deadline
                .get_untracked()
                .is_none_or(|end| gui::clock::current_time() < end)
            {
                return;
            }
            executed.set(true);
            deadline.set(None);
            remaining.set(Duration::ZERO);
            if let Some(f) = source.now(|p| p.on_run.clone()) {
                let _ = f.call(());
            }
        };
        let refresh = {
            let timer = timer.clone();
            move || {
                timer.stop();
                if status() != AutoRunTimerStatus::Counting || executed.get_untracked() || cancelled.get_untracked() {
                    deadline.set(None);
                    return;
                }
                if held() {
                    if let Some(end) = deadline.get_untracked() {
                        remaining.set(end.saturating_sub(gui::clock::current_time()));
                    }
                    deadline.set(None);
                } else {
                    let span = remaining.get_untracked();
                    deadline.set(Some(gui::clock::current_time().saturating_add(span)));
                    timer.start(span, finish);
                }
            }
        };
        gui::untrack(&refresh);
        let _pause = gui::watch(held, {
            let refresh = refresh.clone();
            move |_, _| refresh()
        });
        let _reset = gui::watch(
            move || p.with(|p| (p.status, p.seconds, p.action.clone())),
            move |(_, seconds, _), _| {
                deadline.set(None);
                executed.set(false);
                cancelled.set(false);
                remaining.set(Duration::from_secs(*seconds));
                refresh();
            },
        );
        let tick = crate::agents::parts::use_now(Duration::from_millis(75), move || deadline.get().is_some());
        let left = move || {
            deadline
                .get()
                .map_or_else(|| remaining.get(), |end| end.saturating_sub(tick.get()))
        };
        let display = Computed::new(move || {
            let left = left();
            left.as_secs()
                .saturating_add(u64::from(u8::from(left.subsec_nanos() != 0)))
        });
        let counting = move || status() == AutoRunTimerStatus::Counting && !executed.get() && !cancelled.get();
        let now = move || status() == AutoRunTimerStatus::Cancelled || cancelled.get();
        let running = move || status() == AutoRunTimerStatus::Running || executed.get();
        let run_now = crate::evals::scores_parts::OnePress::new(now);
        column()
            .named("auto-run-timer")
            .interaction(focus)
            .on_hover(move |on| hover.set(on))
            .child(
                row()
                    .child(dynamic_view(
                        move || p.with(|p| p.icon),
                        |icon| icon_mark(icon.unwrap_or(Icon::Terminal), 16.0),
                    ))
                    .child(text_bound(move || p.with(|p| p.action.clone())))
                    .child(show(counting, move || {
                        div()
                            .position(Position::Relative)
                            .width(96.0)
                            .height(32.0)
                            .child(
                                button("auto-run-timer-cancel", || "Cancel".into(), {
                                    let timer = timer.clone();
                                    move || {
                                        if !counting() {
                                            return;
                                        }
                                        timer.stop();
                                        cancelled.set(true);
                                        deadline.set(None);
                                        if let Some(f) = source.now(|p| p.on_cancel.clone()) {
                                            let _ = f.call(());
                                        }
                                    }
                                })
                                .width(96.0),
                            )
                            .child(
                                crate::data::parts::canvas(move || {
                                    let total = p.with(|p| Duration::from_secs(p.seconds).as_secs_f32());
                                    let fraction = if total > 0.0 {
                                        (left().as_secs_f32() / total).clamp(0.0, 1.0)
                                    } else {
                                        0.0
                                    };
                                    vec![outline(96.0, 32.0, 0.0, fraction, c.get().accent)]
                                })
                                .width(96.0)
                                .height(32.0)
                                .position(Position::Absolute)
                                .top(0.0)
                                .left(0.0)
                                .inert(true)
                                .aria_hidden(true),
                            )
                    }))
                    .child(show(
                        move || now() && p.with(|p| p.on_run_now.is_some()),
                        move || {
                            button(
                                "auto-run-timer-run-now",
                                || "Run now".into(),
                                move || {
                                    if now()
                                        && let Some(f) = source.now(|p| p.on_run_now.clone())
                                        && run_now.take()
                                    {
                                        executed.set(true);
                                        let _ = f.call(());
                                    }
                                },
                            )
                            .unavailable(move || run_now.held())
                        },
                    )),
            )
            .child(
                note(move || {
                    if status() == AutoRunTimerStatus::Done {
                        "Done".into()
                    } else if running() {
                        "Running".into()
                    } else if now() {
                        "Cancelled".into()
                    } else {
                        format!("{} seconds remaining", display.get())
                    }
                })
                .role(Role::Status)
                .aria_live(gui::Live::Polite),
            )
            .child(show(
                move || running() || status() == AutoRunTimerStatus::Done,
                move || {
                    run_check(move || {
                        RunCheckProps::default().status(if status() == AutoRunTimerStatus::Done {
                            RunCheckStatus::Done
                        } else {
                            RunCheckStatus::Running
                        })
                    })
                },
            ))
            .into_element()
    })
    .into_element()
}
