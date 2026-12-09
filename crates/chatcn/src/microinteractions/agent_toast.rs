//! Agent toast interaction.

use super::run_check::{RunCheckProps, RunCheckStatus, run_check};
use super::run_check::{button, column, note, pointer_motion, row};
use super::swipe_reply::fraction;
use gui::component::once;
use gui::component::show;
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Computed, Element};
use gui::{Role, Signal, div, text_bound};

/// Stage of the host's agent run.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AgentToastStatus {
    /// Awaiting work.
    #[default]
    Queued,
    /// Working normally.
    Working,
    /// Waiting for a decision.
    NeedsInput,
    /// Completed.
    Done,
    /// Failed.
    Failed,
}

/// Configuration and current data.
#[non_exhaustive]
#[derive(Clone, Debug, PartialEq)]
pub struct AgentToastProps {
    /// status setting.
    pub status: AgentToastStatus,
    /// title setting.
    pub title: String,
    /// detail setting.
    pub detail: String,
    /// progress setting.
    pub progress: Option<f64>,
    /// time setting.
    pub time: String,
    /// question setting.
    pub question: String,
    /// approve label setting.
    pub approve_label: String,
    /// deny label setting.
    pub deny_label: String,
    /// decision id setting.
    pub decision_id: String,
    /// on approve setting.
    pub on_approve: Option<gui::Callback<()>>,
    /// on deny setting.
    pub on_deny: Option<gui::Callback<()>>,
    /// on action setting.
    pub on_action: Option<gui::Callback<()>>,
    /// action label setting.
    pub action_label: Option<String>,
    /// on dismiss setting.
    pub on_dismiss: Option<gui::Callback<()>>,
}
impl Default for AgentToastProps {
    fn default() -> Self {
        Self {
            status: Default::default(),
            title: "Agent run".into(),
            detail: "".into(),
            progress: Default::default(),
            time: "".into(),
            question: "".into(),
            approve_label: "Approve".into(),
            deny_label: "Deny".into(),
            decision_id: Default::default(),
            on_approve: None,
            on_deny: None,
            on_action: None,
            action_label: Default::default(),
            on_dismiss: None,
        }
    }
}
impl AgentToastProps {
    setters!(status: AgentToastStatus, title: String, detail: String, progress: Option<f64>, time: String, question: String, approve_label: String, deny_label: String, decision_id: String, action_label: Option<String>);
    /// Install the on approve callback.
    #[must_use]
    pub fn on_approve(mut self, f: impl Fn() + 'static) -> Self {
        self.on_approve = Some(gui::Callback::new(move |()| f()));
        self
    }
    /// Install the on deny callback.
    #[must_use]
    pub fn on_deny(mut self, f: impl Fn() + 'static) -> Self {
        self.on_deny = Some(gui::Callback::new(move |()| f()));
        self
    }
    /// Install the on action callback.
    #[must_use]
    pub fn on_action(mut self, f: impl Fn() + 'static) -> Self {
        self.on_action = Some(gui::Callback::new(move |()| f()));
        self
    }
    /// Install the on dismiss callback.
    #[must_use]
    pub fn on_dismiss(mut self, f: impl Fn() + 'static) -> Self {
        self.on_dismiss = Some(gui::Callback::new(move |()| f()));
        self
    }
}

