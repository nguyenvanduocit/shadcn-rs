use gui::prelude::*;
use gui::{ScenarioError, div, text};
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
        .map(|(x, tick, label, desktop, mobile)| {
            ChartRow::new(
                *x,
                (*tick).to_owned(),
                (*label).to_owned(),
                if desktop_first {
                    vec![*desktop, *mobile]
                } else {
                    vec![*mobile, *desktop]
                },
            )
        })
        .collect()
}

fn series(label: &str, color: gui::Color) -> ChartSeries {
    ChartSeries::new(label.to_owned(), color)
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
    gui::component::redraw(
        move || {
            roles.map(|role| {
                let c = theme.color(role);
                c.to_rgba().map(f32::to_bits)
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
    let visitors = ChartRow::new(
        0.0,
        String::new(),
        "Visitors".to_owned(),
        vec![275.0, 200.0, 187.0, 173.0, 90.0],
    );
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
    let xy = |mark, config: &[ChartSeries], rows: &[ChartRow], indicator, hide_label| {
        ChartXy::new(mark, config.to_vec(), rows.to_vec())
            .x_tick_margin(Some(12.0))
            .y_axis(true)
            .horizontal_grid(true)
            .y_ticks(Some(3.0))
            .crosshair(Some(
                ChartCrosshair::default().indicator(indicator).hide_label(hide_label),
            ))
    };
    let area_chart = xy(ChartMark::Area, &mobile_desktop, &stacked, ChartIndicator::Dot, false);
    let bar_chart = xy(
        ChartMark::Bar {
            group_padding: 0.2,
            bar_padding: 4.0,
            // `chart-bar-multiple`: `radius={4}` on each bar.
            radius: Corners::all(4.0),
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
                    // A card's ring is drawn 1px outside its box, and the scroller clips there.
                    .padding(1.0)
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
                                        chart_pie(&ChartPie::new(config, &pie_row, 200.0).arc_width(Some(30.0)))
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

/// The React chart-demo dataset, in order from April 1 through April 30, 2024.
const APRIL: [[u16; 2]; 30] = [
    [222, 150],
    [97, 180],
    [167, 120],
    [242, 260],
    [373, 290],
    [301, 340],
    [245, 180],
    [409, 320],
    [59, 110],
    [261, 190],
    [327, 350],
    [292, 210],
    [342, 380],
    [137, 220],
    [120, 170],
    [138, 190],
    [446, 360],
    [364, 410],
    [243, 180],
    [89, 150],
    [137, 200],
    [224, 170],
    [138, 230],
    [387, 290],
    [215, 250],
    [75, 130],
    [383, 420],
    [122, 180],
    [315, 240],
    [454, 380],
];

fn interactive_bar_chart() -> gui::Div {
    use shadcn::theme::ColorRole::{Border, Muted, MutedForeground};
    let mobile_active = gui::Signal::new(false);
    let theme = shadcn::use_theme();
    let design = shadcn::use_design();
    let title_style = move || theme.text(design.card().title);
    let selectors = gui::row(|lay| {
        for (mobile, label) in [(false, "Desktop"), (true, "Mobile")] {
            let sum: u32 = APRIL
                .iter()
                .map(|&[desktop, phone]| u32::from(if mobile { phone } else { desktop }))
                .sum();
            lay.hug(
                shadcn::button(shadcn::ButtonVariant::Ghost, shadcn::ButtonSize::Default)
                    .on_click(move |_| mobile_active.set(mobile))
                    .height(Length::Auto)
                    .radius(0.0)
                    .padding_y(24.0)
                    .padding_x(32.0)
                    .border(0.0)
                    .border_left(1.0)
                    .border_color(move || theme.color(Border))
                    .background(move || {
                        theme
                            .color(Muted)
                            .opacity(if mobile_active.get() == mobile { 0.5 } else { 0.0 })
                    })
                    .child(
                        gui::column(|lay| {
                            lay.hug(
                                text(label)
                                    .text_size(12.0)
                                    .line_height(16.0)
                                    .font_weight(400)
                                    .text_color(move || theme.color(MutedForeground)),
                            );
                            lay.hug(
                                text(format!("{},{:03}", sum / 1000, sum % 1000))
                                    .text_size(30.0)
                                    .line_height(30.0)
                                    .font_weight(700),
                            );
                        })
                        .align_items(Align::Start)
                        .gap(4.0),
                    ),
            );
        }
    });
    shadcn::card(|card| {
        card.padding_top(0.0)
            .padding_bottom(16.0)
            .header(|header| {
                header
                    .display(Display::Flex)
                    .flex_direction(FlexDirection::Row)
                    .align_items(Align::Center)
                    .justify_content(Justify::Between)
                    .padding(0.0)
                    .border_bottom(1.0)
                    .border_color(move || theme.color(Border))
                    .child(
                        gui::column(|lay| {
                            lay.hug(
                                text("Bar Chart - Interactive")
                                    .text_size(move || title_style().size)
                                    .font_weight(move || title_style().weight)
                                    .line_height(move || LineHeight::Px(title_style().line_height)),
                            );
                            lay.hug(
                                text("Showing total visitors for the last 3 months")
                                    .text_size(14.0)
                                    .text_color(move || theme.color(MutedForeground)),
                            );
                        })
                        .padding_x(24.0)
                        .gap(4.0),
                    )
                    .child(selectors)
            })
            .content(|content| {
                content.padding(24.0).child(
                    chart_container(|lay| {
                        lay.fill(
                            1.0,
                            chart_xy(move || {
                                let mobile = mobile_active.get();
                                let (label, role) = if mobile {
                                    ("Mobile", Chart1)
                                } else {
                                    ("Desktop", Chart2)
                                };
                                let data = APRIL
                                    .iter()
                                    .zip(0u16..)
                                    .map(|(&[desktop, phone], i)| {
                                        let day = i.saturating_add(1);
                                        ChartRow::new(
                                            f32::from(i),
                                            // The reference keeps the last tick and every third tick before it.
                                            if day.is_multiple_of(3) {
                                                format!("Apr {day}")
                                            } else {
                                                String::new()
                                            },
                                            format!("Apr {day}, 2024"),
                                            vec![f32::from(if mobile { phone } else { desktop })],
                                        )
                                    })
                                    .collect();
                                ChartXy::new(
                                    ChartMark::Bar {
                                        group_padding: 0.2,
                                        bar_padding: 0.0,
                                        // `chart-demo` gives its bars no radius.
                                        radius: Corners::all(0.0),
                                    },
                                    vec![series(label, theme.color(role))],
                                    data,
                                )
                                .x_tick_margin(Some(8.0))
                                .horizontal_grid(true)
                                .crosshair(Some(ChartCrosshair::default()))
                            }),
                        );
                    })
                    .width(pct(100.0))
                    .height(250.0)
                    .padding_x(12.0),
                )
            })
    })
    .width(pct(100.0))
}

/// The gallery plots judged against their mapped examples.
fn demos() -> gui::Div {
    let months = rows(true);
    let fixed = [
        series("Desktop", gui::Color::hex(0x25_63_eb)),
        series("Mobile", gui::Color::hex(0x60_a5_fa)),
    ];
    // Recharts' default 10% clearance on each side of the band and 4px between
    // bars; the examples give each `<Bar radius={4}>`.
    let full = |axes: bool, crosshair: bool| {
        ChartXy::new(
            ChartMark::Bar {
                group_padding: 0.2,
                bar_padding: 4.0,
                radius: Corners::all(4.0),
            },
            fixed.to_vec(),
            months.clone(),
        )
        .x_tick_margin(axes.then_some(10.0))
        .horizontal_grid(axes)
        .crosshair(crosshair.then(ChartCrosshair::default))
    };
    let plain = full(false, false);
    let axes = full(true, false);
    let tooltip = full(true, true);
    // The legend's `pt-3` and 16px line come out of the container's height.
    let legend = full(true, true);
    // Recharts' Cartesian charts reserve a five-pixel margin on each side.
    let plot = |chart, legend| {
        // Size the frame first so the plot and legend share a single aspect-ratio box.
        div()
            .width(pct(100.0))
            .aspect_ratio(16.0 / 9.0)
            .position(Position::Relative)
            .child(
                chart_container(|lay| {
                    lay.fill(1.0, chart_xy(chart));
                    if let Some(config) = legend {
                        lay.hug(chart_legend_content(config));
                    }
                })
                .position(Position::Absolute)
                .padding(5.0)
                .left(0.0)
                .top(0.0)
                .height(pct(100.0)),
            )
    };
    div()
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(32.0)
        .child(demo("ChartDemo.vue", interactive_bar_chart()))
        .child(demo("ChartBarDemo.vue", plot(plain, None)))
        .child(demo("ChartBarDemoAxis.vue", plot(axes, None)))
        .child(demo("ChartBarDemoLegend.vue", plot(legend, Some(&fixed))))
        .child(demo("ChartBarDemoTooltip.vue", plot(tooltip, None)))
}

/// The centre of the `n`th (from 0) node the debug tools name `name`, moved
/// `dy` down.
fn nth_named(s: &Shot, name: &str, n: usize, dy: f32) -> Result<(f32, f32), ScenarioError> {
    s.last()
        .walk()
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
