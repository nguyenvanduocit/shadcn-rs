//! Mobile paywall.

use super::capability_card::{
    BillingLabels, BillingLocale, action, billing_error, billing_rows, card, choice_card, muted, ordered_ids,
    provide_billing_text, radio_dot, radio_group, radio_item, reading, status_line,
};
use gui::component::{once, show};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Computed, Element, Signal, div};
use std::rc::Rc;
/// Status of a billing operation.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BillingStatus {
    /// No billing operation is in progress.
    #[default]
    Idle,
    /// The billing operation is in progress.
    Processing,
    /// The billing operation failed.
    Failed,
    /// The billing operation succeeded.
    Success,
}
/// A benefit listed on the mobile paywall.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PaywallFeature {
    /// Heading shown for the benefit.
    pub title: String,
    /// Description of the benefit.
    pub detail: String,
    /// Optional icon shown alongside the benefit.
    pub icon: Option<gui::Icon>,
}
/// A purchase option listed on the mobile paywall.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PaywallPlan {
    /// Plan identifier.
    pub id: String,
    /// Display label of the plan.
    pub label: String,
    /// Display price for the billing period.
    pub price: String,
    /// Display text for the billing period.
    pub period: String,
    /// Display text for the equivalent monthly price.
    pub per_month: String,
    /// Additional note shown for the plan.
    pub note: String,
    /// Trial length in days, if a trial is offered.
    pub trial_days: Option<u32>,
}

/// Inputs and application actions for mobile paywall.
#[non_exhaustive]
#[derive(Clone)]
pub struct MobilePaywallProps {
    labels: BillingLabels,
    locale: BillingLocale,
    plans: Value<Vec<PaywallPlan>>,
    value: Value<Option<String>>,
    default_value: String,
    status: Value<BillingStatus>,
    error: Value<String>,
    title: Value<String>,
    subtitle: Value<String>,
    mark: Option<Element>,
    features: Value<Vec<PaywallFeature>>,
    terms_href: Value<String>,
    privacy_href: Value<String>,
    now: Value<Option<std::time::SystemTime>>,
    on_value_change: Option<Rc<dyn Fn(String)>>,
    on_purchase: Option<Rc<dyn Fn(PaywallPlan)>>,
    on_restore: Option<Rc<dyn Fn()>>,
    on_close: Option<Rc<dyn Fn()>>,
    on_done: Option<Rc<dyn Fn()>>,
    on_link: Option<Rc<dyn Fn(String)>>,
}

impl Default for MobilePaywallProps {
    fn default() -> Self {
        Self {
            labels: BillingLabels::default(),
            locale: BillingLocale::default(),
            plans: Value::Fixed(Vec::new()),
            value: Value::Fixed(None),
            default_value: String::new(),
            status: Value::Fixed(BillingStatus::Idle),
            error: Value::Fixed("Please try again".to_owned()),
            title: Value::Fixed("Upgrade to Pro".to_owned()),
            subtitle: Value::Fixed("".to_owned()),
            mark: None,
            features: Value::Fixed(Vec::new()),
            terms_href: Value::Fixed("".to_owned()),
            privacy_href: Value::Fixed("".to_owned()),
            now: Value::Fixed(None),
            on_value_change: None,
            on_purchase: None,
            on_restore: None,
            on_close: None,
            on_done: None,
            on_link: None,
        }
    }
}