/// Build the agent toast.
pub fn agent_toast<M>(props: impl IntoValue<AgentToastProps, M>) -> Element {
    let props = props.into_value();
    once::component(move || {
        let source = crate::agents::parts::Latest::new(props.clone());
        let p = Computed::new(move || crate::read(&props));

        let c = crate::use_chatcn();
        let step = move || p.with(|p| p.status);
        let animate = Signal::new(false);
        let _phase = gui::watch(step, move |_, _| animate.set(pointer_motion()));
        let decision = crate::evals::scores_parts::OnePress::new(move || {
            p.with(|p| (p.status, p.decision_id.clone(), p.question.clone()))
        });
        let request = move |allow| {
            let callback = source.now(|p| {
                if p.status != AgentToastStatus::NeedsInput {
                    None
                } else if allow {
                    p.on_approve.clone()
                } else {
                    p.on_deny.clone()
                }
            });
            if let Some(f) = callback
                && decision.take()
            {
                let _ = f.call(());
            }
        };
        let retry = crate::evals::scores_parts::OnePress::new(|| ());
        let mark = move || match step() {
            AgentToastStatus::Queued => RunCheckStatus::Queued,
            AgentToastStatus::Working => RunCheckStatus::Running,
            AgentToastStatus::NeedsInput => RunCheckStatus::Queued,
            AgentToastStatus::Done => RunCheckStatus::Done,
            AgentToastStatus::Failed => RunCheckStatus::Error,
        };
        column()
            .named("agent-toast")
            .width(340.0)
            .padding(12.0)
            .border_left(3.0)
            .border_color(move || match step() {
                AgentToastStatus::NeedsInput => c.get().status.amber.fg,
                AgentToastStatus::Failed => c.get().status.red.fg,
                _ => c.get().border,
            })
            .radius(move || c.get().radius.md)
            .background(move || c.get().card)
            .child(
                row()
                    .child(run_check(move || RunCheckProps::default().status(mark())))
                    .child(
                        text_bound(move || p.with(|p| p.title.clone()))
                            .font_weight(650)
                            .flex(Flex::grow(1.0)),
                    )
                    .child(note(move || p.with(|p| p.time.clone())))
                    .child(show(
                        move || p.with(|p| p.on_dismiss.is_some()),
                        move || {
                            button(
                                "agent-toast-dismiss",
                                || "Dismiss".into(),
                                move || {
                                    if let Some(f) = source.now(|p| p.on_dismiss.clone()) {
                                        let _ = f.call(());
                                    }
                                },
                            )
                        },
                    )),
            )
            .child(
                note(move || {
                    p.with(|p| {
                        if p.status == AgentToastStatus::NeedsInput {
                            "Needs your input".into()
                        } else {
                            p.detail.clone()
                        }
                    })
                })
                .role(Role::Status)
                .aria_live(gui::Live::Polite)
                .aria_label(move || {
                    p.with(|p| {
                        if p.status == AgentToastStatus::NeedsInput {
                            format!("Needs your input · {}", p.question)
                        } else {
                            p.detail.clone()
                        }
                    })
                }),
            )
            .child(show(
                move || step() == AgentToastStatus::Working && p.with(|p| p.progress.is_some()),
                move || {
                    div().height(3.0).background(move || c.get().border).child(
                        div()
                            .height(3.0)
                            .width(move || pct(100.0 * p.with(|p| p.progress.map_or(0.0, fraction))))
                            .transition(move || {
                                if pointer_motion() {
                                    Properties::WIDTH
                                } else {
                                    Properties::NONE
                                }
                            })
                            .duration_ms(260.0)
                            .background(move || c.get().accent)
                            .aria_hidden(true),
                    )
                },
            ))
            .child(show(
                move || step() == AgentToastStatus::NeedsInput,
                move || {
                    let body = column()
                        .named("agent-toast-question")
                        .child(text_bound(move || p.with(|p| p.question.clone())))
                        .child(
                            row()
                                .child(show(
                                    move || p.with(|p| p.on_approve.is_some()),
                                    move || {
                                        button(
                                            "agent-toast-approve",
                                            move || p.with(|p| p.approve_label.clone()),
                                            move || request(true),
                                        )
                                        .unavailable(move || decision.held())
                                    },
                                ))
                                .child(show(
                                    move || p.with(|p| p.on_deny.is_some()),
                                    move || {
                                        button(
                                            "agent-toast-deny",
                                            move || p.with(|p| p.deny_label.clone()),
                                            move || request(false),
                                        )
                                        .unavailable(move || decision.held())
                                    },
                                )),
                        );
                    if gui::untrack(|| animate.get()) {
                        body.animation(crate::motion::enter(0.30))
                    } else {
                        body
                    }
                },
            ))
            .child(show(
                move || {
                    p.with(|p| {
                        matches!(p.status, AgentToastStatus::Done | AgentToastStatus::Failed) && p.on_action.is_some()
                    })
                },
                move || {
                    button(
                        "agent-toast-action",
                        move || {
                            p.with(|p| {
                                p.action_label.clone().unwrap_or_else(|| {
                                    if p.status == AgentToastStatus::Failed {
                                        "Retry".into()
                                    } else {
                                        "View".into()
                                    }
                                })
                            })
                        },
                        move || {
                            retry.run(|| {
                                if let Some(f) = source.now(|p| p.on_action.clone()) {
                                    let _ = f.call(());
                                }
                            })
                        },
                    )
                },
            ))
            .into_element()
    })
    .into_element()
}
