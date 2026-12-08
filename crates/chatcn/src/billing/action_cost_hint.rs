//! Action cost hint.

use super::capability_card::{BillingLabels, BillingLocale, card, provide_billing_text, reading, status_line};
use gui::component::{once, show};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Computed, Element, Icon, Role, div, icon};
use shadcn::{ButtonSize, ButtonVariant, button, tooltip};
use std::rc::Rc;
/// One entry in the action’s credit cost breakdown.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ActionCostLine {
    /// Label for this cost entry.
    pub label: String,
    /// Credits attributed to this entry.
    pub credits: f64,
}

/// Inputs and application actions for action cost hint.
#[non_exhaustive]
#[derive(Clone)]
pub struct ActionCostHintProps {
    labels: BillingLabels,
    locale: BillingLocale,
    children: Value<String>,
    icon: Option<Icon>,
    variant: Value<ButtonVariant>,
    size: ButtonSize,
    cost: Value<f64>,
    balance: Value<Option<f64>>,
    estimate: Value<bool>,
    breakdown: Value<Vec<ActionCostLine>>,
    unit: Value<String>,
    top_up_label: Value<String>,
    on_action: Option<Rc<dyn Fn()>>,
    on_top_up: Option<Rc<dyn Fn()>>,
}

impl Default for ActionCostHintProps {
    fn default() -> Self {
        Self {
            labels: BillingLabels::default(),
            locale: BillingLocale::default(),
            children: Value::Fixed("Generate".to_owned()),
            icon: None,
            variant: Value::Fixed(ButtonVariant::Default),
            size: ButtonSize::Default,
            cost: Value::Fixed(0.0),
            balance: Value::Fixed(None),
            estimate: Value::Fixed(false),
            breakdown: Value::Fixed(Vec::new()),
            unit: Value::Fixed("credits".to_owned()),
            top_up_label: Value::Fixed("Top up".to_owned()),
            on_action: None,
            on_top_up: None,
        }
    }
}

impl ActionCostHintProps {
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

    /// Adds an action glyph.
    #[must_use]
    pub fn icon(mut self, icon: Icon) -> Self {
        self.icon = Some(icon);
        self
    }

    /// Sets the button appearance.
    #[must_use]
    pub fn variant<M>(mut self, variant: impl IntoValue<ButtonVariant, M>) -> Self {
        self.variant = variant.into_value();
        self
    }

    /// Sets the button dimensions.
    #[must_use]
    pub fn size(mut self, size: ButtonSize) -> Self {
        self.size = size;
        self
    }

    /// Sets the children.
    #[must_use]
    pub fn children<M>(mut self, value: impl IntoValue<String, M>) -> Self {
        self.children = value.into_value();
        self
    }

    /// Sets the cost.
    #[must_use]
    pub fn cost<M>(mut self, value: impl IntoValue<f64, M>) -> Self {
        self.cost = value.into_value();
        self
    }

    /// Sets the balance.
    #[must_use]
    pub fn balance<M>(mut self, value: impl IntoValue<Option<f64>, M>) -> Self {
        self.balance = value.into_value();
        self
    }

    /// Sets the estimate.
    #[must_use]
    pub fn estimate<M>(mut self, value: impl IntoValue<bool, M>) -> Self {
        self.estimate = value.into_value();
        self
    }

    /// Sets the breakdown.
    #[must_use]
    pub fn breakdown<M>(mut self, value: impl IntoValue<Vec<ActionCostLine>, M>) -> Self {
        self.breakdown = value.into_value();
        self
    }

    /// Sets the unit.
    #[must_use]
    pub fn unit<M>(mut self, value: impl IntoValue<String, M>) -> Self {
        self.unit = value.into_value();
        self
    }

    /// Sets the top up label.
    #[must_use]
    pub fn top_up_label<M>(mut self, value: impl IntoValue<String, M>) -> Self {
        self.top_up_label = value.into_value();
        self
    }

    /// Registers the on action handler.
    #[must_use]
    pub fn on_action(mut self, handler: impl Fn() + 'static) -> Self {
        self.on_action = Some(Rc::new(handler));
        self
    }

    /// Registers the on top up handler.
    #[must_use]
    pub fn on_top_up(mut self, handler: impl Fn() + 'static) -> Self {
        self.on_top_up = Some(Rc::new(handler));
        self
    }
}

