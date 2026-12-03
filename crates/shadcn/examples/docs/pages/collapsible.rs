use gui::prelude::*;
use gui::{Icon, Modifiers, NamedKey, ScenarioError, div, icon, text};
use shadcn::{ButtonSize, ButtonVariant, CollapsibleOptions, button, collapsible};

use crate::{Render, Shot, demo, page};

fn panel() -> gui::Div {
    div()
        .radius(8.0)
        .border(1.0)
        .border_color(crate::palette_color(shadcn::theme::ColorRole::Border))
        .padding_x(16.0)
        .padding_y(8.0)
        .text_size(14.0)
        .line_height(20.0)
}

fn detail(title: &'static str, value: &'static str) -> gui::Div {
    panel()
        .child(text(title).font_weight(500))
        .child(text(value).text_color(crate::palette_color(shadcn::theme::ColorRole::MutedForeground)))
}

pub fn render() -> Render {
    page(
        "Collapsible",
        demo(
            "CollapsibleDemo.vue",
            collapsible(gui::Bind::default_value(false), CollapsibleOptions::default(), |cx| {
                let button = button(ButtonVariant::Ghost, ButtonSize::Icon)
                    .size(32.0)
                    .aria_label(Some("Toggle details".to_owned()))
                    .child(icon(Icon::ChevronsUpDown));
                let heading = cx.trigger_in(button, |trigger| {
                    div()
                        .display(Display::Flex)
                        .align_items(Align::Center)
                        .justify_content(Justify::Between)
                        .gap(16.0)
                        .padding_x(16.0)
                        .child(text("Order #4189").text_size(14.0).line_height(20.0).font_weight(600))
                        .child(trigger)
                });
                cx.column([
                    heading,
                    cx.child(
                        panel()
                            .display(Display::Flex)
                            .align_items(Align::Center)
                            .justify_content(Justify::Between)
                            .child(
                                text("Status")
                                    .text_color(crate::palette_color(shadcn::theme::ColorRole::MutedForeground)),
                            )
                            .child(text("Shipped").font_weight(500)),
                    ),
                    cx.content(
                        gui::column(|rows| {
                            rows.hug(detail("Shipping address", "100 Market St, San Francisco"));
                            rows.hug(detail("Items", "2x Studio Headphones"));
                        })
                        .gap(8.0),
                    ),
                ])
                .width(350.0)
                .gap(8.0)
            }),
        ),
    )
}

pub fn script(s: &mut Shot) -> Result<(), ScenarioError> {
    s.frame("closed")?;
    // The toggle is the icon button at the right end of the heading's row.
    let (_, y) = s.locate("Order #4189")?;
    s.click(32.0 + 350.0 - 16.0 - 16.0, y);
    s.frame("clicked open")?;
    s.press(NamedKey::Tab, Modifiers::default());
    s.press(NamedKey::Enter, Modifiers::default());
    s.frame("tab and enter close")?;
    Ok(())
}
