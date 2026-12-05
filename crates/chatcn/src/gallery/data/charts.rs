//! Pages of the heatmap, treemap, cohort table, funnel and candlestick charts.

use gui::component::once;
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

use super::stack;
use crate::data::{
    Candle, CandleEvent, CandlestickChartProps, CandlestickVariant, Cohort, CohortMetric, CohortTableLabels,
    CohortTableProps, DataValueFormat, FunnelChartProps, FunnelStep, FunnelVariant, HeatmapChartProps, HeatmapVariant,
    TreemapChartProps, TreemapColorBy, TreemapIncrease, TreemapItem, candlestick_chart, cohort_table, funnel_chart,
    heatmap_chart, treemap_chart,
};
use crate::gallery::{example, page_frame};

/// A week of requests by hour: a launch on Wednesday afternoon, a logging gap on Friday night.
#[must_use]
pub fn requests_week() -> HeatmapChartProps {
    let days = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];
    let hours: Vec<String> = (0..24).map(|h| format!("{h:02}:00")).collect();
    let values = days
        .iter()
        .enumerate()
        .map(|(d, _)| {
            (0..24_u32)
                .map(|h| {
                    if d == 4 && (1..4).contains(&h) {
                        return None;
                    }
                    let base = if (8..19).contains(&h) { 420.0 } else { 90.0 };
                    let launch = if d == 2 && (13..18).contains(&h) { 900.0 } else { 0.0 };
                    let weekend = if d >= 5 { 0.45 } else { 1.0 };
                    Some((base + f64::from(h % 5) * 23.0 + launch) * weekend)
                })
                .collect()
        })
        .collect();
    HeatmapChartProps::default()
        .title("Requests by hour, last week")
        .unit("requests")
        .x(hours)
        .y(days.iter().map(|d| (*d).to_owned()).collect())
        .values(values)
}

fn evals() -> HeatmapChartProps {
    let models = ["Opus 5.5", "Sonnet 5.5", "Haiku 5.5"];
    let tasks = ["Code", "Math", "Writing", "Tools", "Search"];
    HeatmapChartProps::default()
        .title("Eval pass rate by model and task")
        .value_format(DataValueFormat::Percent)
        .palette(3)
        .x(tasks.iter().map(|t| (*t).to_owned()).collect())
        .y(models.iter().map(|m| (*m).to_owned()).collect())
        .values(vec![
            vec![Some(0.92), Some(0.88), Some(0.81), Some(0.9), Some(0.86)],
            vec![Some(0.86), Some(0.79), Some(0.84), Some(0.83), Some(0.8)],
            vec![Some(0.71), Some(0.62), Some(0.74), None, Some(0.69)],
        ])
}

/// The heatmap page.
pub fn heatmap_render() -> Element {
    once::component(|| {
        page_frame(
            "Heatmap chart",
            "Two categories against each other with the amount as shade.",
            [
                example("Requests by hour", heatmap_chart(requests_week())),
                example(
                    "States",
                    stack(16.0)
                        .child(heatmap_chart(evals()))
                        .child(heatmap_chart(evals().variant(HeatmapVariant::Dots).title("Dots")))
                        .child(heatmap_chart(
                            evals().variant(HeatmapVariant::Isometric).title("Isometric"),
                        ))
                        .child(heatmap_chart(evals().loading(true)))
                        .child(heatmap_chart(HeatmapChartProps::default().title("No requests yet"))),
                ),
            ],
        )
    })
    .into_element()
}

/// Walk the heatmap by key.
pub fn heatmap_script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.settle()?;
    s.frame("ready")?;
    crate::gallery::click_named(s, "heatmap-chart-plot")?;
    s.press(gui::NamedKey::ArrowRight, gui::Modifiers::default());
    s.settle()?;
    s.frame("walked")?;
    Ok(())
}

