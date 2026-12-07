//! Usage-breakdown.
use gui::component::once::component;
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Computed, Element};

use super::parts::{action, button_label, card, col, fraction, heading, quiet, windowed};
use gui::component::show;
use gui::{Signal, Toggled};
use std::collections::BTreeMap;
/// What usage is measured in.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum UsageMetric {
    /// Money spent.
    #[default]
    Cost,
    /// Tokens used.
    Tokens,
    /// Requests made.
    Requests,
}
/// What usage is split by.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum UsageDimension {
    /// By workspace member.
    #[default]
    Member,
    /// By model.
    Model,
    /// By product feature.
    Feature,
}
/// One day's usage of one member, model and feature.
#[derive(Clone, Default, Debug, PartialEq)]
#[non_exhaustive]
pub struct UsageRecord {
    /// The day, `YYYY-MM-DD`.
    pub day: String,
    /// The model used.
    pub model: String,
    /// The member who used it.
    pub member: String,
    /// The feature it was used through.
    pub feature: String,
    /// What it cost.
    pub cost: f64,
    /// Tokens used.
    pub tokens: u64,
    /// Requests made.
    pub requests: u64,
}

impl UsageRecord {
    setters!(day: String, model: String, member: String, feature: String, cost: f64, tokens: u64, requests: u64);
}
/// Data supplied by the settings owner.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct UsageBreakdownLabels {
    /// The heading.
    pub title: String,
    /// What it says with no usage in range.
    pub empty: String,
}
impl Default for UsageBreakdownLabels {
    fn default() -> Self {
        Self {
            title: "Usage breakdown".into(),
            empty: "No usage in this period".into(),
        }
    }
}
impl UsageBreakdownLabels {
    setters!(title: String, empty: String);
}
/// Options and live data for usage-breakdown.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct UsageBreakdownProps {
    /// The usage records.
    pub records: Vec<UsageRecord>,
    /// The ranges to choose from, in days.
    pub ranges: Vec<u32>,
    /// The range shown first, in days.
    pub default_range: u32,
    /// The metric shown first.
    pub default_metric: UsageMetric,
    /// The split shown first.
    pub default_dimension: UsageDimension,
    /// The day ranges end on, `YYYY-MM-DD`; none ends on the latest record.
    pub now: Option<String>,
    /// The currency's code.
    pub currency: String,
    /// The locale amounts are written in.
    pub locale: String,
    /// Its words.
    pub labels: UsageBreakdownLabels,
}
impl Default for UsageBreakdownProps {
    fn default() -> Self {
        Self {
            records: Default::default(),
            ranges: vec![7, 30, 90],
            default_range: 30,
            default_metric: Default::default(),
            default_dimension: Default::default(),
            now: Default::default(),
            currency: "USD".into(),
            locale: Default::default(),
            labels: Default::default(),
        }
    }
}
impl UsageBreakdownProps {
    setters!(records: Vec<UsageRecord>, ranges: Vec<u32>, default_range: u32, default_metric: UsageMetric, default_dimension: UsageDimension, now: Option<String>, currency: String, locale: String, labels: UsageBreakdownLabels);
}
/// Build the usage-breakdown.
pub fn usage_breakdown<M>(props: impl IntoValue<UsageBreakdownProps, M>) -> Element {
    let props: Value<UsageBreakdownProps> = props.into_value();
    component(move || {
        let data = Computed::new(move || crate::read(&props));

        let c = crate::use_chatcn();
        let metric = Signal::new(data.with_untracked(|p| p.default_metric));
        let dimension = Signal::new(data.with_untracked(|p| p.default_dimension));
        let range = Signal::new(data.with_untracked(|p| p.default_range));
        let drill = Signal::new(None::<(UsageDimension, String)>);
        let choices = Computed::new(move || data.with(|p| p.ranges.clone()));
        let rows = Computed::new(move || {
            data.with(|p| aggregate(p, metric.get(), dimension.get(), range.get(), drill.get().as_ref()))
        });
        let total = Computed::new(move || rows.with(|r| r.iter().map(|r| r.current).sum::<f64>()));
        card("usage-breakdown")
            .child(heading(move || data.with(|p| p.labels.title.clone())))
            .child(crate::observability::parts::segmented(
                c,
                "usage-breakdown-metric",
                "Metric",
                vec![
                    ("Cost", UsageMetric::Cost),
                    ("Tokens", UsageMetric::Tokens),
                    ("Requests", UsageMetric::Requests),
                ],
                move || metric.get(),
                move |v| metric.set(v),
            ))
            .child(crate::observability::parts::segmented(
                c,
                "usage-breakdown-dimension",
                "Group by",
                vec![
                    ("Member", UsageDimension::Member),
                    ("Model", UsageDimension::Model),
                    ("Feature", UsageDimension::Feature),
                ],
                move || dimension.get(),
                move |v| {
                    dimension.set(v);
                    drill.set(None);
                },
            ))
            .child(windowed(34.0, 125.0, choices, u32::to_string, move |days| {
                button_label("usage-breakdown-range", move || format!("{} days", days.get()))
                    .aria_pressed(move || {
                        Some(if days.get() == range.get() {
                            Toggled::True
                        } else {
                            Toggled::False
                        })
                    })
                    .on_click(move |_| range.set(days.get_untracked()))
            }))
            .child(show(
                move || drill.with(Option::is_some),
                move || action("usage-breakdown-back", "Back to overview", move || drill.set(None)),
            ))
            .child(show(
                move || rows.with(Vec::is_empty),
                move || quiet(c, move || data.with(|p| p.labels.empty.clone())),
            ))
            .child(windowed(
                54.0,
                400.0,
                rows,
                |r| r.name.clone(),
                move |r| {
                    let value = move || {
                        r.with(|r| match metric.get() {
                            UsageMetric::Cost => {
                                data.with(|p| crate::generative_ui::parts::format_money_exact(r.current, &p.currency))
                            }
                            _ => format!("{:.0}", r.current),
                        })
                    };
                    col(5.0)
                        .child(
                            button_label("usage-breakdown-row", move || {
                                r.with(|r| format!("{} · {}", r.name, value()))
                            })
                            .aria_label(move || {
                                Some(r.with(|r| {
                                    format!(
                                        "{} · {} · {:.0}% of total · Show breakdown",
                                        r.name,
                                        value(),
                                        fraction(r.current, total.get()).unwrap_or_default() * 100.0
                                    )
                                }))
                            })
                            .disabled(move || drill.with(Option::is_some))
                            .on_click(move |_| {
                                drill.set(Some((dimension.get_untracked(), r.with_untracked(|r| r.name.clone()))))
                            }),
                        )
                        .child(quiet(c, move || {
                            r.with(|r| {
                                if let Some(past) = r.previous {
                                    if past > 0.0 {
                                        let change = (r.current / past - 1.0) * 100.0;
                                        let direction = if change >= 0.0 { "Up" } else { "Down" };
                                        format!("{direction} {:.0}% from previous period", change.abs())
                                    } else {
                                        "No comparable usage".into()
                                    }
                                } else {
                                    "New this period".into()
                                }
                            })
                        }))
                },
            ))
    })
    .into_element()
}

