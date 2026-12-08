//! Cancel flow.

use super::capability_card::{
    BillingLabels, BillingLocale, action, billing_rows, card, ordered_ids, provide_billing_text, radio_group,
    radio_item, reading, status_line,
};
use super::mobile_paywall::BillingStatus;
use gui::component::{dynamic_view, each, once, show};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Computed, Element, Role, Signal, TextField, div};
use std::rc::Rc;
/// Alternative offered before cancellation is confirmed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CancelOffer {
    /// No alternative is offered.
    #[default]
    None,
    /// Offer to pause the subscription.
    Pause,
    /// Offer to switch to a lower plan.
    Downgrade,
}
/// Current step of the cancellation flow.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CancelStage {
    /// Collect the reason for cancelling.
    #[default]
    Reason,
    /// Present an alternative to cancellation.
    Offer,
    /// Confirm cancellation.
    Confirm,
}
/// A selectable explanation for cancelling.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CancelReason {
    /// Identifier submitted for this reason.
    pub id: String,
    /// Label shown for this reason.
    pub label: String,
    /// Alternative associated with this reason.
    pub offer: CancelOffer,
    /// Optional prompt for additional feedback.
    pub ask: Option<String>,
}
/// The lower plan offered as an alternative to cancellation.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CancelDowngrade {
    /// Display name of the lower plan.
    pub plan: String,
    /// Display price of the lower plan.
    pub price: String,
}
/// Feedback collected when the user proceeds with cancellation.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CancelResponse {
    /// Identifier of the selected reason, if any.
    pub reason: Option<String>,
    /// Additional feedback entered for the selected reason.
    pub detail: String,
}

/// Inputs and application actions for cancel flow.
#[non_exhaustive]
#[derive(Clone)]
pub struct CancelFlowProps {
    labels: BillingLabels,
    locale: BillingLocale,
    plan: Value<String>,
    ends_at: Value<String>,
    reasons: Value<Vec<CancelReason>>,
    keeps: Value<Vec<String>>,
    loses: Value<Vec<String>>,
    pause_months: Value<Vec<u32>>,
    downgrade: Value<Option<CancelDowngrade>>,
    status: Value<BillingStatus>,
    error: Value<String>,
    on_pause: Option<Rc<dyn Fn(u32, CancelResponse)>>,
    on_downgrade: Option<Rc<dyn Fn(CancelResponse)>>,
    on_cancel: Option<Rc<dyn Fn(CancelResponse)>>,
    on_resume: Option<Rc<dyn Fn()>>,
    on_close: Option<Rc<dyn Fn()>>,
}

impl Default for CancelFlowProps {
    fn default() -> Self {
        Self {
            labels: BillingLabels::default(),
            locale: BillingLocale::default(),
            plan: Value::Fixed("Pro".to_owned()),
            ends_at: Value::Fixed("".to_owned()),
            reasons: Value::Fixed(Vec::new()),
            keeps: Value::Fixed(Vec::new()),
            loses: Value::Fixed(Vec::new()),
            pause_months: Value::Fixed(Vec::new()),
            downgrade: Value::Fixed(None),
            status: Value::Fixed(BillingStatus::Idle),
            error: Value::Fixed("Could not update the subscription".to_owned()),
            on_pause: None,
            on_downgrade: None,
            on_cancel: None,
            on_resume: None,
            on_close: None,
        }
    }
}

impl CancelFlowProps {
    /// Overrides the default Billing copy.
    #[must_use]
    pub fn labels(mut self, labels: BillingLabels) -> Self {
        self.labels = labels;
        self
    }

    /// Supplies the application's locale formatters.
    #[must_use]
    pub fn locale(mut self, locale: BillingLocale) -> Self {
        self.locale = locale;
        self
    }

    /// Sets the plan.
    #[must_use]
    pub fn plan<M>(mut self, value: impl IntoValue<String, M>) -> Self {
        self.plan = value.into_value();
        self
    }

    /// Sets the ends at.
    #[must_use]
    pub fn ends_at<M>(mut self, value: impl IntoValue<String, M>) -> Self {
        self.ends_at = value.into_value();
        self
    }

