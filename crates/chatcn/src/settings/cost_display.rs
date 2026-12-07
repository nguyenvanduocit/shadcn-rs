//! Cost-display.
use gui::component::once::component;
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Computed, Element};

use super::parts::{button_label, col, heading, quiet, row, windowed};
use crate::generative_ui::parts::{minor_digits, money_with};
use gui::component::show;
/// What the cost is of.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum CostDisplayVariant {
    /// One message.
    #[default]
    Message,
    /// A whole run.
    Run,
}
/// One line of the cost's breakdown.
#[derive(Clone, Default, Debug, PartialEq)]
#[non_exhaustive]
pub struct CostLine {
    /// Its stable key.
    pub key: String,
    /// What it is for (`Input tokens`).
    pub label: String,
    /// What it cost.
    pub cost: f64,
    /// How many tokens it took.
    pub tokens: Option<u64>,
    /// How many times it happened (tool calls).
    pub count: Option<u64>,
}

impl CostLine {
    setters!(key: String, label: String, cost: f64, tokens: Option<u64>, count: Option<u64>);
}
/// Data supplied by the settings owner.
#[derive(Clone, Default, Debug, PartialEq)]
#[non_exhaustive]
pub struct CostStat {
    /// What it measures.
    pub label: String,
    /// Its value, as written.
    pub value: String,
}

impl CostStat {
    setters!(label: String, value: String);
}
/// Options and live data for cost-display.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct CostDisplayProps {
    /// The total; none sums the breakdown.
    pub cost: Option<f64>,
    /// What the cost is made of.
    pub breakdown: Vec<CostLine>,
    /// What the cost is of.
    pub variant: CostDisplayVariant,
    /// The currency's code (`USD`).
    pub currency: String,
    /// The locale amounts are written in.
    pub locale: String,
    /// The model that ran.
    pub model: Option<String>,
    /// The model's prices, as written.
    pub pricing: Option<String>,
    /// Whether the cost is still rising (a run in progress).
    pub live: bool,
    /// Further figures shown with the breakdown.
    pub stats: Vec<CostStat>,
}
impl Default for CostDisplayProps {
    fn default() -> Self {
        Self {
            cost: Default::default(),
            breakdown: Default::default(),
            variant: Default::default(),
            currency: "USD".into(),
            locale: Default::default(),
            model: Default::default(),
            pricing: Default::default(),
            live: Default::default(),
            stats: Default::default(),
        }
    }
}
impl CostDisplayProps {
    setters!(cost: Option<f64>, breakdown: Vec<CostLine>, variant: CostDisplayVariant, currency: String, locale: String, model: Option<String>, pricing: Option<String>, live: bool, stats: Vec<CostStat>);
}
/// Build the cost-display.
pub fn cost_display<M>(props: impl IntoValue<CostDisplayProps, M>) -> Element {
    let props: Value<CostDisplayProps> = props.into_value();
    component(move || {
        let data = Computed::new(move || crate::read(&props));

        let c = crate::use_chatcn();
        let total = move || {
            data.with(|p| {
                format_cost(
                    p.cost.unwrap_or_else(|| p.breakdown.iter().map(|line| line.cost).sum()),
                    &p.currency,
                    &p.locale,
                )
            })
        };
        let lines = Computed::new(move || data.with(|p| p.breakdown.clone()));
        let stats = Computed::new(move || data.with(|p| p.stats.clone()));
        col(6.0)
            .named("cost-display")
            .child(show(
                move || data.with(|p| p.variant == CostDisplayVariant::Run),
                move || {
                    col(6.0)
                        .child(heading(move || {
                            data.with(|p| {
                                if p.live {
                                    "Cost so far".into()
                                } else {
                                    "Run cost".into()
                                }
                            })
                        }))
                        .child(windowed(
                            28.0,
                            144.0,
                            stats,
                            |s| s.label.clone(),
                            move |stat| {
                                row(8.0).child(quiet(c, move || stat.with(|s| format!("{} {}", s.label, s.value))))
                            },
                        ))
                },
            ))
            .child(crate::primitives::popover::popover(
                button_label("cost-display-details", total)
                    .aria_label(move || Some(format!("{} cost breakdown", total()))),
                move |panel| {
                    panel.child(
                        col(6.0)
                            .padding(8.0)
                            .child(heading(move || {
                                data.with(|p| p.model.clone().unwrap_or_else(|| "Cost breakdown".into()))
                            }))
                            .child(windowed(
                                30.0,
                                300.0,
                                lines,
                                |l| l.key.clone(),
                                move |line| {
                                    row(12.0)
                                        .child(heading(move || line.with(|l| l.label.clone())))
                                        .child(quiet(c, move || {
                                            line.with(|l| {
                                                l.tokens
                                                    .map(|v| format!("{v} tokens"))
                                                    .or_else(|| l.count.map(|v| format!("{v} calls")))
                                                    .unwrap_or_default()
                                            })
                                        }))
                                        .child(quiet(c, move || {
                                            data.with(|p| line.with(|l| format_cost(l.cost, &p.currency, &p.locale)))
                                        }))
                                },
                            ))
                            .child(heading(move || format!("Total {}", total())))
                            .child(quiet(c, move || data.with(|p| p.pricing.clone().unwrap_or_default()))),
                    )
                },
            ))
    })
    .into_element()
}

/// Format the amount with enough digits to distinguish small message costs.
#[must_use]
pub fn format_cost(cost: f64, currency: &str, locale: &str) -> String {
    if !cost.is_finite() {
        return "Unknown cost".into();
    }
    let absolute = cost.abs();
    let small = |v| money_with(cost, currency, v);
    let amount = if absolute > 0.0 && absolute < 0.0001 {
        format!(
            "{}{}",
            if cost.is_sign_negative() { "−" } else { "" },
            format_args!("<{}", money_with(0.0001, currency, 4))
        )
    } else if absolute < 0.001 && absolute > 0.0 {
        small(5)
    } else if absolute < 0.01 && absolute > 0.0 {
        small(4)
    } else if absolute < 0.1 && absolute > 0.0 {
        small(3)
    } else {
        small(minor_digits(currency))
    };
    if crate::observability::parts::comma_locale(locale) {
        amount
            .replace([',', '.'], "\u{1f}")
            .chars()
            .zip(amount.chars())
            .map(|(a, b)| {
                if a == '\u{1f}' {
                    if b == '.' { ',' } else { '.' }
                } else {
                    a
                }
            })
            .collect()
    } else {
        amount
    }
}
