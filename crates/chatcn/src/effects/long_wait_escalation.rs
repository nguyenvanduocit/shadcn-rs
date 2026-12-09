//! Offer help when a request takes longer than usual.

use gui::component::once;
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Computed, Element};

use crate::observability::parts::{col, row};
use crate::theme::use_chatcn;
use gui::component::show;
use gui::{Callback, Live, Signal, clock, div, text_bound};
use shadcn::{ButtonSize, ButtonVariant, ShimmerExt, button};
use std::time::Duration;

/// Deadlines for the three waiting states.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WaitThresholds {
    /// First visible acknowledgement.
    pub show: u64,
    /// Switch the status from Thinking to Still working.
    pub still: u64,
    /// Offer a notification or cancellation.
    pub offer: u64,
}
impl Default for WaitThresholds {
    fn default() -> Self {
        Self {
            show: 300,
            still: 8_000,
            offer: 20_000,
        }
    }
}
impl WaitThresholds {
    fn ordered(self) -> [u64; 3] {
        [
            self.show,
            self.still.max(self.show),
            self.offer.max(self.still).max(self.show),
        ]
    }
}
/// Localizable controls.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WaitLabels {
    /// Notification request action.
    pub notify: String,
    /// Return to a quiet waiting state.
    pub keep_waiting: String,
    /// Cancel action.
    pub cancel: String,
    /// Accessible action name.
    pub cancel_request: String,
    /// Notification confirmation.
    pub notified: String,
}
impl Default for WaitLabels {
    fn default() -> Self {
        Self {
            notify: "Notify me when done".into(),
            keep_waiting: "Keep waiting".into(),
            cancel: "Cancel".into(),
            cancel_request: "Cancel request".into(),
            notified: "You’ll be notified when it’s ready.".into(),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum WaitStage {
    #[default]
    Hidden,
    Thinking,
    Still,
    Offer,
}
fn stage_at(t: u64, limits: WaitThresholds) -> WaitStage {
    let [show, still, offer] = limits.ordered();
    if t >= offer {
        WaitStage::Offer
    } else if t >= still {
        WaitStage::Still
    } else if t >= show {
        WaitStage::Thinking
    } else {
        WaitStage::Hidden
    }
}
fn ms(t: Duration) -> u64 {
    u64::try_from(t.as_millis()).unwrap_or(u64::MAX)
}

fn arm_wait(
    source: crate::agents::parts::Latest<LongWaitEscalationProps>,
    begin: Signal<Duration>,
    timer: Signal<Option<clock::TimerId>>,
    phase: Signal<WaitStage>,
) {
    if let Some(id) = timer.get_untracked() {
        clock::cancel(id);
        timer.set(None);
    }
    source.now(|p| {
        if !p.active {
            phase.set(WaitStage::Hidden);
            return;
        }
        let now = clock::current_time();
        let t = p
            .elapsed_ms
            .unwrap_or_else(|| ms(now.saturating_sub(begin.get_untracked())));
        phase.set(stage_at(t, p.thresholds));
        if p.elapsed_ms.is_none()
            && let Some(next) = p.thresholds.ordered().into_iter().find(|next| *next > t)
        {
            timer.set(Some(clock::after(
                Duration::from_millis(next.saturating_sub(t)),
                move || arm_wait(source, begin, timer, phase),
            )));
        }
    });
}

/// Inputs to [long_wait_escalation].
#[derive(Clone, PartialEq)]
#[non_exhaustive]
pub struct LongWaitEscalationProps {
    /// active.
    pub active: bool,
    /// wait key.
    pub wait_key: u64,
    /// elapsed ms.
    pub elapsed_ms: Option<u64>,
    /// thresholds.
    pub thresholds: WaitThresholds,
    /// label.
    pub label: String,
    /// still label.
    pub still_label: String,
    /// offer text.
    pub offer_text: String,
    /// on notify.
    pub on_notify: Option<Callback<()>>,
    /// notified.
    pub notified: bool,
    /// on keep waiting.
    pub on_keep_waiting: Option<Callback<()>>,
    /// on cancel.
    pub on_cancel: Option<Callback<()>>,
    /// labels.
    pub labels: WaitLabels,
}

impl Default for LongWaitEscalationProps {
    fn default() -> Self {
        Self {
            active: true,
            wait_key: Default::default(),
            elapsed_ms: Default::default(),
            thresholds: Default::default(),
            label: "Thinking".into(),
            still_label: "Still working".into(),
            offer_text: "This is taking longer than usual.".into(),
            on_notify: Default::default(),
            notified: Default::default(),
            on_keep_waiting: Default::default(),
            on_cancel: Default::default(),
            labels: Default::default(),
        }
    }
}

impl LongWaitEscalationProps {
    /// Set active.
    #[must_use]
    pub fn active(mut self, value: bool) -> Self {
        self.active = value;
        self
    }

    /// Set wait key.
    #[must_use]
    pub fn wait_key(mut self, value: u64) -> Self {
        self.wait_key = value;
        self
    }

    /// Set elapsed ms.
    #[must_use]
    pub fn elapsed_ms(mut self, value: Option<u64>) -> Self {
        self.elapsed_ms = value;
        self
    }

    /// Set thresholds.
    #[must_use]
    pub fn thresholds(mut self, value: WaitThresholds) -> Self {
        self.thresholds = value;
        self
    }

    /// Set label.
    #[must_use]
    pub fn label(mut self, value: String) -> Self {
        self.label = value;
        self
    }

    /// Set still label.
    #[must_use]
    pub fn still_label(mut self, value: String) -> Self {
        self.still_label = value;
        self
    }

    /// Set offer text.
    #[must_use]
    pub fn offer_text(mut self, value: String) -> Self {
        self.offer_text = value;
        self
    }

    /// Set the on notify callback.
    #[must_use]
    pub fn on_notify(mut self, callback: impl Fn(()) + 'static) -> Self {
        self.on_notify = Some(Callback::new(callback));
        self
    }

    /// Set notified.
    #[must_use]
    pub fn notified(mut self, value: bool) -> Self {
        self.notified = value;
        self
    }

    /// Set the on keep waiting callback.
    #[must_use]
    pub fn on_keep_waiting(mut self, callback: impl Fn(()) + 'static) -> Self {
        self.on_keep_waiting = Some(Callback::new(callback));
        self
    }

    /// Set the on cancel callback.
    #[must_use]
    pub fn on_cancel(mut self, callback: impl Fn(()) + 'static) -> Self {
        self.on_cancel = Some(Callback::new(callback));
        self
    }

    /// Set labels.
    #[must_use]
    pub fn labels(mut self, value: WaitLabels) -> Self {
        self.labels = value;
        self
    }
}

/// Offer help when a request takes longer than usual.
pub fn long_wait_escalation<M>(props: impl IntoValue<LongWaitEscalationProps, M>) -> Element {
    let props: Value<LongWaitEscalationProps> = props.into_value();
    once::component(move || {
        let props = props.clone();
        let source = crate::agents::parts::Latest::new(props.clone());
        let data = Computed::new(move || crate::read(&props));
        let c = use_chatcn();
        let begin = Signal::new(Duration::ZERO);
        let timer = Signal::new(None::<clock::TimerId>);
        let stage = Signal::new(WaitStage::Hidden);
        let hide = Signal::new(false);
        let request =
            crate::evals::scores_parts::OnePress::new(move || data.with(|p| (p.wait_key, p.active, p.notified)));
        let stop = crate::evals::scores_parts::OnePress::new(move || data.with(|p| (p.wait_key, p.active)));
        let restart = move || {
            begin.set(clock::current_time());
            hide.set(false);
        };
        gui::component::on_mounted(move || {
            restart();
            arm_wait(source, begin, timer, stage);
        });
        gui::watch(
            move || data.with(|p| (p.active, p.wait_key, p.elapsed_ms, p.thresholds)),
            move |next, old| {
                if next.0 != old.0 || next.1 != old.1 {
                    restart();
                }
                arm_wait(source, begin, timer, stage);
            },
        );
        let waiting = move || stage.get() != WaitStage::Hidden;
        let offer = move || stage.get() == WaitStage::Offer && !hide.get();
        let note = move || {
            data.with(|p| {
                if p.notified {
                    p.labels.notified.clone()
                } else if offer() {
                    p.offer_text.clone()
                } else if stage.get() == WaitStage::Thinking {
                    p.label.clone()
                } else if waiting() {
                    p.still_label.clone()
                } else {
                    String::new()
                }
            })
        };
        col(5.0)
            .named("long-wait-escalation")
            .child(
                div()
                    .aria_live(Live::Polite)
                    .child(text_bound(note).opacity(0.0).width(0.0).height(0.0)),
            )
            .child(show(waiting, move || {
                col(5.0)
                    .animation(crate::motion::fade_in(crate::motion::FAST))
                    .child(show(
                        move || !offer(),
                        move || text_bound(note).shimmer(crate::motion::shimmer()),
                    ))
                    .child(show(offer, move || {
                        col(6.0)
                            .padding(12.0)
                            .radius(move || c.get().radius.md)
                            .background(move || c.get().card)
                            .animation(crate::motion::enter(crate::motion::DISCLOSE))
                            .child(text_bound(note))
                            .child(
                                row(6.0)
                                    .child(show(
                                        move || data.with(|p| p.on_notify.is_some() && !p.notified),
                                        move || {
                                            button(ButtonVariant::Outline, ButtonSize::Sm)
                                                .named("long-wait-escalation-notify")
                                                .min_height(44.0)
                                                .child(text_bound(move || data.with(|p| p.labels.notify.clone())))
                                                .on_click(move |_| {
                                                    source.now(|p| {
                                                        if p.active
                                                            && !p.notified
                                                            && let Some(notify) = &p.on_notify
                                                            && request.take()
                                                        {
                                                            notify.call(());
                                                        }
                                                    })
                                                })
                                        },
                                    ))
                                    .child(
                                        button(ButtonVariant::Outline, ButtonSize::Sm)
                                            .named("long-wait-escalation-keep")
                                            .min_height(44.0)
                                            .child(text_bound(move || data.with(|p| p.labels.keep_waiting.clone())))
                                            .on_click(move |_| {
                                                hide.set(true);
                                                source.now(|p| {
                                                    if let Some(keep) = &p.on_keep_waiting {
                                                        keep.call(());
                                                    }
                                                });
                                            }),
                                    )
                                    .child(show(
                                        move || data.with(|p| p.on_cancel.is_some()),
                                        move || {
                                            button(ButtonVariant::Outline, ButtonSize::Sm)
                                                .named("long-wait-escalation-cancel")
                                                .min_height(44.0)
                                                .aria_label(move || {
                                                    Some(data.with(|p| p.labels.cancel_request.clone()))
                                                })
                                                .child(text_bound(move || data.with(|p| p.labels.cancel.clone())))
                                                .on_click(move |_| {
                                                    source.now(|p| {
                                                        if p.active
                                                            && let Some(cancel) = &p.on_cancel
                                                            && stop.take()
                                                        {
                                                            cancel.call(());
                                                        }
                                                    })
                                                })
                                        },
                                    )),
                            )
                    }))
            }))
    })
    .into_element()
}