/// March AI spend by team and feature.
#[must_use]
pub fn spend() -> TreemapChartProps {
    let l = |id: &str, label: &str, v: f64, prev: f64| TreemapItem::leaf(id, label, v).previous(Some(prev));
    TreemapChartProps::default()
        .title("Where AI spend went in March")
        .value_format(DataValueFormat::Currency("USD".into()))
        .data(vec![
            TreemapItem::group(
                "eng",
                "Engineering",
                vec![
                    l("agent", "Coding agent", 9_840.0, 7_200.0),
                    l("review", "Code review", 3_120.0, 3_300.0),
                    l("tests", "Test generation", 1_480.0, 900.0),
                ],
            ),
            TreemapItem::group(
                "support",
                "Support",
                vec![
                    l("chat", "Support chat", 5_210.0, 5_000.0),
                    l("triage", "Ticket triage", 1_340.0, 1_500.0),
                ],
            ),
            TreemapItem::group(
                "sales",
                "Sales",
                vec![
                    l("research", "Account research", 2_260.0, 1_100.0),
                    l("email", "Email drafts", 640.0, 700.0),
                ],
            ),
        ])
}

/// The treemap page.
pub fn treemap_render() -> Element {
    once::component(|| {
        page_frame(
            "Treemap chart",
            "Parts of a whole by area. Click a group to look inside.",
            [
                example("March AI spend", treemap_chart(spend())),
                example(
                    "States",
                    stack(16.0)
                        .child(treemap_chart(
                            spend()
                                .color_by(TreemapColorBy::Change)
                                .increase(TreemapIncrease::Bad)
                                .description("Tinted by the move since February"),
                        ))
                        .child(treemap_chart(
                            TreemapChartProps::default()
                                .title("Storage by kind")
                                .unit("GB")
                                .height(200.0)
                                .data(vec![
                                    TreemapItem::leaf("logs", "Logs", 820.0),
                                    TreemapItem::leaf("embeddings", "Embeddings", 460.0),
                                    TreemapItem::leaf("files", "Files", 210.0),
                                    TreemapItem::leaf("backups", "Backups", 140.0),
                                ]),
                        ))
                        .child(treemap_chart(spend().loading(true))),
                ),
            ],
        )
    })
    .into_element()
}

/// Look inside Engineering and back out.
pub fn treemap_script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.settle()?;
    s.frame("ready")?;
    crate::gallery::click_named(s, "treemap-chart-plot")?;
    s.frame("zoomed")?;
    s.press(gui::NamedKey::Escape, gui::Modifiers::default());
    s.settle()?;
    s.frame("back")?;
    Ok(())
}

/// Nine weekly cohorts.
#[must_use]
pub fn cohorts() -> CohortTableProps {
    let shape = |k: usize, lift: f64| -> Vec<f64> {
        let mut v = vec![1.0];
        let mut x = 1.0;
        for i in 1..k {
            x *= if i == 1 { 0.66 + lift } else { 0.86 + lift / 3.0 };
            v.push((x * 100.0).round() / 100.0);
        }
        v
    };
    let names = [
        "Jan 5", "Jan 12", "Jan 19", "Jan 26", "Feb 2", "Feb 9", "Feb 16", "Feb 23", "Mar 2",
    ];
    CohortTableProps::default()
        .labels(CohortTableLabels {
            title: "Weekly retention, active users".into(),
            period: "Week".into(),
            ..CohortTableLabels::default()
        })
        .cohorts(
            names
                .iter()
                .enumerate()
                .map(|(i, n)| {
                    let lift = if i >= 5 { 0.05 } else { 0.0 };
                    let size = 1_100_u64.saturating_add(37_u64.saturating_mul(u64::try_from(i).unwrap_or(0)));
                    Cohort::new(*n, size, shape(names.len().saturating_sub(i), lift))
                })
                .collect(),
        )
}

/// The cohort page.
pub fn cohort_render() -> Element {
    once::component(|| {
        page_frame(
            "Cohort table",
            "Retention by cohort and period. Point at a cell to compare its cohort with the average.",
            [
                example("Weekly retention", cohort_table(cohorts())),
                example(
                    "People, another colour, narrow",
                    gui::div()
                        .max_width(360.0)
                        .child(cohort_table(cohorts().palette(4)).default_metric(CohortMetric::Count)),
                ),
            ],
        )
    })
    .into_element()
}

/// Walk to a cell.
pub fn cohort_script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.settle()?;
    crate::gallery::click_named(s, "cohort-table-grid")?;
    s.press(gui::NamedKey::ArrowDown, gui::Modifiers::default());
    s.settle()?;
    s.frame("cell")?;
    Ok(())
}

