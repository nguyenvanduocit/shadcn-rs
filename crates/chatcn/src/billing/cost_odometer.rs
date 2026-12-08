//! Cost odometer.

use super::capability_card::{
    BillingLabels, BillingLocale, billing_rows, card, meter, ordered_ids, provide_billing_text, reading, status_line,
};
use gui::component::{once, show};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Computed, Element, Role, Signal, div};
/// State of the operation whose cost is tracked.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CostStatus {
    /// The operation is running.
    #[default]
    Running,
    /// The operation is idle.
    Idle,
    /// The operation completed.
    Done,
    /// The operation was stopped.
    Stopped,
}
/// Display size of the cost odometer.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CostSize {
    /// Use the standard odometer layout.
    #[default]
    Default,
    /// Use the compact odometer layout.
    Compact,
}
/// An individual charge shown in the cost breakdown.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CostCharge {
    /// Charge identifier.
    pub id: String,
    /// Label shown for the charge.
    pub label: String,
    /// Additional information about the charge.
    pub detail: String,
    /// Charge amount in the odometer’s currency.
    pub amount: f64,
}

/// Inputs and application actions for cost odometer.
#[non_exhaustive]
#[derive(Clone)]
pub struct CostOdometerProps {
    labels: BillingLabels,
    locale: BillingLocale,
    value: Value<f64>,
    cap: Value<Option<f64>>,
    status: Value<CostStatus>,
    currency: Value<String>,
    digits: Value<usize>,
    warn_at: Value<f64>,
    size: Value<CostSize>,
    charges: Value<Vec<CostCharge>>,
    max: Value<usize>,
}

impl Default for CostOdometerProps {
    fn default() -> Self {
        Self {
            labels: BillingLabels::default(),
            locale: BillingLocale::default(),
            value: Value::Fixed(0.0),
            cap: Value::Fixed(None),
            status: Value::Fixed(CostStatus::Running),
            currency: Value::Fixed("USD".to_owned()),
            digits: Value::Fixed(4),
            warn_at: Value::Fixed(0.8),
            size: Value::Fixed(CostSize::Default),
            charges: Value::Fixed(Vec::new()),
            max: Value::Fixed(6),
        }
    }
}

impl CostOdometerProps {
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

    /// Sets the value.
    #[must_use]
    pub fn value<M>(mut self, value: impl IntoValue<f64, M>) -> Self {
        self.value = value.into_value();
        self
    }

    /// Sets the cap.
    #[must_use]
    pub fn cap<M>(mut self, value: impl IntoValue<Option<f64>, M>) -> Self {
        self.cap = value.into_value();
        self
    }

    /// Sets the status.
    #[must_use]
    pub fn status<M>(mut self, value: impl IntoValue<CostStatus, M>) -> Self {
        self.status = value.into_value();
        self
    }

    /// Sets the currency.
    #[must_use]
    pub fn currency<M>(mut self, value: impl IntoValue<String, M>) -> Self {
        self.currency = value.into_value();
        self
    }

    /// Sets the digits.
    #[must_use]
    pub fn digits<M>(mut self, value: impl IntoValue<usize, M>) -> Self {
        self.digits = value.into_value();
        self
    }

    /// Sets the warn at.
    #[must_use]
    pub fn warn_at<M>(mut self, value: impl IntoValue<f64, M>) -> Self {
        self.warn_at = value.into_value();
        self
    }

    /// Sets the size.
    #[must_use]
    pub fn size<M>(mut self, value: impl IntoValue<CostSize, M>) -> Self {
        self.size = value.into_value();
        self
    }

    /// Sets the charges.
    #[must_use]
    pub fn charges<M>(mut self, value: impl IntoValue<Vec<CostCharge>, M>) -> Self {
        self.charges = value.into_value();
        self
    }

    /// Sets the max.
    #[must_use]
    pub fn max<M>(mut self, value: impl IntoValue<usize, M>) -> Self {
        self.max = value.into_value();
        self
    }
}

