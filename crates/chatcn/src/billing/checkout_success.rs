//! Checkout success.

use super::capability_card::{
    BillingLabels, BillingLocale, action, billing_rows, card, ordered_ids, provide_billing_text, reading, status_line,
};
use gui::component::{dynamic_view, once, show};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Computed, Element, FocusHandle, Role, Signal, div, icon};
use std::rc::Rc;
use std::time::Duration;
/// Status of checkout confirmation.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CheckoutStatus {
    /// Checkout confirmation is pending.
    #[default]
    Confirming,
    /// Checkout was confirmed.
    Success,
    /// Checkout confirmation failed.
    Failed,
}
/// A feature shown as unlocked after checkout.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct UnlockedFeature {
    /// Identifier passed to the feature action.
    pub id: String,
    /// Name of the unlocked feature.
    pub title: String,
    /// Description of the unlocked feature.
    pub detail: String,
    /// Optional label for the feature action.
    pub action: Option<String>,
}

/// Options for a paid control that unlocks in place.
#[derive(Clone, Default)]
#[non_exhaustive]
pub struct UnlockableProps {
    labels: BillingLabels,
    locale: BillingLocale,
    locked: Option<Value<bool>>,
    badge: Option<Value<String>>,
    delay: Duration,
    on_locked_click: Option<Rc<dyn Fn()>>,
}

impl UnlockableProps {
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

    /// Sets whether the wrapped control is locked.
    #[must_use]
    pub fn locked<M>(mut self, value: impl IntoValue<bool, M>) -> Self {
        self.locked = Some(value.into_value());
        self
    }

    /// Sets the text of the upgrade badge.
    #[must_use]
    pub fn badge<M>(mut self, value: impl IntoValue<String, M>) -> Self {
        self.badge = Some(value.into_value());
        self
    }

    /// Delays this control's reveal after purchase.
    #[must_use]
    pub fn delay(mut self, delay: Duration) -> Self {
        self.delay = delay;
        self
    }

    /// Reports a press on the upgrade badge.
    #[must_use]
    pub fn on_locked_click(mut self, handler: impl Fn() + 'static) -> Self {
        self.on_locked_click = Some(Rc::new(handler));
        self
    }
}

/// Keeps a paid control mounted across lock and unlock.
#[must_use]
pub fn unlockable(props: UnlockableProps, child: impl IntoElement) -> Element {
    let child = child.into_element();
    once::component(move || {
        let _words = provide_billing_text(props.labels, props.locale);
        let locked = move || props.locked.as_ref().is_some_and(crate::read);
        let behind = Signal::new(gui::untrack(&locked));
        let timer = Signal::new(None::<gui::clock::TimerId>);
        let _unlock = gui::watch(
            move || (locked(), crate::motion::reduced()),
            move |(locked, reduced), _| {
                if let Some(previous) = timer.get_untracked() {
                    gui::clock::cancel(previous);
                    timer.set(None);
                }
                if *locked || *reduced || props.delay.is_zero() {
                    behind.set(*locked);
                } else {
                    timer.set(Some(gui::clock::after(props.delay, move || {
                        timer.set(None);
                        behind.set(false);
                    })));
                }
            },
        );
        let button = props.on_locked_click;
        div()
            .named("unlockable")
            .position(Position::Relative)
            .child(div().inert(behind).aria_hidden(behind).child(child))
            .child(show(
                move || behind.get(),
                move || {
                    let button = button.clone();
                    let badge = props.badge.clone();
                    div()
                        .position(Position::Absolute)
                        .right(0.0)
                        .top(0.0)
                        .exit_animation(crate::motion::exit(0.2))
                        .child(
                            shadcn::button(shadcn::ButtonVariant::Outline, shadcn::ButtonSize::Sm)
                                .named("unlockable-badge")
                                .disabled(button.is_none())
                                .on_click(move |_| {
                                    if let Some(callback) = &button {
                                        callback();
                                    }
                                })
                                .child(reading(move || {
                                    badge.as_ref().map_or_else(|| "Upgrade".to_owned(), crate::read)
                                })),
                        )
                },
            ))
    })
    .into_element()
}

/// Inputs and application actions for checkout success.
#[non_exhaustive]
#[derive(Clone)]
pub struct CheckoutSuccessProps {
    labels: BillingLabels,
    locale: BillingLocale,
    status: Value<CheckoutStatus>,
    plan: Value<String>,
    amount: Value<String>,
    card_label: Value<String>,
    next_charge: Value<String>,
    receipt_href: Value<String>,
    support_href: Value<String>,
    unlocked: Value<Vec<UnlockedFeature>>,
    stagger: Value<u64>,
    error: Value<String>,
    on_done: Option<Rc<dyn Fn()>>,
    on_retry: Option<Rc<dyn Fn()>>,
    on_receipt: Option<Rc<dyn Fn(String)>>,
    on_support: Option<Rc<dyn Fn(String)>>,
    on_feature: Option<Rc<dyn Fn(String)>>,
}

