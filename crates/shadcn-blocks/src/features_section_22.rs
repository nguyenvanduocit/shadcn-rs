use std::rc::Rc;

use gui::prelude::*;
use gui::{Div, Icon, div, icon, text};
use shadcn::theme::{ColorRole, use_theme};
use shadcn::{BadgeVariant, ButtonSize, ButtonVariant, badge, button};

/// A marketing section for an analytics product. The two calls to action
/// delegate navigation to the host application.
pub fn features_section_22(
    on_get_started: impl Fn() + 'static,
    on_view_pricing: impl Fn() + 'static,
) -> impl IntoElement {
    let on_get_started = Rc::new(on_get_started);
    let on_view_pricing = Rc::new(on_view_pricing);
    gui::component::once::component(move || {
        let theme = use_theme();
        let intro = div()
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .gap(12.0)
            .child(badge(BadgeVariant::Outline).align_self(Align::Start).child("Features"))
            .child(
                text("Make better decisions with your marketing data")
                    .role(gui::Role::Heading)
                    .text_size(32.0)
                    .line_height(38.0)
                    .font_weight(650),
            )
            .child(muted(
                "See where growth comes from with live analytics and customizable dashboards.",
            ))
            .child(
                div()
                    .display(Display::Flex)
                    .flex_wrap(true)
                    .gap(8.0)
                    .child(
                        button(ButtonVariant::Default, ButtonSize::Default)
                            .named("features-get-started")
                            .on_click(move |_| on_get_started())
                            .child("Get started free")
                            .child(icon(Icon::ArrowUpRight)),
                    )
                    .child(
                        button(ButtonVariant::Outline, ButtonSize::Default)
                            .named("features-view-pricing")
                            .on_click(move |_| on_view_pricing())
                            .child("View pricing"),
                    ),
            );
        div()
            .named("features-section-22")
            .width(pct(100.0))
            .padding(24.0)
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .gap(24.0)
            .text_color(move || theme.color(ColorRole::Foreground))
            .child(intro)
            .child(
                div().display(Display::Flex).flex_wrap(true).gap(12.0).children([
                    feature(
                        Icon::Search,
                        "SEO",
                        "See which searches bring people to your site.",
                        metrics([("Search impressions", "38.4k"), ("Average position", "4.2")]),
                    ),
                    feature(
                        Icon::Globe,
                        "Cross-platform integration",
                        "Bring campaign data from several channels into one view.",
                        metrics([("Search", "Connected"), ("Social", "Connected"), ("Email", "Connected")]),
                    ),
                    feature(
                        Icon::Activity,
                        "Customizable dashboards",
                        "Build a view around the metrics your team uses.",
                        div()
                            .display(Display::Flex)
                            .flex_direction(FlexDirection::Column)
                            .gap(10.0)
                            .child(metrics([("Weekly revenue", "$5,600"), ("Net profit", "$1,623")]))
                            .child(weekly_chart()),
                    ),
                    feature(
                        Icon::Globe,
                        "Social media marketing",
                        "Track how individual campaigns reach and engage audiences.",
                        metrics([("Campaign reach", "24.8k"), ("Engagement", "6.3%")]),
                    ),
                    feature(
                        Icon::Activity,
                        "Real-time analytics",
                        "Monitor sessions and orders as campaigns are running.",
                        metrics([("Active sessions", "128"), ("Orders today", "46")]),
                    ),
                ]),
            )
    })
}

fn muted(copy: &'static str) -> Div {
    let theme = use_theme();
    div()
        .text_color(move || theme.color(ColorRole::MutedForeground))
        .text_size(14.0)
        .line_height(20.0)
        .child(copy)
}

fn feature(glyph: Icon, title: &'static str, description: &'static str, preview: Div) -> Div {
    let theme = use_theme();
    div()
        .flex(Flex::AUTO)
        .width(248.0)
        .max_width(pct(100.0))
        .padding(16.0)
        .radius(12.0)
        .border(1.0)
        .border_color(move || theme.color(ColorRole::Border))
        .background(move || theme.color(ColorRole::Card))
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(10.0)
        .child(icon(glyph).width(18.0).height(18.0))
        .child(text(title).role(gui::Role::Heading).text_size(17.0).font_weight(600))
        .child(muted(description))
        .child(
            preview
                .padding(12.0)
                .radius(8.0)
                .background(move || theme.color(ColorRole::Muted)),
        )
}

fn metrics<const N: usize>(entries: [(&'static str, &'static str); N]) -> Div {
    div()
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(6.0)
        .children(entries.map(|(label, value)| {
            div()
                .display(Display::Flex)
                .flex_wrap(true)
                .justify_content(Justify::Between)
                .gap(6.0)
                .child(muted(label))
                .child(text(value).text_size(14.0).font_weight(600))
        }))
}

fn weekly_chart() -> Div {
    let theme = use_theme();
    div()
        .aria_label(Some("Weekly revenue rises from Monday to Sunday".to_owned()))
        .role(gui::Role::Image)
        .display(Display::Flex)
        .align_items(Align::End)
        .gap(5.0)
        .children([12.0, 18.0, 16.0, 26.0, 22.0, 34.0, 40.0].map(|height| {
            div()
                .flex(Flex::grow(1.0))
                .height(height)
                .radius(3.0)
                .background(move || theme.color(ColorRole::Primary).opacity(0.74))
        }))
}
