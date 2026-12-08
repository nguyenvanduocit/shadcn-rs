//! Usage meters, price quotes and plan recommendation.
use super::section::{Slot, button, column, frame, live, row, section};
use gui::component::once::{component, use_model};
use gui::prelude::*;
use gui::{Bind, Callback, Element, div, text, text_bound};
use primitives::slider::{Slider, SliderConfig};
use std::collections::BTreeMap;

/// Usage in each meter's native units, keyed by meter ID.
pub type Usage = BTreeMap<String, f64>;

/// One dimension of billable usage.
#[derive(Clone, Debug, PartialEq)]
pub struct UsageMeter {
    /// Stable identifier.
    pub id: String,
    /// Display label.
    pub label: String,
    /// Unit shown alongside usage.
    pub unit: String,
    /// Minimum allowed usage.
    pub min: f64,
    /// Maximum allowed usage.
    pub max: f64,
    /// Initial value.
    pub default_value: f64,
    /// Whether to use logarithmic stops.
    pub log: bool,
    /// Increment between usage values.
    pub step: f64,
    /// Help content shown with the demo.
    pub hint: String,
}

/// An overage price per block of units.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct UsageRate {
    /// Price charged per rate unit.
    pub amount: f64,
    /// Usage quantity covered by one charge.
    pub per: f64,
}

/// Monthly base, included usage, overage rates and hard limits.
#[derive(Clone, Debug, PartialEq)]
pub struct PricePlan {
    /// Stable identifier.
    pub id: String,
    /// Display label.
    pub label: String,
    /// Base subscription charge.
    pub base: f64,
    /// Included quantities by meter identifier.
    pub included: Usage,
    /// Overage rates by meter identifier.
    pub rates: BTreeMap<String, UsageRate>,
    /// Maximum usage by meter identifier.
    pub limits: Usage,
}

/// Billing period.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum UsagePricePeriod {
    #[default]
    /// Monthly billing.
    Monthly,
    /// Yearly billing.
    Yearly,
}

/// A total for the chosen billing period and the meters over their limits.
#[derive(Clone, Debug, PartialEq)]
pub struct UsagePriceQuote {
    /// Estimated price in the selected currency.
    pub total: f64,
    /// Identifiers of meters above their plan limit.
    pub exceeded: Vec<String>,
}

/// Calculate a plan's price. A yearly discount applies to the monthly equivalent.
#[must_use]
pub fn quote_plan(plan: &PricePlan, usage: &Usage, period: UsagePricePeriod, discount: f64) -> UsagePriceQuote {
    let mut monthly = plan.base;
    let mut exceeded = Vec::new();
    for (id, amount) in usage {
        let amount = if amount.is_finite() { amount.max(0.0) } else { 0.0 };
        if plan.limits.get(id).is_some_and(|limit| amount > *limit) {
            exceeded.push(id.clone());
        }
        if let Some(rate) = plan.rates.get(id).filter(|rate| rate.per.is_finite() && rate.per > 0.0) {
            monthly += (amount - plan.included.get(id).copied().unwrap_or(0.0)).max(0.0) / rate.per * rate.amount;
        }
    }
    let discount = if discount.is_finite() {
        discount.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let total = if period == UsagePricePeriod::Yearly {
        monthly * (1.0 - discount) * 12.0
    } else {
        monthly
    };
    UsagePriceQuote { total, exceeded }
}

/// Return the least expensive plan covering the current usage. Equal prices keep input order.
#[must_use]
pub fn recommend_plan(plans: &[PricePlan], usage: &Usage, period: UsagePricePeriod, discount: f64) -> Option<String> {
    plans
        .iter()
        .filter_map(|plan| {
            let quote = quote_plan(plan, usage, period, discount);
            (quote.exceeded.is_empty() && quote.total.is_finite()).then_some((plan, quote.total))
        })
        .min_by(|(_, left), (_, right)| left.total_cmp(right))
        .map(|(plan, _)| plan.id.clone())
}

/// Localized calculator labels.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UsagePriceLabels {
    /// Label for monthly billing.
    pub monthly: String,
    /// Label for yearly billing.
    pub yearly: String,
    /// Label for a plan that exceeds its limits.
    pub over_limit: String,
    /// Label for the plan selection action.
    pub select: String,
}
impl Default for UsagePriceLabels {
    fn default() -> Self {
        Self {
            monthly: "Monthly".to_owned(),
            yearly: "Yearly".to_owned(),
            over_limit: "Over limit".to_owned(),
            select: "Choose plan".to_owned(),
        }
    }
}

