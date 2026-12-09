//! Hold delete interaction.

use super::run_check::{icon_mark, note, row};
use gui::component::each;
use gui::component::once;
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Computed, Element};
use gui::{DragPhase, Icon, Key, NamedKey, Role, Signal, div};
use std::time::Duration;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct DeleteHold {
    key: Option<NamedKey>,
    start: Duration,
    span: Duration,
}

/// Configuration and current data.
#[non_exhaustive]
#[derive(Clone, Debug, PartialEq)]
pub struct HoldDeleteProps {
    /// on confirm setting.
    pub on_confirm: Option<gui::Callback<()>>,
    /// hold ms setting.
    pub hold_ms: u64,
    /// done setting.
    pub done: bool,
    /// label setting.
    pub label: String,
    /// done label setting.
    pub done_label: String,
    /// segments setting.
    pub segments: usize,
}
impl Default for HoldDeleteProps {
    fn default() -> Self {
        Self {
            on_confirm: None,
            hold_ms: 1500,
            done: Default::default(),
            label: "Hold to delete".into(),
            done_label: "Deleted".into(),
            segments: 18,
        }
    }
}
impl HoldDeleteProps {
    setters!(hold_ms: u64, done: bool, label: String, done_label: String, segments: usize);
    /// Install the on confirm callback.
    #[must_use]
    pub fn on_confirm(mut self, f: impl Fn() + 'static) -> Self {
        self.on_confirm = Some(gui::Callback::new(move |()| f()));
        self
    }
}