/// Mounts an action and its credit readout.
#[must_use]
pub fn action_cost_hint(props: ActionCostHintProps) -> Element {
    once::component(move || {
        let words = provide_billing_text(props.labels, props.locale);
        let children = Computed::new(move || crate::read(&props.children));
        let cost = Computed::new(move || crate::read(&props.cost));
        let balance = Computed::new(move || crate::read(&props.balance));
        let estimate = Computed::new(move || crate::read(&props.estimate));
        let breakdown = Computed::new(move || crate::read(&props.breakdown));
        let unit = Computed::new(move || crate::read(&props.unit));
        let variant = Computed::new(move || crate::read(&props.variant));
        let top_up_label = Computed::new(move || crate::read(&props.top_up_label));
        let on_action = props.on_action;
        let on_top_up = props.on_top_up;
        let can_top_up = on_top_up.is_some();
        let invalid = move || !cost.get().is_finite() || cost.get() < 0.0;
        let shortfall = move || {
            balance
                .get()
                .filter(|balance| balance.is_finite() && !invalid() && *balance < cost.get())
                .map(|balance| cost.get() - balance)
        };
        let blocked =
            move || invalid() || shortfall().is_some() || balance.get().is_some_and(|amount| !amount.is_finite());
        let unavailable = move || {
            shortfall().map_or_else(
                || "Cost unavailable".to_owned(),
                |short| {
                    words.message(
                        "{short} more {0} needed",
                        &[("short", words.decimal(short)), ("0", unit.get())],
                    )
                },
            )
        };
        let price = move || {
            if invalid() {
                "—".to_owned()
            } else {
                format!("{}{}", if estimate.get() { "~" } else { "" }, words.decimal(cost.get()))
            }
        };
        let details = move || {
            let mut rows = breakdown.with(|rows| {
                rows.iter()
                    .map(|row| format!("{}: {} {}", row.label, row.credits, unit.get()))
                    .collect::<Vec<_>>()
            });
            if blocked() {
                rows.push(unavailable());
            } else if let Some(amount) = balance.get() {
                rows.push(words.message(
                    "Balance after: {0} {1}",
                    &[("0", format!("{}", amount - cost.get())), ("1", unit.get())],
                ));
            }
            rows.join(" · ")
        };
        let guard = crate::evals::scores_parts::OnePress::new(blocked);
        let run = on_action.is_some();
        let control = button(move || variant.get(), props.size)
            .into_div()
            .named("action-cost-hint-action")
            .unavailable(move || blocked() || !run)
            .aria_label(move || {
                Some(words.message(
                    "{0} · {1} {2} {3}",
                    &[
                        ("0", children.get()),
                        ("1", (if estimate.get() { "about" } else { "costs" }).to_string()),
                        ("2", price().trim_start_matches('~').to_string()),
                        ("3", unit.get()),
                    ],
                ))
            })
            .aria_description(details)
            .on_click(move |_| {
                if !blocked()
                    && let Some(handler) = &on_action
                {
                    guard.run(|| handler());
                }
            })
            .child(props.icon.map(|glyph| icon(glyph).aria_hidden(true).size(16.0)))
            .child(reading(move || children.get()))
            .child(crate::commerce::parts::rolling("action-cost-hint-cost", price))
            .child(reading(move || unit.get()));
        card("action-cost-hint")
            .child(
                tooltip(control, card("action-cost-hint-breakdown").child(reading(details)))
                    .enabled_when(move || !details().is_empty())
                    .delay_duration(std::time::Duration::from_millis(125)),
            )
            .child(show(blocked, move || {
                div()
                    .role(Role::Alert)
                    .child(icon(Icon::TriangleAlert).aria_hidden(true).size(14.0))
                    .child(status_line(unavailable))
            }))
            .child(show(
                move || shortfall().is_some() && can_top_up,
                move || {
                    let on_top_up = on_top_up.clone();
                    button(ButtonVariant::Outline, ButtonSize::Sm)
                        .named("action-cost-hint-top-up")
                        .on_click(move |_| {
                            if let Some(handler) = &on_top_up {
                                handler();
                            }
                        })
                        .child(reading(move || top_up_label.get()))
                },
            ))
    })
    .into_element()
}
