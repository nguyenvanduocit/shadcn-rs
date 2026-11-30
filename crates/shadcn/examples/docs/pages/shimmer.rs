use gui::prelude::*;
use gui::{Color, Div, ScenarioError, Signal, Text, div, text};
use shadcn::{ButtonSize, ButtonVariant, Shimmer, ShimmerExt, button, use_theme};

use crate::{Render, Shot, demo, page};

const LABEL: &str = "Generating response\u{2026}";

pub fn render() -> Render {
    let replayed = Signal::labeled("replayed", 0_u64);
    Box::new(move || {
        page(
            "Shimmer",
            gui::column(|lay| {
                lay.hug(demo(
                    "ShimmerDemo.vue",
                    div()
                        .display(Display::Flex)
                        .align_items(Align::Center)
                        .justify_content(Justify::Center)
                        .height(pct(100.0))
                        .width(pct(100.0))
                        .child(
                            text(LABEL)
                                .text_size(14.0)
                                .line_height(20.0)
                                .text_color(
                                    use_theme()
                                        .bind_ink(shadcn::theme::Tone::role(shadcn::theme::ColorRole::MutedForeground)),
                                )
                                .shimmer(Shimmer::default()),
                        ),
                ));
                lay.hug(demo(
                    "ShimmerAngleDemo.vue",
                    pair(
                        (Shimmer::default(), "shimmer"),
                        (Shimmer::default().angle(45.0), "shimmer-angle-45"),
                    ),
                ));
                lay.hug(demo(
                    "ShimmerColorDemo.vue",
                    muted(
                        div()
                            .display(Display::Flex)
                            .flex_direction(FlexDirection::Column)
                            .align_items(Align::Center)
                            .gap(8.0),
                    )
                    .child(text(LABEL).shimmer(Shimmer::default().color(blue_500().opacity(0.6))))
                    .child(text(LABEL).shimmer(Shimmer::default().color(Color::hex(0x0037_8add)))),
                ));
                lay.hug(demo(
                    "ShimmerDisablingDemo.vue",
                    // `md:shimmer-none`: the verdict's 1280px viewport is past `md`.
                    muted(
                        div()
                            .display(Display::Flex)
                            .flex_direction(FlexDirection::Column)
                            .align_items(Align::Center)
                            .gap(12.0),
                    )
                    .child(text(LABEL))
                    .child(caption("shimmer md:shimmer-none")),
                ));
                lay.hug(demo(
                    "ShimmerDurationDemo.vue",
                    pair(
                        (Shimmer::default(), "shimmer"),
                        (Shimmer::default().duration_ms(1000.0), "shimmer-duration-1000"),
                    ),
                ));
                lay.hug(demo(
                    "ShimmerPlayOnceDemo.vue",
                    gui::column(|lay| {
                        lay.hug(
                            // Vue's `:key="key"`: a new node, a new sweep.
                            gui::component::dynamic_view(
                                move || replayed.get(),
                                |_| {
                                    text(LABEL)
                                        .text_size(14.0)
                                        .line_height(20.0)
                                        .text_color(use_theme().bind_ink(shadcn::theme::Tone::role(
                                            shadcn::theme::ColorRole::MutedForeground,
                                        )))
                                        .shimmer(Shimmer::default().duration_ms(1100.0).once())
                                },
                            ),
                        );
                        lay.hug(
                            button(ButtonVariant::Outline, ButtonSize::Sm)
                                .on_click(move |_| replayed.update(|k| *k = k.wrapping_add(1)))
                                .child("Replay"),
                        );
                    })
                    .align_items(Align::Center)
                    .gap(16.0),
                ));
                lay.hug(demo(
                    "ShimmerRTLDemo.vue",
                    muted(
                        div()
                            .margin_x(Length::Auto)
                            .display(Display::Grid)
                            .width(pct(100.0))
                            .max_width(512.0)
                            .gap(24.0)
                            .text_align(TextAlign::Center)
                            .grid_columns(Tracks::repeat(2, Track::Fr(1.0))),
                    )
                    .child(
                        gui::column(|lay| {
                            lay.hug(text(LABEL).direction(Direction::Ltr).shimmer(Shimmer::default()));
                            lay.hug(caption("dir=\"ltr\""));
                        })
                        .gap(12.0),
                    )
                    .child(
                        gui::column(|lay| {
                            lay.hug(
                                text("جارٍ إنشاء الرد\u{2026}")
                                    .direction(Direction::Rtl)
                                    .shimmer(Shimmer::default().reverse()),
                            );
                            lay.hug(caption("dir=\"rtl\""));
                        })
                        .gap(12.0),
                    ),
                ));
                lay.hug(demo(
                    "ShimmerSpreadDemo.vue",
                    pair(
                        (Shimmer::default().spread(16.0), "shimmer-spread-4"),
                        (Shimmer::default().spread(96.0), "shimmer-spread-24"),
                    ),
                ));
            })
            .gap(32.0),
        )
    })
}

/// Tailwind's `blue-500`.
fn blue_500() -> Color {
    shadcn::Theme::default()
        .accent(shadcn::theme::Accent::Blue)
        .colors
        .light
        .get(shadcn::theme::ColorRole::Chart2)
        .into()
}

/// `text-sm text-muted-foreground`, which the demos set on their root.
fn muted(d: Div) -> Div {
    d.text_size(14.0)
        .line_height(20.0)
        .text_color(use_theme().bind_ink(shadcn::theme::Tone::role(shadcn::theme::ColorRole::MutedForeground)))
}

/// `<p class="font-mono text-xs">`: the class a column demonstrates.
fn caption(label: &str) -> Text {
    text(label)
        .font_family(FontFamily::GEIST_MONO)
        .text_size(12.0)
        .line_height(16.0)
}

/// Two shimmers side by side, each over the class it shows
/// (`mx-auto grid w-full max-w-lg gap-6 text-center sm:grid-cols-2`).
fn pair(left: (Shimmer, &str), right: (Shimmer, &str)) -> Div {
    let column = |(shimmer, label): (Shimmer, &str)| {
        gui::column(|lay| {
            lay.hug(text(LABEL).shimmer(shimmer));
            lay.hug(caption(label));
        })
        .gap(12.0)
    };
    muted(
        div()
            .margin_x(Length::Auto)
            .display(Display::Grid)
            .width(pct(100.0))
            .max_width(512.0)
            .gap(24.0)
            .text_align(TextAlign::Center)
            .grid_columns(Tracks::repeat(2, Track::Fr(1.0))),
    )
    .child(column(left))
    .child(column(right))
}

pub fn script(s: &mut Shot) -> Result<(), ScenarioError> {
    s.frame("sweeps start left of the text")?;
    s.at(1.0);
    s.frame("highlight mid-sweep")?;
    s.click_text("Replay")?;
    s.at(1.55);
    s.frame("replayed sweep mid-way")?;
    Ok(())
}