#[derive(Clone, Default, Debug, PartialEq)]
struct Ranked {
    name: String,
    current: f64,
    previous: Option<f64>,
}
impl UsageRecord {
    fn group(&self, dimension: UsageDimension) -> &str {
        match dimension {
            UsageDimension::Member => &self.member,
            UsageDimension::Model => &self.model,
            UsageDimension::Feature => &self.feature,
        }
    }
}
fn aggregate(
    p: &UsageBreakdownProps,
    metric: UsageMetric,
    dimension: UsageDimension,
    days: u32,
    drill: Option<&(UsageDimension, String)>,
) -> Vec<Ranked> {
    use crate::observability::parts::{civil_days, fd64};
    let Some(end) = p
        .now
        .as_deref()
        .and_then(civil_days)
        .or_else(|| p.records.iter().filter_map(|r| civil_days(&r.day)).max())
    else {
        return Vec::new();
    };
    let start = end.saturating_add(1).saturating_sub(i64::from(days));
    let prior = start.saturating_sub(i64::from(days));
    let mut groups = BTreeMap::<String, (Option<f64>, Option<f64>)>::new();
    for r in &p.records {
        if drill.is_some_and(|(k, v)| r.group(*k) != v) {
            continue;
        }
        let Some(day) = civil_days(&r.day) else { continue };
        if !(prior..=end).contains(&day) {
            continue;
        }
        let number = match metric {
            UsageMetric::Cost => r.cost,
            UsageMetric::Tokens => fd64(r.tokens),
            UsageMetric::Requests => fd64(r.requests),
        };
        if !number.is_finite() {
            continue;
        }
        let key = drill.map_or(dimension, |(k, _)| {
            if *k == UsageDimension::Model {
                UsageDimension::Feature
            } else {
                UsageDimension::Model
            }
        });
        let row = groups.entry(r.group(key).to_owned()).or_default();
        let value = if day < start { &mut row.1 } else { &mut row.0 };
        *value = Some(value.unwrap_or_default() + number);
    }
    let mut rows = groups
        .into_iter()
        .filter_map(|(name, (current, previous))| {
            current.map(|current| Ranked {
                name,
                current,
                previous,
            })
        })
        .collect::<Vec<_>>();
    rows.sort_by(|a, b| b.current.total_cmp(&a.current).then_with(|| a.name.cmp(&b.name)));
    rows
}
