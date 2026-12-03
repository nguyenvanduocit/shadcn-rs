use gui::prelude::*;
use gui::{Icon, ScenarioError, TextField, div, icon};
use shadcn::{
    BadgeVariant, ButtonSize, ButtonVariant, EmptyMediaVariant, InputGroupAlign, InputGroupButtonSize,
    ItemMediaVariant, ItemSize, ItemVariant, badge, button, input_group, input_group_addon, input_group_button,
    input_group_input, input_group_textarea, progress, spinner, spinner_of,
};

use crate::{Render, Shot, demo, page};

/// Tailwind's `red-500`, `green-500`, `blue-500`, `yellow-500`, `purple-500`.
use shadcn::theme::{Accent, ColorRole};
const COLORS: [Accent; 5] = [Accent::Red, Accent::Green, Accent::Blue, Accent::Yellow, Accent::Purple];

pub fn render() -> Render {
    let message = TextField::new("");
    let long_message = TextField::new("");
    page(
        "Spinner",
        div()
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .gap(24.0)
            .child(demo(
                "SpinnerBasic.vue",
                gui::column(|lay| {
                    lay.hug(spinner());
                })
                .align_items(Align::Center)
                .justify_content(Justify::Center)
                .gap(32.0),
            ))
            .child(demo(
                "SpinnerDemo.vue",
                gui::column(|lay| {
                    lay.hug(shadcn::item(ItemVariant::Muted, ItemSize::Default, |item| {
                        item.radius(16.0 * 0.8)
                            .media(ItemMediaVariant::Default, |media| media.child(spinner()))
                            .content(|content| content.title("Processing payment..."))
                            .content(|content| {
                                content.flex(Flex::NONE).justify_content(Justify::End).child(
                                    gui::text("$100.00")
                                        .text_size(14.0)
                                        .line_height(20.0)
                                        .tabular_nums(true),
                                )
                            })
                    }));
                })
                .width(pct(100.0))
                .max_width(320.0)
                .gap(16.0),
            ))
            .child(demo(
                "SpinnerSizeDemo.vue",
                gui::row(|lay| {
                    lay.hug(spinner().size(12.0));
                    lay.hug(spinner().size(16.0));
                    lay.hug(spinner().size(24.0));
                    lay.hug(spinner().size(32.0));
                })
                .align_items(Align::Center)
                .gap(24.0),
            ))
            .child(demo(
                "SpinnerColorDemo.vue",
                gui::row(|lay| {
                    for accent in COLORS {
                        let color = shadcn::Theme::default()
                            .accent(accent)
                            .colors
                            .light
                            .get(ColorRole::Chart2);
                        lay.hug(spinner().size(24.0).text_color(gui::Color::from(color)));
                    }
                })
                .align_items(Align::Center)
                .gap(24.0),
            ))
            .child(demo(
                "SpinnerBadgeDemo.vue",
                gui::row(|lay| {
                    lay.hug(badge(BadgeVariant::Default).icon_start(spinner()).child("Syncing"));
                    lay.hug(badge(BadgeVariant::Secondary).icon_start(spinner()).child("Updating"));
                    lay.hug(badge(BadgeVariant::Outline).icon_start(spinner()).child("Processing"));
                })
                .align_items(Align::Center)
                .gap(16.0),
            ))
            .child(demo(
                "SpinnerButtonDemo.vue",
                gui::column(|lay| {
                    for child in [
                        (ButtonVariant::Default, "Loading..."),
                        (ButtonVariant::Outline, "Please wait"),
                        (ButtonVariant::Secondary, "Processing"),
                    ]
                    .map(|(variant, label)| {
                        button(variant, ButtonSize::Sm)
                            .disabled(true)
                            .icon_start(spinner())
                            .child(label)
                    }) {
                        lay.hug(child);
                    }
                })
                .align_items(Align::Center)
                .gap(16.0),
            ))
            .child(demo(
                "SpinnerEmptyDemo.vue",
                shadcn::empty(|empty| {
                    empty
                        .width(pct(100.0))
                        .header(|header| {
                            // The spinner keeps its own `size-4` on the tile.
                            header
                                .media(EmptyMediaVariant::Icon, |media| media.child(spinner()))
                                .title("Processing your request")
                                .description("Please wait while we process your request. Do not refresh the page.")
                        })
                        .content(|content| {
                            content.child(button(ButtonVariant::Outline, ButtonSize::Sm).child("Cancel"))
                        })
                }),
            ))
            .child(demo(
                "SpinnerCustomDemo.vue",
                gui::row(|lay| {
                    lay.hug(spinner_of(Icon::Loader));
                })
                .align_items(Align::Center)
                .gap(16.0),
            ))
            .child(demo(
                "SpinnerInputGroupDemo.vue",
                div()
                    .display(Display::Flex)
                    .width(pct(100.0))
                    .max_width(448.0)
                    .display(Display::Flex)
                    .flex_direction(FlexDirection::Column)
                    .gap(16.0)
                    .child(
                        input_group(
                            input_group_input(&message)
                                .placeholder("Send a message...")
                                .disabled(true),
                        )
                        .addon(input_group_addon(InputGroupAlign::InlineEnd).child(spinner())),
                    )
                    .child(
                        input_group(
                            input_group_textarea(&long_message)
                                .placeholder("Send a message...")
                                .disabled(true),
                        )
                        .addon(
                            input_group_addon(InputGroupAlign::BlockEnd)
                                .child(spinner())
                                .child("Validating...")
                                .button(
                                    input_group_button(ButtonVariant::Default, InputGroupButtonSize::Xs)
                                        .margin_left(Length::Auto)
                                        .child(icon(Icon::ArrowUp)),
                                ),
                        ),
                    ),
            ))
            .child(demo(
                "SpinnerItemDemo.vue",
                div()
                    .display(Display::Flex)
                    .width(pct(100.0))
                    .max_width(448.0)
                    .display(Display::Flex)
                    .flex_direction(FlexDirection::Column)
                    .gap(16.0)
                    // `--radius: 1rem`: the item (`rounded-md`) and its button
                    // (`rounded-md`) follow it. The media sits beside the title,
                    // as an item with a description puts it (style-vega.css:691-693).
                    .child(shadcn::item(ItemVariant::Outline, ItemSize::Default, |item| {
                        item.radius(16.0 * 0.8)
                            .media_described(ItemMediaVariant::Icon, |media| media.child(spinner()))
                            .content(|content| content.title("Downloading...").description("129 MB / 1000 MB"))
                            .actions(|actions| {
                                actions.child(
                                    button(ButtonVariant::Outline, ButtonSize::Sm)
                                        .radius(16.0 * 0.8)
                                        .child("Cancel"),
                                )
                            })
                            .footer(|section| section.child(progress(75.0)))
                    })),
            )),
    )
}

pub fn script(s: &mut Shot) -> Result<(), ScenarioError> {
    s.frame("at 0s")?;
    s.at(0.125);
    s.frame("at 0.125s, turned 45 degrees")?;
    Ok(())
}
