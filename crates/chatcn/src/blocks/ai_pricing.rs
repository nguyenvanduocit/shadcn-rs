//! Plan comparison with shared credit estimates and exact minor-unit arithmetic.
use super::chatbot::{column, row};
use crate::evals::scores_parts::OnePress;
use crate::generative_ui::{
    ComparisonAttribute, ComparisonOption, ComparisonTableProps, ComparisonValue, comparison_table,
};
use crate::{read, use_chatcn};
use gui::component::once::component;
use gui::component::{each, show};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Callback, Element, div, text, text_bound};
use gui::{Computed, Role, Signal, ValueRange};
use shadcn::{ButtonSize, ButtonVariant, button};
use shadcn::{Orientation, slider};
use std::collections::BTreeSet;

/// Component state or visual treatment.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum AiPricingBilling {
    /// Yearly.
    #[default]
    Yearly,
    /// Monthly.
    Monthly,
}
/// Prices are in the supplied currency's minor units; annual price is the annual invoice.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AiPricingPlan {
    /// Stable plan id.
    pub id: String,
    /// Plan name.
    pub name: String,
    /// Monthly invoice in minor units.
    pub monthly: u64,
    /// Annual invoice in minor units.
    pub yearly: u64,
    /// Included credits each month.
    pub credits: u64,
    /// Minor units per thousand extra credits, if overage is allowed.
    pub overage_per_1k: Option<u64>,
    /// Supported model ids. Empty means all models.
    pub models: Vec<String>,
    /// Plan benefits.
    pub features: Vec<String>,
}
/// One model and its per-run cost.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct AiPricingModel {
    /// Stable model id.
    pub id: String,
    /// Model name.
    pub name: String,
    /// Credits required for one run.
    pub credits_per_run: u64,
    /// Whether initial estimates should use this model.
    pub recommended: bool,
    /// Values keyed by comparison attribute.
    pub attributes: Vec<(String, ComparisonValue)>,
}
/// Frozen checkout selection, made from the currently displayed inputs.
#[derive(Clone, Debug, PartialEq)]
pub struct AiPricingSelection {
    /// Selected plan.
    pub plan: AiPricingPlan,
    /// Billing period.
    pub billing: AiPricingBilling,
    /// Estimated monthly runs.
    pub runs: u32,
    /// Model used by the estimate.
    pub model: AiPricingModel,
}
/// Cost of an estimate under one plan.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AiPricingQuote {
    /// Estimated monthly credits.
    pub credits: u128,
    /// Estimated monthly credits above the included limit.
    pub extra: u128,
    /// Estimated cost for the selected billing period, if purchasable.
    pub total: Option<u128>,
}
/// Exact estimate in credits and minor currency units.
pub fn ai_pricing_quote(
    plan: &AiPricingPlan,
    billing: AiPricingBilling,
    runs: u32,
    model: &AiPricingModel,
) -> AiPricingQuote {
    let credits = u128::from(runs) * u128::from(model.credits_per_run);
    let extra = credits.saturating_sub(u128::from(plan.credits));
    let base = u128::from(match billing {
        AiPricingBilling::Monthly => plan.monthly,
        AiPricingBilling::Yearly => plan.yearly,
    });
    let months = if billing == AiPricingBilling::Yearly { 12 } else { 1 };
    let supported = plan.models.is_empty() || plan.models.contains(&model.id);
    let total = if !supported {
        None
    } else if extra == 0 {
        Some(base)
    } else {
        plan.overage_per_1k
            .and_then(|rate| extra.checked_mul(u128::from(rate)))
            .map(|cost| cost.div_ceil(1000))
            .and_then(|cost| cost.checked_mul(months))
            .and_then(|cost| base.checked_add(cost))
    };
    AiPricingQuote { credits, extra, total }
}

/// Inputs and actions for this component.
#[non_exhaustive]
#[derive(Clone)]
pub struct AiPricingProps {
    /// Plans.
    pub plans: Value<Vec<AiPricingPlan>>,
    /// Models.
    pub models: Value<Vec<AiPricingModel>>,
    /// Attributes.
    pub attributes: Value<Vec<ComparisonAttribute>>,
    /// Default billing.
    pub default_billing: AiPricingBilling,
    /// Default runs.
    pub default_runs: u32,
    /// Default model.
    pub default_model: Option<String>,
    /// On select plan.
    pub on_select_plan: Option<Callback<AiPricingSelection>>,
    /// Currency.
    pub currency: Value<String>,
    /// Locale.
    pub locale: Value<String>,
}
impl Default for AiPricingProps {
    fn default() -> Self {
        Self {
            plans: Value::Fixed(Vec::new()),
            models: Value::Fixed(Vec::new()),
            attributes: Value::Fixed(Vec::new()),
            default_billing: AiPricingBilling::Yearly,
            default_runs: 1200,
            default_model: None,
            on_select_plan: None,
            currency: Value::Fixed("USD".to_owned()),
            locale: Value::Fixed("en-US".to_owned()),
        }
    }
}
impl AiPricingProps {
    setters!(default_billing: AiPricingBilling, default_runs: u32, default_model: Option<String>);
    /// Bind plans to a value or getter.
    #[must_use]
    pub fn plans<M>(mut self, value: impl IntoValue<Vec<AiPricingPlan>, M>) -> Self {
        self.plans = value.into_value();
        self
    }

