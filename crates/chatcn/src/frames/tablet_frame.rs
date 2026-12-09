//! Tablet hardware with rotation, a safe display and optional keyboard case.
use super::phone_frame::*;
use super::plain_screen::*;
use crate::{read, use_chatcn};
use gui::component::{dynamic_view, once::component, show};
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Computed, Element, div};
/// Configuration for TabletFrame.
#[derive(Clone, PartialEq)]
#[non_exhaustive]
pub struct TabletFrameProps {
    /// The hardware.
    pub hardware: HardwareFrameOptions,
    /// The orientation.
    pub orientation: DeviceOrientation,
    /// The keyboard.
    pub keyboard: bool,
    /// The status bar.
    pub status_bar: FrameStatusBar,
    /// The home indicator.
    pub home_indicator: bool,
    /// The buttons.
    pub buttons: bool,
}
impl Default for TabletFrameProps {
    fn default() -> Self {
        Self {
            hardware: HardwareFrameOptions::sized(650.0),
            orientation: Default::default(),
            keyboard: Default::default(),
            status_bar: Default::default(),
            home_indicator: true,
            buttons: true,
        }
    }
}
impl TabletFrameProps {
    setters!(hardware: HardwareFrameOptions, orientation: DeviceOrientation, keyboard: bool, status_bar: FrameStatusBar, home_indicator: bool, buttons: bool);
}

/// Render the tablet at a full logical viewport, with optional keyboard-case furniture.
pub fn tablet_frame<M>(props: impl IntoValue<TabletFrameProps, M>, children: impl IntoElement) -> Element {
    let props = props.into_value();
    let children = children.into_element();
    component(move || {
        let data = Computed::new(move || read(&props));
        let hardware = move || data.with(|p| p.hardware);
        let orient = move || data.with(|p| p.orientation);
        let turn = orientation_motion(orient);
        let size = move || rotated(FrameSize::new(862.0, 1222.0), orient());
        let keys = move || data.with(|p| p.keyboard) && orient() == DeviceOrientation::Landscape;
        let c = use_chatcn();
        frame_viewport(
            move || {
                let s = size();
                device_outer(
                    FrameSize::new(s.width, s.height + if keys() { 230.0 } else { 0.0 }),
                    hardware(),
                )
            },
            col(0.0)
                .named("tablet-frame")
                .animation(move || turn.get())
                .size(pct(100.0))
                .child(
                    shell_edge(hardware, || 36.0)
                        .width(move || size().width)
                        .height(move || size().height)
                        .padding(21.0)
                        .child(themed_screen(
                            move || hardware().screen_tone,
                            move || {
                                frame_viewport(
                                    move || {
                                        screen_options(
                                            size(),
                                            21.0,
                                            rotated(FrameSize::new(820.0, 1180.0), orient()),
                                            hardware(),
                                            Edges {
                                                top: 28.0,
                                                right: 0.0,
                                                bottom: 20.0,
                                                left: 0.0,
                                            },
                                            16.0,
                                        )
                                    },
                                    div()
                                        .named("tablet-frame-screen")
                                        .position(Position::Relative)
                                        .size(pct(100.0))
                                        .child(children)
                                        .child(
                                            div()
                                                .position(Position::Absolute)
                                                .top(4.0)
                                                .left(8.0)
                                                .right(8.0)
                                                .pass_through()
                                                .child(dynamic_view(
                                                    move || data.with(|p| p.status_bar.clone()),
                                                    move |status| match status {
                                                        FrameStatusBar::System => phone_status_bar(
                                                            PhoneStatusBarProps::default()
                                                                .layout(PhoneStatusLayout::Edges),
                                                        ),
                                                        FrameStatusBar::Hidden => Element::Empty,
                                                        FrameStatusBar::Custom(slot) => slot.render(),
                                                    },
                                                )),
                                        )
                                        .child(home_line(move || data.with(|p| p.home_indicator)))
                                        .child(glass_glare(move || hardware().glare)),
                                )
                            },
                        ))
                        .child(show(
                            move || data.with(|p| p.buttons),
                            move || {
                                div()
                                    .position(Position::Absolute)
                                    .right(0.0)
                                    .top(72.0)
                                    .width(4.0)
                                    .height(54.0)
                                    .background(move || c.get().fg_muted)
                                    .radius(2.0)
                                    .pass_through()
                                    .aria_hidden(true)
                            },
                        )),
                )
                .child(show(keys, move || {
                    col(0.0)
                        .named("tablet-keyboard-case")
                        .height(230.0)
                        .align_items(Align::Center)
                        .background(move || material(c, hardware().finish))
                        .radius(16.0)
                        .aria_hidden(true)
                        .inert(true)
                        .child(super::keyboard::keyboard(
                            super::keyboard::KeyboardProps::default()
                                .width(400.0)
                                .fn_row(super::keyboard::KeyboardFunctionRow::None),
                        ))
                })),
        )
    })
    .into_element()
}
