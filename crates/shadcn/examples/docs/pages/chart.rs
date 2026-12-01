use gui::prelude::*;
use gui::{Icon, ScenarioError, div, icon, text};
use shadcn::{
    ChartCrosshair, ChartIndicator, ChartMark, ChartPie, ChartRow, ChartSeries, ChartXy, chart_container,
    chart_legend_content, chart_pie, chart_summary, chart_xy,
};

use shadcn::theme::ColorRole::{Chart1, Chart2, Chart3, Chart4, Chart5};

use crate::{Render, Shot, demo, page, section};

/// The demos' `chartData`: each month's first day (days since 2024-01-01), tick, label and values.
const MONTHS: [(f32, &str, &str, f32, f32); 6] = [
    (0.0, "Jan", "January", 186.0, 80.0),
    (31.0, "Feb", "February", 305.0, 200.0),
    (60.0, "Mar", "March", 237.0, 120.0),
    (91.0, "Apr", "April", 73.0, 190.0),
    (121.0, "May", "May", 209.0, 130.0),
    (152.0, "Jun", "June", 214.0, 140.0),
];

/// The months' rows with the two series in `order` (`true` puts Desktop first).
fn rows(desktop_first: bool) -> Vec<ChartRow> {
    MONTHS
        .iter()
        .map(|(x, tick, label, desktop, mobile)| ChartRow {
            x: *x,
            tick: (*tick).to_owned(),
            label: (*label).to_owned(),
            values: if desktop_first {
                vec![*desktop, *mobile]
            } else {
                vec![*mobile, *desktop]
            },
        })
        .collect()
}

fn series(label: &str, color: gui::Color) -> ChartSeries {
    ChartSeries {
        label: label.to_owned(),
        color,
    }
}

/// Resolve the configured series' palette tokens when a mounted plot reads its data.
fn themed_chart(chart: ChartXy, roles: &'static [shadcn::theme::ColorRole]) -> gui::Div {
    let theme = shadcn::use_theme();
    chart_xy(move || {
        let mut chart = chart.clone();
        for (series, &role) in chart.config.iter_mut().zip(roles) {
            series.color = theme.color(role);
        }
        chart
    })
}