    /// Sets the reasons.
    #[must_use]
    pub fn reasons<M>(mut self, value: impl IntoValue<Vec<CancelReason>, M>) -> Self {
        self.reasons = value.into_value();
        self
    }

    /// Sets the keeps.
    #[must_use]
    pub fn keeps<M>(mut self, value: impl IntoValue<Vec<String>, M>) -> Self {
        self.keeps = value.into_value();
        self
    }

    /// Sets the loses.
    #[must_use]
    pub fn loses<M>(mut self, value: impl IntoValue<Vec<String>, M>) -> Self {
        self.loses = value.into_value();
        self
    }

    /// Sets the pause months.
    #[must_use]
    pub fn pause_months<M>(mut self, value: impl IntoValue<Vec<u32>, M>) -> Self {
        self.pause_months = value.into_value();
        self
    }

    /// Sets the downgrade.
    #[must_use]
    pub fn downgrade<M>(mut self, value: impl IntoValue<Option<CancelDowngrade>, M>) -> Self {
        self.downgrade = value.into_value();
        self
    }

    /// Sets the status.
    #[must_use]
    pub fn status<M>(mut self, value: impl IntoValue<BillingStatus, M>) -> Self {
        self.status = value.into_value();
        self
    }

    /// Sets the error.
    #[must_use]
    pub fn error<M>(mut self, value: impl IntoValue<String, M>) -> Self {
        self.error = value.into_value();
        self
    }

    /// Registers the on pause handler.
    #[must_use]
    pub fn on_pause(mut self, handler: impl Fn(u32, CancelResponse) + 'static) -> Self {
        self.on_pause = Some(Rc::new(handler));
        self
    }

    /// Registers the on downgrade handler.
    #[must_use]
    pub fn on_downgrade(mut self, handler: impl Fn(CancelResponse) + 'static) -> Self {
        self.on_downgrade = Some(Rc::new(handler));
        self
    }

    /// Registers the on cancel handler.
    #[must_use]
    pub fn on_cancel(mut self, handler: impl Fn(CancelResponse) + 'static) -> Self {
        self.on_cancel = Some(Rc::new(handler));
        self
    }

    /// Registers the on resume handler.
    #[must_use]
    pub fn on_resume(mut self, handler: impl Fn() + 'static) -> Self {
        self.on_resume = Some(Rc::new(handler));
        self
    }

    /// Registers the on close handler.
    #[must_use]
    pub fn on_close(mut self, handler: impl Fn() + 'static) -> Self {
        self.on_close = Some(Rc::new(handler));
        self
    }
}

