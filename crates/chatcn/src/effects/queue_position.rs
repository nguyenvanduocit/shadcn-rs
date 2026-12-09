//! Show a changing place in line and the available queue actions.

use gui::component::once;
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Computed, Element};

use super::number_flow::{NumberFlowProps, NumberFlowTrend, announce_latest, number_flow};
use super::progress_ring_eta::WaitEstimate;
use super::text_morph::{TextMorphProps, text_morph};
use crate::observability::parts::{col, row};
use crate::theme::use_chatcn;
use gui::component::show;
use gui::{Bind, Callback, Div, Live, Toggled, div, text_bound};
use shadcn::{ButtonSize, ButtonVariant, button};

/// State of the wait.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum QueuePositionStatus {
    /// Still queued.
    #[default]
    Queued,
    /// The work is about to start.
    Starting,
    /// The user left the queue.
    Left,
}
/// English ordinal suffix.
#[must_use]
pub fn queue_ordinal(position: u32) -> &'static str {
    if matches!(position % 100, 11..=13) {
        "th"
    } else {
        match position % 10 {
            1 => "st",
            2 => "nd",
            3 => "rd",
            _ => "th",
        }
    }
}

/// Inputs to [queue_position].
#[derive(Clone, PartialEq)]
#[non_exhaustive]
pub struct QueuePositionProps {
    /// position.
    pub position: u32,
    /// status.
    pub status: QueuePositionStatus,
    /// wait.
    pub wait: Option<WaitEstimate>,
    /// label.
    pub label: String,
    /// notify.
    pub notify: Bind<bool>,
    /// on leave.
    pub on_leave: Option<Callback<()>>,
    /// on rejoin.
    pub on_rejoin: Option<Callback<()>>,
    /// suffix.
    pub suffix: Option<String>,
    /// queue label.
    pub queue_label: String,
    /// disabled.
    pub disabled: bool,
}

impl Default for QueuePositionProps {
    fn default() -> Self {
        Self {
            position: Default::default(),
            status: Default::default(),
            wait: Default::default(),
            label: "Generating image".into(),
            notify: Default::default(),
            on_leave: Default::default(),
            on_rejoin: Default::default(),
            suffix: Default::default(),
            queue_label: "in queue".into(),
            disabled: Default::default(),
        }
    }
}

impl QueuePositionProps {
    /// Set position.
    #[must_use]
    pub fn position(mut self, value: u32) -> Self {
        self.position = value;
        self
    }

    /// Set status.
    #[must_use]
    pub fn status(mut self, value: QueuePositionStatus) -> Self {
        self.status = value;
        self
    }

    /// Set wait.
    #[must_use]
    pub fn wait(mut self, value: Option<WaitEstimate>) -> Self {
        self.wait = value;
        self
    }

    /// Set label.
    #[must_use]
    pub fn label(mut self, value: String) -> Self {
        self.label = value;
        self
    }

    /// Set notify.
    #[must_use]
    pub fn notify(mut self, value: Bind<bool>) -> Self {
        self.notify = value;
        self
    }

    /// Set the on leave callback.
    #[must_use]
    pub fn on_leave(mut self, callback: impl Fn(()) + 'static) -> Self {
        self.on_leave = Some(Callback::new(callback));
        self
    }

    /// Set the on rejoin callback.
    #[must_use]
    pub fn on_rejoin(mut self, callback: impl Fn(()) + 'static) -> Self {
        self.on_rejoin = Some(Callback::new(callback));
        self
    }

    /// Set suffix.
    #[must_use]
    pub fn suffix(mut self, value: Option<String>) -> Self {
        self.suffix = value;
        self
    }

    /// Set queue label.
    #[must_use]
    pub fn queue_label(mut self, value: String) -> Self {
        self.queue_label = value;
        self
    }

    /// Set disabled.
    #[must_use]
    pub fn disabled(mut self, value: bool) -> Self {
        self.disabled = value;
        self
    }
}

