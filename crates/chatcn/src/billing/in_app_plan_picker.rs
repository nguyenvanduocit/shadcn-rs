//! In-app plan picker.

use super::capability_card::{
    BillingLabels, BillingLocale, billing_error, billing_rows, card, choice_card, muted, ordered_ids,
    provide_billing_text, radio_group, radio_item, reading, status_line,
};
use super::mobile_paywall::BillingStatus;
use gui::component::{each, once, show};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Computed, Element, Signal, div};
use std::rc::Rc;
/// Billing interval for a plan selection.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PlanBilling {
    /// Bill once per year.
    #[default]
    Yearly,
    /// Bill once per month.
    Monthly,
}
/// A subscription option shown in the plan picker.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PickerPlan {
    /// Plan identifier.
    pub id: String,
    /// Display name of the plan.
    pub name: String,
    /// Short description of the plan.
    pub description: String,
    /// Price on the monthly billing interval.
    pub monthly: f64,
    /// Price on the yearly billing interval.
    pub yearly: f64,
    /// Models included with the plan.
    pub models: Vec<String>,
    /// Display text describing the usage limit.
    pub limit: String,
    /// Display text describing the plan’s speed.
    pub speed_label: String,
    /// Numeric speed rank used to compare plans.
    pub speed_level: u32,
    /// Whether the plan is recommended.
    pub recommended: bool,
}

/// Inputs and application actions for in-app plan picker.
#[non_exhaustive]
#[derive(Clone)]
pub struct InAppPlanPickerProps {
    labels: BillingLabels,
    locale: BillingLocale,
    plans: Value<Vec<PickerPlan>>,
    value: Value<Option<String>>,
    default_value: String,
    status: Value<BillingStatus>,
    error: Value<String>,
    billing: Value<Option<PlanBilling>>,
    default_billing: PlanBilling,
    current_plan_id: Value<String>,
    period_end: Value<String>,
    title: Value<String>,
    description: Value<String>,
    currency: Value<String>,
    on_value_change: Option<Rc<dyn Fn(String)>>,
    on_billing_change: Option<Rc<dyn Fn(PlanBilling)>>,
    on_confirm: Option<Rc<dyn Fn(String, PlanBilling)>>,
}

impl Default for InAppPlanPickerProps {
    fn default() -> Self {
        Self {
            labels: BillingLabels::default(),
            locale: BillingLocale::default(),
            plans: Value::Fixed(Vec::new()),
            value: Value::Fixed(None),
            default_value: String::new(),
            status: Value::Fixed(BillingStatus::Idle),
            error: Value::Fixed("Please try again".to_owned()),
            billing: Value::Fixed(None),
            default_billing: PlanBilling::Yearly,
            current_plan_id: Value::Fixed("".to_owned()),
            period_end: Value::Fixed("".to_owned()),
            title: Value::Fixed("Choose a plan".to_owned()),
            description: Value::Fixed("".to_owned()),
            currency: Value::Fixed("USD".to_owned()),
            on_value_change: None,
            on_billing_change: None,
            on_confirm: None,
        }
    }
}

impl InAppPlanPickerProps {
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

    /// Sets the plans.
    #[must_use]
    pub fn plans<M>(mut self, value: impl IntoValue<Vec<PickerPlan>, M>) -> Self {
        self.plans = value.into_value();
        self
    }

    /// Sets the value.
    #[must_use]
    pub fn value<M>(mut self, value: impl IntoValue<Option<String>, M>) -> Self {
        self.value = value.into_value();
        self
    }

