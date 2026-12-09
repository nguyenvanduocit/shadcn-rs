//! Reconnect strip interaction.

use super::run_check::{button, icon_mark, note, pointer_motion, row};
use gui::component::once;
use gui::component::{dynamic_view, show};
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Computed, Element};
use gui::{Icon, Live, Role, Signal, div};
use std::time::Duration;

/// Connection state provided by the host.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ReconnectStripStatus {
    /// No strip.
    #[default]
    Online,
    /// Connection lost.
    Offline,
    /// Connecting now.
    Connecting,
    /// Temporary confirmation.
    Restored,
}

/// Configuration and current data.
#[non_exhaustive]
#[derive(Clone, Debug, PartialEq)]
pub struct ReconnectStripProps {
    /// status setting.
    pub status: ReconnectStripStatus,
    /// retry in setting.
    pub retry_in: u64,
    /// on retry now setting.
    pub on_retry_now: Option<gui::Callback<()>>,
    /// restored ms setting.
    pub restored_ms: u64,
    /// on settled setting.
    pub on_settled: Option<gui::Callback<()>>,
}
impl Default for ReconnectStripProps {
    fn default() -> Self {
        Self {
            status: Default::default(),
            retry_in: Default::default(),
            on_retry_now: None,
            restored_ms: 1_800,
            on_settled: None,
        }
    }
}
impl ReconnectStripProps {
    setters!(status: ReconnectStripStatus, retry_in: u64, restored_ms: u64);
    /// Install the on retry now callback.
    #[must_use]
    pub fn on_retry_now(mut self, f: impl Fn() + 'static) -> Self {
        self.on_retry_now = Some(gui::Callback::new(move |()| f()));
        self
    }
    /// Install the on settled callback.
    #[must_use]
    pub fn on_settled(mut self, f: impl Fn() + 'static) -> Self {
        self.on_settled = Some(gui::Callback::new(move |()| f()));
        self
    }
}

/// Build the reconnect strip.
pub fn reconnect_strip<M>(props: impl IntoValue<ReconnectStripProps, M>) -> Element {
    let props = props.into_value();
    once::component(move || {
        let source = crate::agents::parts::Latest::new(props.clone());
        let p = Computed::new(move || crate::read(&props));

        let c = crate::use_chatcn();
        let state = move || p.with(|p| p.status);
        let dismissed = Signal::new(false);
        let entered = Signal::new(false);
        let timer = crate::generative_ui::parts::Timer::scoped();
        let owned = timer.clone();
        let schedule = move |ms| {
            owned.start(Duration::from_millis(ms), move || {
                if source.now(|p| p.status == ReconnectStripStatus::Restored) {
                    dismissed.set(true);
                    if let Some(f) = source.now(|p| p.on_settled.clone()) {
                        let _ = f.call(());
                    }
                }
            })
        };
        if gui::untrack(state) == ReconnectStripStatus::Restored {
            schedule(gui::untrack(|| p.with(|p| p.restored_ms)));
        }
        let _watch = gui::watch(move || p.with(|p| (p.status, p.restored_ms)), {
            let timer = timer.clone();
            move |&(state, ms), &(old, _)| {
                timer.stop();
                dismissed.set(false);
                entered.set(old == ReconnectStripStatus::Online && pointer_motion());
                if state == ReconnectStripStatus::Restored {
                    schedule(ms);
                }
            }
        });
        let guard = crate::evals::scores_parts::OnePress::new(state);
        let headline = move || match state() {
            ReconnectStripStatus::Offline => "Offline",
            ReconnectStripStatus::Connecting => "Reconnecting",
            ReconnectStripStatus::Restored => "Back online",
            ReconnectStripStatus::Online => "",
        };
        div()
            .named("reconnect-strip")
            .child(show(
                move || state() != ReconnectStripStatus::Online && !dismissed.get(),
                move || {
                    let strip = row()
                        .padding(8.0)
                        .radius(move || c.get().radius.md)
                        .background(move || match state() {
                            ReconnectStripStatus::Offline => c.get().status.amber.bg,
                            ReconnectStripStatus::Connecting => c.get().status.blue.bg,
                            ReconnectStripStatus::Restored => c.get().status.green.bg,
                            ReconnectStripStatus::Online => c.get().inset,
                        })
                        .child(dynamic_view(
                            move || (state(), crate::motion::reduced()),
                            |(state, reduced)| match state {
                                ReconnectStripStatus::Connecting if !*reduced => {
                                    icon_mark(Icon::LoaderCircle, 16.0).animation(gui::Animation::spin())
                                }
                                ReconnectStripStatus::Connecting => icon_mark(Icon::LoaderCircle, 16.0),
                                ReconnectStripStatus::Restored => icon_mark(Icon::Check, 16.0),
                                _ => icon_mark(Icon::Cloud, 16.0),
                            },
                        ))
                        .child(
                            note(move || headline().into())
                                .role(Role::Status)
                                .aria_live(Live::Polite),
                        )
                        .child(show(
                            move || state() == ReconnectStripStatus::Offline,
                            move || {
                                row()
                                    .child(note(move || p.with(|p| format!("Next try in {}s", p.retry_in))))
                                    .child(show(
                                        move || p.with(|p| p.on_retry_now.is_some()),
                                        move || {
                                            button(
                                                "reconnect-strip-retry",
                                                || "Try now".into(),
                                                move || {
                                                    if state() == ReconnectStripStatus::Offline
                                                        && let Some(f) = source.now(|p| p.on_retry_now.clone())
                                                        && guard.take()
                                                    {
                                                        let _ = f.call(());
                                                    }
                                                },
                                            )
                                            .unavailable(move || guard.held())
                                        },
                                    ))
                            },
                        ));
                    if gui::untrack(|| entered.get()) {
                        strip.animation(
                            gui::Animation::enter()
                                .slide(gui::motion::Slide::Y(gui::style::Calc::px(-8.0)))
                                .duration(0.42),
                        )
                    } else {
                        strip
                    }
                },
            ))
            .into_element()
    })
    .into_element()
}