impl Default for CheckoutSuccessProps {
    fn default() -> Self {
        Self {
            labels: BillingLabels::default(),
            locale: BillingLocale::default(),
            status: Value::Fixed(CheckoutStatus::Confirming),
            plan: Value::Fixed("Pro".to_owned()),
            amount: Value::Fixed("".to_owned()),
            card_label: Value::Fixed("".to_owned()),
            next_charge: Value::Fixed("".to_owned()),
            receipt_href: Value::Fixed("".to_owned()),
            support_href: Value::Fixed("".to_owned()),
            unlocked: Value::Fixed(Vec::new()),
            stagger: Value::Fixed(140),
            error: Value::Fixed("Payment confirmation failed".to_owned()),
            on_done: None,
            on_retry: None,
            on_receipt: None,
            on_support: None,
            on_feature: None,
        }
    }
}

impl CheckoutSuccessProps {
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

    /// Sets the status.
    #[must_use]
    pub fn status<M>(mut self, value: impl IntoValue<CheckoutStatus, M>) -> Self {
        self.status = value.into_value();
        self
    }

    /// Sets the plan.
    #[must_use]
    pub fn plan<M>(mut self, value: impl IntoValue<String, M>) -> Self {
        self.plan = value.into_value();
        self
    }

    /// Sets the amount.
    #[must_use]
    pub fn amount<M>(mut self, value: impl IntoValue<String, M>) -> Self {
        self.amount = value.into_value();
        self
    }

    /// Sets the card label.
    #[must_use]
    pub fn card_label<M>(mut self, value: impl IntoValue<String, M>) -> Self {
        self.card_label = value.into_value();
        self
    }

    /// Sets the next charge.
    #[must_use]
    pub fn next_charge<M>(mut self, value: impl IntoValue<String, M>) -> Self {
        self.next_charge = value.into_value();
        self
    }

    /// Sets the receipt href.
    #[must_use]
    pub fn receipt_href<M>(mut self, value: impl IntoValue<String, M>) -> Self {
        self.receipt_href = value.into_value();
        self
    }

    /// Sets the support href.
    #[must_use]
    pub fn support_href<M>(mut self, value: impl IntoValue<String, M>) -> Self {
        self.support_href = value.into_value();
        self
    }

    /// Sets the unlocked.
    #[must_use]
    pub fn unlocked<M>(mut self, value: impl IntoValue<Vec<UnlockedFeature>, M>) -> Self {
        self.unlocked = value.into_value();
        self
    }

    /// Sets the stagger.
    #[must_use]
    pub fn stagger<M>(mut self, value: impl IntoValue<u64, M>) -> Self {
        self.stagger = value.into_value();
        self
    }

    /// Sets the error.
    #[must_use]
    pub fn error<M>(mut self, value: impl IntoValue<String, M>) -> Self {
        self.error = value.into_value();
        self
    }

    /// Registers the on done handler.
    #[must_use]
    pub fn on_done(mut self, handler: impl Fn() + 'static) -> Self {
        self.on_done = Some(Rc::new(handler));
        self
    }

    /// Registers the on retry handler.
    #[must_use]
    pub fn on_retry(mut self, handler: impl Fn() + 'static) -> Self {
        self.on_retry = Some(Rc::new(handler));
        self
    }

    /// Registers the on receipt handler.
    #[must_use]
    pub fn on_receipt(mut self, handler: impl Fn(String) + 'static) -> Self {
        self.on_receipt = Some(Rc::new(handler));
        self
    }

    /// Registers the on support handler.
    #[must_use]
    pub fn on_support(mut self, handler: impl Fn(String) + 'static) -> Self {
        self.on_support = Some(Rc::new(handler));
        self
    }

    /// Registers the on feature handler.
    #[must_use]
    pub fn on_feature(mut self, handler: impl Fn(String) + 'static) -> Self {
        self.on_feature = Some(Rc::new(handler));
        self
    }
}