/// Mounts cost odometer.
#[must_use]
pub fn cost_odometer(props: CostOdometerProps) -> Element {
    once::component(move || {
        let words = provide_billing_text(props.labels, props.locale);
        let value = Computed::new(move || crate::read(&props.value));
        let cap = Computed::new(move || crate::read(&props.cap));
        let status = Computed::new(move || crate::read(&props.status));
        let currency = Computed::new(move || crate::read(&props.currency));
        let digits = Computed::new(move || crate::read(&props.digits));
        let warn_at = Computed::new(move || crate::read(&props.warn_at));
        let size = Computed::new(move || crate::read(&props.size));
        let charges = Computed::new(move || crate::read(&props.charges));
        let max = Computed::new(move || crate::read(&props.max));
        let share = move || {
            cap.get()
                .filter(|cap| cap.is_finite() && *cap > 0.0)
                .map(|cap| value.get() / cap)
        };
        let money = move |amount: f64| {
            let digits = digits.get().min(12);
            if amount.is_finite() {
                format!("{} {amount:.digits$}", currency.get())
            } else {
                "Cost unavailable".to_owned()
            }
        };
        card("cost-odometer")
            .child(
                crate::observability::parts::row(8.0)
                    .aria_label(move || Some(money(value.get())))
                    .child(
                        show(
                            move || status.get() == CostStatus::Running,
                            move || crate::commerce::parts::rolling("cost-odometer-value", move || money(value.get())),
                        )
                        .or_else(move || reading(move || money(value.get())).tabular_nums(true)),
                    )
                    .child(status_line(move || {
                        match status.get() {
                            CostStatus::Idle => "Idle",
                            CostStatus::Running => "Running",
                            CostStatus::Done => "Complete",
                            CostStatus::Stopped => "Stopped",
                        }
                        .to_owned()
                    })),
            )
            .child(show(
                move || share().is_some(),
                move || {
                    meter(share)
                        .role(Role::Meter)
                        .aria_label(Some(words.label("Spend against cap")))
                        .aria_value(move || {
                            words.message(
                                "{0} of {1} spent",
                                &[("0", money(value.get())), ("1", money(cap.get().unwrap_or_default()))],
                            )
                        })
                },
            ))
            .child(show(
                move || share().is_some_and(|share| share >= warn_at.get()),
                move || {
                    status_line(move || {
                        if share().is_some_and(|share| share >= 1.0) {
                            "Spend cap reached"
                        } else {
                            "Approaching spend cap"
                        }
                        .to_owned()
                    })
                },
            ))
            .child(show(
                move || size.get() == CostSize::Default && !charges.with(Vec::is_empty),
                move || charge_rows(charges, max, money, words),
            ))
    })
    .into_element()
}

/// Displays the run's charges separately from its live odometer.
#[must_use]
pub fn cost_breakdown(props: CostOdometerProps) -> Element {
    once::component(move || {
        let words = provide_billing_text(props.labels, props.locale);
        let charges = Computed::new(move || crate::read(&props.charges));
        let max = Computed::new(move || crate::read(&props.max));
        let currency = Computed::new(move || crate::read(&props.currency));
        card("cost-breakdown").child(charge_rows(
            charges,
            max,
            move |amount| {
                if amount.is_finite() {
                    words.money(amount, &currency.get())
                } else {
                    "Cost unavailable".to_owned()
                }
            },
            words,
        ))
    })
    .into_element()
}

fn charge_rows(
    charges: Computed<Vec<CostCharge>>,
    max: Computed<usize>,
    money: impl Fn(f64) -> String + Copy + 'static,
    words: super::capability_card::BillingText,
) -> gui::Div {
    let expanded = Signal::new(false);
    let entries = Computed::new(move || {
        charges.with(|all| {
            ordered_ids(
                all.iter()
                    .skip(if expanded.get() {
                        0
                    } else {
                        all.len().saturating_sub(max.get())
                    })
                    .map(|charge| charge.id.clone()),
            )
        })
    });

    div()
        .child(billing_rows(
            move || entries.get(),
            move |id| {
                reading(move || {
                    charges.with(|all| {
                        all.iter()
                            .find(|charge| charge.id == id)
                            .map_or_else(String::new, |charge| {
                                words.message(
                                    "{0} · {1} · {2}",
                                    &[
                                        ("0", charge.label.to_string()),
                                        ("1", money(charge.amount)),
                                        ("2", charge.detail.to_string()),
                                    ],
                                )
                            })
                    })
                })
            },
        ))
        .child(show(
            move || charges.with(Vec::len) > max.get(),
            move || {
                shadcn::button(shadcn::ButtonVariant::Ghost, shadcn::ButtonSize::Sm)
                    .named("cost-odometer-expand")
                    .on_click(move |_| expanded.set(!expanded.get_untracked()))
                    .child(reading(move || {
                        if expanded.get() {
                            "Show fewer"
                        } else {
                            "Show older charges"
                        }
                        .to_owned()
                    }))
            },
        ))
}
