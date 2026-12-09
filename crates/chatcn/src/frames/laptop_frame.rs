//! Laptop display and lower deck, including wake and trackpad feedback.
use super::keyboard::{KeyboardFunctionRow, KeyboardModifiers, KeyboardProps, KeyboardView, keyboard};
use super::phone_frame::*;
use super::plain_screen::*;
use crate::{read, use_chatcn};
use gui::component::{dynamic_view, once::component, show};
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Computed, Element, div};

/// Camera looking at the laptop.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LaptopView {
    /// Display straight on.
    #[default]
    Front,
    /// From above the right corner.
    ThreeQuarter,
    /// From above the left corner.
    ThreeQuarterLeft,
    /// High above the keys.
    High,
    /// Nearly overhead.
    Top,
    /// Side profile.
    Side,
}
/// Trackpad contact with a stable gesture id.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TrackpadTap {
    /// Normalized x.
    pub x: f32,
    /// Normalized y.
    pub y: f32,
    /// Repeat id.
    pub id: String,
}
/// Configuration for LaptopFrame.
#[derive(Clone, PartialEq)]
#[non_exhaustive]
pub struct LaptopFrameProps {
    /// The hardware.
    pub hardware: HardwareFrameOptions,
    /// The view.
    pub view: LaptopView,
    /// The notch.
    pub notch: bool,
    /// The legends.
    pub legends: bool,
    /// The modifiers.
    pub modifiers: KeyboardModifiers,
    /// The camera.
    pub camera: bool,
    /// The lid angle.
    pub lid_angle: Option<f32>,
    /// The screen.
    pub screen: bool,
    /// The wake.
    pub wake: bool,
    /// The backlight.
    pub backlight: Option<f32>,
    /// The spill.
    pub spill: Option<gui::Color>,
    /// The pressed keys.
    pub pressed_keys: Vec<String>,
    /// The listen keys.
    pub listen_keys: bool,
    /// The trackpad tap.
    pub trackpad_tap: Option<TrackpadTap>,
}
impl Default for LaptopFrameProps {
    fn default() -> Self {
        Self {
            hardware: HardwareFrameOptions::sized(760.0),
            view: Default::default(),
            notch: true,
            legends: true,
            modifiers: Default::default(),
            camera: Default::default(),
            lid_angle: Default::default(),
            screen: true,
            wake: true,
            backlight: Default::default(),
            spill: Default::default(),
            pressed_keys: Default::default(),
            listen_keys: Default::default(),
            trackpad_tap: Default::default(),
        }
    }
}
impl LaptopFrameProps {
    setters!(hardware: HardwareFrameOptions, view: LaptopView, notch: bool, legends: bool, modifiers: KeyboardModifiers, camera: bool, lid_angle: Option<f32>, screen: bool, wake: bool, backlight: Option<f32>, spill: Option<gui::Color>, pressed_keys: Vec<String>, listen_keys: bool, trackpad_tap: Option<TrackpadTap>);
}

