//! The booking page at device sizes: presets, rotate, typed sizes and handles over the breakpoint ruler, and the
//! switcher's states.

use gui::component::once::component;
use gui::prelude::*;
use gui::{Div, Element, IntoElement, NamedKey, Scenario, ScenarioError, Signal, div, text, text_bound};

use super::{Palette, kiln, labelled};
use crate::app_builder::{DeviceSize, DeviceSwitcherProps, device_switcher};
use crate::computer_use::Screen;
use crate::gallery::{click_named, example, page_frame};
use crate::theme::use_chatcn;

/// The booking page as the app writes it: it reflows with its width (wrapping rows, no fixed boxes).
pub(crate) fn studio_page(palette: impl Fn() -> Palette + Copy + 'static) -> Div {
    let card = move |when: &'static str, title: &'static str, body: &'static str, price: &'static str| {
        div()
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .gap(8.0)
            .flex_grow(1.0)
            .flex_basis(200.0)
            .padding(16.0)
            .radius(move || palette().radius)
            .border(1.0)
            .border_color(move || palette().border)
            .background(move || Some(palette().surface))
            .child(text(when).text_size(11.0).text_color(move || palette().muted))
            .child(text(title).text_size(15.0).font_weight(600))
            .child(
                text(body)
                    .text_size(13.0)
                    .line_height(1.5)
                    .text_color(move || palette().muted),
            )
            .child(text(price).text_size(13.0).font_weight(600))
    };
    let button = move |words: &'static str, solid: bool| {
        div()
            .padding_x(18.0)
            .height(40.0)
            .display(Display::Flex)
            .align_items(Align::Center)
            .radius(move || palette().radius)
            .border(1.0)
            .border_color(move || if solid { palette().primary } else { palette().border })
            .background(move || Some(if solid { palette().primary } else { palette().surface }))
            .text_color(move || if solid { palette().on_primary } else { palette().text })
            .text_size(14.0)
            .font_weight(500)
            .child(text(words))
    };
    div()
        .named("mock-studio")
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .min_height(Length::Fraction(1.0))
        .background(move || Some(palette().bg))
        .text_color(move || palette().text)
        .child(
            div()
                .display(Display::Flex)
                .align_items(Align::Center)
                .flex_wrap(true)
                .gap(20.0)
                .padding_x(24.0)
                .padding_y(14.0)
                .border_bottom(1.0)
                .border_color(move || palette().border)
                .child(text("Fern Street Clay").text_size(15.0).font_weight(600))
                .child(
                    div()
                        .display(Display::Flex)
                        .gap(14.0)
                        .flex_grow(1.0)
                        .text_size(13.0)
                        .text_color(move || palette().muted)
                        .child(text("Classes"))
                        .child(text("Open studio"))
                        .child(text("Memberships")),
                )
                .child(button("Book a class", false)),
        )
        .child(
            div()
                .display(Display::Flex)
                .flex_wrap(true)
                .align_items(Align::End)
                .gap(24.0)
                .padding_x(24.0)
                .padding_y(40.0)
                .child(
                    div()
                        .display(Display::Flex)
                        .flex_direction(FlexDirection::Column)
                        .gap(14.0)
                        .flex_grow(2.0)
                        .flex_basis(300.0)
                        .child(
                            text("Make something with your hands this week")
                                .text_size(40.0)
                                .font_weight(600)
                                .line_height(1.1),
                        )
                        .child(
                            text(
                                "Small wheel and handbuilding classes in a converted print shop. Eight students, two \
                                  instructors, clay and firing included.",
                            )
                            .text_size(14.0)
                            .line_height(1.6)
                            .text_color(move || palette().muted),
                        )
                        .child(
                            div()
                                .display(Display::Flex)
                                .flex_wrap(true)
                                .gap(10.0)
                                .child(button("See this week's classes", true))
                                .child(button("Gift a class", false)),
                        ),
                )
                .child(
                    div()
                        .display(Display::Flex)
                        .flex_direction(FlexDirection::Column)
                        .gap(8.0)
                        .flex_grow(1.0)
                        .flex_basis(220.0)
                        .padding(20.0)
                        .radius(move || palette().radius * 1.6)
                        .background(move || Some(palette().tint))
                        .child(text("Next class").text_size(12.0).text_color(move || palette().muted))
                        .child(text("Wheel throwing 101").text_size(17.0).font_weight(600))
                        .child(text("Tue 18:30 to 20:30 · 6 of 8 left").text_size(12.0)),
                ),
        )
        .child(
            div()
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .gap(12.0)
                .padding_x(24.0)
                .padding_bottom(32.0)
                .child(text("This week").text_size(18.0).font_weight(600))
                .child(
                    div()
                        .display(Display::Flex)
                        .flex_wrap(true)
                        .gap(12.0)
                        .child(card(
                            "Tue 18:30",
                            "Wheel throwing 101",
                            "Center, open and pull your first cylinders.",
                            "$240",
                        ))
                        .child(card(
                            "Sat 10:00",
                            "Handbuilding: tiles",
                            "Slab plates and pressed tiles.",
                            "$68",
                        ))
                        .child(card(
                            "Thu 19:00",
                            "Glaze lab",
                            "Test tiles, layering and what cone 6 does to iron.",
                            "$45",
                        )),
                ),
        )
}

