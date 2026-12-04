//! Chart: an area under a headline, quiet bars with one in full colour, a donut, the other types, streaming points
//! and the states.

use std::time::Duration;

use gui::component::once;
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError, Signal, div};

use crate::gallery::{click_named, example, page_frame};
use crate::generative_ui::{
    CardVariant, ChartDatum, ChartHeadline, ChartLayout, ChartProps, ChartSeries, ChartType, Curve, NumberFormat,
    ProportionStyle, chart,
};

fn rows(points: &[(&str, f64)]) -> Vec<ChartDatum> {
    points.iter().map(|(l, v)| ChartDatum::one(*l, *v)).collect()
}

/// Fourteen days of output tokens, in millions.
#[must_use]
pub fn tokens() -> Vec<ChartDatum> {
    let v = [2.9, 3.1, 3.0, 3.4, 3.3, 3.8, 4.1, 3.9, 4.4, 4.2, 4.6, 4.9, 4.7, 5.1];
    v.iter()
        .enumerate()
        .map(|(i, v)| ChartDatum::one(format!("Nov {}", i.saturating_add(1)), *v))
        .collect()
}

/// Spend by model.
#[must_use]
pub fn spend() -> Vec<ChartDatum> {
    rows(&[
        ("Frontier model", 1833.0),
        ("Fast model", 611.0),
        ("Embeddings", 305.0),
        ("Reranker", 183.0),
        ("Speech", 123.0),
    ])
}

fn three_series(labels: &[&str], a: &[f64], b: &[f64], c: &[f64]) -> Vec<ChartDatum> {
    labels
        .iter()
        .enumerate()
        .map(|(i, l)| ChartDatum::new(*l, vec![a.get(i).copied(), b.get(i).copied(), c.get(i).copied()]))
        .collect()
}

fn series(names: &[&str]) -> Vec<ChartSeries> {
    names
        .iter()
        .map(|n| ChartSeries::new(n.to_lowercase()).label(Some((*n).to_owned())))
        .collect()
}

fn streaming() -> gui::Div {
    div().child(once::component(|| {
        let n = Signal::new(3_usize);
        let tick = gui::Scope::new();
        fn next(n: Signal<usize>, scope: gui::Scope) {
            scope.run(|| {
                let _timer = gui::clock::after(Duration::from_millis(600), move || {
                    if scope.is_alive() && n.is_alive() && n.get_untracked() < 12 {
                        n.set(n.get_untracked().saturating_add(1));
                        next(n, scope);
                    }
                });
            });
        }
        next(n, tick);
        chart(move || {
            let all = tokens();
            ChartProps::new(ChartType::Line, all.into_iter().take(n.get()).collect())
                .title(Some("Output tokens, live".to_owned()))
                .unit(Some("M".to_owned()))
                .domain(Some((0.0, 6.0)))
                .expected_count(Some(12))
                .streaming(n.get() < 12)
        })
    }))
}

