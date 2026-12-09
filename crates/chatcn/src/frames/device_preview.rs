//! Select a real device frame, rotate it, and set its finish.
use super::phone_frame::*;
use super::plain_screen::*;
use super::{
    browser_frame::{BrowserFrameProps, browser_frame},
    laptop_frame::{LaptopFrameProps, laptop_frame},
    monitor_frame::{MonitorFrameProps, monitor_frame},
    tablet_frame::{TabletFrameProps, tablet_frame},
    watch_frame::{WatchFrameProps, watch_frame},
};
use crate::{read, use_chatcn};
use gui::component::{dynamic_view, once::component, show};
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Bind, NamedKey, Toggled};
use gui::{Computed, Element, Role, div, text};
/// Hardware offered by the preview.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum PreviewDevice {
    /// Phone.
    #[default]
    Phone,
    /// Tablet.
    Tablet,
    /// Laptop.
    Laptop,
    /// Monitor.
    Monitor,
    /// Browser.
    Browser,
    /// Watch.
    Watch,
}
impl PreviewDevice {
    fn name(self) -> &'static str {
        match self {
            Self::Phone => "Phone",
            Self::Tablet => "Tablet",
            Self::Laptop => "Laptop",
            Self::Monitor => "Monitor",
            Self::Browser => "Browser",
            Self::Watch => "Watch",
        }
    }
    fn rotates(self) -> bool {
        matches!(self, Self::Phone | Self::Tablet)
    }
}
/// Configuration for DevicePreview.
#[derive(Clone, PartialEq)]
#[non_exhaustive]
pub struct DevicePreviewProps {
    /// The devices.
    pub devices: Vec<PreviewDevice>,
    /// The device.
    pub device: Bind<PreviewDevice>,
    /// The orientation.
    pub orientation: Bind<DeviceOrientation>,
    /// The finish.
    pub finish: Bind<FrameFinish>,
    /// The height.
    pub height: f32,
    /// The url.
    pub url: String,
    /// The toolbar.
    pub toolbar: bool,
    /// The interactive.
    pub interactive: bool,
    /// The screen tone.
    pub screen_tone: DeviceScreenTone,
    /// The content.
    pub content: Option<gui::Derive<(PreviewDevice, DeviceOrientation), FrameSlot>>,
}
impl Default for DevicePreviewProps {
    fn default() -> Self {
        Self {
            devices: vec![
                PreviewDevice::Phone,
                PreviewDevice::Tablet,
                PreviewDevice::Laptop,
                PreviewDevice::Browser,
            ],
            device: Default::default(),
            orientation: Default::default(),
            finish: Default::default(),
            height: 560.0,
            url: Default::default(),
            toolbar: true,
            interactive: true,
            screen_tone: Default::default(),
            content: Default::default(),
        }
    }
}
impl DevicePreviewProps {
    setters!(devices: Vec<PreviewDevice>, device: Bind<PreviewDevice>, orientation: Bind<DeviceOrientation>, finish: Bind<FrameFinish>, height: f32, url: String, toolbar: bool, interactive: bool, screen_tone: DeviceScreenTone, content: Option<gui::Derive<(PreviewDevice,DeviceOrientation),FrameSlot>>);
}

