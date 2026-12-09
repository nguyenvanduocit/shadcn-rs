//! Retry spin interaction.

use super::run_check::{button, column, icon_mark, note, pointer_motion, row};
use gui::component::once;
use gui::component::{dynamic_view, show};
use gui::motion::{Keyframe, Pose};
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Computed, Element};
use gui::{Icon, Role, Signal, div};

/// Request state.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RetrySpinStatus {
    /// Can retry.
    #[default]
    Error,
    /// Request running.
    Retrying,
    /// Recovered.
    Ok,
}

/// Configuration and current data.
#[non_exhaustive]
#[derive(Clone, Debug, PartialEq)]
pub struct RetrySpinProps {
    /// status setting.
    pub status: RetrySpinStatus,
    /// message setting.
    pub message: String,
    /// on retry setting.
    pub on_retry: Option<gui::Callback<()>>,
    /// attempt setting.
    pub attempt: u32,
    /// retrying label setting.
    pub retrying_label: String,
    /// retry label setting.
    pub retry_label: String,
}
impl Default for RetrySpinProps {
    fn default() -> Self {
        Self {
            status: Default::default(),
            message: "Something went wrong".into(),
            on_retry: None,
            attempt: 1,
            retrying_label: "Retrying".into(),
            retry_label: "Retry".into(),
        }
    }
}
impl RetrySpinProps {
    setters!(status: RetrySpinStatus, message: String, attempt: u32, retrying_label: String, retry_label: String);
    /// Install the on retry callback.
    #[must_use]
    pub fn on_retry(mut self, f: impl Fn() + 'static) -> Self {
        self.on_retry = Some(gui::Callback::new(move |()| f()));
        self
    }
}

/// Build the retry spin.
pub fn retry_spin<M>(props: impl IntoValue<RetrySpinProps, M>) -> Element {
    let props = props.into_value();
    once::component(move || {
        let source = crate::agents::parts::Latest::new(props.clone());
        let p = Computed::new(move || crate::read(&props));

        let state = move || p.with(|p| p.status);
        let c = crate::use_chatcn();
        let turn = Signal::new(false);
        let _watch = gui::watch(state, move |new, old| {
            turn.set(*old == RetrySpinStatus::Retrying && *new != *old && pointer_motion())
        });
        let guard = crate::evals::scores_parts::OnePress::new(|| ());
        div()
            .named("retry-spin")
            .child(
                show(
                    move || state() != RetrySpinStatus::Ok,
                    move || {
                        row()
                            .child(dynamic_view(
                                move || (state(), crate::motion::reduced()),
                                move |(state, reduced)| {
                                    let mark = icon_mark(Icon::RefreshCw, 16.0);
                                    if *reduced {
                                        mark
                                    } else if *state == RetrySpinStatus::Retrying {
                                        mark.animation(gui::Animation::spin())
                                    } else if gui::untrack(|| turn.get()) {
                                        mark.animation(gui::Animation::new(
                                            vec![Keyframe::new(0.0, Pose::default().rotate(Some(-125.0)))],
                                            crate::motion::DIALOG,
                                            crate::motion::EASE_OUT,
                                        ))
                                    } else {
                                        mark
                                    }
                                },
                            ))
                            .child(
                                column().child(
                                    note(move || {
                                        p.with(|p| {
                                            let base = if p.status == RetrySpinStatus::Retrying {
                                                &p.retrying_label
                                            } else {
                                                &p.message
                                            };
                                            if p.attempt >= 2 {
                                                format!("{base} · Attempt {}", p.attempt)
                                            } else {
                                                base.clone()
                                            }
                                        })
                                    })
                                    .role(move || {
                                        if state() == RetrySpinStatus::Error {
                                            Role::Alert
                                        } else {
                                            Role::Status
                                        }
                                    })
                                    .text_color(move || {
                                        if state() == RetrySpinStatus::Error {
                                            c.get().status.red.fg
                                        } else {
                                            c.get().fg
                                        }
                                    }),
                                ),
                            )
                            .child(show(
                                move || p.with(|p| p.status == RetrySpinStatus::Error && p.on_retry.is_some()),
                                move || {
                                    button(
                                        "retry-spin-retry",
                                        move || p.with(|p| p.retry_label.clone()),
                                        move || {
                                            guard.run(|| {
                                                if let Some(f) = source.now(|p| {
                                                    if p.status == RetrySpinStatus::Error {
                                                        p.on_retry.clone()
                                                    } else {
                                                        None
                                                    }
                                                }) {
                                                    let _ = f.call(());
                                                }
                                            })
                                        },
                                    )
                                },
                            ))
                    },
                )
                .or_else(move || {
                    div()
                        .aria_hidden(true)
                        .animation(crate::motion::fade_in(crate::motion::FAST))
                }),
            )
            .into_element()
    })
    .into_element()
}