    /// Sets the default value.
    #[must_use]
    pub fn default_value(mut self, value: String) -> Self {
        self.default_value = value;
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

    /// Sets the billing.
    #[must_use]
    pub fn billing<M>(mut self, value: impl IntoValue<Option<PlanBilling>, M>) -> Self {
        self.billing = value.into_value();
        self
    }

    /// Sets the default billing.
    #[must_use]
    pub fn default_billing(mut self, value: PlanBilling) -> Self {
        self.default_billing = value;
        self
    }

    /// Sets the current plan id.
    #[must_use]
    pub fn current_plan_id<M>(mut self, value: impl IntoValue<String, M>) -> Self {
        self.current_plan_id = value.into_value();
        self
    }

    /// Sets the period end.
    #[must_use]
    pub fn period_end<M>(mut self, value: impl IntoValue<String, M>) -> Self {
        self.period_end = value.into_value();
        self
    }

    /// Sets the title.
    #[must_use]
    pub fn title<M>(mut self, value: impl IntoValue<String, M>) -> Self {
        self.title = value.into_value();
        self
    }

    /// Sets the description.
    #[must_use]
    pub fn description<M>(mut self, value: impl IntoValue<String, M>) -> Self {
        self.description = value.into_value();
        self
    }

    /// Sets the currency.
    #[must_use]
    pub fn currency<M>(mut self, value: impl IntoValue<String, M>) -> Self {
        self.currency = value.into_value();
        self
    }

    /// Registers the on value change handler.
    #[must_use]
    pub fn on_value_change(mut self, handler: impl Fn(String) + 'static) -> Self {
        self.on_value_change = Some(Rc::new(handler));
        self
    }

    /// Registers the on billing change handler.
    #[must_use]
    pub fn on_billing_change(mut self, handler: impl Fn(PlanBilling) + 'static) -> Self {
        self.on_billing_change = Some(Rc::new(handler));
        self
    }

    /// Registers the on confirm handler.
    #[must_use]
    pub fn on_confirm(mut self, handler: impl Fn(String, PlanBilling) + 'static) -> Self {
        self.on_confirm = Some(Rc::new(handler));
        self
    }
}

/// Mounts in-app plan picker.
#[must_use]
pub fn in_app_plan_picker(props: InAppPlanPickerProps) -> Element {
    once::component(move || {
        let words = provide_billing_text(props.labels, props.locale);
        let plans = Computed::new(move || crate::read(&props.plans));
        let value = Computed::new(move || crate::read(&props.value));
        let default_value = props.default_value;
        let status = Computed::new(move || crate::read(&props.status));
        let error = Computed::new(move || crate::read(&props.error));
        let billing = Computed::new(move || crate::read(&props.billing));
        let default_billing = props.default_billing;
        let current_plan_id = Computed::new(move || crate::read(&props.current_plan_id));
        let period_end = Computed::new(move || crate::read(&props.period_end));
        let title = Computed::new(move || crate::read(&props.title));
        let description = Computed::new(move || crate::read(&props.description));
        let currency = Computed::new(move || crate::read(&props.currency));
        let on_value_change = props.on_value_change;
        let on_billing_change = props.on_billing_change;
        let on_confirm = props.on_confirm;
        let local = Signal::new(default_value);
        let pick = move || {
            plans.with(|plans| {
                let controlled = value.get();
                let requested = controlled.clone().unwrap_or_else(|| local.get());
                plans
                    .iter()
                    .find(|item| item.id == requested)
                    .or_else(|| {
                        if controlled.is_none() && requested.is_empty() {
                            plans.iter().find(|item| item.recommended)
                        } else {
                            None
                        }
                    })
                    .or_else(|| {
                        if controlled.is_none() && requested.is_empty() {
                            plans.first()
                        } else {
                            None
                        }
                    })
                    .cloned()
            })
        };
        let set_pick = Rc::new(move |id: String| {
            if value.get().is_none() {
                local.set(id.clone());
            }
            if let Some(callback) = &on_value_change {
                callback(id);
            }
        });
        let payment = crate::evals::scores_parts::OnePress::new(move || status.get());
        let plans_disabled = move || payment.held() || status.get() == BillingStatus::Processing;
        let plans_radio = radio_group(
            move || pick().map(|plan| plan.id),
            move |id| {
                if !plans_disabled() {
                    set_pick(id);
                }
            },
        );

        let local_billing = Signal::new(default_billing);
        let cycle = move || billing.get().unwrap_or_else(|| local_billing.get());
        let set_cycle = move |next| {
            if status.get() == BillingStatus::Processing || payment.held() || cycle() == next {
                return;
            }
            if billing.get().is_none() {
                local_billing.set(next);
            }
            if let Some(callback) = &on_billing_change {
                callback(next);
            }
        };
        let billing_radio = radio_group(move || Some(cycle()), set_cycle);
        let downgrade = move || {
            pick()
                .zip(plans.with(|items| items.iter().find(|plan| plan.id == current_plan_id.get()).cloned()))
                .filter(|(next, current)| {
                    next.id != current.id
                        && (next.monthly < current.monthly
                            || next.speed_level < current.speed_level
                            || current.models.iter().any(|model| !next.models.contains(model)))
                })
        };
        let confirm = on_confirm.is_some();

        let ids = Computed::new(move || ordered_ids(plans.get().into_iter().map(|item| item.id)));
        let wide =
            move || ids.with(Vec::len) <= 3 && gui::environment::window_size().is_some_and(|(width, _)| width >= 840.0);
        let plan_card = move |id: String| {
            let key = id.clone();
            let data = Computed::new(move || {
                plans.with(|items| items.iter().find(|item| item.id == key).cloned().unwrap_or_default())
            });
            let chosen = move || pick().is_some_and(|plan| plan.id == data.get().id);
            let price = move || {
                data.with(|item| {
                    let price = if cycle() == PlanBilling::Yearly {
                        item.yearly
                    } else {
                        item.monthly
                    };
                    if price == 0.0 {
                        "Free".to_owned()
                    } else if !price.is_finite() || price < 0.0 {
                        "Price unavailable".to_owned()
                    } else {
                        words.money(price, &currency.get())
                    }
                })
            };
            radio_item(
                plans_radio,
                choice_card(chosen)
                    .named("in-app-plan-picker-plan")
                    .min_height(196.0)
                    .align_items(Align::Start)
                    .padding(14.0)
                    .disabled(plans_disabled)
                    .child(
                        crate::observability::parts::col(4.0)
                            .child(
                                reading(move || {
                                    data.with(|item| {
                                        let tag = if item.id == current_plan_id.get() {
                                            " · Current plan"
                                        } else if item.recommended {
                                            " · Recommended"
                                        } else {
                                            ""
                                        };
                                        words.message(
                                            "{plan}{tag}",
                                            &[("plan", item.name.clone()), ("tag", words.label(tag))],
                                        )
                                    })
                                })
                                .font_weight(600),
                            )
                            .child(muted(move || data.with(|item| item.description.clone())))
                            .child(
                                div()
                                    .aria_label(move || Some(price()))
                                    .child(crate::commerce::parts::rolling("in-app-plan-picker-price", price)),
                            )
                            .child(reading(move || {
                                data.with(|item| words.message("Models · {0}", &[("0", item.models.join(", "))]))
                            }))
                            .child(reading(move || {
                                data.with(|item| words.message("Usage · {0}", &[("0", item.limit.to_string())]))
                            }))
                            .child(reading(move || {
                                data.with(|item| words.message("Speed · {0}", &[("0", item.speed_label.to_string())]))
                            })),
                    ),
                id,
                plans_disabled,
            )
        };
        card("in-app-plan-picker")
            .max_width(820.0)
            .gap(14.0)
            .child(reading(move || title.get()).text_size(22.0).font_weight(600))
            .child(reading(move || description.get()))
            .child(
                [PlanBilling::Monthly, PlanBilling::Yearly].into_iter().fold(
                    billing_radio
                        .root(
                            crate::observability::parts::row(6.0),
                            Some(gui::Axis::Horizontal),
                            false,
                        )
                        .aria_label(Some(words.label("Billing period"))),
                    |periods, period| {
                        let checked = move || cycle() == period;
                        periods.child(radio_item(
                            billing_radio,
                            shadcn::button(
                                move || {
                                    if checked() {
                                        shadcn::ButtonVariant::Default
                                    } else {
                                        shadcn::ButtonVariant::Outline
                                    }
                                },
                                shadcn::ButtonSize::Sm,
                            )
                            .named(if period == PlanBilling::Monthly {
                                "in-app-plan-picker-monthly"
                            } else {
                                "in-app-plan-picker-yearly"
                            })
                            .disabled(plans_disabled)
                            .child(gui::text(words.label(
                                if period == PlanBilling::Monthly {
                                    "Monthly"
                                } else {
                                    "Yearly"
                                },
                            ))),
                            period,
                            plans_disabled,
                        ))
                    },
                ),
            )
            .child(
                plans_radio
                    .root(div(), None, false)
                    .aria_label(Some(words.label("Plans")))
                    .child(
                        show(wide, move || {
                            div()
                                .display(Display::Grid)
                                .gap(12.0)
                                .grid_columns(move || vec![Track::Fr(1.0); ids.with(Vec::len).max(1)])
                                .child(each(move || ids.get(), Clone::clone, move |row| plan_card(row.key())))
                        })
                        .or_else(move || billing_rows(move || ids.get(), plan_card)),
                    ),
            )
            .child(show(
                move || downgrade().is_some(),
                move || {
                    status_line(move || {
                        downgrade().map_or_else(String::new, |(next, current)| {
                            let gone = current
                                .models
                                .iter()
                                .filter(|model| !next.models.contains(model))
                                .cloned()
                                .collect::<Vec<_>>();
                            let mut changes = Vec::new();
                            if !gone.is_empty() {
                                changes.push(words.message("Models removed: {0}", &[("0", gone.join(", "))]));
                            }
                            if next.speed_level < current.speed_level {
                                changes.push(
                                    words.message("Speed changes to {0}", &[("0", next.speed_label.to_string())]),
                                );
                            }
                            if next.limit != current.limit {
                                changes.push(words.message("Usage changes to {0}", &[("0", next.limit.to_string())]));
                            }
                            let date = period_end.get();
                            let date = if date.is_empty() {
                                "at the end of this period".to_owned()
                            } else {
                                words.message("on {date}", &[("date", date)])
                            };
                            words.message(
                                "Downgrade to {0} {date}. {1}",
                                &[("0", next.name), ("date", date), ("1", changes.join(" · "))],
                            )
                        })
                    })
                },
            ))
            .child(show(
                move || status.get() == BillingStatus::Failed,
                move || billing_error(move || error.get()),
            ))
            .child(
                shadcn::button(shadcn::ButtonVariant::Default, shadcn::ButtonSize::Sm)
                    .named("in-app-plan-picker-confirm")
                    .disabled(move || {
                        !confirm
                            || payment.held()
                            || status.get() == BillingStatus::Processing
                            || pick().is_none_or(|plan| {
                                plan.id == current_plan_id.get()
                                    || !(if cycle() == PlanBilling::Yearly {
                                        plan.yearly
                                    } else {
                                        plan.monthly
                                    })
                                    .is_finite()
                            })
                    })
                    .on_click(move |_| {
                        if let (Some(plan), Some(callback)) = (pick(), &on_confirm)
                            && plan.id != current_plan_id.get()
                            && status.get() != BillingStatus::Processing
                            && payment.take()
                        {
                            callback(plan.id, cycle());
                        }
                    })
                    .child(status_line(move || {
                        if status.get() == BillingStatus::Processing {
                            "Updating plan…"
                        } else {
                            "Confirm plan"
                        }
                        .to_owned()
                    })),
            )
    })
    .into_element()
}
