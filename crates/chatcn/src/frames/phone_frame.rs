//! Phone hardware, a safe-area display, and a controllable rotation preview.
use super::plain_screen::*;
use crate::{read, use_chatcn};
use gui::Signal;
use gui::component::{dynamic_view, once::component, show};
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Computed, Div, Element, div, text_bound};
use std::time::Duration;

/// Device material.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FrameFinish {
    /// Resolve from ambient scheme.
    #[default]
    Auto,
    /// Bright metal.
    Silver,
    /// Dark gray metal.
    Graphite,
    /// Black hardware.
    Black,
    /// Pale hardware.
    White,
}
/// Handheld device orientation.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DeviceOrientation {
    /// Upright.
    #[default]
    Portrait,
    /// Sideways.
    Landscape,
}
/// Screen color treatment.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DeviceScreenTone {
    /// Follow page.
    #[default]
    Auto,
    /// Day display.
    Light,
    /// Night display.
    Dark,
}
/// Reusable hardware options for device frames.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HardwareFrameOptions {
    /// Drawn hardware width.
    pub width: f32,
    /// Metal or polymer finish.
    pub finish: FrameFinish,
    /// Add contrasting edge sheen.
    pub shading: bool,
    /// Add a quiet contact shadow.
    pub shadow: bool,
    /// Draw a diagonal reflection.
    pub glare: bool,
    /// Override only the logical width of the screen.
    pub viewport: Option<f32>,
    /// Theme inside the screen.
    pub screen_tone: DeviceScreenTone,
}
impl HardwareFrameOptions {
    /// Set the rendered width while keeping the hardware defaults.
    pub fn sized(width: f32) -> Self {
        Self {
            width,
            ..Self::default()
        }
    }
}
impl Default for HardwareFrameOptions {
    fn default() -> Self {
        Self {
            width: 360.0,
            finish: FrameFinish::Auto,
            shading: true,
            shadow: true,
            glare: false,
            viewport: None,
            screen_tone: DeviceScreenTone::Auto,
        }
    }
}
/// Side of the phone shown to the viewer.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PhoneView {
    /// Display side.
    #[default]
    Front,
    /// Camera and case side.
    Back,
}
/// Camera area at the top of the phone.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum PhoneCutout {
    /// Hardware pill.
    #[default]
    Pill,
    /// No visible aperture.
    None,
    /// Supplied island or aperture.
    Custom(FrameSlot),
}
/// Status bar spacing.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PhoneStatusLayout {
    /// Grouped around the camera.
    #[default]
    Split,
    /// Against the far edges.
    Edges,
}
/// Configuration for PhoneStatusBar.
#[derive(Clone, PartialEq)]
#[non_exhaustive]
pub struct PhoneStatusBarProps {
    /// The time.
    pub time: String,
    /// The signal.
    pub signal: Option<u8>,
    /// The wifi.
    pub wifi: Option<u8>,
    /// The battery.
    pub battery: u8,
    /// The charging.
    pub charging: bool,
    /// The layout.
    pub layout: PhoneStatusLayout,
}
impl Default for PhoneStatusBarProps {
    fn default() -> Self {
        Self {
            time: "10:24".into(),
            signal: Some(4),
            wifi: Some(3),
            battery: 100,
            charging: Default::default(),
            layout: Default::default(),
        }
    }
}
impl PhoneStatusBarProps {
    setters!(time: String, signal: Option<u8>, wifi: Option<u8>, battery: u8, charging: bool, layout: PhoneStatusLayout);
}

/// Configuration for PhoneFrame.
#[derive(Clone, PartialEq)]
#[non_exhaustive]
pub struct PhoneFrameProps {
    /// The hardware.
    pub hardware: HardwareFrameOptions,
    /// The orientation.
    pub orientation: DeviceOrientation,
    /// The status bar.
    pub status_bar: FrameStatusBar,
    /// The home indicator.
    pub home_indicator: bool,
    /// The cutout.
    pub cutout: PhoneCutout,
    /// The buttons.
    pub buttons: bool,
    /// The view.
    pub view: PhoneView,
    /// The mark.
    pub mark: Option<FrameSlot>,
    /// The label.
    pub label: Option<String>,
}
impl Default for PhoneFrameProps {
    fn default() -> Self {
        Self {
            hardware: Default::default(),
            orientation: Default::default(),
            status_bar: Default::default(),
            home_indicator: true,
            cutout: Default::default(),
            buttons: true,
            view: Default::default(),
            mark: Default::default(),
            label: Default::default(),
        }
    }
}
impl PhoneFrameProps {
    setters!(hardware: HardwareFrameOptions, orientation: DeviceOrientation, status_bar: FrameStatusBar, home_indicator: bool, cutout: PhoneCutout, buttons: bool, view: PhoneView, mark: Option<FrameSlot>, label: Option<String>);
}

