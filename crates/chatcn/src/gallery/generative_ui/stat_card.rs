//! Stat card: a KPI row split by hairlines, and the states and variants.

use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError, div};

use crate::gallery::{example, page_frame};
use crate::generative_ui::{
    CardVariant, GoodDirection, NumberFormat, StatCardProps, StatCardSize, StatDelta, StatTarget, StatValue,
    TrendStyle, stat_card, stat_card_group,
};

fn delta(v: f64, label: &str) -> Option<StatDelta> {
    Some(StatDelta::new(v).label(Some(label.to_owned())))
}

/// The four figures of the KPI row, plain for a group.
#[must_use]
pub fn kpis() -> Vec<StatCardProps> {
    vec![
        StatCardProps::new("Requests", 1_300_000.0)
            .format(NumberFormat::Compact)
            .delta(delta(0.124, "vs last week"))
            .trend(vec![
                0.9, 0.95, 0.93, 1.0, 1.02, 0.98, 1.05, 1.1, 1.15, 1.12, 1.2, 1.25, 1.3,
            ]),
        StatCardProps::new("p95 latency", 121.0)
            .unit(Some("ms".to_owned()))
            .delta(delta(-0.31, "vs last week"))
            .good_direction(GoodDirection::Down)
            .trend(vec![
                180.0, 176.0, 190.0, 172.0, 168.0, 205.0, 160.0, 150.0, 140.0, 132.0, 121.0,
            ]),
        StatCardProps::new("Agent runs today", 3482.0)
            .delta(delta(0.067, "vs yesterday"))
            .trend(vec![
                180.0, 200.0, 240.0, 280.0, 300.0, 290.0, 330.0, 320.0, 345.0, 335.0, 360.0,
            ])
            .trend_style(TrendStyle::Bars),
        StatCardProps::new("Inference spend", 1840.0)
            .format(NumberFormat::Currency)
            .good_direction(GoodDirection::Down)
            .target(Some(StatTarget::new(2500.0).label(Some("October budget".to_owned()))))
            .hint(Some("Resets on Nov 1".to_owned())),
    ]
    .into_iter()
    .map(|p| p.variant(CardVariant::Plain))
    .collect()
}

fn grid(cards: Vec<StatCardProps>) -> gui::Div {
    div()
        .display(Display::Grid)
        .grid_columns(gui::Tracks::repeat(3, gui::Track::Fr(1.0)))
        .gap(12.0)
        .children(cards.into_iter().map(stat_card))
}

/// The page.
#[must_use]
pub fn render() -> Element {
    page_frame(
        "Stat card",
        "A figure with a delta chip that knows which way is good, a sparkline or bars, and a target meter.",
        [
            example("KPI row", stat_card_group(kpis().into_iter().map(stat_card))).named("stat-card-kpis"),
            example(
                "States and variants",
                grid(vec![
                    StatCardProps::default().label("Loading".to_owned()).loading(true),
                    StatCardProps::new("Monthly active agents", 48_210.0)
                        .size(StatCardSize::Lg)
                        .delta(delta(0.042, "vs September")),
                    StatCardProps::new("Status", StatValue::Text("Healthy".to_owned()))
                        .hint(Some("All 14 regions answering".to_owned())),
                    StatCardProps::new("Signups", 1240.0)
                        .target(Some(StatTarget::new(1000.0).label(Some("monthly goal".to_owned()))))
                        .delta(delta(0.24, "vs goal")),
                    StatCardProps::new("GPU hours", 3120.0)
                        .good_direction(GoodDirection::Down)
                        .target(Some(StatTarget::new(2800.0).label(Some("quota".to_owned())))),
                    StatCardProps::new("Cache hit rate", 0.62)
                        .format(NumberFormat::Percent)
                        .delta(delta(0.0, "vs last week"))
                        .good_direction(GoodDirection::Neutral),
                    StatCardProps::default()
                        .label("Tokens so far".to_owned())
                        .streaming(true),
                    StatCardProps::new("Errors", 12.0)
                        .variant(CardVariant::Plain)
                        .delta(delta(0.5, "vs yesterday"))
                        .good_direction(GoodDirection::Down),
                ]),
            ),
        ],
    )
    .into_element()
}

/// Takes the page.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    Ok(())
}