/// Billing calculator options and controlled values.
#[derive(Clone)]
#[non_exhaustive]
pub struct UsagePriceCalculatorProps {
    /// Heading shown above the demo.
    pub title: String,
    /// Supporting description.
    pub description: String,
    /// Configurable usage quantities.
    pub meters: Vec<UsageMeter>,
    /// Available price plans.
    pub plans: Vec<PricePlan>,
    /// Controlled or initial usage values.
    pub usage: Option<Bind<Usage>>,
    /// Controlled or initial billing period.
    pub period: Bind<UsagePricePeriod>,
    /// Yearly discount as a fraction.
    pub yearly_discount: f64,
    /// Currency code for quoted prices.
    pub currency: String,
    /// Locale used to format prices.
    pub locale: String,
    /// Called with the selected plan and its current quote.
    pub on_select_plan: Option<Callback<(String, UsagePriceQuote)>>,
    /// Label for the recommended plan.
    pub recommended_label: String,
    /// Message shown when no plan covers the current usage.
    pub contact_label: String,
    /// Display strings used by the calculator.
    pub labels: UsagePriceLabels,
    /// Whether the controls are disabled.
    pub disabled: gui::value::Value<bool>,
    /// Optional footer content.
    pub footnote: Option<Slot>,
}

impl Default for UsagePriceCalculatorProps {
    fn default() -> Self {
        Self {
            title: String::new(),
            description: String::new(),
            meters: Vec::new(),
            plans: Vec::new(),
            usage: None,
            period: Bind::default(),
            yearly_discount: 0.0,
            currency: "USD".to_owned(),
            locale: String::new(),
            on_select_plan: None,
            recommended_label: "Best fit".to_owned(),
            contact_label: "Talk to sales".to_owned(),
            labels: UsagePriceLabels::default(),
            disabled: gui::value::Value::Fixed(false),
            footnote: None,
        }
    }
}
impl UsagePriceCalculatorProps {
    setters!(title: String, description: String, meters: Vec<UsageMeter>, plans: Vec<PricePlan>,
        yearly_discount: f64, currency: String, locale: String, recommended_label: String,
        contact_label: String, labels: UsagePriceLabels, footnote: Option<Slot>);
    /// Set the usage binding.
    pub fn usage(mut self, value: impl Into<Bind<Usage>>) -> Self {
        self.usage = Some(value.into());
        self
    }
    /// Set the period binding.
    pub fn period(mut self, value: impl Into<Bind<UsagePricePeriod>>) -> Self {
        self.period = value.into();
        self
    }
    /// Set the disabled binding.
    pub fn disabled<M>(mut self, value: impl gui::value::IntoValue<bool, M>) -> Self {
        self.disabled = value.into_value();
        self
    }
    /// Set the select plan callback.
    pub fn on_select_plan(mut self, action: impl Fn(String, UsagePriceQuote) + 'static) -> Self {
        self.on_select_plan = Some(Callback::new(move |(id, quote)| action(id, quote)));
        self
    }
}

fn meter_steps(meter: &UsageMeter) -> Vec<f64> {
    let mut stops = vec![meter.min];
    for exponent in -308..=308 {
        let magnitude = 10.0_f64.powi(exponent);
        stops.extend(
            [1.0, 2.0, 2.5, 5.0]
                .map(|factor| magnitude * factor)
                .into_iter()
                .filter(|value| *value > meter.min && *value < meter.max),
        );
    }
    if meter.max > meter.min {
        stops.push(meter.max);
    }
    stops
}

fn money(total: f64, currency: &str, locale: &str) -> String {
    use crate::generative_ui::parts::{format_money_exact, grouped, minor_digits};
    if locale.starts_with("de") || locale.starts_with("fr") {
        let amount = grouped(total, minor_digits(currency), false)
            .chars()
            .map(|ch| match ch {
                ',' if locale.starts_with("de") => '.',
                ',' => '\u{202f}',
                '.' => ',',
                ch => ch,
            })
            .collect::<String>();
        format!("{amount}\u{a0}{currency}")
    } else {
        format_money_exact(total, currency)
    }
}