/// Configuration for PhoneFlip.
#[derive(Clone, PartialEq)]
#[non_exhaustive]
pub struct PhoneFlipProps {
    /// The frame.
    pub frame: PhoneFrameProps,
    /// The side.
    pub side: PhoneView,
    /// The spin.
    pub spin: bool,
    /// The paused.
    pub paused: bool,
}
impl Default for PhoneFlipProps {
    fn default() -> Self {
        Self {
            frame: Default::default(),
            side: Default::default(),
            spin: Default::default(),
            paused: Default::default(),
        }
    }
}
impl PhoneFlipProps {
    setters!(frame: PhoneFrameProps, side: PhoneView, spin: bool, paused: bool);
}

/// Provide orientation motion handling for phone flip props.
pub(super) fn orientation_motion(orientation: impl Fn() -> DeviceOrientation + 'static) -> Signal<Option<Animation>> {
    let animation = Signal::new(None::<Animation>);
    let _change = gui::watch(orientation, move |now, _| {
        if crate::motion::reduced() {
            animation.set(Some(crate::motion::fade_in(0.15)));
            return;
        }
        let angle = if *now == DeviceOrientation::Landscape {
            -90.0
        } else {
            90.0
        };
        animation.set(Some(Animation::new(
            vec![gui::motion::Keyframe::new(
                0.0,
                gui::motion::Pose::default().rotate(Some(angle)),
            )],
            0.3,
            crate::motion::EASE_OUT,
        )));
    });
    animation
}

