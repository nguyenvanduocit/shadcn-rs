//! Voice session mute, devices, captions and hang-up controls.
use super::mic_selector::{AudioDevice, devices};
use super::parts::live;
use super::waveform::{WaveformProps, waveform};
use crate::{read, use_chatcn};
use gui::component::once::component;
use gui::component::show;
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Bind, Callback, Element, div, text, text_bound};
use gui::{Role, Toggled};
use shadcn::{ButtonSize, ButtonVariant, button};
/// Visual or interaction state.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum VoiceControlsStatus {
    /// Active.
    #[default]
    Active,
    /// Connecting.
    Connecting,
    /// Ended.
    Ended,
}
/// Visual or interaction state.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum VoiceControlsSize {
    /// Md.
    #[default]
    Md,
    /// Lg.
    Lg,
}

/// The microphone failure and its recovery hint.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ChatcnMicrophoneError {
    /// A short, actionable message.
    pub message: String,
}
/// Inputs and actions for this element.
#[non_exhaustive]
#[derive(Clone)]
pub struct VoiceControlsProps {
    /// Muted.
    pub muted: Value<bool>,
    /// On muted change.
    pub on_muted_change: Option<Callback<bool>>,
    /// Input level.
    pub input_level: Value<f32>,
    /// Microphones.
    pub microphones: Value<Vec<AudioDevice>>,
    /// Microphone.
    pub microphone: Bind<Option<String>>,
    /// Speakers.
    pub speakers: Value<Vec<AudioDevice>>,
    /// Speaker.
    pub speaker: Bind<Option<String>>,
    /// Captions.
    pub captions: Value<bool>,
    /// On captions change.
    pub on_captions_change: Option<Callback<bool>>,
    /// Mic error.
    pub mic_error: Value<Option<ChatcnMicrophoneError>>,
    /// On retry microphone.
    pub on_retry_microphone: Option<Callback<()>>,
    /// Status.
    pub status: Value<VoiceControlsStatus>,
    /// On end.
    pub on_end: Option<Callback<()>>,
    /// End label.
    pub end_label: Value<String>,
    /// Size.
    pub size: VoiceControlsSize,
    /// Disabled.
    pub disabled: Value<bool>,
    /// Children.
    pub children: Vec<Element>,
}

impl Default for VoiceControlsProps {
    fn default() -> Self {
        Self {
            muted: Value::Fixed(false),
            on_muted_change: None,
            input_level: Value::Fixed(0.0),
            microphones: Value::Fixed(Vec::new()),
            microphone: Bind::default(),
            speakers: Value::Fixed(Vec::new()),
            speaker: Bind::default(),
            captions: Value::Fixed(true),
            on_captions_change: None,
            mic_error: Value::Fixed(None),
            on_retry_microphone: None,
            status: Value::Fixed(VoiceControlsStatus::Active),
            on_end: None,
            end_label: Value::Fixed("End".to_owned()),
            size: VoiceControlsSize::Md,
            disabled: Value::Fixed(false),
            children: Vec::new(),
        }
    }
}

impl VoiceControlsProps {
    setters!(microphone: Bind<Option<String>>, speaker: Bind<Option<String>>, size: VoiceControlsSize, children: Vec<Element>);
    /// Bind muted to a value or getter.
    pub fn muted<M>(mut self, value: impl IntoValue<bool, M>) -> Self {
        self.muted = value.into_value();
        self
    }

    /// Register the muted change handler.
    pub fn on_muted_change(mut self, f: impl Fn(bool) + 'static) -> Self {
        self.on_muted_change = Some(Callback::from(f));
        self
    }

    /// Bind input level to a value or getter.
    pub fn input_level<M>(mut self, value: impl IntoValue<f32, M>) -> Self {
        self.input_level = value.into_value();
        self
    }

    /// Bind microphones to a value or getter.
    pub fn microphones<M>(mut self, value: impl IntoValue<Vec<AudioDevice>, M>) -> Self {
        self.microphones = value.into_value();
        self
    }

    /// Bind speakers to a value or getter.
    pub fn speakers<M>(mut self, value: impl IntoValue<Vec<AudioDevice>, M>) -> Self {
        self.speakers = value.into_value();
        self
    }

    /// Bind captions to a value or getter.
    pub fn captions<M>(mut self, value: impl IntoValue<bool, M>) -> Self {
        self.captions = value.into_value();
        self
    }

    /// Register the captions change handler.
    pub fn on_captions_change(mut self, f: impl Fn(bool) + 'static) -> Self {
        self.on_captions_change = Some(Callback::from(f));
        self
    }

    /// Bind mic error to a value or getter.
    pub fn mic_error<M>(mut self, value: impl IntoValue<Option<ChatcnMicrophoneError>, M>) -> Self {
        self.mic_error = value.into_value();
        self
    }

    /// Register the retry microphone handler.
    pub fn on_retry_microphone(mut self, f: impl Fn() + 'static) -> Self {
        self.on_retry_microphone = Some(Callback::from(move |()| f()));
        self
    }

    /// Bind status to a value or getter.
    pub fn status<M>(mut self, value: impl IntoValue<VoiceControlsStatus, M>) -> Self {
        self.status = value.into_value();
        self
    }

    /// Register the end handler.
    pub fn on_end(mut self, f: impl Fn() + 'static) -> Self {
        self.on_end = Some(Callback::from(move |()| f()));
        self
    }

