//! Hold to run interaction.

use super::run_check::{RunCheckProps, RunCheckStatus, run_check};
use super::run_check::{icon_mark, note, row};
use gui::component::once;
use gui::component::{dynamic_view, show};
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Computed, Element};
use gui::{DragPhase, FocusHandle, Icon, Key, NamedKey, Role, Signal, div, text_bound};
use std::time::Duration;

/// Task state.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum HoldToRunStatus {
    /// Ready for a deliberate hold.
    #[default]
    Idle,
    /// Command is running.
    Running,
    /// Finished successfully.
    Done,
    /// Command failed.
    Error,
}
/// Emphasis of the confirmation fill.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum HoldToRunTone {
    /// Ordinary confirmation.
    #[default]
    Default,
    /// Destructive confirmation.
    Danger,
}
/// Text displayed at each stage.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HoldToRunLabels {
    /// Ready.
    pub idle: String,
    /// Before the deadline.
    pub holding: String,
    /// Working.
    pub running: String,
    /// Success.
    pub done: String,
    /// Failed.
    pub error: String,
}
impl Default for HoldToRunLabels {
    fn default() -> Self {
        Self {
            idle: "Hold to run".into(),
            holding: "Keep holding".into(),
            running: "Running".into(),
            done: "Done".into(),
            error: "Failed".into(),
        }
    }
}

/// Configuration and current data.
#[non_exhaustive]
#[derive(Clone, Debug, PartialEq)]
pub struct HoldToRunProps {
    /// command setting.
    pub command: String,
    /// on confirm setting.
    pub on_confirm: Option<gui::Callback<()>>,
    /// status setting.
    pub status: HoldToRunStatus,
    /// hold ms setting.
    pub hold_ms: u64,
    /// tone setting.
    pub tone: HoldToRunTone,
    /// icon setting.
    pub icon: Option<gui::Icon>,
    /// labels setting.
    pub labels: HoldToRunLabels,
}
impl Default for HoldToRunProps {
    fn default() -> Self {
        Self {
            command: "Run task".into(),
            on_confirm: None,
            status: Default::default(),
            hold_ms: 1100,
            tone: Default::default(),
            icon: Default::default(),
            labels: Default::default(),
        }
    }
}
impl HoldToRunProps {
    setters!(command: String, status: HoldToRunStatus, hold_ms: u64, tone: HoldToRunTone, icon: Option<gui::Icon>, labels: HoldToRunLabels);
    /// Install the on confirm callback.
    #[must_use]
    pub fn on_confirm(mut self, f: impl Fn() + 'static) -> Self {
        self.on_confirm = Some(gui::Callback::new(move |()| f()));
        self
    }
}

