//! The dashboard: four figures in cards, tabs over a revenue chart and the
//! recent activity, whose card has a context menu.

use gui::prelude::*;
use gui::{Bind, Div, Element, Icon, Signal, div, icon, text, text_bound};
use shadcn::{
    BadgeVariant, ChartCrosshair, ChartIndicator, ChartMark, ChartRow, ChartSeries, ChartXy, MenuItem, badge,
    chart_container, chart_legend_content, chart_xy, context_menu, context_menu_content, context_menu_item,
    context_menu_label, context_menu_separator, context_menu_shortcut, context_menu_trigger, tabs, theme, toast,
};

use super::frame;

/// Each month: its first day (days since Jan 1), tick, label, this year and last.
const MONTHS: [(f32, &str, &str, f32, f32); 6] = [
    (0.0, "Jan", "January", 4200.0, 3100.0),
    (31.0, "Feb", "February", 5300.0, 3900.0),
    (59.0, "Mar", "March", 4800.0, 4100.0),
    (90.0, "Apr", "April", 6100.0, 4400.0),
    (120.0, "May", "May", 5900.0, 5000.0),
    (151.0, "Jun", "June", 7200.0, 5200.0),
];

/// The figures across the top: title, value, change.
const FIGURES: [(&str, &str, &str); 4] = [
    ("Total Revenue", "$45,231.89", "+20.1% from last month"),
    ("Subscriptions", "+2,350", "+180.1% from last month"),
    ("Sales", "+12,234", "+19% from last month"),
    ("Active Now", "+573", "+201 since last hour"),
];

/// The recent activity: who, what, when.
const ACTIVITY: [(&str, &str, &str); 5] = [
    ("Olivia Martin", "Upgraded to Pro", "2m ago"),
    ("Jackson Lee", "Paid invoice #1042", "14m ago"),
    ("Isabella Nguyen", "Invited 3 members", "1h ago"),
    ("William Kim", "Cancelled a subscription", "3h ago"),
    ("Sofia Davis", "Created a project", "yesterday"),
];

pub fn body() -> Element {
    let figures = div()
        .named("figures")
        .display(Display::Grid)
        // Two by two: four across leave a card narrower than its title in the docs' column.
        .grid_columns(Tracks::repeat(2, Track::Fr(1.0)))
        .gap(16.0)
        .children(FIGURES.map(|(title, value, change)| figure(title, value, change)));
    let last = Signal::labeled("last activity action", String::from("none"));
    let tabs = tabs(Bind::default_value("overview".to_owned()), move |cx| {
        vec![
            cx.list(|l| vec![l.trigger("overview", "Overview"), l.trigger("activity", "Activity")]),
            cx.content("overview").child(revenue()).finish(),
            cx.content("activity").child(activity(last)).finish(),
        ]
    });
    frame(
        "Dashboard",
        "How the business did this half year.",
        div()
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .gap(16.0)
            .child(figures)
            .child(tabs),
    )
    .child(crate::page_toaster())
    .into_element()
}

fn figure(title: &str, value: &str, change: &str) -> Div {
    let t = theme();
    shadcn::card(|card| {
        card.header(|header| header.description(title).title(value))
            .content(|content| {
                content.child(
                    text(change.to_owned())
                        .text_size(12.0)
                        .line_height(16.0)
                        .text_color(t.muted_foreground),
                )
            })
    })
}

fn revenue() -> Div {
    let handle = shadcn::use_theme();
    let config = move || {
        let [c1, c2, ..] = handle.colors().chart;
        vec![
            ChartSeries::new("This year".to_owned(), c1),
            ChartSeries::new("Last year".to_owned(), c2),
        ]
    };
    let rows: Vec<ChartRow> = MONTHS
        .iter()
        .map(|(x, tick, label, now, then)| {
            ChartRow::new(*x, (*tick).to_owned(), (*label).to_owned(), vec![*now, *then])
        })
        .collect();
    let chart = move || {
        ChartXy::new(
            ChartMark::Bar {
                group_padding: 0.2,
                bar_padding: 4.0,
                // shadcn's grouped bars (`chart-bar-multiple`): `radius={4}`.
                radius: Corners::all(4.0),
            },
            config(),
            rows.clone(),
        )
        .x_tick_margin(Some(12.0))
        .y_axis(true)
        .horizontal_grid(true)
        .crosshair(Some(
            ChartCrosshair::default()
                .indicator(ChartIndicator::Dot)
                .hide_label(false),
        ))
    };
    shadcn::card(|card| {
        card.named("revenue")
            .header(|header| header.title("Revenue").description("January - June, against last year"))
            .content(|content| {
                content.child(chart_container(|lay| {
                    lay.hug(chart_xy(chart));
                    lay.hug(chart_legend_content(&config()));
                }))
            })
    })
}

fn activity(last: Signal<String>) -> Div {
    let t = theme();
    let rows = div()
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(12.0)
        .children(ACTIVITY.map(|(who, what, when)| {
            div()
                .display(Display::Flex)
                .align_items(Align::Center)
                .gap(12.0)
                .child(
                    div()
                        .flex(Flex::grow(1.0))
                        .display(Display::Flex)
                        .flex_direction(FlexDirection::Column)
                        .child(text(who).font_weight(500))
                        .child(text(what).text_color(t.muted_foreground)),
                )
                .child(badge(BadgeVariant::Secondary).child(when))
        }));
    let area = div()
        .named("activity-area")
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(12.0)
        .child(rows)
        .child(
            text("Right-click the list for actions.")
                .text_size(12.0)
                .line_height(16.0)
                .text_color(t.muted_foreground),
        );
    let item = move |name: &'static str, glyph: Icon, keys: &str| {
        context_menu_item(name, MenuItem::default())
            .on_select(move |_| {
                last.set(name.to_owned());
                toast::success(format!("{name}: done"));
            })
            .child(icon(glyph).text_color(t.muted_foreground))
            .child(name)
            .child(context_menu_shortcut(keys))
    };
    let menu = context_menu().child(context_menu_trigger(area)).child(
        context_menu_content()
            .width(220.0)
            .child(context_menu_label("Activity", false))
            .child(context_menu_separator())
            .child(item("Refresh", Icon::RefreshCw, "⌘R"))
            .child(item("Export CSV", Icon::Download, "⌘E"))
            .child(item("Archive all", Icon::Inbox, "⌘⌫")),
    );
    shadcn::card(|card| {
        card.named("activity")
            .header(|header| {
                header
                    .title("Recent Activity")
                    .description("What happened across the workspace.")
            })
            .content(|content| content.child(menu))
            .content(|content| {
                content.child(
                    text_bound(move || format!("Last action: {}", last.get()))
                        .text_size(12.0)
                        .line_height(16.0)
                        .text_color(t.muted_foreground),
                )
            })
    })
}
