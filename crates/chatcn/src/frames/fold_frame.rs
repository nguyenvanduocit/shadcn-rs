//! Foldable hardware with separate cover and continuous inner display.
use super::phone_frame::*;
use super::plain_screen::*;
use crate::{read, use_chatcn};
use gui::Callback;
use gui::component::{once::component, show};
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Computed, Element, div};
/// Which position the folding device is in.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FoldPosture {
    /// Cover facing the reader.
    Closed,
    /// Inner screen facing the reader.
    #[default]
    Open,
    /// On its hinge.
    Stand,
    /// Rear hardware.
    Back,
}
/// Configuration for FoldFrame.
#[derive(Clone, PartialEq)]
#[non_exhaustive]
pub struct FoldFrameProps {
    /// The posture.
    pub posture: FoldPosture,
    /// The angle.
    pub angle: Option<f32>,
    /// The hardware.
    pub hardware: HardwareFrameOptions,
    /// The cover.
    pub cover: Option<FrameSlot>,
    /// The start.
    pub start: Option<FrameSlot>,
    /// The end.
    pub end: Option<FrameSlot>,
    /// The inner.
    pub inner: Option<FrameSlot>,
    /// The status bar.
    pub status_bar: bool,
    /// The time.
    pub time: String,
    /// The home indicator.
    pub home_indicator: bool,
    /// The crease.
    pub crease: bool,
    /// The buttons.
    pub buttons: bool,
    /// The cover tone.
    pub cover_tone: DeviceScreenTone,
    /// The on settle.
    pub on_settle: Option<Callback<FoldPosture>>,
}
impl Default for FoldFrameProps {
    fn default() -> Self {
        Self {
            posture: Default::default(),
            angle: Default::default(),
            hardware: HardwareFrameOptions::sized(720.0),
            cover: Default::default(),
            start: Default::default(),
            end: Default::default(),
            inner: Default::default(),
            status_bar: true,
            time: "10:24".into(),
            home_indicator: true,
            crease: true,
            buttons: true,
            cover_tone: Default::default(),
            on_settle: Default::default(),
        }
    }
}
impl FoldFrameProps {
    setters!(posture: FoldPosture, angle: Option<f32>, hardware: HardwareFrameOptions, cover: Option<FrameSlot>, start: Option<FrameSlot>, end: Option<FrameSlot>, inner: Option<FrameSlot>, status_bar: bool, time: String, home_indicator: bool, crease: bool, buttons: bool, cover_tone: DeviceScreenTone, on_settle: Option<Callback<FoldPosture>>);
}

