//! Monitor and all-in-one display silhouettes.
use super::phone_frame::*;
use super::plain_screen::*;
use crate::{read, use_chatcn};
use gui::component::{once::component, show};
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Computed, Element, div};
/// The monitor's lower case.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MonitorVariant {
    /// Uniform frame.
    #[default]
    Monitor,
    /// A lower chin integrated into the case.
    AllInOne,
}
/// Configuration for MonitorFrame.
#[derive(Clone, PartialEq)]
#[non_exhaustive]
pub struct MonitorFrameProps {
    /// The hardware.
    pub hardware: HardwareFrameOptions,
    /// The variant.
    pub variant: MonitorVariant,
    /// The stand.
    pub stand: bool,
}
impl Default for MonitorFrameProps {
    fn default() -> Self {
        Self {
            hardware: HardwareFrameOptions::sized(760.0),
            variant: Default::default(),
            stand: true,
        }
    }
}
impl MonitorFrameProps {
    setters!(hardware: HardwareFrameOptions, variant: MonitorVariant, stand: bool);
}

/// Display a live screen at a desktop viewport inside the selected hardware.
pub fn monitor_frame<M>(props: impl IntoValue<MonitorFrameProps, M>, children: impl IntoElement) -> Element {
    let props = props.into_value();
    let children = children.into_element();
    component(move || {
        let data = Computed::new(move || read(&props));
        let c = use_chatcn();
        let hardware = move || data.with(|p| p.hardware);
        let chin = move || {
            if data.with(|p| p.variant == MonitorVariant::AllInOne) {
                75.0
            } else {
                0.0
            }
        };
        let stand = move || data.with(|p| p.stand);
        frame_viewport(
            move || {
                device_outer(
                    FrameSize::new(1480.0, 850.0 + chin() + if stand() { 140.0 } else { 0.0 }),
                    hardware(),
                )
            },
            col(0.0)
                .named("monitor-frame")
                .size(pct(100.0))
                .align_items(Align::Center)
                .child(
                    shell_edge(hardware, || 21.0)
                        .width(pct(100.0))
                        .height(move || 850.0 + chin())
                        .padding(20.0)
                        .child(themed_screen(
                            move || hardware().screen_tone,
                            move || {
                                frame_viewport(
                                    move || {
                                        screen_options(
                                            FrameSize::new(1480.0, 850.0),
                                            20.0,
                                            FrameSize::new(1440.0, 810.0),
                                            hardware(),
                                            Edges::all(0.0),
                                            9.0,
                                        )
                                    },
                                    div()
                                        .named("monitor-frame-screen")
                                        .size(pct(100.0))
                                        .position(Position::Relative)
                                        .child(children)
                                        .child(glass_glare(move || hardware().glare)),
                                )
                            },
                        ))
                        .child(show(
                            move || chin() > 0.0,
                            move || {
                                row(0.0)
                                    .justify_content(Justify::Center)
                                    .height(70.0)
                                    .aria_hidden(true)
                                    .child(div().size(10.0).radius(5.0).background(move || c.get().fg_faint))
                            },
                        )),
                )
                .child(show(stand, move || {
                    col(0.0)
                        .named("monitor-frame-stand")
                        .align_items(Align::Center)
                        .aria_hidden(true)
                        .child(
                            div()
                                .width(128.0)
                                .height(112.0)
                                .background(move || material(c, hardware().finish)),
                        )
                        .child(
                            div()
                                .width(308.0)
                                .height(20.0)
                                .radius(9.0)
                                .background(move || material(c, hardware().finish)),
                        )
                })),
        )
    })
    .into_element()
}