/// Provide device outer handling for phone flip props.
pub(super) fn device_outer(native: FrameSize, options: HardwareFrameOptions) -> FrameOptions {
    let mut f = FrameOptions::desktop(native.width, native.height);
    f.width = FrameWidth::Pixels(options.width);
    f.bezel = FrameBezel::None;
    f.radius = 0.0;
    f
}
/// Provide rotated handling for phone flip props.
pub(super) fn rotated(size: FrameSize, orientation: DeviceOrientation) -> FrameSize {
    if orientation == DeviceOrientation::Landscape {
        FrameSize::new(size.height, size.width)
    } else {
        size
    }
}
/// Provide material handling for phone flip props.
pub(super) fn material(c: crate::ChatcnHandle, finish: FrameFinish) -> gui::Color {
    let dark = c.shadcn().scheme().is_dark();
    match finish {
        FrameFinish::Auto if dark => c.get().fg_faint,
        FrameFinish::Auto | FrameFinish::Silver => c.get().border_strong,
        FrameFinish::Graphite => c.get().fg_faint,
        FrameFinish::Black => gui::Color::BLACK,
        FrameFinish::White => gui::Color::WHITE,
    }
}
/// Provide themed screen handling for phone flip props.
pub(super) fn themed_screen(
    tone: impl Fn() -> DeviceScreenTone + 'static,
    render: impl FnOnce() -> Element + Clone + 'static,
) -> Element {
    shadcn::with_theme(
        move |theme| match tone() {
            DeviceScreenTone::Auto => {}
            DeviceScreenTone::Light => theme.scheme = shadcn::Scheme::Light,
            DeviceScreenTone::Dark => theme.scheme = shadcn::Scheme::Dark,
        },
        render,
    )
    .into_element()
}
/// Provide glass glare handling for phone flip props.
pub(super) fn glass_glare(on: impl Fn() -> bool + 'static) -> impl IntoElement {
    show(on, || {
        div()
            .position(Position::Absolute)
            .inset(0.0)
            .aria_hidden(true)
            .pass_through()
            .background_image(BackgroundImage::new(LinearGradient::new(
                126.0,
                [
                    Stop {
                        color: StopColor::Color(gui::Color::WHITE.opacity(0.15)),
                        at: Calc::fraction(0.0),
                    },
                    Stop {
                        color: StopColor::Color(gui::Color::WHITE.opacity(0.05)),
                        at: Calc::fraction(0.29),
                    },
                    Stop {
                        color: StopColor::Color(gui::Color::TRANSPARENT),
                        at: Calc::fraction(0.52),
                    },
                ]
                .into(),
            )))
    })
}
/// Provide home line handling for phone flip props.
pub(super) fn home_line(on: impl Fn() -> bool + 'static) -> impl IntoElement {
    let c = use_chatcn();
    show(on, move || {
        div()
            .named("device-home-indicator")
            .position(Position::Absolute)
            .bottom(8.0)
            .left(Length::Fraction(0.5))
            .translate_x(Calc::fraction(-0.5))
            .size(5.0)
            .width(126.0)
            .radius(3.0)
            .background(move || c.get().fg_muted)
            .pass_through()
            .aria_hidden(true)
    })
}
/// Provide shell edge handling for phone flip props.
pub(super) fn shell_edge(
    options: impl Fn() -> HardwareFrameOptions + Copy + 'static,
    radius: impl Fn() -> f32 + Copy + 'static,
) -> Div {
    let c = use_chatcn();
    div()
        .position(Position::Relative)
        .radius(radius)
        .border(1.0)
        .border_color(move || {
            if options().shading {
                c.get().fg_subtle
            } else {
                c.get().border
            }
        })
        .background(move || material(c, options().finish))
        .shadow(move || {
            if options().shadow {
                [
                    Shadow::new(gui::Color::BLACK.opacity(0.28)).y(6.0).blur(15.0),
                    Shadow::new(gui::Color::BLACK.opacity(0.15)).y(14.0).blur(35.0),
                ]
                .into()
            } else {
                Shadows::new()
            }
        })
        .child(show(
            move || options().shadow,
            move || {
                div()
                    .position(Position::Absolute)
                    .left(8.0)
                    .right(8.0)
                    .bottom(-3.0)
                    .height(7.0)
                    .radius(12.0)
                    .background(gui::Color::BLACK.opacity(0.24))
                    .aria_hidden(true)
                    .pass_through()
            },
        ))
}
/// Provide screen options handling for phone flip props.
pub(super) fn screen_options(
    outer: FrameSize,
    bezel: f32,
    logical_base: FrameSize,
    options: HardwareFrameOptions,
    safe: Edges<f32>,
    radius: f32,
) -> FrameOptions {
    let native = options
        .viewport
        .map(positive)
        .filter(|w| *w > 1.0)
        .unwrap_or(logical_base.width);
    let factor = native / logical_base.width.max(1.0);
    FrameOptions {
        viewport: FrameSize::new(native, logical_base.height * factor),
        width: FrameWidth::Pixels((outer.width - bezel * 2.0).max(1.0)),
        safe: Edges {
            top: safe.top * factor,
            right: safe.right * factor,
            bottom: safe.bottom * factor,
            left: safe.left * factor,
        },
        radius: radius * factor,
        bezel: FrameBezel::None,
    }
}
/// Readable handset status bar. The containing hardware hides it from assistive technology.
pub fn phone_status_bar<M>(props: impl IntoValue<PhoneStatusBarProps, M>) -> Element {
    let props = props.into_value();
    component(move || {
        let data = Computed::new(move || read(&props));
        let c = use_chatcn();
        row(7.0)
            .named("phone-status-bar")
            .justify_content(Justify::Between)
            .padding_x(move || {
                if data.with(|p| p.layout == PhoneStatusLayout::Edges) {
                    16.0
                } else {
                    24.0
                }
            })
            .height(26.0)
            .aria_hidden(true)
            .pass_through()
            .child(
                text_bound(move || data.with(|p| p.time.clone()))
                    .text_size(12.0)
                    .font_weight(650)
                    .tabular_nums(true),
            )
            .child(
                row(4.0)
                    .child(text_bound(move || {
                        data.with(|p| p.signal.map_or_else(String::new, |n| "▮".repeat(usize::from(n.min(4)))))
                    }))
                    .child(text_bound(move || {
                        data.with(|p| {
                            p.wifi.map_or_else(String::new, |n| {
                                match n.min(3) {
                                    0 => "○",
                                    1 => "◔",
                                    2 => "◕",
                                    _ => "◉",
                                }
                                .into()
                            })
                        })
                    }))
                    .child(
                        row(1.0)
                            .width(22.0)
                            .height(11.0)
                            .padding(1.0)
                            .radius(3.0)
                            .border(1.0)
                            .border_color(move || c.get().fg_muted)
                            .child(
                                div()
                                    .height(7.0)
                                    .radius(2.0)
                                    .width(move || {
                                        Length::Fraction(f32::from(data.with(|p| p.battery.min(100))) / 100.0)
                                    })
                                    .background(move || {
                                        if data.with(|p| p.charging) {
                                            c.get().status.green.fg
                                        } else {
                                            c.get().fg
                                        }
                                    }),
                            ),
                    ),
            )
    })
    .into_element()
}
/// Front or rear view of a phone with independently sized live content.
pub fn phone_frame<M>(props: impl IntoValue<PhoneFrameProps, M>, children: impl IntoElement) -> Element {
    let props = props.into_value();
    let children = children.into_element();
    component(move || {
        let data = Computed::new(move || read(&props));
        let size = move || rotated(FrameSize::new(419.0, 878.0), data.with(|p| p.orientation));
        let hardware = move || data.with(|p| p.hardware);
        let back = move || data.with(|p| p.view == PhoneView::Back);
        let turn = orientation_motion(move || data.with(|p| p.orientation));
        let portrait = move || data.with(|p| p.orientation == DeviceOrientation::Portrait);
        let inside = move || {
            screen_options(
                size(),
                13.0,
                rotated(FrameSize::new(393.0, 852.0), data.with(|p| p.orientation)),
                hardware(),
                if portrait() {
                    Edges {
                        top: 59.0,
                        right: 0.0,
                        bottom: 34.0,
                        left: 0.0,
                    }
                } else {
                    Edges {
                        top: 24.0,
                        right: 32.0,
                        bottom: 24.0,
                        left: 32.0,
                    }
                },
                48.0,
            )
        };
        let c = use_chatcn();
        frame_viewport(
            move || device_outer(size(), hardware()),
            shell_edge(hardware, || 60.0)
                .named("phone-frame")
                .animation(move || turn.get())
                .size(pct(100.0))
                .aria_label(move || data.with(|p| p.label.clone()))
                .child(show(
                    move || data.with(|p| p.buttons),
                    move || {
                        div()
                            .position(Position::Absolute)
                            .inset(0.0)
                            .aria_hidden(true)
                            .pass_through()
                            .child(
                                div()
                                    .position(Position::Absolute)
                                    .left(0.0)
                                    .top(124.0)
                                    .width(4.0)
                                    .height(46.0)
                                    .radius(2.0)
                                    .background(move || c.get().fg_muted),
                            )
                            .child(
                                div()
                                    .position(Position::Absolute)
                                    .right(0.0)
                                    .top(172.0)
                                    .width(4.0)
                                    .height(60.0)
                                    .radius(2.0)
                                    .background(move || c.get().fg_muted),
                            )
                    },
                ))
                .child(show(back, move || {
                    div()
                        .named("phone-frame-back")
                        .position(Position::Absolute)
                        .inset(12.0)
                        .radius(48.0)
                        .background(move || material(c, hardware().finish))
                        .child(
                            col(6.0)
                                .position(Position::Absolute)
                                .top(20.0)
                                .left(20.0)
                                .size(100.0)
                                .radius(23.0)
                                .background(move || c.get().border_strong)
                                .padding(12.0)
                                .aria_hidden(true)
                                .children((0..3).map(|_| {
                                    div()
                                        .size(20.0)
                                        .radius(10.0)
                                        .border(2.0)
                                        .border_color(move || c.get().fg_muted)
                                        .background(gui::Color::BLACK)
                                })),
                        )
                        .child(
                            row(0.0)
                                .position(Position::Absolute)
                                .left(Length::Fraction(0.5))
                                .top(Length::Fraction(0.5))
                                .translate_x(Calc::fraction(-0.5))
                                .translate_y(Calc::fraction(-0.5))
                                .size(56.0)
                                .justify_content(Justify::Center)
                                .aria_hidden(true)
                                .child(slot(move || data.with(|p| p.mark.clone()))),
                        )
                }))
                .child(
                    div()
                        .position(Position::Absolute)
                        .inset(13.0)
                        .display(move || if back() { Display::None } else { Display::Block })
                        .inert(back)
                        .child(themed_screen(
                            move || hardware().screen_tone,
                            move || {
                                let c = use_chatcn();
                                frame_viewport(
                                    inside,
                                    div()
                                        .named("phone-frame-screen")
                                        .position(Position::Relative)
                                        .size(pct(100.0))
                                        .background(move || c.get().bg)
                                        .child(children)
                                        .child(glass_glare(move || hardware().glare))
                                        .child(
                                            div()
                                                .position(Position::Absolute)
                                                .top(12.0)
                                                .left(8.0)
                                                .right(8.0)
                                                .pass_through()
                                                .child(dynamic_view(
                                                    move || data.with(|p| p.status_bar.clone()),
                                                    move |status| match status {
                                                        FrameStatusBar::System => {
                                                            phone_status_bar(PhoneStatusBarProps::default())
                                                        }
                                                        FrameStatusBar::Hidden => Element::Empty,
                                                        FrameStatusBar::Custom(content) => content.render(),
                                                    },
                                                )),
                                        )
                                        .child(show(portrait, move || {
                                            div()
                                                .position(Position::Absolute)
                                                .top(11.0)
                                                .left(Length::Fraction(0.5))
                                                .translate_x(Calc::fraction(-0.5))
                                                .child(dynamic_view(
                                                    move || data.with(|p| p.cutout.clone()),
                                                    move |cutout| match cutout {
                                                        PhoneCutout::Custom(content) => content.render(),
                                                        PhoneCutout::None => Element::Empty,
                                                        PhoneCutout::Pill => div()
                                                            .named("phone-camera-cutout")
                                                            .width(102.0)
                                                            .height(28.0)
                                                            .radius(14.0)
                                                            .background(gui::Color::BLACK)
                                                            .pass_through()
                                                            .aria_hidden(true)
                                                            .into_element(),
                                                    },
                                                ))
                                        }))
                                        .child(home_line(move || data.with(|p| p.home_indicator))),
                                )
                            },
                        )),
                ),
        )
    })
    .into_element()
}
/// Show either side or run an eight-second rotation with a pause control.
pub fn phone_flip<M>(props: impl IntoValue<PhoneFlipProps, M>, children: impl IntoElement) -> Element {
    let props = props.into_value();
    let children = children.into_element();
    component(move || {
        let data = Computed::new(move || read(&props));
        let first = gui::untrack(|| data.with(|p| p.side));
        let other = if first == PhoneView::Front {
            PhoneView::Back
        } else {
            PhoneView::Front
        };
        let held = Signal::new(false);
        let hovered = Signal::new(false);
        let focus = gui::Interaction::new();
        let reduced = crate::motion::reduced();
        let side = use_frame_script(
            first,
            vec![
                FrameStep {
                    wait: Duration::from_secs(4),
                    set: gui::Derive::new(move |_| other),
                },
                FrameStep {
                    wait: Duration::from_secs(4),
                    set: gui::Derive::new(move |_| first),
                },
            ],
            FrameScriptOptions {
                repeat: true,
                loop_gap: Duration::ZERO,
            },
            move || {
                !data.with(|p| p.spin && !p.paused) || held.get() || hovered.get() || focus.focus_within() || reduced
            },
        );
        col(5.0)
            .named("phone-flip")
            .interaction(focus)
            .on_hover(move |on| hovered.set(on))
            .child(phone_frame(
                move || {
                    data.with(|p| p.frame.clone())
                        .view(if data.with(|p| p.spin) && !reduced {
                            side.get()
                        } else {
                            data.with(|p| p.side)
                        })
                },
                children,
            ))
            .child(show(
                move || data.with(|p| p.spin) && !reduced,
                move || {
                    button(
                        "phone-flip-pause",
                        move || {
                            if held.get() {
                                "Resume rotation"
                            } else {
                                "Pause rotation"
                            }
                            .into()
                        },
                        || false,
                        move || held.set(!held.get_untracked()),
                    )
                },
            ))
    })
    .into_element()
}