/// Build the hold to run.
pub fn hold_to_run<M>(props: impl IntoValue<HoldToRunProps, M>) -> Element {
    let props = props.into_value();
    once::component(move || {
        let source = crate::agents::parts::Latest::new(props.clone());
        let p = Computed::new(move || crate::read(&props));

        let c = crate::use_chatcn();
        let focus = FocusHandle::new();
        let active = Signal::new(None::<(Option<NamedKey>, Duration, Duration)>);
        let timer = crate::generative_ui::parts::Timer::scoped();
        let signature = move || p.with(|p| (p.status, p.command.clone(), p.hold_ms));
        let guard = crate::evals::scores_parts::OnePress::new(signature);
        let ready = move || p.with(|p| p.status == HoldToRunStatus::Idle && p.on_confirm.is_some()) && !guard.held();
        let stop = {
            let timer = timer.clone();
            move || {
                timer.stop();
                active.set(None);
            }
        };
        let _reset = gui::watch(signature, {
            let stop = stop.clone();
            move |_, _| stop()
        });
        let _blur = gui::watch(move || focus.is_focused(), {
            let stop = stop.clone();
            move |focused, _| {
                if !focused && active.with_untracked(|v| v.is_some_and(|(key, _, _)| key.is_some())) {
                    stop();
                }
            }
        });
        let start = move |key: Option<NamedKey>| {
            if !ready() || active.get_untracked().is_some() {
                return;
            }
            let state = signature();
            let span = Duration::from_millis(state.2.max(1));
            active.set(Some((key, gui::clock::current_time(), span)));
            timer.start(span, move || {
                if !ready()
                    || signature() != state
                    || (key.is_some() && !focus.is_focused())
                    || active.get_untracked().is_none()
                {
                    active.set(None);
                    return;
                }
                active.set(None);
                if let Some(f) = source.now(|p| p.on_confirm.clone())
                    && guard.take()
                {
                    let _ = f.call(());
                }
            });
        };
        let tick = crate::agents::parts::use_now(Duration::from_millis(16), move || active.get().is_some());
        let progress = move || {
            if guard.held() || p.with(|p| p.status != HoldToRunStatus::Idle) {
                1.0
            } else {
                active.get().map_or(0.0, |(_, at, span)| {
                    (tick.get().saturating_sub(at).as_secs_f32() / span.as_secs_f32()).clamp(0.0, 1.0)
                })
            }
        };
        let label = move || {
            p.with(|p| match p.status {
                HoldToRunStatus::Running => p.labels.running.clone(),
                HoldToRunStatus::Done => p.labels.done.clone(),
                HoldToRunStatus::Error => p.labels.error.clone(),
                HoldToRunStatus::Idle if guard.held() => p.labels.running.clone(),
                HoldToRunStatus::Idle if active.get().is_some() => p.labels.holding.clone(),
                HoldToRunStatus::Idle => p.labels.idle.clone(),
            })
        };
        let drag_start = start.clone();
        let drag_stop = {
            let stop = stop.clone();
            move || {
                if active.with_untracked(|v| v.is_some_and(|(key, _, _)| key.is_none())) {
                    stop();
                }
            }
        };
        let key_stop = stop.clone();
        div()
            .named("hold-to-run")
            .focusable()
            .track_focus(focus)
            .role(Role::Button)
            .aria_label(move || p.with(|p| format!("{} · {}", label(), p.command)))
            .unavailable(move || !ready())
            .position(Position::Relative)
            .overflow(Overflow::Hidden)
            .border(1.0)
            .radius(move || c.get().radius.md)
            .border_color(move || c.get().border)
            .background(move || c.get().card)
            .on_drag(move |e| match e.phase {
                DragPhase::Start => drag_start(None),
                DragPhase::Move
                    if e.x < e.bounds.x || e.y < e.bounds.y || e.x > e.bounds.right() || e.y > e.bounds.bottom() =>
                {
                    drag_stop()
                }
                DragPhase::End | DragPhase::Cancel => drag_stop(),
                _ => {}
            })
            .on_key_down(move |e| match e.key {
                Key::Named(key @ (NamedKey::Enter | NamedKey::Space)) => {
                    if !e.repeat {
                        start(Some(key));
                    }
                    true
                }
                Key::Named(NamedKey::Escape) => {
                    stop();
                    true
                }
                _ => false,
            })
            .on_key_up(move |e| {
                if let Key::Named(key @ (NamedKey::Enter | NamedKey::Space)) = e.key {
                    if active.with_untracked(|v| v.is_some_and(|(held, _, _)| held == Some(key))) {
                        key_stop();
                    }
                    return true;
                }
                false
            })
            .child(
                div()
                    .position(Position::Absolute)
                    .left(0.0)
                    .top(0.0)
                    .bottom(0.0)
                    .width(move || pct(progress() * 100.0))
                    .background(move || {
                        if p.with(|p| p.tone == HoldToRunTone::Danger) {
                            c.get().status.red.bg
                        } else {
                            c.get().accent.opacity(0.28)
                        }
                    })
                    .inert(true)
                    .aria_hidden(true),
            )
            .child(
                row()
                    .padding(10.0)
                    .child(dynamic_view(
                        move || p.with(|p| p.icon),
                        |mark| icon_mark(mark.unwrap_or(Icon::Terminal), 17.0),
                    ))
                    .child(
                        text_bound(move || p.with(|p| p.command.clone()))
                            .text_size(12.0)
                            .truncate(true),
                    )
                    .child(note(label))
                    .child(show(
                        move || p.with(|p| p.status != HoldToRunStatus::Idle),
                        move || {
                            run_check(move || {
                                RunCheckProps::default().status(p.with(|p| match p.status {
                                    HoldToRunStatus::Idle => RunCheckStatus::Queued,
                                    HoldToRunStatus::Running => RunCheckStatus::Running,
                                    HoldToRunStatus::Done => RunCheckStatus::Done,
                                    HoldToRunStatus::Error => RunCheckStatus::Error,
                                }))
                            })
                        },
                    )),
            )
            .into_element()
    })
    .into_element()
}