/// Activation this week against last.
#[must_use]
pub fn activation() -> FunnelChartProps {
    let s = |l: &str, v: f64, p: f64| FunnelStep::new(l, v).previous(Some(p));
    FunnelChartProps::default()
        .title("Activation, this week")
        .unit("people")
        .steps(vec![
            s("Visited pricing", 12_400.0, 11_900.0),
            s("Started sign up", 9_640.0, 8_570.0),
            s("Verified email", 7_230.0, 6_600.0),
            s("Connected a source", 3_180.0, 3_170.0),
            s("Paid", 1_420.0, 1_300.0),
        ])
}

/// The funnel page.
pub fn funnel_render() -> Element {
    once::component(|| {
        page_frame(
            "Funnel chart",
            "Where people stop on the way through. The biggest drop is marked.",
            [
                example("Activation", funnel_chart(activation())),
                example(
                    "States",
                    stack(16.0)
                        .child(funnel_chart(activation().variant(FunnelVariant::Bars).title("Bars")))
                        .child(funnel_chart(
                            activation().variant(FunnelVariant::Compact).title("Compact"),
                        ))
                        .child(funnel_chart(
                            FunnelChartProps::default().title("Without a comparison").steps(vec![
                                FunnelStep::new("Opened", 800.0),
                                FunnelStep::new("Clicked", 310.0),
                                FunnelStep::new("Bought", 42.0),
                            ]),
                        ))
                        .child(funnel_chart(activation().loading(true)))
                        .child(funnel_chart(
                            activation()
                                .error(Some("The funnel did not load.".into()))
                                .on_retry(|| {}),
                        )),
                ),
            ],
        )
    })
    .into_element()
}

/// Walk the steps.
pub fn funnel_script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.settle()?;
    s.frame("ready")?;
    crate::gallery::click_named(s, "funnel-chart-plot")?;
    s.press(gui::NamedKey::End, gui::Modifiers::default());
    s.settle()?;
    s.frame("last step")?;
    Ok(())
}

/// Three months of a ticker, seeded so every render is the same.
#[must_use]
pub fn ticker(days: usize) -> CandlestickChartProps {
    let mut price = 48.0_f64;
    let candles = (0..days)
        .map(|i| {
            let k = f64::from(u32::try_from(i).unwrap_or(0));
            let drift = (k * 0.7).sin() * 0.9 + (k * 0.13).cos() * 0.4 + if i == 40 { 4.5 } else { 0.05 };
            let open = price;
            let close = (price + drift).max(1.0);
            let high = open.max(close) + 0.4 + (k * 1.3).sin().abs() * 0.6;
            let low = open.min(close) - 0.4 - (k * 0.9).cos().abs() * 0.5;
            price = close;
            Candle::new(format!("D{:03}", i.saturating_add(1)), open, high, low, close)
                .volume(Some(1_200_000.0 + (k * 0.5).sin().abs() * 900_000.0))
        })
        .collect();
    CandlestickChartProps::default()
        .symbol("NWND".into())
        .title("Northwind")
        .value_format(DataValueFormat::Currency("USD".into()))
        .candles(candles)
        .events(vec![CandleEvent::new("D041", "Q4 earnings beat")])
        .ranges(vec![("1M".into(), 21), ("3M".into(), 63), ("All".into(), days)])
}

/// The candlestick page.
pub fn candlestick_render() -> Element {
    once::component(|| {
        page_frame(
            "Candlestick chart",
            "A price day by day. Point at a day for its numbers.",
            [
                example("Three months", candlestick_chart(ticker(90)).default_range("3M")),
                example(
                    "States",
                    stack(16.0)
                        .child(candlestick_chart(ticker(90).variant(CandlestickVariant::Line)).default_range("1M"))
                        .child(candlestick_chart(ticker(90).variant(CandlestickVariant::Ohlc)).default_range("1M"))
                        .child(candlestick_chart(ticker(90).loading(true)))
                        .child(candlestick_chart(
                            ticker(90).error(Some("Prices did not load.".into())).on_retry(|| {}),
                        )),
                ),
            ],
        )
    })
    .into_element()
}

/// Walk the days.
pub fn candlestick_script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.settle()?;
    s.frame("ready")?;
    crate::gallery::click_named(s, "candlestick-chart-plot")?;
    s.press(gui::NamedKey::ArrowLeft, gui::Modifiers::default());
    s.settle()?;
    s.frame("day")?;
    Ok(())
}
