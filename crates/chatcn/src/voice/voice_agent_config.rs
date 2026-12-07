//! Voice agent settings and a host-owned asynchronous save.
use super::mic_selector::{AudioDevice, devices};
use super::voice_picker::VoiceOption;
use crate::{read, use_chatcn};
use gui::component::once::component;
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Bind, Live, Signal, TextField};
use gui::{Callback, Element, div, text, text_bound};
use shadcn::{ButtonSize, ButtonVariant, button};
use std::cell::Cell;
use std::rc::Rc;

/// Editable settings for a voice agent.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VoiceAgentSettings {
    /// System prompt.
    pub prompt: String,
    /// Spoken opening message.
    pub greeting: String,
    /// Selected voice id.
    pub voice: Option<String>,
    /// Enabled tool ids.
    pub tools: Vec<String>,
    /// Caller speaks before the agent.
    pub caller_first: bool,
    /// Interruption sensitivity from zero (off) through three (high).
    pub interruption: u8,
    /// Seconds of silence before the agent checks in.
    pub check_in_after: u32,
    /// Seconds of silence before ending the call.
    pub hang_up_after: u32,
}

impl Default for VoiceAgentSettings {
    fn default() -> Self {
        Self {
            prompt: String::new(),
            greeting: String::new(),
            voice: None,
            tools: Vec::new(),
            caller_first: false,
            interruption: 2,
            check_in_after: 8,
            hang_up_after: 30,
        }
    }
}

/// A tool offered to the agent.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct VoiceAgentTool {
    /// Stable tool id.
    pub id: String,
    /// Display name.
    pub label: String,
}

/// A one-shot completion for a save request. Safe to complete after navigation.
#[derive(Clone)]
pub struct VoiceAgentSave {
    pending: Rc<Cell<bool>>,
    mounted: Rc<Cell<bool>>,
    status: Signal<SaveStatus>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
enum SaveStatus {
    #[default]
    Idle,
    Saving,
    Saved,
    Error(String),
}

impl VoiceAgentSave {
    /// Complete the request with success or an actionable error message.
    pub fn finish(&self, result: Result<(), String>) {
        if self.mounted.get() && self.pending.replace(false) {
            self.status.set(match result {
                Ok(()) => SaveStatus::Saved,
                Err(reason) => SaveStatus::Error(reason),
            });
        }
    }
}

/// Inputs and actions for this element.
#[non_exhaustive]
#[derive(Clone)]
pub struct VoiceAgentConfigProps {
    /// Value.
    pub value: Value<VoiceAgentSettings>,
    /// On value change.
    pub on_value_change: Option<Callback<VoiceAgentSettings>>,
    /// Voices.
    pub voices: Value<Vec<VoiceOption>>,
    /// Tools.
    pub tools: Value<Vec<VoiceAgentTool>>,
    /// On save.
    pub on_save: Option<Callback<(VoiceAgentSettings, VoiceAgentSave)>>,
    /// On preview voice.
    pub on_preview_voice: Option<Callback<String>>,
}

impl Default for VoiceAgentConfigProps {
    fn default() -> Self {
        Self {
            value: Value::Fixed(VoiceAgentSettings::default()),
            on_value_change: None,
            voices: Value::Fixed(Vec::new()),
            tools: Value::Fixed(Vec::new()),
            on_save: None,
            on_preview_voice: None,
        }
    }
}

impl VoiceAgentConfigProps {
    /// Bind value to a value or getter.
    pub fn value<M>(mut self, value: impl IntoValue<VoiceAgentSettings, M>) -> Self {
        self.value = value.into_value();
        self
    }

    /// Register the value change handler.
    pub fn on_value_change(mut self, f: impl Fn(VoiceAgentSettings) + 'static) -> Self {
        self.on_value_change = Some(Callback::from(f));
        self
    }

    /// Bind voices to a value or getter.
    pub fn voices<M>(mut self, value: impl IntoValue<Vec<VoiceOption>, M>) -> Self {
        self.voices = value.into_value();
        self
    }