    /// Bind end label to a value or getter.
    pub fn end_label<M>(mut self, value: impl IntoValue<String, M>) -> Self {
        self.end_label = value.into_value();
        self
    }

    /// Bind disabled to a value or getter.
    pub fn disabled<M>(mut self, value: impl IntoValue<bool, M>) -> Self {
        self.disabled = value.into_value();
        self
    }
}

impl VoiceControlsProps {
    /// Observe microphone changes.
    pub fn on_microphone_change(mut self, f: impl Into<Callback<Option<String>>>) -> Self {
        self.microphone = self.microphone.on_change(f);
        self
    }
    /// Observe speaker changes.
    pub fn on_speaker_change(mut self, f: impl Into<Callback<Option<String>>>) -> Self {
        self.speaker = self.speaker.on_change(f);
        self
    }
}

pub(crate) fn toggle(on: bool) -> Option<Toggled> {
    Some(if on { Toggled::True } else { Toggled::False })
}

/// Build the voice control group.
pub fn voice_controls(p: VoiceControlsProps) -> Element {
    component(move || {
        let c = use_chatcn();
        let (mic, mic_menu, speaker, captions, error, end) =
            (p.clone(), p.clone(), p.clone(), p.clone(), p.clone(), p.clone());
        let size = match p.size {
            VoiceControlsSize::Md => ButtonSize::Sm,
            VoiceControlsSize::Lg => ButtonSize::Lg,
        };
        let pressed = mic.muted.clone();
        let label = mic.muted.clone();
        let active = mic.muted.clone();
        let no_signal = mic.mic_error.clone();
        let level = mic.input_level.clone();
        let mic_disabled = live(&mic.disabled);
        div()
            .named("voice-controls")
            .role(Role::Group)
            .aria_label(Some("Call controls".into()))
            .display(Display::Flex)
            .align_items(Align::Center)
            .gap(4.0)
            .padding(4.0)
            .radius(999.0)
            .background(move || Some(c.get().card))
            .child(
                button(ButtonVariant::Ghost, size)
                    .named("voice-controls-mute")
                    .into_div()
                    .hit_slop(4.0)
                    .disabled(mic_disabled)
                    .aria_pressed(move || toggle(read(&pressed)))
                    .child(text_bound(move || {
                        if read(&label) { "Unmute" } else { "Mute" }.to_owned()
                    }))
                    .on_click(move |_| {
                        if let Some(f) = &mic.on_muted_change {
                            f.call(!read(&mic.muted));
                        }
                    }),
            )
            .child(
                div().width(28.0).overflow_x(Overflow::Hidden).child(waveform(
                    WaveformProps {
                        level,
                        ..WaveformProps::default()
                    }
                    .active(move || !read(&active) && read(&no_signal).is_none()),
                )),
            )
            .child(show(
                {
                    let v = mic_menu.microphones.clone();
                    move || !read(&v).is_empty()
                },
                move || {
                    devices(
                        mic_menu.microphone.clone(),
                        mic_menu.microphones.clone(),
                        mic_menu.disabled.clone(),
                        "Microphone".into(),
                    )
                },
            ))
            .child(show(
                {
                    let v = speaker.speakers.clone();
                    move || !read(&v).is_empty()
                },
                move || {
                    devices(
                        speaker.speaker.clone(),
                        speaker.speakers.clone(),
                        speaker.disabled.clone(),
                        "Speaker".into(),
                    )
                },
            ))
            .child(show(
                {
                    let visible = p.on_captions_change.is_some();
                    move || visible
                },
                move || {
                    let a = captions.captions.clone();
                    let b = a.clone();
                    let action = captions.on_captions_change.clone();
                    button(ButtonVariant::Ghost, size)
                        .named("voice-controls-captions")
                        .into_div()
                        .hit_slop(4.0)
                        .disabled(live(&captions.disabled))
                        .aria_pressed(move || toggle(read(&a)))
                        .child(text("Captions"))
                        .on_click(move |_| {
                            if let Some(f) = &action {
                                f.call(!read(&b));
                            }
                        })
                },
            ))
            .child(show(
                {
                    let v = error.mic_error.clone();
                    move || read(&v).is_some()
                },
                move || {
                    let v = error.mic_error.clone();
                    let action = error.on_retry_microphone.clone();
                    div()
                        .child(text_bound(move || read(&v).map(|e| e.message).unwrap_or_default()))
                        .when_some(action, |d, f| {
                            d.child(
                                button(ButtonVariant::Outline, size)
                                    .disabled(live(&error.disabled))
                                    .child(text("Try again"))
                                    .on_click(move |_| {
                                        f.call(());
                                    }),
                            )
                        })
                },
            ))
            .children(p.children)
            .child(show(
                {
                    let s = end.status.clone();
                    move || read(&s) != VoiceControlsStatus::Ended
                },
                move || {
                    let (status, label, f) = (end.status.clone(), end.end_label.clone(), end.on_end.clone());
                    button(ButtonVariant::Destructive, size)
                        .named("voice-controls-end")
                        .into_div()
                        .hit_slop(4.0)
                        .disabled(live(&end.disabled))
                        .child(text_bound(move || {
                            if read(&status) == VoiceControlsStatus::Connecting {
                                "Cancel".into()
                            } else {
                                read(&label)
                            }
                        }))
                        .on_click(move |_| {
                            if let Some(f) = &f {
                                f.call(());
                            }
                        })
                },
            ))
    })
    .into_element()
}
