//! Low credit banner.

use super::capability_card::{BillingLabels, BillingLocale, action, card, meter_timed, provide_billing_text, reading};
use gui::component::{once, show};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Computed, Element, Icon, Live, Role, icon};
use std::rc::Rc;
/// Layout of the low-credit warning.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LowCreditVariant {
    /// Show the warning as a banner.
    #[default]
    Banner,
    /// Show the warning inline.
    Inline,
}

/// Inputs and application actions for low credit banner.
#[non_exhaustive]
#[derive(Clone)]
pub struct LowCreditBannerProps {
    labels: BillingLabels,
    locale: BillingLocale,
    remaining: Value<f64>,
    total: Value<f64>,
    days_left: Value<Option<f64>>,
    unit: Value<String>,
    variant: Value<LowCreditVariant>,
    warn_below: Value<f64>,
    on_top_up: Option<Rc<dyn Fn()>>,
    on_auto_top_up: Option<Rc<dyn Fn()>>,
    on_dismiss: Option<Rc<dyn Fn()>>,
}

impl Default for LowCreditBannerProps {
    fn default() -> Self {
        Self {
            labels: BillingLabels::default(),
            locale: BillingLocale::default(),
            remaining: Value::Fixed(0.0),
            total: Value::Fixed(0.0),
            days_left: Value::Fixed(None),
            unit: Value::Fixed("credits".to_owned()),
            variant: Value::Fixed(LowCreditVariant::Banner),
            warn_below: Value::Fixed(3.0),
            on_top_up: None,
            on_auto_top_up: None,
            on_dismiss: None,
        }
    }
}

impl LowCreditBannerProps {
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

    /// Sets the remaining.
    #[must_use]
    pub fn remaining<M>(mut self, value: impl IntoValue<f64, M>) -> Self {
        self.remaining = value.into_value();
        self
    }

    /// Sets the total.
    #[must_use]
    pub fn total<M>(mut self, value: impl IntoValue<f64, M>) -> Self {
        self.total = value.into_value();
        self
    }

    /// Sets the days left.
    #[must_use]
    pub fn days_left<M>(mut self, value: impl IntoValue<Option<f64>, M>) -> Self {
        self.days_left = value.into_value();
        self
    }

    /// Sets the unit.
    #[must_use]
    pub fn unit<M>(mut self, value: impl IntoValue<String, M>) -> Self {
        self.unit = value.into_value();
        self
    }

    /// Sets the variant.
    #[must_use]
    pub fn variant<M>(mut self, value: impl IntoValue<LowCreditVariant, M>) -> Self {
        self.variant = value.into_value();
        self
    }

    /// Sets the warn below.
    #[must_use]
    pub fn warn_below<M>(mut self, value: impl IntoValue<f64, M>) -> Self {
        self.warn_below = value.into_value();
        self
    }

    /// Registers the on top up handler.
    #[must_use]
    pub fn on_top_up(mut self, handler: impl Fn() + 'static) -> Self {
        self.on_top_up = Some(Rc::new(handler));
        self
    }

    /// Registers the on auto top up handler.
    #[must_use]
    pub fn on_auto_top_up(mut self, handler: impl Fn() + 'static) -> Self {
        self.on_auto_top_up = Some(Rc::new(handler));
        self
    }

    /// Registers the on dismiss handler.
    #[must_use]
    pub fn on_dismiss(mut self, handler: impl Fn() + 'static) -> Self {
        self.on_dismiss = Some(Rc::new(handler));
        self
    }
}

/// Mounts low credit banner.
#[must_use]
pub fn low_credit_banner(props: LowCreditBannerProps) -> Element {
    once::component(move || {
        let words = provide_billing_text(props.labels, props.locale);
        let remaining = Computed::new(move || crate::read(&props.remaining));
        let total = Computed::new(move || crate::read(&props.total));
        let days_left = Computed::new(move || crate::read(&props.days_left));
        let unit = Computed::new(move || crate::read(&props.unit));
        let variant = Computed::new(move || crate::read(&props.variant));
        let warn_below = Computed::new(move || crate::read(&props.warn_below));
        let on_top_up = props.on_top_up;
        let on_auto_top_up = props.on_auto_top_up;
        let on_dismiss = props.on_dismiss;
        let theme = crate::theme::use_chatcn();
        let exhausted = move || remaining.get().is_finite() && remaining.get() <= 0.0;
        let inline = move || variant.get() == LowCreditVariant::Inline;
        card("low-credit-banner")
            .role(move || if exhausted() { Role::Alert } else { Role::Status })
            .aria_live(move || if exhausted() { Live::Assertive } else { Live::Polite })
            .child(
                icon(Icon::CircleAlert)
                    .aria_hidden(true)
                    .size(15.0)
                    .text_color(move || {
                        if exhausted() {
                            theme.get().status.red.fg
                        } else {
                            theme.get().status.amber.fg
                        }
                    }),
            )
            .child(
                reading(move || {
                    let amount = remaining.get();
                    if !amount.is_finite() {
                        return "Credit balance unavailable".to_owned();
                    }
                    if amount <= 0.0 {
                        return words.message("Out of {0}", &[("0", unit.get())]);
                    }
                    let balance = words.message(
                        "{amount} {0} remaining",
                        &[("amount", words.decimal(amount)), ("0", unit.get())],
                    );
                    match days_left.get().filter(|days| days.is_finite() && *days >= 0.0) {
                        Some(days) if days < 1.0 => {
                            words.message("{balance} · less than a day left", &[("balance", balance)])
                        }
                        Some(days) => words.message(
                            "{balance} · about {days} days left",
                            &[("balance", balance), ("days", words.number(days, 1))],
                        ),
                        None => balance,
                    }
                })
                .text_color(move || {
                    if remaining.get() <= 0.0 {
                        theme.get().status.red.fg
                    } else if variant.get() == LowCreditVariant::Banner
                        || days_left.get().is_some_and(|days| days < warn_below.get())
                    {
                        theme.get().status.amber.fg
                    } else {
                        theme.get().fg
                    }
                }),
            )
            .child(show(
                move || {
                    total.get().is_finite()
                        && total.get() > 0.0
                        && (!inline() || gui::environment::window_size().is_none_or(|(width, _)| width >= 480.0))
                },
                move || meter_timed(move || Some(remaining.get() / total.get()), 300.0).aria_hidden(true),
            ))
            .child(
                on_top_up
                    .is_some()
                    .then(|| action("low-credit-banner-top-up", "Top up", on_top_up, || true)),
            )
            .child(
                on_auto_top_up
                    .is_some()
                    .then(|| action("low-credit-banner-auto", "Set up auto top up", on_auto_top_up, || true)),
            )
            .child(
                on_dismiss
                    .is_some()
                    .then(|| action("low-credit-banner-dismiss", "Dismiss", on_dismiss, || true)),
            )
    })
    .into_element()
}