/// Show a changing place in line and the available queue actions.
pub fn queue_position<M>(props: impl IntoValue<QueuePositionProps, M>) -> Element {
    let props: Value<QueuePositionProps> = props.into_value();
    once::component(move || {
        let props = props.clone();
        let source = crate::agents::parts::Latest::new(props.clone());
        let data = Computed::new(move || crate::read(&props));
        let c = use_chatcn();
        let notify = once::use_model(data.with_untracked(|p| p.notify.clone()));
        let status = move || data.with(|p| p.status);
        let queued = move || status() == QueuePositionStatus::Queued;
        let position = move || data.with(|p| p.position);
        let suffix = move || data.with(|p| p.suffix.clone().unwrap_or_else(|| queue_ordinal(p.position).into()));
        let label = move || {
            data.with(|p| match p.status {
                QueuePositionStatus::Starting => "Starting".into(),
                QueuePositionStatus::Left => "You left the queue".into(),
                QueuePositionStatus::Queued if p.position == 0 => "Waiting for a queue position".into(),
                QueuePositionStatus::Queued => format!("{}{} {}", p.position, suffix(), p.queue_label),
            })
        };
        let announce = announce_latest(
            move || {
                data.with(|p| {
                    let wait = if p.status == QueuePositionStatus::Queued {
                        p.wait
                            .map(|wait| format!(", {} wait", wait.describe()))
                            .unwrap_or_default()
                    } else {
                        String::new()
                    };
                    format!("{}{wait}", label())
                })
            },
            || Some(3_000),
        );
        let disabled = move || data.with(|p| p.disabled);
        let leave = move |rejoin: bool| {
            source.now(|p| {
                if p.disabled {
                    return;
                }
                let callback = if rejoin && p.status == QueuePositionStatus::Left {
                    &p.on_rejoin
                } else if !rejoin && p.status == QueuePositionStatus::Queued {
                    &p.on_leave
                } else {
                    return;
                };
                if let Some(call) = callback {
                    call.call(());
                }
            })
        };
        col(6.0)
            .named("queue-position")
            .padding(10.0)
            .radius(move || c.get().radius.lg)
            .background(move || c.get().card)
            .opacity(move || if disabled() { 0.65 } else { 1.0 })
            .child(text_bound(move || data.with(|p| p.label.clone())).font_weight(600))
            .child(show(
                move || queued() && position() > 0,
                move || {
                    row(4.0)
                        .child(number_flow(move || {
                            NumberFlowProps::default()
                                .value(f64::from(position()))
                                .trend(NumberFlowTrend::Down)
                                .announce_ms(None)
                        }))
                        .child(text_morph(move || {
                            TextMorphProps::default()
                                .text(suffix())
                                .reserve(vec!["st".into(), "nd".into(), "rd".into(), "th".into()])
                                .duration_ms(240)
                        }))
                        .child(text_bound(move || data.with(|p| p.queue_label.clone())))
                },
            ))
            .child(show(move || !queued() || position() == 0, move || text_bound(label)))
            .child(show(queued, move || {
                text_bound(move || {
                    data.with(|p| {
                        p.wait
                            .map(|wait| format!("{} wait", wait.describe()))
                            .unwrap_or_default()
                    })
                })
            }))
            .child(
                row(6.0)
                    .child(show(queued, move || {
                        Div::from(
                            button(ButtonVariant::Outline, ButtonSize::Sm)
                                .named("queue-position-notify")
                                .disabled(disabled)
                                .child("Notify me")
                                .on_click(move |_| {
                                    if !gui::untrack(disabled) {
                                        notify.set(!notify.get_untracked().unwrap_or(false));
                                    }
                                }),
                        )
                        .min_height(44.0)
                        .aria_pressed(move || {
                            Some(if notify.get().unwrap_or(false) {
                                Toggled::True
                            } else {
                                Toggled::False
                            })
                        })
                    }))
                    .child(show(
                        move || queued() && data.with(|p| p.on_leave.is_some()),
                        move || {
                            button(ButtonVariant::Outline, ButtonSize::Sm)
                                .named("queue-position-leave")
                                .min_height(44.0)
                                .disabled(disabled)
                                .child("Leave queue")
                                .on_click(move |_| leave(false))
                        },
                    ))
                    .child(show(
                        move || status() == QueuePositionStatus::Left && data.with(|p| p.on_rejoin.is_some()),
                        move || {
                            button(ButtonVariant::Outline, ButtonSize::Sm)
                                .named("queue-position-rejoin")
                                .min_height(44.0)
                                .disabled(disabled)
                                .child("Rejoin queue")
                                .on_click(move |_| leave(true))
                        },
                    )),
            )
            .child(
                div()
                    .aria_live(Live::Polite)
                    .child(text_bound(move || announce.get()).opacity(0.0).width(0.0).height(0.0)),
            )
    })
    .into_element()
}