    /// Bind models to a value or getter.
    #[must_use]
    pub fn models<M>(mut self, value: impl IntoValue<Vec<AiPricingModel>, M>) -> Self {
        self.models = value.into_value();
        self
    }

    /// Bind attributes to a value or getter.
    #[must_use]
    pub fn attributes<M>(mut self, value: impl IntoValue<Vec<ComparisonAttribute>, M>) -> Self {
        self.attributes = value.into_value();
        self
    }

    /// Register the select plan handler.
    #[must_use]
    pub fn on_select_plan(mut self, f: impl Fn(AiPricingSelection) + 'static) -> Self {
        self.on_select_plan = Some(Callback::from(f));
        self
    }

    /// Bind currency to a value or getter.
    #[must_use]
    pub fn currency<M>(mut self, value: impl IntoValue<String, M>) -> Self {
        self.currency = value.into_value();
        self
    }

    /// Bind locale to a value or getter.
    #[must_use]
    pub fn locale<M>(mut self, value: impl IntoValue<String, M>) -> Self {
        self.locale = value.into_value();
        self
    }
}

fn decimals(currency: &str) -> u32 {
    match currency {
        "BIF" | "CLP" | "DJF" | "GNF" | "ISK" | "JPY" | "KMF" | "KRW" | "PYG" | "RWF" | "UGX" | "UYI" | "VND"
        | "VUV" | "XAF" | "XOF" | "XPF" => 0,
        "BHD" | "IQD" | "JOD" | "KWD" | "LYD" | "OMR" | "TND" => 3,
        "CLF" | "UYW" => 4,
        _ => 2,
    }
}
fn money(minor: u128, currency: &str, locale: &str) -> String {
    let digits = decimals(currency);
    let factor = 10_u128.pow(digits);
    let sep = if locale.starts_with("de") || locale.starts_with("fr") {
        ','
    } else {
        '.'
    };
    if digits == 0 {
        format!("{currency} {}", minor / factor)
    } else {
        format!("{currency} {}{sep}{:0width$}",minor/factor,minor%factor,width:usize::try_from(digits).unwrap_or(2))
    }
}
fn options<M>(rows: Vec<M>, id: impl Fn(&M) -> &str) -> Vec<M> {
    let mut seen = BTreeSet::new();
    rows.into_iter().filter(|p| seen.insert(id(p).to_owned())).collect()
}
fn month_label(billing: AiPricingBilling) -> &'static str {
    match billing {
        AiPricingBilling::Yearly => "year",
        AiPricingBilling::Monthly => "month",
    }
}
fn meter_width(used: u128, allowed: u64) -> f32 {
    if allowed == 0 {
        return if used > 0 { 100.0 } else { 0.0 };
    }
    let hundredths = (used.saturating_mul(10_000) / u128::from(allowed)).min(10_000);
    f32::from(u16::try_from(hundredths).unwrap_or(10_000)) / 100.0
}