/// The demo, what it reported, then the states.
pub fn render() -> Element {
    component(|| {
        let c = use_chatcn();
        let told: Signal<Option<String>> = Signal::new(None);
        let screen = Screen::new(|| studio_page(kiln).into_element());
        let (s2, s3, s4) = (screen.clone(), screen.clone(), screen.clone());
        page_frame(
            "Device switcher",
            "Pick a device, rotate it, type a width or drag a handle and watch the breakpoint ruler. The page is built \
             at the real width and scaled down to fit.",
            [
                example(
                    "The booking page on a tablet",
                    div()
                        .display(Display::Flex)
                        .flex_direction(FlexDirection::Column)
                        .gap(10.0)
                        .width(980.0)
                        .child(
                            device_switcher(DeviceSwitcherProps::default().screen_slot(screen).on_size_change(
                                move |s, preset| {
                                    told.set(Some(format!(
                                        "{} by {}{}",
                                        s.width,
                                        s.height,
                                        preset.map(|p| format!(", {p}")).unwrap_or_default()
                                    )));
                                },
                            ))
                            .default_size(DeviceSize::new(820.0, 1180.0)),
                        )
                        .child(
                            text_bound(move || told.get().unwrap_or_else(|| "No change yet".to_owned()))
                                .named("device-switcher-demo-told")
                                .text_size(12.0)
                                .text_color(move || c.get().fg_muted),
                        ),
                ),
                example(
                    "States",
                    div()
                        .display(Display::Flex)
                        .flex_direction(FlexDirection::Column)
                        .gap(16.0)
                        .width(980.0)
                        .child(
                            div()
                                .display(Display::Flex)
                                .gap(16.0)
                                .child(labelled(
                                    "Phone, landscape",
                                    div().width(482.0).child(
                                        device_switcher(DeviceSwitcherProps::default().screen_slot(s2).height(360.0))
                                            .default_size(DeviceSize::new(844.0, 390.0)),
                                    ),
                                ))
                                .child(labelled(
                                    "Custom width between md and lg",
                                    div().width(482.0).child(
                                        device_switcher(DeviceSwitcherProps::default().screen_slot(s3).height(360.0))
                                            .default_size(DeviceSize::new(912.0, 700.0)),
                                    ),
                                )),
                        )
                        .child(
                            div()
                                .display(Display::Flex)
                                .gap(16.0)
                                .child(labelled(
                                    "Nothing built yet",
                                    div().width(482.0).child(
                                        device_switcher(DeviceSwitcherProps::default().height(360.0))
                                            .default_size(DeviceSize::new(1440.0, 900.0)),
                                    ),
                                ))
                                .child(labelled(
                                    "Disabled while building",
                                    div().width(482.0).child(
                                        device_switcher(
                                            DeviceSwitcherProps::default()
                                                .screen_slot(s4)
                                                .height(360.0)
                                                .disabled(true),
                                        )
                                        .default_size(DeviceSize::new(390.0, 844.0)),
                                    ),
                                )),
                        ),
                ),
            ],
        )
    })
    .into_element()
}

/// Pick the phone, rotate it, then widen it from a handle.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    click_named(s, "device-switcher-rotate")?;
    s.frame("rotated")?;
    click_named(s, "device-switcher-handle")?;
    s.press(NamedKey::ArrowLeft, gui::Modifiers::default().shift(true));
    s.settle()?;
    s.frame("wider")?;
    click_named(s, "device-switcher-mark")?;
    s.frame("sm")?;
    Ok(())
}