    /// Bind tools to a value or getter.
    pub fn tools<M>(mut self, value: impl IntoValue<Vec<VoiceAgentTool>, M>) -> Self {
        self.tools = value.into_value();
        self
    }

    /// Register the save handler.
    pub fn on_save(mut self, f: impl Fn((VoiceAgentSettings, VoiceAgentSave)) + 'static) -> Self {
        self.on_save = Some(Callback::from(f));
        self
    }

    /// Register the preview voice handler.
    pub fn on_preview_voice(mut self, f: impl Fn(String) + 'static) -> Self {
        self.on_preview_voice = Some(Callback::from(f));
        self
    }
}

fn update(p: &VoiceAgentConfigProps, set: impl FnOnce(&mut VoiceAgentSettings)) {
    if let Some(f) = &p.on_value_change {
        let mut value = read(&p.value);
        set(&mut value);
        f.call(value);
    }
}
fn editor(p: VoiceAgentConfigProps, caption: &'static str, prompt: bool) -> gui::Div {
    let read_field = move |v: VoiceAgentSettings| if prompt { v.prompt } else { v.greeting };
    let value = p.value.clone();
    let field = TextField::new("");
    gui::watch(
        move || read_field(read(&value)),
        move |now, _| {
            if field.text() != *now {
                field.set_text(now.clone());
            }
        },
    );
    let first = p.value.clone();
    gui::on_mounted(move || field.set_text(read_field(read(&first))));
    div()
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(4.0)
        .child(text(caption).font_weight(600))
        .child(
            shadcn::textarea()
                .field(field)
                .map(move |e| e.aria_label(Some(caption.to_owned())))
                .on_change(move |s| {
                    update(&p, |v| {
                        if prompt {
                            v.prompt = s;
                        } else {
                            v.greeting = s;
                        }
                    })
                }),
        )
}

fn seconds_field(p: VoiceAgentConfigProps, label: &'static str, end: bool) -> gui::Div {
    let now = p.value.clone();
    div()
        .display(Display::Flex)
        .align_items(Align::Center)
        .gap(8.0)
        .child(text_bound(move || {
            let v = read(&now);
            format!(
                "{label}: {} seconds",
                if end { v.hang_up_after } else { v.check_in_after }
            )
        }))
        .children([false, true].map(|plus| {
            let p = p.clone();
            button(ButtonVariant::Outline, ButtonSize::Xs)
                .aria_label(Some(format!("{} {label}", if plus { "Increase" } else { "Decrease" })))
                .child(text(if plus { "+" } else { "−" }))
                .on_click(move |_| {
                    update(&p, |v| {
                        let n = if end {
                            &mut v.hang_up_after
                        } else {
                            &mut v.check_in_after
                        };
                        *n = if plus { n.saturating_add(1) } else { n.saturating_sub(1) };
                    })
                })
        }))
}

/// Draw a controlled configuration form with visible save progress.
pub fn voice_agent_config(p: VoiceAgentConfigProps) -> Element {
    component(move || {
        let c = use_chatcn();
        let saved = Signal::new(SaveStatus::Idle);
        let mounted = Rc::new(Cell::new(true));
        let cleanup = mounted.clone();
        gui::on_cleanup(move || cleanup.set(false));
        let (choices, voice, change, preview, tools, rows, caller, caller_action, sensitivity, adjust, save) = (
            p.voices.clone(),
            p.value.clone(),
            p.clone(),
            p.clone(),
            p.tools.clone(),
            p.clone(),
            p.value.clone(),
            p.clone(),
            p.value.clone(),
            p.clone(),
            p.clone(),
        );
        let selected = Bind::value(move || read(&voice).voice).on_change(move |id| update(&change, |v| v.voice = id));
        div()
            .named("voice-agent-config")
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .gap(10.0)
            .child(editor(p.clone(), "System prompt", true))
            .child(editor(p.clone(), "First message", false))
            .child(
                div()
                    .display(Display::Flex)
                    .gap(8.0)
                    .align_items(Align::Center)
                    .child(text("Voice"))
                    .child(devices(
                        selected,
                        Value::Bound(std::rc::Rc::new(move || {
                            read(&choices)
                                .into_iter()
                                .filter(|v| !v.disabled)
                                .map(|v| AudioDevice {
                                    device_id: v.id,
                                    label: v.name,
                                })
                                .collect()
                        })),
                        Value::Fixed(false),
                        "Choose voice".into(),
                    ))
                    .child(
                        button(ButtonVariant::Outline, ButtonSize::Sm)
                            .named("voice-agent-config-preview")
                            .child(text("Preview voice"))
                            .on_click(move |_| {
                                if let (Some(f), Some(id)) = (&preview.on_preview_voice, read(&preview.value).voice) {
                                    f.call(id);
                                }
                            }),
                    ),
            )
            .child(
                button(ButtonVariant::Ghost, ButtonSize::Sm)
                    .named("voice-agent-config-caller-first")
                    .aria_checked(move || super::voice_controls::toggle(read(&caller).caller_first))
                    .child(text("Caller speaks first"))
                    .on_click(move |_| update(&caller_action, |v| v.caller_first = !v.caller_first)),
            )
            .child(text("Tools").font_weight(600))
            .child(gui::component::each(
                move || read(&tools),
                |v| v.id.clone(),
                move |r| {
                    let p = rows.clone();
                    let state = rows.value.clone();
                    button(ButtonVariant::Ghost, ButtonSize::Sm)
                        .role(gui::Role::CheckBox)
                        .aria_checked(move || super::voice_controls::toggle(read(&state).tools.contains(&r.key())))
                        .child(text_bound(move || r.item().label))
                        .on_click(move |_| {
                            update(&p, |v| {
                                let id = r.key();
                                if v.tools.contains(&id) {
                                    v.tools.retain(|x| x != &id);
                                } else {
                                    v.tools.push(id);
                                }
                            })
                        })
                },
            ))
            .child(
                div()
                    .display(Display::Flex)
                    .gap(8.0)
                    .align_items(Align::Center)
                    .child(text_bound(move || {
                        match read(&sensitivity).interruption {
                            0 => "Interruptions off",
                            1 => "Low · Interrupt on sustained speech",
                            2 => "Medium · Interrupt on clear speech",
                            _ => "High · Interrupt as soon as speech starts",
                        }
                        .into()
                    }))
                    .child(
                        button(ButtonVariant::Outline, ButtonSize::Xs)
                            .child(text("Change sensitivity"))
                            .on_click(move |_| {
                                update(&adjust, |v| {
                                    v.interruption = if v.interruption >= 3 {
                                        0
                                    } else {
                                        v.interruption.saturating_add(1)
                                    };
                                })
                            }),
                    ),
            )
            .child(seconds_field(p.clone(), "Check in after", false))
            .child(seconds_field(p, "Hang up after", true))
            .child(
                button(ButtonVariant::Default, ButtonSize::Sm)
                    .named("voice-agent-config-save")
                    .disabled(move || saved.get() == SaveStatus::Saving)
                    .child(text("Save"))
                    .on_click(move |_| {
                        if let Some(f) = &save.on_save {
                            if saved.get_untracked() == SaveStatus::Saving {
                                return;
                            }
                            saved.set(SaveStatus::Saving);
                            f.call((
                                read(&save.value),
                                VoiceAgentSave {
                                    pending: Rc::new(Cell::new(true)),
                                    mounted: mounted.clone(),
                                    status: saved,
                                },
                            ));
                        }
                    }),
            )
            .child(
                div()
                    .aria_live(Live::Polite)
                    .text_color(move || c.get().fg_muted)
                    .child(text_bound(move || match saved.get() {
                        SaveStatus::Idle => String::new(),
                        SaveStatus::Saving => "Saving".into(),
                        SaveStatus::Saved => "Saved".into(),
                        SaveStatus::Error(e) => e,
                    })),
            )
    })
    .into_element()
}