/// Mounts checkout success.
#[must_use]
pub fn checkout_success(props: CheckoutSuccessProps) -> Element {
    once::component(move || {
        let words = provide_billing_text(props.labels, props.locale);
        let status = Computed::new(move || crate::read(&props.status));
        let plan = Computed::new(move || crate::read(&props.plan));
        let amount = Computed::new(move || crate::read(&props.amount));
        let card_label = Computed::new(move || crate::read(&props.card_label));
        let next_charge = Computed::new(move || crate::read(&props.next_charge));
        let receipt_href = Computed::new(move || crate::read(&props.receipt_href));
        let support_href = Computed::new(move || crate::read(&props.support_href));
        let unlocked = Computed::new(move || crate::read(&props.unlocked));
        let stagger = Computed::new(move || crate::read(&props.stagger));
        let error = Computed::new(move || crate::read(&props.error));
        let on_done = props.on_done;
        let on_retry = props.on_retry;
        let on_receipt = props.on_receipt;
        let on_support = props.on_support;
        let on_feature = props.on_feature;
        let success = on_done;
        let failed = on_retry;
        let receipt = on_receipt;
        let support = on_support;
        let feature = on_feature;
        card("checkout-success").child(dynamic_view(
            move || status.get(),
            move |state| match state {
                CheckoutStatus::Confirming => div()
                    .child(shadcn::spinner())
                    .child(status_line(|| "Confirming payment".to_owned())),
                CheckoutStatus::Failed => div()
                    .child(reading(move || error.get()).role(Role::Alert))
                    .child(action("checkout-success-retry", "Try again", failed.clone(), || true))
                    .child(show(move || !support_href.get().is_empty(), {
                        let support = support.clone();
                        move || {
                            let support = support
                                .clone()
                                .map(|callback| -> Rc<dyn Fn()> { Rc::new(move || callback(support_href.get())) });
                            action("checkout-success-support", "Contact support", support, || true)
                        }
                    })),
                CheckoutStatus::Success => {
                    let heading = FocusHandle::new();
                    gui::component::on_mounted(move || heading.focus());
                    let started = gui::clock::current_time();
                    let feature = feature.clone();
                    let receipt = receipt
                        .clone()
                        .map(|callback| -> Rc<dyn Fn()> { Rc::new(move || callback(receipt_href.get())) });
                    div()
                        .child(div().focusable().tab_stop(false).track_focus(heading).child(
                            status_line(move || words.message("{0} is ready", &[("0", plan.get())])).text_size(20.0),
                        ))
                        .child(reading(move || {
                            [amount.get(), card_label.get(), next_charge.get()]
                                .into_iter()
                                .filter(|part| !part.is_empty())
                                .collect::<Vec<_>>()
                                .join(" · ")
                        }))
                        .child(billing_rows(
                            move || ordered_ids(unlocked.get().into_iter().map(|row| row.id)),
                            move |id| {
                                let reveal_id = id.clone();
                                let delay = move || {
                                    unlocked.with(|items| {
                                        let at = items.iter().position(|item| item.id == reveal_id).unwrap_or_default();
                                        let at = u64::try_from(at).unwrap_or(u64::MAX);
                                        if crate::motion::reduced() {
                                            Duration::ZERO
                                        } else {
                                            Duration::from_millis(at.saturating_mul(stagger.get()))
                                        }
                                    })
                                };
                                let remaining = move |delay: Duration| {
                                    delay.saturating_sub(gui::clock::current_time().saturating_sub(started))
                                };
                                let initial = remaining(gui::untrack(&delay));
                                let revealed = Signal::new(initial.is_zero());
                                let start_timer =
                                    move |left: Duration| gui::clock::after(left, move || revealed.set(true));
                                let timer = Signal::new((!initial.is_zero()).then(|| start_timer(initial)));
                                let _reveal = gui::watch(delay, move |delay, _| {
                                    if let Some(previous) = timer.get_untracked() {
                                        gui::clock::cancel(previous);
                                    }
                                    let left = remaining(*delay);
                                    revealed.set(left.is_zero());
                                    timer.set((!left.is_zero()).then(|| start_timer(left)));
                                });
                                let data = Computed::new(move || {
                                    unlocked.with(|rows| {
                                        rows.iter().find(|item| item.id == id).cloned().unwrap_or_default()
                                    })
                                });
                                let feature = feature.clone();
                                div()
                                    .child(dynamic_view(
                                        move || revealed.get(),
                                        |shown| {
                                            icon(if *shown {
                                                gui::Icon::Check
                                            } else {
                                                gui::Icon::CircleDashed
                                            })
                                            .aria_hidden(true)
                                            .size(14.0)
                                        },
                                    ))
                                    .child(reading(move || data.with(|item| item.title.clone())))
                                    .child(reading(move || data.with(|item| item.detail.clone())))
                                    .child(show(
                                        move || data.with(|item| item.action.is_some()),
                                        move || {
                                            let callback = feature.clone();
                                            shadcn::button(shadcn::ButtonVariant::Ghost, shadcn::ButtonSize::Sm)
                                                .disabled(callback.is_none())
                                                .on_click(move |_| {
                                                    if let Some(callback) = &callback {
                                                        callback(data.get().id);
                                                    }
                                                })
                                                .child(reading(move || {
                                                    data.with(|item| item.action.clone().unwrap_or_default())
                                                }))
                                        },
                                    ))
                            },
                        ))
                        .child(action("checkout-success-receipt", "View receipt", receipt, move || {
                            !receipt_href.get().is_empty()
                        }))
                        .child(action("checkout-success-done", "Done", success.clone(), || true))
                }
            },
        ))
    })
    .into_element()
}