/// A live and keyboard-operable gallery of handset and desktop layouts.
pub fn device_preview<M>(props: impl IntoValue<DevicePreviewProps, M>, children: impl IntoElement) -> Element {
    let props = props.into_value();
    let children = children.into_element();
    component(move || {
        let initial = gui::untrack(|| read(&props));
        let data = Computed::new(move || read(&props));
        let device = gui::once::use_model(initial.device);
        let orient = gui::once::use_model(initial.orientation);
        let finish = gui::once::use_model(initial.finish);
        let slots = gui::Keyed::<PreviewDevice, gui::FocusHandle>::new();
        let choice = move || {
            let requested = device.get().unwrap_or_default();
            data.with(|p| {
                if p.devices.contains(&requested) {
                    Some(requested)
                } else {
                    p.devices.first().copied()
                }
            })
        };
        let orientation = move || orient.get().unwrap_or_default();
        let c = use_chatcn();
        let hardware = move || {
            data.with(|p| HardwareFrameOptions {
                width: match choice().unwrap_or_default() {
                    PreviewDevice::Phone if orientation() == DeviceOrientation::Portrait => p.height * 0.47,
                    PreviewDevice::Watch => p.height * 0.45,
                    PreviewDevice::Tablet if orientation() == DeviceOrientation::Portrait => p.height * 0.69,
                    _ => p.height * 1.15,
                },
                finish: finish.get().unwrap_or_default(),
                screen_tone: p.screen_tone,
                ..HardwareFrameOptions::default()
            })
        };
        let finishes = [
            FrameFinish::Auto,
            FrameFinish::Silver,
            FrameFinish::Graphite,
            FrameFinish::Black,
            FrameFinish::White,
        ];
        col(8.0)
            .named("device-preview")
            .min_width(0.0)
            .child(show(
                move || data.with(|p| p.toolbar),
                move || {
                    row(8.0)
                        .flex_wrap(true)
                        .role(Role::Toolbar)
                        .aria_label("Device options")
                        .child(
                            row(3.0)
                                .role(Role::TabList)
                                .aria_label("Device")
                                .child(gui::component::each(
                                    move || data.with(|p| p.devices.clone()),
                                    |v| *v,
                                    move |item| {
                                        let value = item.key();
                                        let handle = slots.hold(&value, gui::FocusHandle::new);
                                        row(0.0)
                                            .named("device-preview-device")
                                            .role(Role::Tab)
                                            .track_focus(handle)
                                            .focusable()
                                            .tab_stop(move || choice() == Some(value))
                                            .aria_selected(move || Some(choice() == Some(value)))
                                            .padding(7.0)
                                            .radius(6.0)
                                            .background(move || (choice() == Some(value)).then(|| c.get().fill_active))
                                            .on_click(move |_| device.set(value))
                                            .on_key_down(move |ev| {
                                                let next = data.with_untracked(|p| {
                                                    let at = p.devices.iter().position(|d| *d == value)?;
                                                    if ev.is(NamedKey::ArrowRight) {
                                                        p.devices
                                                            .get(at.saturating_add(1))
                                                            .or_else(|| p.devices.first())
                                                            .copied()
                                                    } else if ev.is(NamedKey::ArrowLeft) {
                                                        at.checked_sub(1)
                                                            .and_then(|i| p.devices.get(i))
                                                            .or_else(|| p.devices.last())
                                                            .copied()
                                                    } else {
                                                        None
                                                    }
                                                });
                                                if let Some(next) = next {
                                                    device.set(next);
                                                    if let Some(handle) = slots.peek(&next) {
                                                        handle.focus();
                                                    }
                                                    true
                                                } else {
                                                    false
                                                }
                                            })
                                            .child(text(value.name()))
                                    },
                                )),
                        )
                        .child(show(
                            move || choice().is_some_and(PreviewDevice::rotates),
                            move || {
                                row(0.0)
                                    .named("device-preview-rotate")
                                    .role(Role::Button)
                                    .focusable()
                                    .padding(6.0)
                                    .aria_pressed(move || {
                                        Some(if orientation() == DeviceOrientation::Landscape {
                                            Toggled::True
                                        } else {
                                            Toggled::False
                                        })
                                    })
                                    .on_click(move |_| {
                                        orient.set(if orientation() == DeviceOrientation::Landscape {
                                            DeviceOrientation::Portrait
                                        } else {
                                            DeviceOrientation::Landscape
                                        })
                                    })
                                    .child(text("Rotate"))
                            },
                        ))
                        .child(
                            row(3.0)
                                .role(Role::RadioGroup)
                                .aria_label("Finish")
                                .focusable()
                                .on_key_down(move |ev| {
                                    let next = ev.is(NamedKey::ArrowRight) || ev.is(NamedKey::ArrowDown);
                                    if !next && !ev.is(NamedKey::ArrowLeft) && !ev.is(NamedKey::ArrowUp) {
                                        return false;
                                    }
                                    let at = finishes
                                        .iter()
                                        .position(|v| Some(*v) == finish.get_untracked())
                                        .unwrap_or_default();
                                    if let Some(new) = finishes.get(if next {
                                        at.saturating_add(1) % finishes.len()
                                    } else {
                                        at.checked_sub(1).unwrap_or(finishes.len() - 1)
                                    }) {
                                        finish.set(*new);
                                    }
                                    true
                                })
                                .children(finishes.map(|value| {
                                    row(0.0)
                                        .role(Role::RadioButton)
                                        .aria_label(format!("{value:?}"))
                                        .aria_checked(move || {
                                            Some(if finish.get() == Some(value) {
                                                Toggled::True
                                            } else {
                                                Toggled::False
                                            })
                                        })
                                        .size(22.0)
                                        .radius(11.0)
                                        .background(move || material(c, value))
                                        .border(1.0)
                                        .border_color(move || c.get().border_strong)
                                        .on_click(move |_| finish.set(value))
                                })),
                        )
                },
            ))
            .child(
                panel(0.0)
                    .named("device-preview-stage")
                    .role(Role::TabPanel)
                    .height(move || data.with(|p| positive(p.height)))
                    .align_items(Align::Center)
                    .justify_content(Justify::Center)
                    .overflow(Overflow::Hidden)
                    .child(
                        div()
                            .width(pct(100.0))
                            .inert(move || !data.with(|p| p.interactive))
                            .child(dynamic_view(choice, move |device| {
                                let Some(device) = *device else {
                                    return gui::text("No devices available").into_element();
                                };
                                let content = div()
                                    .size(pct(100.0))
                                    .child(show(move || data.with(|p| p.content.is_none()), {
                                        let children = children.clone();
                                        move || children.clone()
                                    }))
                                    .child(dynamic_view(
                                        move || {
                                            data.with(|p| {
                                                p.content.as_ref().map(|render| render.call((device, orientation())))
                                            })
                                        },
                                        |part| part.as_ref().map(FrameSlot::render),
                                    ));
                                match device {
                                    PreviewDevice::Phone => phone_frame(
                                        move || {
                                            PhoneFrameProps::default()
                                                .hardware(hardware())
                                                .orientation(orientation())
                                        },
                                        content,
                                    ),
                                    PreviewDevice::Tablet => tablet_frame(
                                        move || {
                                            TabletFrameProps::default()
                                                .hardware(hardware())
                                                .orientation(orientation())
                                        },
                                        content,
                                    ),
                                    PreviewDevice::Laptop => {
                                        laptop_frame(move || LaptopFrameProps::default().hardware(hardware()), content)
                                    }
                                    PreviewDevice::Monitor => monitor_frame(
                                        move || MonitorFrameProps::default().hardware(hardware()),
                                        content,
                                    ),
                                    PreviewDevice::Watch => {
                                        watch_frame(move || WatchFrameProps::default().hardware(hardware()), content)
                                    }
                                    PreviewDevice::Browser => browser_frame(
                                        move || {
                                            BrowserFrameProps::default()
                                                .url(data.with(|p| p.url.clone()))
                                                .height(Length::Px((data.with(|p| p.height) - 90.0).max(100.0)))
                                        },
                                        content,
                                    ),
                                }
                            })),
                    ),
            )
    })
    .into_element()
}
