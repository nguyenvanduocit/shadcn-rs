//! A scaled product composition with independently live laptop and phone viewports.
use super::plain_screen::*;
use crate::{read, use_chatcn};
use gui::component::{once::component, show};
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Computed, Element, div};
/// Which side the phone overlaps.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DeviceStackSide {
    /// Reading-order start.
    Start,
    /// Reading-order end.
    #[default]
    End,
}
/// Device case material.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DeviceStackFinish {
    /// Neutral aluminum.
    #[default]
    Silver,
    /// Dark anodized case.
    Black,
}
/// Configuration for DeviceStack.
#[derive(Clone, PartialEq)]
#[non_exhaustive]
pub struct DeviceStackProps {
    /// The side.
    pub side: DeviceStackSide,
    /// The width.
    pub width: f32,
    /// The finish.
    pub finish: DeviceStackFinish,
    /// The laptop finish.
    pub laptop_finish: Option<DeviceStackFinish>,
    /// The phone finish.
    pub phone_finish: Option<DeviceStackFinish>,
    /// The shadow.
    pub shadow: bool,
    /// The laptop props.
    pub laptop_props: FrameOptions,
    /// The phone props.
    pub phone_props: PlainScreenProps,
    /// The inert.
    pub inert: bool,
    /// The rtl.
    pub rtl: bool,
}
impl Default for DeviceStackProps {
    fn default() -> Self {
        Self {
            side: Default::default(),
            width: 880.0,
            finish: Default::default(),
            laptop_finish: Default::default(),
            phone_finish: Default::default(),
            shadow: true,
            laptop_props: FrameOptions::desktop(1440.0, 900.0),
            phone_props: Default::default(),
            inert: Default::default(),
            rtl: Default::default(),
        }
    }
}
impl DeviceStackProps {
    setters!(side: DeviceStackSide, width: f32, finish: DeviceStackFinish, laptop_finish: Option<DeviceStackFinish>, phone_finish: Option<DeviceStackFinish>, shadow: bool, laptop_props: FrameOptions, phone_props: PlainScreenProps, inert: bool, rtl: bool);
}

/// Place a laptop and a phone into a single scaled composition.
pub fn device_stack<M>(
    props: impl IntoValue<DeviceStackProps, M>,
    laptop: impl IntoElement,
    phone: impl IntoElement,
) -> Element {
    let props = props.into_value();
    let laptop = laptop.into_element();
    let phone = phone.into_element();
    component(move || {
        let data = Computed::new(move || read(&props));
        let c = use_chatcn();
        let at_end = move || data.with(|p| (p.side == DeviceStackSide::End) != p.rtl);
        let case = move |is_phone| {
            data.with(|p| {
                let finish = if is_phone { p.phone_finish } else { p.laptop_finish }.unwrap_or(p.finish);
                match finish {
                    DeviceStackFinish::Black => c.get().fg_muted.opacity(0.8),
                    DeviceStackFinish::Silver => c.get().border_strong,
                }
            })
        };
        frame_viewport(
            move || {
                let mut f = FrameOptions::desktop(880.0, 530.0);
                f.width = FrameWidth::Pixels(data.with(|p| p.width));
                f.bezel = FrameBezel::None;
                f.radius = 0.0;
                f
            },
            div()
                .named("device-stack")
                .position(Position::Relative)
                .size(pct(100.0))
                .inert(move || data.with(|p| p.inert))
                .child(
                    div()
                        .named("device-stack-laptop")
                        .position(Position::Absolute)
                        .width(700.0)
                        .top(12.0)
                        .left(move || if at_end() { 24.0 } else { 154.0 })
                        .radius(16.0)
                        .padding(9.0)
                        .background(move || case(false))
                        .child(frame_viewport(
                            move || {
                                let mut f = data.with(|p| p.laptop_props);
                                f.width = FrameWidth::Pixels(682.0);
                                f
                            },
                            laptop,
                        ))
                        .child(
                            div()
                                .height(10.0)
                                .radius(6.0)
                                .aria_hidden(true)
                                .background(move || c.get().border),
                        )
                        .child(show(
                            move || data.with(|p| p.shadow),
                            move || {
                                div()
                                    .position(Position::Absolute)
                                    .width(108.0)
                                    .top(14.0)
                                    .bottom(14.0)
                                    .left(move || if at_end() { 592.0 } else { 0.0 })
                                    .background(move || gui::Color::BLACK.opacity(0.13))
                                    .radius(14.0)
                                    .pass_through()
                                    .aria_hidden(true)
                            },
                        )),
                )
                .child(show(
                    move || data.with(|p| p.shadow),
                    move || {
                        div()
                            .position(Position::Absolute)
                            .bottom(9.0)
                            .left(move || if at_end() { 637.0 } else { 44.0 })
                            .width(186.0)
                            .height(12.0)
                            .radius(40.0)
                            .background(move || gui::Color::BLACK.opacity(0.2))
                            .pass_through()
                            .aria_hidden(true)
                    },
                ))
                .child(
                    div()
                        .named("device-stack-phone")
                        .position(Position::Absolute)
                        .bottom(14.0)
                        .left(move || if at_end() { 626.0 } else { 28.0 })
                        .width(210.0)
                        .padding(6.0)
                        .radius(31.0)
                        .background(move || case(true))
                        .child(plain_screen(
                            move || {
                                let mut p = data.with(|p| p.phone_props.clone());
                                p.frame.width = FrameWidth::Pixels(198.0);
                                p
                            },
                            phone,
                        )),
                ),
        )
    })
    .into_element()
}