/// Present live content on a laptop and draw the active keyboard in raised views.
pub fn laptop_frame<M>(props: impl IntoValue<LaptopFrameProps, M>, children: impl IntoElement) -> Element {
    let props = props.into_value();
    let children = children.into_element();
    component(move || {
        let data = Computed::new(move || read(&props));
        let c = use_chatcn();
        let hardware = move || data.with(|p| p.hardware);
        let view = move || data.with(|p| p.view);
        let angle = move || data.with(|p| positive(p.lid_angle.unwrap_or(103.0)).min(130.0));
        let raised = move || view() != LaptopView::Front;
        let visible = move || data.with(|p| p.screen && (!raised() || angle() >= 12.0 && (!p.wake || angle() > 18.0)));
        let screen_height = move || {
            if !raised() {
                941.0
            } else {
                (941.0 * (angle().to_radians().sin()).abs()).max(36.0)
            }
        };
        let deck = move || match view() {
            LaptopView::Front => 30.0,
            LaptopView::Top => 350.0,
            LaptopView::High => 280.0,
            LaptopView::Side => 78.0,
            _ => 220.0,
        };
        frame_viewport(
            move || device_outer(FrameSize::new(1512.0, screen_height() + deck()), hardware()),
            col(0.0).named("laptop-frame").size(pct(100.0)).child(
                shell_edge(hardware, || 24.0)
                    .named("laptop-frame-lid")
                    .height(move || screen_height())
                    .rotate(move || match view() {
                        LaptopView::ThreeQuarter => -2.0,
                        LaptopView::ThreeQuarterLeft => 2.0,
                        _ => 0.0,
                    })
                    .overflow(Overflow::Hidden)
                    .padding(18.0)
                    .child(
                        div()
                            .position(Position::Relative)
                            .size(pct(100.0))
                            .background(gui::Color::BLACK)
                            .child(
                                div()
                                    .size(pct(100.0))
                                    .opacity(move || if visible() { 1.0 } else { 0.0 })
                                    .inert(move || !visible())
                                    .transition(Properties::OPACITY)
                                    .duration_ms(move || if visible() { 280.0 } else { 160.0 })
                                    .child(themed_screen(
                                        move || hardware().screen_tone,
                                        move || {
                                            frame_viewport(
                                                move || {
                                                    screen_options(
                                                        FrameSize::new(1512.0, 941.0),
                                                        18.0,
                                                        FrameSize::new(1440.0, 900.0),
                                                        hardware(),
                                                        Edges {
                                                            top: if data.with(|p| p.notch) { 28.0 } else { 0.0 },
                                                            right: 0.0,
                                                            bottom: 0.0,
                                                            left: 0.0,
                                                        },
                                                        12.0,
                                                    )
                                                },
                                                div()
                                                    .named("laptop-frame-screen")
                                                    .position(Position::Relative)
                                                    .size(pct(100.0))
                                                    .child(children)
                                                    .child(glass_glare(move || hardware().glare)),
                                            )
                                        },
                                    ))
                                    .child(show(
                                        move || data.with(|p| p.notch),
                                        move || {
                                            row(5.0)
                                                .position(Position::Absolute)
                                                .top(0.0)
                                                .left(Length::Fraction(0.5))
                                                .translate_x(Calc::fraction(-0.5))
                                                .width(114.0)
                                                .height(24.0)
                                                .radius(7.0)
                                                .justify_content(Justify::Center)
                                                .background(gui::Color::BLACK)
                                                .aria_hidden(true)
                                                .pass_through()
                                                .child(show(
                                                    move || data.with(|p| p.camera),
                                                    move || {
                                                        div()
                                                            .size(6.0)
                                                            .radius(3.0)
                                                            .background(move || c.get().status.green.fg)
                                                    },
                                                ))
                                        },
                                    )),
                            ),
                    )
                    .child(
                        col(3.0)
                            .named("laptop-frame-deck")
                            .height(deck)
                            .radius(12.0)
                            .align_items(Align::Center)
                            .background(move || material(c, hardware().finish))
                            .aria_hidden(true)
                            .child(show(
                                move || raised() && view() != LaptopView::Side && data.with(|p| p.legends),
                                move || {
                                    keyboard(move || {
                                        let p = data.get();
                                        KeyboardProps::default()
                                            .width(if view() == LaptopView::Top { 630.0 } else { 430.0 })
                                            .view(KeyboardView::Flat)
                                            .fn_row(KeyboardFunctionRow::Half)
                                            .modifiers(p.modifiers)
                                            .pressed(p.pressed_keys)
                                            .listen(p.listen_keys)
                                            .backlight(p.backlight.unwrap_or_else(|| {
                                                if c.shadcn().scheme().is_dark() { 0.55 } else { 0.0 }
                                            }))
                                    })
                                },
                            ))
                            .child(show(
                                move || raised() && view() != LaptopView::Side,
                                move || {
                                    div()
                                        .position(Position::Relative)
                                        .width(190.0)
                                        .height(46.0)
                                        .radius(7.0)
                                        .border(1.0)
                                        .border_color(move || c.get().border)
                                        .background(move || {
                                            data.with(|p| p.spill).unwrap_or_else(|| c.get().fill).opacity(0.14)
                                        })
                                        .child(dynamic_view(
                                            move || data.with(|p| p.trackpad_tap.as_ref().map(|t| t.id.clone())),
                                            move |id| {
                                                id.as_ref().map(|_| {
                                                    div()
                                                        .named("laptop-trackpad-tap")
                                                        .position(Position::Absolute)
                                                        .left(move || {
                                                            Length::Fraction(data.with(|p| {
                                                                p.trackpad_tap.as_ref().map_or(0.5, |t| unit(t.x))
                                                            }))
                                                        })
                                                        .top(move || {
                                                            Length::Fraction(data.with(|p| {
                                                                p.trackpad_tap.as_ref().map_or(0.5, |t| unit(t.y))
                                                            }))
                                                        })
                                                        .translate_x(Calc::fraction(-0.5))
                                                        .translate_y(Calc::fraction(-0.5))
                                                        .size(32.0)
                                                        .radius(16.0)
                                                        .border(2.0)
                                                        .border_color(move || c.get().fg_muted)
                                                        .opacity(0.0)
                                                        .animation(Animation::new(
                                                            vec![gui::motion::Keyframe::new(
                                                                0.0,
                                                                gui::motion::Pose::default().opacity(Some(1.0)),
                                                            )],
                                                            if crate::motion::reduced() { 0.12 } else { 0.28 },
                                                            crate::motion::EASE_OUT,
                                                        ))
                                                })
                                            },
                                        ))
                                },
                            )),
                    ),
            ),
        )
    })
    .into_element()
}