/// Present the cover or inner app according to the current posture.
pub fn fold_frame<M>(props: impl IntoValue<FoldFrameProps, M>) -> Element {
    let props = props.into_value();
    component(move || {
        let latest = crate::agents::parts::Latest::new(props.clone());
        let data = Computed::new(move || read(&props));
        let c = use_chatcn();
        let posture = move || data.with(|p| p.posture);
        let hardware = move || data.with(|p| p.hardware);
        let inner = move || matches!(posture(), FoldPosture::Open | FoldPosture::Stand);
        let reduced = crate::motion::reduced();
        let angle = move || {
            data.with(|p| {
                positive(
                    p.angle
                        .unwrap_or(if p.posture == FoldPosture::Stand { 115.0 } else { 180.0 }),
                )
                .min(180.0)
            })
        };
        let projection = move || {
            if reduced {
                1.0
            } else {
                (angle() / 2.0).to_radians().sin().max(0.12)
            }
        };
        let total = move || {
            if inner() {
                FrameSize::new(974.0, 910.0)
            } else {
                FrameSize::new(502.0, 910.0)
            }
        };
        let settle = std::rc::Rc::new(std::cell::Cell::new(None));
        let cleanup = settle.clone();
        gui::on_unmounted(move || {
            if let Some(id) = cleanup.take() {
                gui::clock::cancel(id);
            }
        });
        let _settle = gui::watch(
            move || (posture(), angle()),
            move |&(p, _), _| {
                if let Some(id) = settle.take() {
                    gui::clock::cancel(id);
                }
                let delay = std::time::Duration::from_millis(if reduced { 0 } else { 150 });
                settle.set(Some(gui::clock::after(delay, move || {
                    if let Some(cb) = latest.now(|p| p.on_settle.clone()) {
                        cb.call(p);
                    }
                })));
            },
        );
        let display = move |opening| {
            let width = if opening { 944.0 } else { 472.0 };
            let child = if opening {
                div()
                    .size(pct(100.0))
                    .position(Position::Relative)
                    .child(slot(move || data.with(|p| p.inner.clone())))
                    .child(show(
                        move || data.with(|p| p.inner.is_none()),
                        move || {
                            row(0.0)
                                .size(pct(100.0))
                                .align_items(Align::Stretch)
                                .child(
                                    div()
                                        .width(pct(50.0))
                                        .child(slot(move || data.with(|p| p.start.clone()))),
                                )
                                .child(div().width(pct(50.0)).child(slot(move || data.with(|p| p.end.clone()))))
                        },
                    ))
            } else {
                div()
                    .size(pct(100.0))
                    .child(slot(move || data.with(|p| p.cover.clone())))
            };
            themed_screen(
                move || {
                    if opening {
                        hardware().screen_tone
                    } else {
                        data.with(|p| p.cover_tone)
                    }
                },
                move || {
                    let mut frame = FrameOptions::desktop(width, 880.0);
                    frame.width = FrameWidth::Pixels(width);
                    frame.bezel = FrameBezel::None;
                    frame.radius = 28.0;
                    frame.safe = Edges {
                        top: 35.0,
                        right: 0.0,
                        bottom: 26.0,
                        left: 0.0,
                    };
                    frame_viewport(
                        frame,
                        div()
                            .position(Position::Relative)
                            .size(pct(100.0))
                            .child(child)
                            .child(show(
                                move || data.with(|p| p.status_bar),
                                move || {
                                    div().position(Position::Absolute).top(5.0).left(8.0).right(8.0).child(
                                        phone_status_bar(move || {
                                            PhoneStatusBarProps::default().time(data.with(|p| p.time.clone()))
                                        }),
                                    )
                                },
                            ))
                            .child(home_line(move || data.with(|p| p.home_indicator)))
                            .child(glass_glare(move || hardware().glare))
                            .child(show(
                                move || opening && data.with(|p| p.crease),
                                move || {
                                    div()
                                        .position(Position::Absolute)
                                        .top(0.0)
                                        .bottom(0.0)
                                        .left(pct(50.0))
                                        .width(4.0)
                                        .background(move || c.get().border.opacity(0.45))
                                        .pass_through()
                                        .aria_hidden(true)
                                },
                            )),
                    )
                },
            )
        };
        frame_viewport(
            move || {
                let mut options = hardware();
                options.width *= total().width / 974.0;
                device_outer(total(), options)
            },
            shell_edge(hardware, || 42.0)
                .named("fold-frame")
                .size(pct(100.0))
                .padding(15.0)
                .child(
                    div()
                        .named("fold-frame-inner")
                        .size(pct(100.0))
                        .inert(move || !inner())
                        .display(move || if inner() { Display::Block } else { Display::None })
                        .scale_x(projection)
                        .child(display(true)),
                )
                .child(
                    div()
                        .named("fold-frame-cover")
                        .size(pct(100.0))
                        .inert(move || posture() != FoldPosture::Closed)
                        .display(move || {
                            if posture() == FoldPosture::Closed {
                                Display::Block
                            } else {
                                Display::None
                            }
                        })
                        .child(display(false)),
                )
                .child(show(
                    move || posture() == FoldPosture::Back,
                    move || {
                        div().named("fold-frame-back").size(pct(100.0)).aria_hidden(true).child(
                            col(6.0)
                                .size(96.0)
                                .radius(20.0)
                                .padding(10.0)
                                .background(move || c.get().border_strong)
                                .children((0..3).map(|_| div().size(20.0).radius(10.0).background(gui::Color::BLACK))),
                        )
                    },
                ))
                .child(show(
                    move || data.with(|p| p.buttons),
                    move || {
                        div()
                            .position(Position::Absolute)
                            .right(0.0)
                            .top(88.0)
                            .width(4.0)
                            .height(52.0)
                            .radius(2.0)
                            .background(move || c.get().fg_muted)
                            .pass_through()
                            .aria_hidden(true)
                    },
                )),
        )
    })
    .into_element()
}