/// Build the hold delete.
pub fn hold_delete<M>(props: impl IntoValue<HoldDeleteProps, M>) -> Element {
    let props = props.into_value();
    once::component(move || {
        let source = crate::agents::parts::Latest::new(props.clone());
        let p = Computed::new(move || crate::read(&props));

        let c = crate::use_chatcn();
        let focus = gui::FocusHandle::new();
        let active = Signal::new(None::<DeleteHold>);
        let released = Signal::new(None::<(Duration, f32)>);
        let decay = crate::generative_ui::parts::Timer::scoped();
        let done = move || p.with(|p| p.done);
        let timer = crate::generative_ui::parts::Timer::scoped();
        let stop = move |timer: &crate::generative_ui::parts::Timer| {
            if let Some(hold) = active.get_untracked() {
                timer.stop();
                if hold.key.is_none() && super::run_check::pointer_motion() {
                    let now = gui::clock::current_time();
                    let ratio =
                        (now.saturating_sub(hold.start).as_secs_f32() / hold.span.as_secs_f32()).clamp(0.0, 1.0);
                    released.set(Some((now, ratio)));
                }
                active.set(None);
            }
        };
        let _retract = gui::watch(
            move || released.get(),
            move |next, _| {
                if next.is_some() {
                    decay.start(Duration::from_millis(220), move || released.set(None));
                } else {
                    decay.stop();
                }
            },
        );
        let guard = crate::evals::scores_parts::OnePress::new(move || (done(), p.with(|p| p.hold_ms)));
        let ready = move || !done() && !guard.held() && p.with(|p| p.on_confirm.is_some());
        let signature = move || {
            (
                p.with(|p| (p.done, p.hold_ms, p.on_confirm.is_some())),
                focus.is_focused(),
            )
        };
        let _cancel = gui::watch(signature, {
            let timer = timer.clone();
            move |next, old| {
                if next.0 != old.0 || (!next.1 && active.with_untracked(|x| x.is_some_and(|x| x.key.is_some()))) {
                    stop(&timer);
                }
            }
        });
        let start = {
            let timer = timer.clone();
            move |key| {
                if !ready() || active.get_untracked().is_some() {
                    return;
                }
                released.set(None);
                let span = Duration::from_millis(p.with(|p| p.hold_ms).max(1));
                let now = gui::clock::current_time();
                active.set(Some(DeleteHold { key, start: now, span }));
                timer.start(span, move || {
                    if active.get_untracked().is_none() || !ready() || key.is_some() && !focus.is_focused() {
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
            }
        };
        let tick = crate::agents::parts::use_now(Duration::from_millis(32), move || {
            active.get().is_some() || released.get().is_some() && !crate::motion::reduced()
        });
        let remaining = Computed::new(move || {
            active.get().map(|hold| {
                let left = hold.span.saturating_sub(tick.get().saturating_sub(hold.start));
                u64::try_from(left.as_millis()).unwrap_or(u64::MAX).div_ceil(100)
            })
        });
        let progress = move || {
            if done() || guard.held() {
                1.0
            } else {
                active.get().map_or_else(
                    || {
                        if crate::motion::reduced() {
                            0.0
                        } else {
                            released.get().map_or(0.0, |(at, ratio)| {
                                ratio
                                    * (1.0
                                        - crate::motion::EASE_OUT
                                            .at((tick.get().saturating_sub(at).as_secs_f32() / 0.22).clamp(0.0, 1.0)))
                            })
                        }
                    },
                    |x| (tick.get().saturating_sub(x.start).as_secs_f32() / x.span.as_secs_f32()).clamp(0.0, 1.0),
                )
            }
        };
        let (lock_start, lock_tick) = super::run_check::phase(done, Duration::from_millis(600), |_, n| *n);
        let label = move || {
            if done() || guard.held() {
                p.with(|p| p.done_label.clone())
            } else if let Some(decis) = remaining.get() {
                format!("Deleting in {}.{} s", decis / 10, decis % 10)
            } else {
                p.with(|p| p.label.clone())
            }
        };
        let press = start.clone();
        let key_timer = timer.clone();
        let end_timer = timer.clone();
        div()
            .named("hold-delete")
            .role(Role::Button)
            .track_focus(focus)
            .aria_label(label)
            .unavailable(move || !ready())
            .position(Position::Relative)
            .overflow(Overflow::Hidden)
            .height(44.0)
            .border(1.0)
            .radius(move || c.get().radius.md)
            .border_color(move || c.get().status.red.border)
            .background(move || c.get().status.red.bg)
            .on_drag(move |e| match e.phase {
                DragPhase::Start => press(None),
                DragPhase::Move
                    if e.x < e.bounds.x || e.x > e.bounds.right() || e.y < e.bounds.y || e.y > e.bounds.bottom() =>
                {
                    if active.with_untracked(|x| x.is_some_and(|x| x.key.is_none())) {
                        stop(&timer);
                    }
                }
                DragPhase::End | DragPhase::Cancel => {
                    if active.with_untracked(|x| x.is_some_and(|x| x.key.is_none())) {
                        stop(&timer);
                    }
                }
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
                    stop(&key_timer);
                    true
                }
                _ => false,
            })
            .on_key_up(move |e| {
                if let Key::Named(key @ (NamedKey::Enter | NamedKey::Space)) = e.key {
                    if active.with_untracked(|x| x.is_some_and(|x| x.key == Some(key))) {
                        stop(&end_timer);
                    }
                    true
                } else {
                    false
                }
            })
            .child(
                div()
                    .position(Position::Absolute)
                    .left(0.0)
                    .right(0.0)
                    .top(0.0)
                    .bottom(0.0)
                    .aria_hidden(true)
                    .inert(true)
                    .display(Display::Flex)
                    .gap(2.0)
                    .padding(2.0)
                    .child(each(
                        move || (0..p.with(|p| p.segments.clamp(1, 128))).collect::<Vec<_>>(),
                        |i| *i,
                        move |item| {
                            let i = item.key();
                            div().flex_grow(1.0).radius(2.0).background(move || {
                                let rank = crate::generative_ui::parts::fcount(i);
                                let count = crate::generative_ui::parts::fcount(p.with(|p| p.segments.clamp(1, 128)));
                                let fill = (progress() * count - rank).clamp(0.0, 1.0);
                                let ink = c.get().status.red.fg;
                                let wave = lock_start.get().filter(|_| !crate::motion::reduced()).map_or(1.0, |t| {
                                    ((lock_tick.get().saturating_sub(t).as_secs_f32() - rank * 0.022) / 0.18)
                                        .clamp(0.0, 1.0)
                                });
                                ink.opacity(if done() { 0.22 + 0.26 * wave } else { 0.14 + 0.55 * fill })
                            })
                        },
                    )),
            )
            .child(
                row()
                    .position(Position::Relative)
                    .justify_content(Justify::Center)
                    .height(44.0)
                    .child(
                        note(label)
                            .font_weight(650)
                            .role(Role::Status)
                            .aria_live(gui::Live::Polite),
                    )
                    .child(gui::component::show(
                        move || done() || guard.held(),
                        move || icon_mark(Icon::Check, 14.0),
                    )),
            )
            .into_element()
    })
    .into_element()
}