/// The pie and legend take concrete colours, so update their artwork when a series colour changes.
fn themed_artwork<const N: usize>(
    labels: [&'static str; N],
    roles: [shadcn::theme::ColorRole; N],
    draw: impl Fn(&[ChartSeries]) -> gui::Div + 'static,
) -> gui::Element {
    let theme = shadcn::use_theme();
    gui::component::dynamic_view(
        move || {
            roles.map(|role| {
                let c = theme.color(role);
                [c.r, c.g, c.b, c.a].map(f32::to_bits)
            })
        },
        move |colors| {
            let config: Vec<_> = labels
                .iter()
                .zip(colors)
                .map(|(label, channels)| {
                    let [r, g, b, a] = channels.map(f32::from_bits);
                    series(label, gui::Color { r, g, b, a })
                })
                .collect();
            draw(&config)
        },
    )
    .into_element()
}

fn chart_card(title: &str, description: &str, chart: impl IntoElement, footer: &str) -> gui::Div {
    shadcn::card(|card| {
        card.header(|header| header.title(title).description(description))
            .content(|content| content.child(chart))
            .footer(|section| {
                section
                    .display(Display::Flex)
                    .flex_direction(FlexDirection::Column)
                    .align_items(Align::Start)
                    .gap(8.0)
                    .text_size(14.0)
                    .line_height(20.0)
                    .child(
                        text("Trending up by 5.2% this month")
                            .font_weight(500)
                            .line_height(LineHeight::Relative(1.0)),
                    )
                    .child(
                        text(footer)
                            .line_height(LineHeight::Relative(1.0))
                            .text_color(crate::palette_color(shadcn::theme::ColorRole::MutedForeground)),
                    )
            })
    })
}

pub fn render() -> Render {
    let stacked = rows(false);
    let grouped = rows(true);
    let visitors = ChartRow {
        x: 0.0,
        tick: String::new(),
        label: "Visitors".to_owned(),
        values: vec![275.0, 200.0, 187.0, 173.0, 90.0],
    };
    let t = shadcn::use_theme();
    let [c1, c2, c3, c4, c5] = t.colors().chart;
    let desktop_mobile = [series("Desktop", c1), series("Mobile", c2)];
    let mobile_desktop = [series("Mobile", c2), series("Desktop", c1)];
    let desktop = [series("Desktop", c1)];
    let browsers = [
        series("Chrome", c1),
        series("Safari", c2),
        series("Firefox", c3),
        series("Edge", c4),
        series("Other", c5),
    ];
    let xy = |mark, config: &[ChartSeries], rows: &[ChartRow], indicator, hide_label| ChartXy {
        mark,
        config: config.to_vec(),
        rows: rows.to_vec(),

        axes: true,
        y_ticks: Some(3.0),
        crosshair: Some(ChartCrosshair { indicator, hide_label }),
    };
    let area_chart = xy(ChartMark::Area, &mobile_desktop, &stacked, ChartIndicator::Dot, false);
    let bar_chart = xy(
        ChartMark::Bar {
            group_padding: 0.0,
            bar_padding: 0.15,
        },
        &desktop_mobile,
        &grouped,
        ChartIndicator::Dot,
        false,
    );
    let line_chart = xy(ChartMark::Line, &desktop, &grouped, ChartIndicator::Line, true);
    let browser_labels = ["Chrome", "Safari", "Firefox", "Edge", "Other"];
    let browser_roles = [Chart1, Chart2, Chart3, Chart4, Chart5];
    let pie_row = visitors.clone();
    page(
        "Chart",
        div()
            .flex(Flex::grow(1.0))
            .min_height(0.0)
            .overflow_y(Overflow::Scroll)
            .overflow_x(Overflow::Hidden)
            .child(
                div()
                    .display(Display::Flex)
                    .flex_direction(FlexDirection::Column)
                    .gap(32.0)
                    .padding_right(12.0)
                    .child(
                        div()
                            .display(Display::Grid)
                            .grid_columns(Tracks::repeat(2, Track::Fr(1.0)))
                            .gap(16.0)
                            .child(chart_card(
                                "Area Chart - Stacked",
                                "Showing total visitors for the last 6 months",
                                chart_container(|lay| {
                                    lay.hug(themed_chart(area_chart, &[Chart2, Chart1]));
                                }),
                                "January - June 2024",
                            ))
                            .child(chart_card(
                                "Bar Chart - Multiple",
                                "January - June 2024",
                                chart_container(|lay| {
                                    lay.hug(themed_chart(bar_chart, &[Chart1, Chart2]));
                                    lay.hug(themed_artwork(
                                        ["Desktop", "Mobile"],
                                        [Chart1, Chart2],
                                        chart_legend_content,
                                    ));
                                }),
                                "Showing total visitors for the last 6 months",
                            ))
                            .child(chart_card(
                                "Line Chart",
                                "January - June 2024",
                                chart_container(|lay| {
                                    lay.hug(themed_chart(line_chart, &[Chart1]));
                                }),
                                "Showing total visitors for the last 6 months",
                            ))
                            .child(chart_card(
                                "Pie Chart - Donut",
                                "January - June 2024",
                                chart_container(|lay| {
                                    lay.hug(themed_artwork(browser_labels, browser_roles, move |config| {
                                        chart_pie(&ChartPie {
                                            config,
                                            row: &pie_row,
                                            size: 200.0,
                                            arc_width: Some(30.0),
                                        })
                                    }));
                                    lay.hug(themed_artwork(browser_labels, browser_roles, chart_legend_content));
                                    lay.hug(
                                        text(chart_summary(&browsers, std::slice::from_ref(&visitors)))
                                            .padding_top(12.0)
                                            .text_color(crate::palette_color(
                                                shadcn::theme::ColorRole::MutedForeground,
                                            )),
                                    );
                                })
                                .align_items(Align::Center),
                                "Showing total visitors for the last 6 months",
                            )),
                    )
                    .child(section("shadcn-vue demos", demos())),
            ),
    )
}

/// shadcn-vue's chart demos, one for one, for the verdict.
fn demos() -> gui::Div {
    let t = shadcn::use_theme();
    let [c1, c2, ..] = t.colors().chart;
    let months = rows(true);
    let themed = [series("Desktop", c1), series("Mobile", c2)];
    let fixed = [
        series("Desktop", gui::Color::hex(0x25_63_eb)),
        series("Mobile", gui::Color::hex(0x60_a5_fa)),
    ];
    // `bar-padding="0.1" group-padding="0"`, with or without the axes and the crosshair.
    let full = |axes, crosshair: bool| ChartXy {
        mark: ChartMark::Bar {
            group_padding: 0.0,
            bar_padding: 0.1,
        },
        config: fixed.to_vec(),
        rows: months.clone(),

        axes,
        y_ticks: None,
        crosshair: crosshair.then(ChartCrosshair::default),
    };
    // `VisGroupedBar`'s defaults: `group-padding` 0.05, `bar-padding` 0.
    let in_card = ChartXy {
        mark: ChartMark::Bar {
            group_padding: 0.05,
            bar_padding: 0.0,
        },
        config: themed.to_vec(),

        ..full(true, true)
    };
    let plain = full(false, false);
    let axes = full(true, false);
    let tooltip = full(true, true);
    // The legend's `pt-3` and 16px line come out of the container's height.
    let legend = full(true, true);
    div()
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(32.0)
        .child(demo(
            "ChartDemo.vue",
            shadcn::card(|card| {
                card.width(pct(100.0))
                    .max_width(448.0)
                    .header(|header| header.title("Bar Chart - Multiple").description("January - June 2024"))
                    .content(|content| {
                        content.child(chart_container(|lay| {
                            lay.hug(themed_chart(in_card, &[Chart1, Chart2]));
                        }))
                    })
                    .footer(|section| {
                        section
                            .display(Display::Flex)
                            .flex_direction(FlexDirection::Column)
                            .align_items(Align::Start)
                            .gap(8.0)
                            .text_size(14.0)
                            .line_height(20.0)
                            .child(
                                div()
                                    .display(Display::Flex)
                                    .gap(8.0)
                                    .font_weight(500)
                                    .line_height(LineHeight::Relative(1.0))
                                    .child("Trending up by 5.2% this month")
                                    .child(icon(Icon::TrendingUp).size(16.0)),
                            )
                            .child(
                                text("Showing total visitors for the last 6 months")
                                    .line_height(LineHeight::Relative(1.0))
                                    .text_color(crate::palette_color(shadcn::theme::ColorRole::MutedForeground)),
                            )
                    })
            }),
        ))
        .child(demo(
            "ChartBarDemo.vue",
            chart_container(|lay| {
                lay.hug(chart_xy(plain));
            }),
        ))
        .child(demo(
            "ChartBarDemoAxis.vue",
            chart_container(|lay| {
                lay.hug(chart_xy(axes));
            }),
        ))
        .child(demo(
            "ChartBarDemoLegend.vue",
            // The plot and legend share one aspect-ratio box. The plot takes its remaining height.
            div()
                .width(pct(100.0))
                .aspect_ratio(16.0 / 9.0)
                .position(Position::Relative)
                .child(
                    chart_container(|lay| {
                        lay.fill(1.0, chart_xy(legend));
                        lay.hug(chart_legend_content(&fixed));
                    })
                    .position(Position::Absolute)
                    .left(0.0)
                    .top(0.0)
                    .height(pct(100.0)),
                ),
        ))
        .child(demo(
            "ChartBarDemoTooltip.vue",
            chart_container(|lay| {
                lay.hug(chart_xy(tooltip));
            }),
        ))
}

/// The centre of the `n`th (from 0) node the debug tools name `name`, moved
/// `dy` down.
fn nth_named(s: &Shot, name: &str, n: usize, dy: f32) -> Result<(f32, f32), ScenarioError> {
    s.last()
        .nodes
        .iter()
        .filter(|node| node.name == Some(name))
        .nth(n)
        .map(|node| {
            let b = node.bounds(gui::inspect::OUTSIDE);
            (b.x + b.width / 2.0, b.y + b.height / 2.0 + dy)
        })
        .ok_or_else(|| ScenarioError::TextNotFound(name.to_owned()))
}

pub fn script(s: &mut Shot) -> Result<(), ScenarioError> {
    s.frame("default")?;
    // Over a row's tick, up in its plot: the row the plot finds is hovered.
    let (x, y) = nth_named(s, "chart-tick", 1, -60.0)?;
    s.hover(x, y);
    s.frame("area hover February")?;
    let (x, y) = nth_named(s, "chart-tick", 9, -60.0)?;
    s.hover(x, y);
    s.frame("bar hover April")?;
    s.wheel(400.0);
    s.frame("scrolled to line and donut")?;
    let (x, y) = nth_named(s, "chart-tick", 14, -60.0)?;
    s.hover(x, y);
    s.frame("line hover March")?;
    Ok(())
}