/// Mounts cancel flow.
#[must_use]
pub fn cancel_flow(props: CancelFlowProps) -> Element {
    once::component(move || {
        let words = provide_billing_text(props.labels, props.locale);
        let plan = Computed::new(move || crate::read(&props.plan));
        let ends_at = Computed::new(move || crate::read(&props.ends_at));
        let reasons = Computed::new(move || crate::read(&props.reasons));
        let keeps = Computed::new(move || crate::read(&props.keeps));
        let loses = Computed::new(move || crate::read(&props.loses));
        let pause_months = Computed::new(move || crate::read(&props.pause_months));
        let downgrade = Computed::new(move || crate::read(&props.downgrade));
        let status = Computed::new(move || crate::read(&props.status));
        let error = Computed::new(move || crate::read(&props.error));
        let on_pause = props.on_pause;
        let on_downgrade = props.on_downgrade;
        let on_cancel = props.on_cancel;
        let on_resume = props.on_resume;
        let on_close = props.on_close;
        let stage = Signal::new(CancelStage::Reason);
        let reason = Signal::new(None::<String>);
        let detail = TextField::new(String::new());
        let reasons_radio = radio_group(
            move || reason.get(),
            move |id| {
                if reason.get_untracked().as_ref() != Some(&id) {
                    detail.set_text(String::new());
                    reason.set(Some(id));
                }
            },
        );
        let pause_length = Signal::new(None::<u32>);
        let pause_radio = radio_group(move || pause_length.get(), move |months| pause_length.set(Some(months)));
        let selected =
            move || reasons.with(|all| all.iter().find(|row| Some(&row.id) == reason.get().as_ref()).cloned());
        let response = move || {
            let selected = selected();
            CancelResponse {
                detail: if selected.as_ref().is_some_and(|reason| reason.ask.is_some()) {
                    detail.text()
                } else {
                    String::new()
                },
                reason: selected.map(|item| item.id),
            }
        };
        let offer = move || match selected().map_or(CancelOffer::None, |reason| reason.offer) {
            CancelOffer::Pause if !pause_months.with(Vec::is_empty) => CancelOffer::Pause,
            CancelOffer::Downgrade if downgrade.get().is_some() => CancelOffer::Downgrade,
            _ => CancelOffer::None,
        };
        let pending = crate::evals::scores_parts::OnePress::new(move || status.get());
        let idle = move || status.get() != BillingStatus::Processing && !pending.held();
        let heading = gui::FocusHandle::new();
        let _focus_stage = gui::watch(move || stage.get(), move |_, _| heading.focus());
        card("cancel-flow")
            .child(
                div().focusable().tab_stop(false).track_focus(heading).child(
                    reading(move || words.message("Cancel {0}", &[("0", plan.get())]))
                        .text_size(20.0)
                        .font_weight(600),
                ),
            )
            .child(show(
                move || status.get() == BillingStatus::Failed,
                move || reading(move || error.get()).role(Role::Alert),
            ))
            .child(show(
                move || status.get() == BillingStatus::Success,
                move || {
                    div().child(status_line(|| "Subscription updated".to_owned())).child(
                        on_resume
                            .is_some()
                            .then(|| action("cancel-flow-resume", "Undo", on_resume.clone(), || true)),
                    )
                },
            ))
            .child(show(
                move || status.get() != BillingStatus::Success,
                move || {
                    let pause = on_pause.clone();
                    let downgrade_action = on_downgrade.clone();
                    let cancel = on_cancel.clone();
                    div().child(dynamic_view(
                        move || stage.get(),
                        move |stage_value| match stage_value {
                            CancelStage::Reason => {
                                crate::observability::parts::col(6.0)
                                    .animation(crate::motion::enter(0.2))
                                    .child(reading(|| "Why are you leaving? (Optional)".to_owned()))
                                    .child(
                                        reasons_radio
                                            .root(div(), None, false)
                                            .aria_label(Some(words.label("Cancellation reasons")))
                                            .child(billing_rows(
                                                move || ordered_ids(reasons.get().into_iter().map(|reason| reason.id)),
                                                move |id| {
                                                    let row_id = id.clone();
                                                    let label_id = id.clone();
                                                    radio_item(
                                                        reasons_radio,
                                                        shadcn::button(
                                                            move || {
                                                                if reason.get().as_ref() == Some(&row_id) {
                                                                    shadcn::ButtonVariant::Default
                                                                } else {
                                                                    shadcn::ButtonVariant::Outline
                                                                }
                                                            },
                                                            shadcn::ButtonSize::Sm,
                                                        )
                                                        .child(reading(move || {
                                                            reasons.with(|items| {
                                                                items
                                                                    .iter()
                                                                    .find(|item| item.id == label_id)
                                                                    .map_or_else(String::new, |item| item.label.clone())
                                                            })
                                                        })),
                                                        id,
                                                        move || !idle(),
                                                    )
                                                },
                                            )),
                                    )
                                    .child(show(
                                        move || selected().is_some_and(|item| item.ask.is_some()),
                                        move || {
                                            shadcn::input().field(detail).map(move |view| {
                                                view.aria_label(move || selected().and_then(|item| item.ask))
                                            })
                                        },
                                    ))
                                    .child(action(
                                        "cancel-flow-next",
                                        "Continue",
                                        Some(Rc::new(move || {
                                            stage.set(if offer() == CancelOffer::None {
                                                CancelStage::Confirm
                                            } else {
                                                CancelStage::Offer
                                            })
                                        })),
                                        idle,
                                    ))
                            }
                            CancelStage::Offer => {
                                let pause = pause.clone();
                                let downgrade_action = downgrade_action.clone();
                                crate::observability::parts::col(6.0)
                                    .animation(crate::motion::enter(0.2))
                                    .child(show(
                                        move || offer() == CancelOffer::Pause,
                                        move || {
                                            let pause = pause.clone();
                                            pause_radio
                                                .root(div(), None, false)
                                                .aria_label(Some(words.label("Pause length")))
                                                .child(each(
                                                    move || {
                                                        pause_months
                                                            .get()
                                                            .into_iter()
                                                            .filter(|months| *months > 0)
                                                            .collect::<std::collections::BTreeSet<_>>()
                                                            .into_iter()
                                                            .collect()
                                                    },
                                                    |months: &u32| *months,
                                                    move |row| {
                                                        let months = row.key();
                                                        radio_item(
                                                            pause_radio,
                                                            shadcn::button(
                                                                shadcn::ButtonVariant::Outline,
                                                                shadcn::ButtonSize::Sm,
                                                            )
                                                            .disabled(move || !idle())
                                                            .child(reading(move || {
                                                                words.message(
                                                                    "{months} months",
                                                                    &[("months", months.to_string())],
                                                                )
                                                            })),
                                                            months,
                                                            move || !idle(),
                                                        )
                                                    },
                                                ))
                                                .child(action(
                                                    "cancel-flow-pause",
                                                    "Pause subscription",
                                                    pause.map(|callback| -> Rc<dyn Fn()> {
                                                        Rc::new(move || {
                                                            if let Some(months) = pause_length.get().filter(|months| {
                                                                *months > 0
                                                                    && pause_months
                                                                        .with(|options| options.contains(months))
                                                            }) && idle()
                                                                && pending.take()
                                                            {
                                                                callback(months, response());
                                                            }
                                                        })
                                                    }),
                                                    move || {
                                                        idle()
                                                            && pause_length.get().is_some_and(|months| {
                                                                pause_months.with(|options| options.contains(&months))
                                                            })
                                                    },
                                                ))
                                        },
                                    ))
                                    .child(show(
                                        move || offer() == CancelOffer::Downgrade,
                                        move || {
                                            let apply = downgrade_action.clone().map(|callback| -> Rc<dyn Fn()> {
                                                Rc::new(move || {
                                                    if idle() && pending.take() {
                                                        callback(response());
                                                    }
                                                })
                                            });
                                            div()
                                                .child(reading(move || {
                                                    downgrade.get().map_or_else(String::new, |info| {
                                                        words.message(
                                                            "Switch to {0} · {1}",
                                                            &[("0", info.plan.to_string()), ("1", info.price)],
                                                        )
                                                    })
                                                }))
                                                .child(action("cancel-flow-downgrade", "Switch plan", apply, idle))
                                        },
                                    ))
                                    .child(action(
                                        "cancel-flow-continue",
                                        "Continue to cancel",
                                        Some(Rc::new(move || stage.set(CancelStage::Confirm))),
                                        idle,
                                    ))
                            }
                            CancelStage::Confirm => {
                                let cancel = cancel.clone().map(|callback| -> Rc<dyn Fn()> {
                                    Rc::new(move || {
                                        if idle() && pending.take() {
                                            callback(response());
                                        }
                                    })
                                });
                                crate::observability::parts::col(6.0)
                                    .child(reading(move || {
                                        words.message("Access ends {0}", &[("0", ends_at.get())])
                                    }))
                                    .child(reading(move || {
                                        words.message("You keep: {0}", &[("0", keeps.get().join(", "))])
                                    }))
                                    .child(reading(move || {
                                        words.message("You lose: {0}", &[("0", loses.get().join(", "))])
                                    }))
                                    .child(action("cancel-flow-confirm", "Cancel subscription", cancel, idle))
                            }
                        },
                    ))
                },
            ))
            .child(
                on_close
                    .is_some()
                    .then(|| action("cancel-flow-close", "Keep my plan", on_close, idle)),
            )
    })
    .into_element()
}