/// The page.
#[must_use]
pub fn render() -> Element {
    let months = ["Jan", "Feb", "Mar", "Apr", "May", "Jun"];
    page_frame(
        "Chart",
        "Bars, lines, areas and proportions that stay quiet until pointed at, with a headline and a table.",
        [
            example(
                "Charts in an answer",
                div()
                    .display(Display::Flex)
                    .flex_direction(FlexDirection::Column)
                    .gap(16.0)
                    .child(chart(
                        ChartProps::new(ChartType::Area, tokens())
                            .title(Some("Output tokens".to_owned()))
                            .description(Some("Millions per day, all agents in production".to_owned()))
                            .headline(Some(
                                ChartHeadline::new(53.5)
                                    .delta(Some(0.184))
                                    .label(Some("vs the previous 14 days".to_owned())),
                            ))
                            .unit(Some("M".to_owned()))
                            .footer(Some("Source: gateway usage logs".to_owned())),
                    ))
                    .child(
                        div()
                            .display(Display::Grid)
                            .grid_columns(gui::Tracks::repeat(2, gui::Track::Fr(1.0)))
                            .gap(16.0)
                            .child(chart(
                                ChartProps::new(
                                    ChartType::Bar,
                                    rows(&[
                                        ("v8", 0.71),
                                        ("v9", 0.74),
                                        ("v10", 0.73),
                                        ("v11", 0.79),
                                        ("v12", 0.82),
                                        ("v13", 0.81),
                                        ("v14", 0.88),
                                    ]),
                                )
                                .title(Some("Eval pass rate by prompt version".to_owned()))
                                .description(Some("Support agent, 412 graded conversations per run".to_owned()))
                                .format(NumberFormat::Percent)
                                .domain(Some((0.0, 1.0)))
                                .highlight(Some("v14".to_owned())),
                            ))
                            .child(chart(
                                ChartProps::new(ChartType::Proportion, spend())
                                    .title(Some("Inference spend by model".to_owned()))
                                    .description(Some("November to date".to_owned()))
                                    .format(NumberFormat::Currency)
                                    .proportion_style(ProportionStyle::Donut),
                            )),
                    ),
            )
            .named("chart-demo"),
            example(
                "Bars, lines, areas and proportions",
                div()
                    .display(Display::Grid)
                    .grid_columns(gui::Tracks::repeat(2, gui::Track::Fr(1.0)))
                    .gap(16.0)
                    .child(chart(
                        ChartProps::new(
                            ChartType::Bar,
                            rows(&[
                                ("Retrieval latency", 412.0),
                                ("Tool call timeouts", 268.0),
                                ("Rate limits", 151.0),
                                ("Bad JSON", 96.0),
                            ]),
                        )
                        .title(Some("Incidents by cause".to_owned()))
                        .layout(ChartLayout::Horizontal),
                    ))
                    .child(chart(
                        ChartProps::new(
                            ChartType::Bar,
                            three_series(
                                &months,
                                &[40.0, 52.0, 48.0, 61.0, 70.0, 66.0],
                                &[22.0, 25.0, 30.0, 28.0, 35.0, 38.0],
                                &[8.0, 10.0, 9.0, 14.0, 12.0, 15.0],
                            ),
                        )
                        .title(Some("Runs by surface".to_owned()))
                        .series(series(&["Chat", "API", "Batch"]))
                        .stacked(true),
                    ))
                    .child(chart(
                        ChartProps::new(
                            ChartType::Line,
                            three_series(
                                &months,
                                &[120.0, 132.0, 128.0, 140.0, 151.0, 149.0],
                                &[98.0, 104.0, 111.0, 108.0, 117.0, 124.0],
                                &[80.0, 79.0, 86.0, 91.0, 89.0, 97.0],
                            ),
                        )
                        .title(Some("p95 latency by region".to_owned()))
                        .series(series(&["US", "EU", "APAC"]))
                        .unit(Some("ms".to_owned())),
                    ))
                    .child(chart(
                        ChartProps::new(
                            ChartType::Bar,
                            three_series(&months, &[12.0, -4.0, 8.0, -9.0, 15.0, 6.0], &[], &[]),
                        )
                        .title(Some("Net seats".to_owned()))
                        .description(Some("Negative bars hang under the baseline".to_owned())),
                    ))
                    .child(chart(
                        ChartProps::new(ChartType::Area, tokens())
                            .title(Some("Linear area".to_owned()))
                            .curve(Curve::Linear)
                            .unit(Some("M".to_owned())),
                    ))
                    .child(chart(
                        ChartProps::new(ChartType::Proportion, spend())
                            .title(Some("Spend split".to_owned()))
                            .format(NumberFormat::Currency),
                    )),
            ),
            example("Streaming points", streaming()),
            example(
                "States",
                div()
                    .display(Display::Grid)
                    .grid_columns(gui::Tracks::repeat(2, gui::Track::Fr(1.0)))
                    .gap(16.0)
                    .child(chart(
                        ChartProps::new(ChartType::Bar, Vec::new())
                            .title(Some("Loading".to_owned()))
                            .loading(true),
                    ))
                    .child(chart(
                        ChartProps::new(ChartType::Line, Vec::new()).title(Some("Nothing yet".to_owned())),
                    ))
                    .child(chart(
                        ChartProps::new(ChartType::Bar, rows(&[("#1187", 268.0), ("#1188", 251.0)]))
                            .title(Some("CI build time".to_owned()))
                            .error(Some("props.data.2.value: Expected number".to_owned())),
                    ))
                    .child(chart(
                        ChartProps::new(
                            ChartType::Line,
                            vec![
                                ChartDatum::one("Mon", 4.0),
                                ChartDatum::one("Tue", 5.0),
                                ChartDatum::new("Wed", vec![None]),
                                ChartDatum::one("Thu", 6.0),
                                ChartDatum::one("Fri", 5.5),
                            ],
                        )
                        .title(Some("A gap in a line".to_owned()))
                        .variant(CardVariant::Plain),
                    )),
            ),
        ],
    )
    .into_element()
}

/// Points at the bars, steps the keys, opens the table.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    click_named(s, "chart-plot")?;
    s.press(gui::NamedKey::ArrowRight, gui::Modifiers::default());
    s.settle()?;
    s.frame("pointed")?;
    click_named(s, "chart-table-toggle")?;
    s.frame("table")?;
    s.wait(Duration::from_secs(6));
    s.settle()?;
    s.frame("streamed")?;
    Ok(())
}