/// Mount a calculator.
#[must_use]
pub fn usage_price_calculator(props: UsagePriceCalculatorProps) -> Element {
    component(move || {
        let p = props;
        let meters = p
            .meters
            .into_iter()
            .filter(|meter| meter.min.is_finite() && meter.max.is_finite() && meter.max >= meter.min)
            .collect::<Vec<_>>();
        let meters = std::rc::Rc::new(
            meters
                .into_iter()
                .map(|meter| {
                    let stops = if meter.log { meter_steps(&meter) } else { Vec::new() };
                    (meter, stops)
                })
                .collect::<Vec<_>>(),
        );
        let defaults = meters
            .iter()
            .map(|(meter, _)| (meter.id.clone(), meter.default_value))
            .collect();
        let usage = use_model(p.usage.unwrap_or_else(|| Bind::default_value(defaults)));
        let period = use_model(p.period);
        let meter_data = meters.clone();
        let value = gui::Computed::new(move || {
            meter_data
                .iter()
                .map(|(meter, stops)| {
                    let current = usage
                        .with(|map| map.get(&meter.id).copied())
                        .flatten()
                        .unwrap_or(meter.default_value);
                    (meter.id.clone(), snap_meter(meter, stops, current))
                })
                .collect::<Usage>()
        });
        // Read the configured meters from the original props for the controls.
        let mut controls = column(14.0);
        if p.yearly_discount > 0.0 {
            controls = controls.child(
                row(8.0).children(
                    [
                        (UsagePricePeriod::Monthly, p.labels.monthly),
                        (UsagePricePeriod::Yearly, p.labels.yearly),
                    ]
                    .map(|(target, label)| {
                        let disabled = p.disabled.clone();
                        button("usage-price-period", move || label.clone(), move || period.set(target))
                            .disabled(move || crate::read(&disabled))
                            .aria_selected(move || Some(period.get() == Some(target)))
                    }),
                ),
            );
        }
        for (meter, stops) in meters.iter() {
            let stops = stops.clone();
            let id = meter.id.clone();
            let read_id = id.clone();
            let stops_read = stops.clone();
            let max = if meter.log {
                f64::from(u32::try_from(stops.len().saturating_sub(1)).unwrap_or(0))
            } else {
                meter.max
            };
            let min = if meter.log { 0.0 } else { meter.min };
            let step = if meter.log || !meter.step.is_finite() || meter.step <= 0.0 {
                1.0
            } else {
                meter.step
            };
            let disabled = p.disabled.clone();
            let readout_id = id.clone();
            let unit = meter.unit.clone();
            let shown = move || {
                let amount = value.with(|map| map.get(&read_id).copied()).unwrap_or(min);
                let index = stops_read.partition_point(|stop| *stop <= amount).saturating_sub(1);
                vec![if stops_read.is_empty() {
                    amount
                } else {
                    f64::from(u32::try_from(index).unwrap_or(0))
                }]
            };
            let model = use_model(Bind::value(shown).on_change(move |new: Vec<f64>| {
                let Some(amount) = new.first().copied() else { return };
                let amount = if stops.is_empty() {
                    amount
                } else {
                    let index = stops
                        .iter()
                        .enumerate()
                        .find(|(index, _)| f64::from(u32::try_from(*index).unwrap_or(0)) == amount);
                    let Some((_, amount)) = index else { return };
                    *amount
                };
                let mut next = usage.get_untracked().unwrap_or_default();
                next.insert(id.clone(), amount);
                usage.set(next);
            }));
            let direction = primitives::use_direction(None);
            let slider = Slider::new(model, direction);
            slider.set_config(SliderConfig::default().min(min).max(max).step(step));
            let availability = move || primitives::Availability::from_disabled(crate::read(&disabled));
            slider.set_availability(gui::untracked(&availability));
            let _availability = gui::watch(availability, move |next, _| slider.set_availability(*next));
            let c = crate::use_chatcn();
            let reversed = move || direction.tracked() == Direction::Rtl;
            let fraction = move || slider_percent(slider.fraction(0));
            let thumb_id = readout_id.clone();
            let thumb_unit = unit.clone();
            let raw_min = meter.min;
            let raw_max = meter.max;
            let thumb = slider
                .thumb(
                    div()
                        .named("usage-price-meter")
                        .position(Position::Absolute)
                        .top(px(10.0))
                        .width(14.0)
                        .height(14.0)
                        .radius(7.0)
                        .background(move || c.get().primary)
                        .left(move || {
                            let at = fraction();
                            Length::calc(if reversed() { 1.0 - at } else { at }, -7.0)
                        })
                        .with_interaction(|div, interaction| {
                            div.ring(move || interaction.focus_visible().then(|| Ring::new(2.0, c.get().primary)))
                        }),
                    0,
                )
                .aria_label(Some(meter.label.clone()))
                .aria_description(meter.hint.clone())
                .aria_value_range(move || {
                    let amount = value.with(|map| map.get(&thumb_id).copied()).unwrap_or(raw_min);
                    gui::ValueRange::default()
                        .min(raw_min)
                        .max(raw_max)
                        .now(Some(amount))
                        .text(Some(format!("{amount} {thumb_unit}")))
                });
            let slider = slider.root(
                div()
                    .position(Position::Relative)
                    .min_width(180.0)
                    .height(34.0)
                    .child(
                        div()
                            .position(Position::Absolute)
                            .top(px(16.0))
                            .left(px(0.0))
                            .right(px(0.0))
                            .height(2.0)
                            .background(move || c.get().border),
                    )
                    .child(
                        div()
                            .position(Position::Absolute)
                            .top(px(16.0))
                            .height(2.0)
                            .left(move || {
                                if reversed() {
                                    pct(100.0 * (1.0 - fraction()))
                                } else {
                                    px(0.0)
                                }
                            })
                            .width(move || pct(100.0 * fraction()))
                            .background(move || c.get().primary),
                    )
                    .child(thumb),
            );
            controls = controls.child(
                column(5.0)
                    .aria_label(Some(meter.label.clone()))
                    .child(row(8.0).child(text(meter.label.clone())).child(text_bound(move || {
                        let current = value.with(|map| map.get(&readout_id).copied()).unwrap_or(0.0);
                        format!("{current} {unit}")
                    })))
                    .child(slider)
                    .child(text(meter.hint.clone())),
            );
        }
        let discount = p.yearly_discount;
        let plans = p.plans.clone();
        let recommended = gui::Computed::new(move || {
            value.with(|usage| recommend_plan(&plans, usage, period.get().unwrap_or_default(), discount))
        });
        let best_label = p.recommended_label.clone();
        let sales = p.contact_label;
        let plan_labels = p
            .plans
            .iter()
            .map(|plan| (plan.id.clone(), plan.label.clone()))
            .collect::<BTreeMap<_, _>>();
        let mut quotes = column(8.0).child(live(move || {
            recommended
                .get()
                .and_then(|id| plan_labels.get(&id))
                .map_or_else(|| sales.clone(), |label| format!("{best_label}: {label}"))
        }));
        for plan in p.plans {
            let id = plan.id.clone();
            let plan_label = plan.label.clone();
            let quote = gui::Computed::new(move || {
                value.with(|usage| quote_plan(&plan, usage, period.get().unwrap_or_default(), discount))
            });
            let currency = p.currency.clone();
            let locale = p.locale.clone();
            let over = p.labels.over_limit.clone();
            let c = crate::use_chatcn();
            let badge_id = id.clone();
            let best_label = p.recommended_label.clone();
            let select = p.labels.select.clone();
            let on_select = p.on_select_plan.clone();
            let disabled = p.disabled.clone();
            let mut card = frame()
                .border_color(move || {
                    if recommended.with(|best| best.as_ref() == Some(&badge_id)) {
                        c.get().primary
                    } else {
                        c.get().border
                    }
                })
                .child(text(plan_label))
                .child(text_bound(move || {
                    quote.with(|quote| {
                        if quote.exceeded.is_empty() {
                            money(quote.total, &currency, &locale)
                        } else {
                            format!("{over}: {}", quote.exceeded.join(", "))
                        }
                    })
                }))
                .child(text_bound({
                    let id = id.clone();
                    move || {
                        if recommended.with(|best| best.as_ref() == Some(&id)) {
                            format!("✓ {best_label}")
                        } else {
                            String::new()
                        }
                    }
                }));
            if let Some(on_select) = on_select {
                card = card.child(
                    button(
                        "usage-price-plan",
                        move || select.clone(),
                        move || {
                            on_select.call((id.clone(), quote.get()));
                        },
                    )
                    .disabled(move || crate::read(&disabled) || quote.with(|quote| !quote.exceeded.is_empty())),
                );
            }
            quotes = quotes.child(card);
        }
        let mut stage = column(16.0).child(row(16.0).child(controls).child(quotes));
        if let Some(footnote) = p.footnote {
            stage = stage.child(footnote());
        }
        section(
            &p.title,
            &p.description,
            None,
            div().named("usage-price-calculator").child(stage),
            false,
            false,
            false,
        )
    })
    .into_element()
}

fn snap_meter(meter: &UsageMeter, stops: &[f64], current: f64) -> f64 {
    let current = if current.is_finite() {
        current.clamp(meter.min, meter.max)
    } else {
        meter.min
    };
    if meter.log {
        return stops
            .iter()
            .copied()
            .min_by(|a, b| (a - current).abs().total_cmp(&(b - current).abs()))
            .unwrap_or(current);
    }
    let config =
        SliderConfig::default()
            .min(meter.min)
            .max(meter.max)
            .step(if meter.step.is_finite() && meter.step > 0.0 {
                meter.step
            } else {
                1.0
            });
    primitives::slider::snap(current, &config)
}

fn slider_percent(value: f64) -> f32 {
    // Nanosecond rounding is finer than one pixel at any supported track width.
    if value.is_finite() {
        std::time::Duration::from_secs_f64(value.clamp(0.0, 1.0)).as_secs_f32()
    } else {
        0.0
    }
}