/// Compose the plan cards, estimate and model comparison.
pub fn ai_pricing(p: AiPricingProps) -> Element {
    component(move || {
        let c = use_chatcn();
        let billing = Signal::new(p.default_billing);
        let initial_runs = p.default_runs.min(20_000);
        let runs = Signal::new(initial_runs);
        let ratio = Signal::new(vec![f64::from(initial_runs)]);
        let _sync = gui::watch(move || runs.get(), move |runs, _| ratio.set(vec![f64::from(*runs)]));
        let model_id = Signal::new(p.default_model.clone());
        let model_items = p.models.clone();
        let plans_source = p.plans.clone();
        let models = Computed::new(move || options(read(&model_items), |m| &m.id));
        let plans = Computed::new(move || options(read(&plans_source), |p| &p.id));
        let current = Computed::new(move || {
            models.with(|all| {
                model_id
                    .get()
                    .and_then(|id| all.iter().find(|m| m.id == id).cloned())
                    .or_else(|| all.iter().find(|m| m.recommended).cloned())
                    .or_else(|| all.first().cloned())
            })
        });
        let fits = Computed::new(move || {
            let model = current.get()?;
            plans.with(|p| {
                p.iter()
                    .filter_map(|p| {
                        let quote = ai_pricing_quote(p, billing.get(), runs.get(), &model);
                        (quote.extra == 0)
                            .then_some(quote.total)
                            .flatten()
                            .map(|total| (total, p.id.clone()))
                    })
                    .min()
                    .map(|(_, id)| id)
            })
        });
        let guard = OnePress::new(|| ());
        let (columns, cards, table) = (Signal::new(1_usize), p.clone(), p.clone());
        column(20.0)
            .named("ai-pricing")
            .on_measured(move |gui::Placed { bounds: b, .. }| {
                columns.set(if b.width >= 840.0 {
                    3
                } else if b.width >= 540.0 {
                    2
                } else {
                    1
                })
            })
            .child(
                row(12.0)
                    .flex_wrap(true)
                    .justify_content(Justify::Between)
                    .child(
                        column(4.0)
                            .child(text("Plans and pricing").text_size(34.0).font_weight(600))
                            .child(
                                text("Estimate the credits your agents will use.").text_color(move || c.get().fg_muted),
                            ),
                    )
                    .child(
                        row(4.0).role(Role::Group).aria_label("Billing period").children(
                            [
                                (AiPricingBilling::Monthly, "Monthly"),
                                (AiPricingBilling::Yearly, "Yearly"),
                            ]
                            .map(|(period, word)| {
                                button(
                                    move || {
                                        if billing.get() == period {
                                            ButtonVariant::Secondary
                                        } else {
                                            ButtonVariant::Ghost
                                        }
                                    },
                                    ButtonSize::Sm,
                                )
                                .named(if period == AiPricingBilling::Monthly {
                                    "ai-pricing-monthly"
                                } else {
                                    "ai-pricing-yearly"
                                })
                                .aria_pressed(move || Some(gui::Toggled::from(billing.get() == period)))
                                .child(text(word))
                                .on_click(move |_| billing.set(period))
                            }),
                        ),
                    ),
            )
            .child(
                column(8.0)
                    .padding(12.0)
                    .border(1.0)
                    .border_color(move || c.get().border)
                    .radius(move || c.get().radius.lg)
                    .child(
                        text_bound(move || format!("{} runs a month", runs.get()))
                            .named("ai-pricing-estimate")
                            .font_weight(600),
                    )
                    .child(
                        slider(Orientation::Horizontal)
                            .model(ratio)
                            .min(0.0)
                            .max(20_000.0)
                            .step(1.0)
                            .on_change(move |n: Vec<f64>| {
                                if let Some(n) = n.first().filter(|n| n.is_finite()) {
                                    let value = n
                                        .round()
                                        .clamp(0.0, 20_000.0)
                                        .to_string()
                                        .parse::<u32>()
                                        .unwrap_or_default();
                                    runs.set(value);
                                }
                            }),
                    )
                    .child(
                        row(4.0)
                            .flex_wrap(true)
                            .role(Role::Group)
                            .aria_label("Estimate model")
                            .child(each(
                                move || models.get(),
                                |m| m.id.clone(),
                                move |m| {
                                    let active = move || current.with(|v| v.as_ref().is_some_and(|i| i.id == m.key()));
                                    button(
                                        move || {
                                            if active() {
                                                ButtonVariant::Secondary
                                            } else {
                                                ButtonVariant::Ghost
                                            }
                                        },
                                        ButtonSize::Sm,
                                    )
                                    .aria_pressed(move || Some(gui::Toggled::from(active())))
                                    .child(text_bound(move || m.with_item(|v| v.name.clone())))
                                    .on_click(move |_| model_id.set(Some(m.key())))
                                },
                            )),
                    ),
            )
            .child(row(8.0).align_items(Align::Stretch).flex_wrap(true).child(each(
                move || plans.get(),
                |p| p.id.clone(),
                move |plan| {
                    let card = cards.clone();
                    let quote = Computed::new(move || {
                        current.with(|model| {
                            model
                                .as_ref()
                                .map(|model| plan.with_item(|p| ai_pricing_quote(p, billing.get(), runs.get(), model)))
                                .unwrap_or_default()
                        })
                    });
                    let best = move || fits.get().as_ref() == Some(&plan.key());
                    let allowed = move || plan.with_item(|p| p.credits);
                    let facts = card.clone();
                    let offer = card.clone();
                    let on_select = card.on_select_plan.clone();
                    column(10.0)
                        .named("ai-pricing-plan")
                        .width(move || {
                            pct(match columns.get() {
                                3 => 32.0,
                                2 => 48.0,
                                _ => 100.0,
                            })
                        })
                        .padding(16.0)
                        .background(move || Some(c.get().card))
                        .radius(move || c.get().radius.xl)
                        .border(1.0)
                        .border_color(move || if best() { c.get().accent } else { c.get().border })
                        .child(
                            row(8.0)
                                .child(
                                    text_bound(move || plan.with_item(|p| p.name.clone()))
                                        .font_weight(600)
                                        .flex_grow(1.0),
                                )
                                .child(show(best, || text("Best fit").named("ai-pricing-best").text_size(11.0))),
                        )
                        .child(
                            text_bound(move || {
                                plan.with_item(|p| {
                                    let b = billing.get();
                                    let base = if b == AiPricingBilling::Yearly {
                                        p.yearly
                                    } else {
                                        p.monthly
                                    };
                                    format!(
                                        "{} / {}",
                                        money(u128::from(base), &read(&facts.currency), &read(&facts.locale)),
                                        month_label(b)
                                    )
                                })
                            })
                            .text_size(25.0)
                            .font_weight(600),
                        )
                        .child(text_bound(move || format!("{} credits a month", allowed())).text_size(12.0))
                        .child(
                            column(4.0)
                                .role(Role::Meter)
                                .aria_label("Monthly credits")
                                .aria_value_range(move || {
                                    let q = quote.get();
                                    ValueRange::default()
                                        .min(0.0)
                                        .max(100.0)
                                        .now(Some(f64::from(meter_width(q.credits, allowed()))))
                                        .text(Some(format!("{} of {} credits", q.credits, allowed())))
                                })
                                .child(
                                    div()
                                        .height(5.0)
                                        .radius(999.0)
                                        .overflow(Overflow::Hidden)
                                        .background(move || Some(c.get().inset))
                                        .child(
                                            div()
                                                .height(5.0)
                                                .width(move || pct(meter_width(quote.get().credits, allowed())))
                                                .background(move || {
                                                    Some(if quote.get().extra > 0 {
                                                        c.get().status.amber.fg
                                                    } else {
                                                        c.get().accent
                                                    })
                                                }),
                                        ),
                                )
                                .child(
                                    text_bound(move || {
                                        let q = quote.get();
                                        if q.extra == 0 && q.total.is_some() {
                                            format!("{} of {} credits", q.credits, allowed())
                                        } else if let Some(total) = q.total {
                                            format!(
                                                "{} extra credits · estimated {} / {}",
                                                q.extra,
                                                money(total, &read(&offer.currency), &read(&offer.locale)),
                                                month_label(billing.get())
                                            )
                                        } else if q.extra > 0 {
                                            "Limit reached".into()
                                        } else {
                                            "Model unavailable on this plan".into()
                                        }
                                    })
                                    .text_size(12.0)
                                    .text_color(move || c.get().fg_muted),
                                ),
                        )
                        .child(column(4.0).role(Role::List).child(each(
                            move || plan.with_item(|p| p.features.iter().cloned().enumerate().collect()),
                            |f| f.0,
                            move |f| {
                                text_bound(move || f.with_item(|v| v.1.clone()))
                                    .role(Role::ListItem)
                                    .text_size(13.0)
                            },
                        )))
                        .when_some(on_select, |d, f| {
                            d.child(
                                button(ButtonVariant::Outline, ButtonSize::Sm)
                                    .named("ai-pricing-select")
                                    .disabled(move || quote.get().total.is_none())
                                    .child(text("Choose plan"))
                                    .on_click(move |_| {
                                        guard.run(|| {
                                            if quote.get_untracked().total.is_some() {
                                                if let Some(model) = current.get_untracked() {
                                                    f.call(AiPricingSelection {
                                                        plan: plan.item_untracked(),
                                                        billing: billing.get_untracked(),
                                                        runs: runs.get_untracked(),
                                                        model,
                                                    });
                                                }
                                            }
                                        })
                                    }),
                            )
                        })
                },
            )))
            .child(show(move || plans.with(Vec::is_empty), || text("No plans available")))
            .child(show(
                move || models.with(|v| !v.is_empty()),
                move || {
                    let table = table.clone();
                    comparison_table(move || {
                        let options = models.with(|models| {
                            models
                                .iter()
                                .map(|m| {
                                    let mut option = ComparisonOption::new(m.id.clone(), m.name.clone());
                                    for (key, value) in &m.attributes {
                                        option = option.value(key.clone(), value.clone());
                                    }
                                    option
                                })
                                .collect()
                        });
                        ComparisonTableProps::new(options, read(&table.attributes))
                            .title(Some("Compare models".to_owned()))
                            .currency(read(&table.currency))
                    })
                },
            ))
    })
    .into_element()
}