impl MobilePaywallProps {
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
    pub fn plans<M>(mut self, value: impl IntoValue<Vec<PaywallPlan>, M>) -> Self {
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

    /// Sets the title.
    #[must_use]
    pub fn title<M>(mut self, value: impl IntoValue<String, M>) -> Self {
        self.title = value.into_value();
        self
    }

    /// Sets the subtitle.
    #[must_use]
    pub fn subtitle<M>(mut self, value: impl IntoValue<String, M>) -> Self {
        self.subtitle = value.into_value();
        self
    }

    /// Sets the mark.
    #[must_use]
    pub fn mark(mut self, value: Option<Element>) -> Self {
        self.mark = value;
        self
    }

    /// Sets the features.
    #[must_use]
    pub fn features<M>(mut self, value: impl IntoValue<Vec<PaywallFeature>, M>) -> Self {
        self.features = value.into_value();
        self
    }

    /// Sets the terms href.
    #[must_use]
    pub fn terms_href<M>(mut self, value: impl IntoValue<String, M>) -> Self {
        self.terms_href = value.into_value();
        self
    }

    /// Sets the privacy href.
    #[must_use]
    pub fn privacy_href<M>(mut self, value: impl IntoValue<String, M>) -> Self {
        self.privacy_href = value.into_value();
        self
    }

    /// Sets the now.
    #[must_use]
    pub fn now<M>(mut self, value: impl IntoValue<Option<std::time::SystemTime>, M>) -> Self {
        self.now = value.into_value();
        self
    }

    /// Registers the on value change handler.
    #[must_use]
    pub fn on_value_change(mut self, handler: impl Fn(String) + 'static) -> Self {
        self.on_value_change = Some(Rc::new(handler));
        self
    }

    /// Registers the on purchase handler.
    #[must_use]
    pub fn on_purchase(mut self, handler: impl Fn(PaywallPlan) + 'static) -> Self {
        self.on_purchase = Some(Rc::new(handler));
        self
    }

    /// Registers the on restore handler.
    #[must_use]
    pub fn on_restore(mut self, handler: impl Fn() + 'static) -> Self {
        self.on_restore = Some(Rc::new(handler));
        self
    }

    /// Registers the on close handler.
    #[must_use]
    pub fn on_close(mut self, handler: impl Fn() + 'static) -> Self {
        self.on_close = Some(Rc::new(handler));
        self
    }

    /// Registers the on done handler.
    #[must_use]
    pub fn on_done(mut self, handler: impl Fn() + 'static) -> Self {
        self.on_done = Some(Rc::new(handler));
        self
    }

    /// Registers the on link handler.
    #[must_use]
    pub fn on_link(mut self, handler: impl Fn(String) + 'static) -> Self {
        self.on_link = Some(Rc::new(handler));
        self
    }
}

/// Mounts mobile paywall.
#[must_use]
pub fn mobile_paywall(props: MobilePaywallProps) -> Element {
    once::component(move || {
        let words = provide_billing_text(props.labels, props.locale);
        let plans = Computed::new(move || crate::read(&props.plans));
        let value = Computed::new(move || crate::read(&props.value));
        let default_value = props.default_value;
        let status = Computed::new(move || crate::read(&props.status));
        let error = Computed::new(move || crate::read(&props.error));
        let title = Computed::new(move || crate::read(&props.title));
        let subtitle = Computed::new(move || crate::read(&props.subtitle));
        let mark = props.mark;
        let features = Computed::new(move || crate::read(&props.features));
        let terms_href = Computed::new(move || crate::read(&props.terms_href));
        let privacy_href = Computed::new(move || crate::read(&props.privacy_href));
        let now = Computed::new(move || crate::read(&props.now));
        let on_value_change = props.on_value_change;
        let on_purchase = props.on_purchase;
        let on_restore = props.on_restore;
        let on_close = props.on_close;
        let on_done = props.on_done;
        let on_link = props.on_link;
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

        let paid = move || status.get() == BillingStatus::Success;
        let charge = on_purchase.is_some();
        let dated = move || {
            let plan = pick()?;
            let days = plan.trial_days.filter(|days| *days > 0)?;
            let deadline = now
                .get()
                .unwrap_or_else(gui::clock::wall_time)
                .checked_add(std::time::Duration::from_secs(u64::from(days).saturating_mul(86_400)))?;
            let since_epoch = deadline.duration_since(std::time::UNIX_EPOCH).ok()?.as_secs() / 86_400;
            let date = words.date(i64::try_from(since_epoch).ok()?)?;
            Some(words.message(
                "{days} days free · {0} on {date} · Cancel before then to avoid a charge",
                &[("days", days.to_string()), ("0", plan.price), ("date", date)],
            ))
        };
        let terms = on_link
            .clone()
            .map(|callback| -> Rc<dyn Fn()> { Rc::new(move || callback(terms_href.get())) });
        let privacy = on_link.map(|callback| -> Rc<dyn Fn()> { Rc::new(move || callback(privacy_href.get())) });
        let theme = crate::theme::use_chatcn();
        card("mobile-paywall")
            .width(pct(100.0))
            .max_width(376.0)
            .min_height(544.0)
            .padding(18.0)
            .gap(12.0)
            .child(mark)
            .child(reading(move || title.get()).text_size(22.0).font_weight(600))
            .child(muted(move || subtitle.get()))
            .child(billing_rows(
                move || features.with(|items| (0..items.len()).map(|index| index.to_string()).collect()),
                move |index| {
                    let index = index.parse::<usize>().ok();
                    let feature = Computed::new(move || {
                        features.with(|items| index.and_then(|index| items.get(index)).cloned().unwrap_or_default())
                    });
                    crate::observability::parts::row(8.0)
                        .padding_y(4.0)
                        .child(gui::component::dynamic_view(
                            move || feature.with(|item| item.icon),
                            |glyph| glyph.map(|glyph| gui::icon(glyph).size(16.0).aria_hidden(true)),
                        ))
                        .child(
                            crate::observability::parts::col(2.0)
                                .child(reading(move || feature.with(|item| item.title.clone())).font_weight(600))
                                .child(muted(move || feature.with(|item| item.detail.clone()))),
                        )
                },
            ))
            .child(
                plans_radio
                    .root(div(), None, false)
                    .aria_label(Some(words.label("Plans")))
                    .child(billing_rows(
                        move || ordered_ids(plans.get().into_iter().map(|item| item.id)),
                        move |id| {
                            let key = id.clone();
                            let data = Computed::new(move || {
                                plans
                                    .with(|items| items.iter().find(|item| item.id == key).cloned().unwrap_or_default())
                            });
                            let chosen = move || pick().is_some_and(|plan| plan.id == data.get().id);
                            radio_item(
                                plans_radio,
                                choice_card(chosen)
                                    .named("mobile-paywall-plan")
                                    .disabled(plans_disabled)
                                    .child(radio_dot(chosen))
                                    .child(
                                        crate::observability::parts::col(3.0)
                                            .flex_grow(1.0)
                                            .child(
                                                reading(move || data.with(|item| item.label.clone())).font_weight(600),
                                            )
                                            .child(muted(move || {
                                                data.with(|item| {
                                                    words.message(
                                                        "{price} {period}",
                                                        &[
                                                            ("price", item.price.clone()),
                                                            ("period", item.period.clone()),
                                                        ],
                                                    )
                                                })
                                            }))
                                            .child(muted(move || data.with(|item| item.note.clone()))),
                                    )
                                    .child(muted(move || data.with(|item| item.per_month.clone()))),
                                id,
                                plans_disabled,
                            )
                        },
                    )),
            )
            .child(show(
                move || dated().is_some(),
                move || {
                    crate::observability::parts::col(4.0)
                        .animation(crate::motion::enter(0.22))
                        .child(reading(|| "Today · Trial access starts".to_owned()).font_weight(600))
                        .child(reading(move || dated().unwrap_or_default()))
                },
            ))
            .child(show(
                move || dated().is_none() && pick().is_some(),
                move || {
                    reading(move || {
                        pick().map_or_else(String::new, |plan| {
                            words.message(
                                "{0} {1} · Renews automatically until you cancel",
                                &[("0", plan.price.to_string()), ("1", plan.period)],
                            )
                        })
                    })
                },
            ))
            .child(show(
                move || status.get() == BillingStatus::Failed,
                move || billing_error(move || error.get()),
            ))
            .child(show(paid, move || {
                action("mobile-paywall-done", "Done", on_done.clone(), || true)
            }))
            .child(show(
                move || !paid(),
                move || {
                    let purchase = on_purchase.clone();
                    let restore = on_restore.clone().map(|callback| -> Rc<dyn Fn()> {
                        Rc::new(move || {
                            if status.get() != BillingStatus::Processing && payment.take() {
                                callback();
                            }
                        })
                    });
                    crate::observability::parts::col(8.0)
                        .margin_top(12.0)
                        .border_top(1.0)
                        .border_color(move || theme.get().border)
                        .padding_top(10.0)
                        .child(
                            shadcn::button(shadcn::ButtonVariant::Default, shadcn::ButtonSize::Sm)
                                .into_div()
                                .named("mobile-paywall-buy")
                                .width(pct(100.0))
                                .height(36.0)
                                .radius(999.0)
                                .aria_description(move || {
                                    dated()
                                        .or_else(|| {
                                            pick().map(|plan| {
                                                words.message(
                                                    "{0} {1}. Renews automatically until you cancel.",
                                                    &[("0", plan.price.to_string()), ("1", plan.period)],
                                                )
                                            })
                                        })
                                        .unwrap_or_default()
                                })
                                .disabled(move || {
                                    !charge
                                        || payment.held()
                                        || status.get() == BillingStatus::Processing
                                        || pick().is_none()
                                })
                                .on_click(move |_| {
                                    if let (Some(plan), Some(callback)) = (pick(), &purchase)
                                        && status.get() != BillingStatus::Processing
                                        && payment.take()
                                    {
                                        callback(plan);
                                    }
                                })
                                .child(status_line(move || {
                                    if paid() {
                                        "Purchase confirmed".to_owned()
                                    } else if payment.held() || status.get() == BillingStatus::Processing {
                                        "Processing purchase…".to_owned()
                                    } else if dated().is_some() {
                                        "Start free trial".to_owned()
                                    } else {
                                        pick().map_or_else(
                                            || "Choose a plan".to_owned(),
                                            |plan| {
                                                words.message(
                                                    "Subscribe for {0} {1}",
                                                    &[("0", plan.price.to_string()), ("1", plan.period)],
                                                )
                                            },
                                        )
                                    }
                                })),
                        )
                        .child(restore.is_some().then(|| {
                            action("mobile-paywall-restore", "Restore purchase", restore, move || {
                                !payment.held() && status.get() != BillingStatus::Processing
                            })
                        }))
                },
            ))
            .child(
                on_close
                    .is_some()
                    .then(|| action("mobile-paywall-close", "Close", on_close, || true)),
            )
            .child(terms.is_some().then(|| {
                action("mobile-paywall-terms", "Terms", terms, move || {
                    !terms_href.get().is_empty()
                })
            }))
            .child(privacy.is_some().then(|| {
                action("mobile-paywall-privacy", "Privacy", privacy, move || {
                    !privacy_href.get().is_empty()
                })
            }))
    })
    .into_element()
}
