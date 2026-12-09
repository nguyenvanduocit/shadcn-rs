//! Watch face, case, band and crown with a live small-screen viewport.
use super::phone_frame::*;
use super::plain_screen::*;
use crate::{read, use_chatcn};
use gui::component::{once::component, show};
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Computed, Element, div};
/// Face outline.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum WatchFace {
    /// Rounded rectangle.
    #[default]
    Rect,
    /// Circle.
    Round,
}
/// Configuration for WatchFrame.
#[derive(Clone, PartialEq)]
#[non_exhaustive]
pub struct WatchFrameProps {
    /// The hardware.
    pub hardware: HardwareFrameOptions,
    /// The face.
    pub face: WatchFace,
    /// The band.
    pub band: bool,
    /// The dark screen.
    pub dark_screen: bool,
}
impl Default for WatchFrameProps {
    fn default() -> Self {
        Self {
            hardware: HardwareFrameOptions::sized(236.0),
            face: Default::default(),
            band: true,
            dark_screen: true,
        }
    }
}
impl WatchFrameProps {
    setters!(hardware: HardwareFrameOptions, face: WatchFace, band: bool, dark_screen: bool);
}

/// Place a small live view inside a watch, with decorative hardware.
pub fn watch_frame<M>(props: impl IntoValue<WatchFrameProps, M>, children: impl IntoElement) -> Element {
    let props = props.into_value();
    let children = children.into_element();
    component(move || {
        let data = Computed::new(move || read(&props));
        let c = use_chatcn();
        let size = move || {
            if data.with(|p| p.face == WatchFace::Round) {
                FrameSize::new(212.0, 212.0)
            } else {
                FrameSize::new(212.0, 254.0)
            }
        };
        let hardware = move || data.with(|p| p.hardware);
        let band = move || data.with(|p| p.band);
        let radius = move || {
            if data.with(|p| p.face == WatchFace::Round) {
                106.0
            } else {
                56.0
            }
        };
        let band_segment = move || {
            div()
                .width(140.0)
                .height(75.0)
                .aria_hidden(true)
                .radius(20.0)
                .background(move || material(c, hardware().finish))
        };
        frame_viewport(
            move || {
                device_outer(
                    FrameSize::new(236.0, size().height + if band() { 150.0 } else { 0.0 }),
                    hardware(),
                )
            },
            col(0.0)
                .named("watch-frame")
                .size(pct(100.0))
                .align_items(Align::Center)
                .child(show(band, band_segment))
                .child(
                    shell_edge(hardware, radius)
                        .width(move || size().width)
                        .height(move || size().height)
                        .padding(12.0)
                        .child(
                            div()
                                .named("watch-frame-crown")
                                .position(Position::Absolute)
                                .right(-8.0)
                                .top(48.0)
                                .size(16.0)
                                .radius(8.0)
                                .background(move || c.get().border_strong)
                                .aria_hidden(true)
                                .pass_through(),
                        )
                        .child(themed_screen(
                            move || {
                                if data.with(|p| p.dark_screen) {
                                    DeviceScreenTone::Dark
                                } else {
                                    hardware().screen_tone
                                }
                            },
                            move || {
                                frame_viewport(
                                    move || {
                                        let s = size();
                                        screen_options(
                                            s,
                                            12.0,
                                            FrameSize::new(s.width - 24.0, s.height - 24.0),
                                            hardware(),
                                            Edges::all(10.0),
                                            radius() - 12.0,
                                        )
                                    },
                                    div()
                                        .named("watch-frame-screen")
                                        .position(Position::Relative)
                                        .size(pct(100.0))
                                        .child(children)
                                        .child(glass_glare(move || hardware().glare)),
                                )
                            },
                        )),
                )
                .child(show(band, band_segment)),
        )
    })
    .into_element()
}
