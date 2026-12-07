//! A microphone chooser driven by the host's device inventory and permission.
use super::waveform::{WaveformProps, waveform};
use crate::read;
use gui::component::once::{component, use_model};
use gui::component::{dynamic_view, show};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Bind, Callback, Element, div, text};
use shadcn::{ButtonSize, ButtonVariant, button};

/// An input or output device.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AudioDevice {
    /// Stable host identifier.
    pub device_id: String,
    /// Device name.
    pub label: String,
}

/// Visual or interaction state.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum MicPermission {
    /// Prompt.
    #[default]
    Prompt,
    /// Granted.
    Granted,
    /// Denied.
    Denied,
}
/// Inputs and actions for this element.
#[non_exhaustive]
#[derive(Clone)]
pub struct MicSelectorProps {
    /// Value.
    pub value: Bind<Option<String>>,
    /// Devices.
    pub devices: Value<Vec<AudioDevice>>,
    /// Permission.
    pub permission: Value<MicPermission>,
    /// Levels.
    pub levels: Value<std::collections::BTreeMap<String, f32>>,
    /// On permission change.
    pub on_permission_change: Option<Callback<MicPermission>>,
    /// On request permission.
    pub on_request_permission: Option<Callback<()>>,
    /// Size.
    pub size: ButtonSize,
    /// Disabled.
    pub disabled: Value<bool>,
    /// Labels.
    pub labels: MicSelectorLabels,
}

impl Default for MicSelectorProps {
    fn default() -> Self {
        Self {
            value: Bind::default(),
            devices: Value::Fixed(Vec::new()),
            permission: Value::Fixed(MicPermission::Prompt),
            levels: Value::Fixed(Default::default()),
            on_permission_change: None,
            on_request_permission: None,
            size: ButtonSize::Sm,
            disabled: Value::Fixed(false),
            labels: MicSelectorLabels::default(),
        }
    }
}

impl MicSelectorProps {
    setters!(value: Bind<Option<String>>, size: ButtonSize, labels: MicSelectorLabels);
    /// Bind devices to a value or getter.
    pub fn devices<M>(mut self, value: impl IntoValue<Vec<AudioDevice>, M>) -> Self {
        self.devices = value.into_value();
        self
    }

    /// Bind permission to a value or getter.
    pub fn permission<M>(mut self, value: impl IntoValue<MicPermission, M>) -> Self {
        self.permission = value.into_value();
        self
    }

    /// Bind levels to a value or getter.
    pub fn levels<M>(mut self, value: impl IntoValue<std::collections::BTreeMap<String, f32>, M>) -> Self {
        self.levels = value.into_value();
        self
    }

    /// Register the permission change handler.
    pub fn on_permission_change(mut self, f: impl Fn(MicPermission) + 'static) -> Self {
        self.on_permission_change = Some(Callback::from(f));
        self
    }

    /// Register the request permission handler.
    pub fn on_request_permission(mut self, f: impl Fn() + 'static) -> Self {
        self.on_request_permission = Some(Callback::from(move |()| f()));
        self
    }

    /// Bind disabled to a value or getter.
    pub fn disabled<M>(mut self, value: impl IntoValue<bool, M>) -> Self {
        self.disabled = value.into_value();
        self
    }
}

/// Translatable microphone strings.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MicSelectorLabels {
    /// Device selection placeholder.
    pub select: String,
    /// Permission action.
    pub allow: String,
    /// Permission recovery instructions.
    pub denied: String,
    /// Empty inventory.
    pub empty: String,
}
impl Default for MicSelectorLabels {
    fn default() -> Self {
        Self {
            select: "Microphone".into(),
            allow: "Allow microphone".into(),
            denied: "Allow microphone access in your system settings.".into(),
            empty: "No microphones found".into(),
        }
    }
}

impl MicSelectorProps {
    /// Initial device id.
    pub fn default_value(mut self, id: impl Into<String>) -> Self {
        self.value = self.value.with_default(Some(id.into()));
        self
    }
    /// Observe selection changes.
    pub fn on_value_change(mut self, f: impl Into<Callback<Option<String>>>) -> Self {
        self.value = self.value.on_change(f);
        self
    }
}

pub(crate) fn devices(
    bind: Bind<Option<String>>,
    options: Value<Vec<AudioDevice>>,
    disabled: Value<bool>,
    placeholder: String,
) -> impl IntoElement {
    shadcn::select(bind, move |cx| {
        let options = options.clone();
        vec![
            cx.value(placeholder.clone()),
            cx.content_layout(move |_, slots| {
                slots.each(
                    move || read(&options),
                    |d| d.device_id.clone(),
                    |cx, slots, row| slots.push(cx.item(row.key(), move || row.item().label).finish()),
                );
            })
            .finish(),
        ]
    })
    .disabled(super::parts::live(&disabled))
}

/// Show permission recovery or the available microphones.
pub fn mic_selector(p: MicSelectorProps) -> Element {
    component(move || {
        let chosen = use_model(p.value.clone());
        if let Some(change) = p.on_permission_change.clone() {
            let permission = p.permission.clone();
            let _watch = gui::watch(
                move || read(&permission),
                move |now, _| {
                    change.call(*now);
                },
            );
        }
        let state = p.permission.clone();
        div().named("mic-selector").child(dynamic_view(
            move || read(&state),
            move |state| match state {
                MicPermission::Denied => text(p.labels.denied.clone()).into_element(),
                MicPermission::Prompt => {
                    let request = p.on_request_permission.clone();
                    button(ButtonVariant::Outline, p.size)
                        .disabled(super::parts::live(&p.disabled))
                        .named("mic-selector-allow")
                        .child(text(p.labels.allow.clone()))
                        .on_click(move |_| {
                            if let Some(f) = &request {
                                f.call(());
                            }
                        })
                        .into_element()
                }
                MicPermission::Granted => {
                    let levels = p.levels.clone();
                    let empty = p.devices.clone();
                    let label = p.labels.empty.clone();
                    div()
                        .display(Display::Flex)
                        .gap(8.0)
                        .align_items(Align::Center)
                        .child(devices(
                            Bind::value(move || chosen.get().flatten()).on_change(move |id| chosen.set(id)),
                            p.devices.clone(),
                            p.disabled.clone(),
                            p.labels.select.clone(),
                        ))
                        .child(waveform(WaveformProps::default().level(move || {
                            chosen
                                .get()
                                .flatten()
                                .and_then(|id| read(&levels).get(&id).copied())
                                .unwrap_or_default()
                        })))
                        .child(show(move || read(&empty).is_empty(), move || text(label.clone())))
                        .into_element()
                }
            },
        ))
    })
    .into_element()
}
