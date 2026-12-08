//! Audio device test.

use super::live_captions::{hint, panel, status_text, voice_action};
use super::mic_permission_gate::{
    MicGateRequest, MicGateStatus, MicGateVariant, MicPermissionGateProps, mic_permission_gate,
};
use super::mic_selector::AudioDevice;
use gui::Element;
use gui::prelude::*;
use gui::value::{IntoValue, Value};
/// Microphone availability during an audio device test.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum DeviceMicStatus {
    /// The microphone is active and can report input levels.
    #[default]
    Active,
    /// Microphone access needs to be requested.
    NeedsPermission,
    /// A microphone access request is in progress.
    Requesting,
    /// The microphone could not be activated.
    Error,
}
/// Result of checking the microphone input level.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum MicCheck {
    /// Waiting for microphone input.
    #[default]
    Waiting,
    /// The microphone picked up sound at a usable level.
    Heard,
    /// The microphone picked up sound below the target level.
    Quiet,
    /// No sound was detected.
    Silent,
    /// The microphone input is clipping.
    Clipping,
}
/// State of the speaker test.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum SpeakerCheck {
    /// The speaker test has not started.
    #[default]
    Idle,
    /// The test sound is playing.
    Playing,
    /// The user is being asked whether they heard the test sound.
    Asked,
    /// The user confirmed they heard the test sound.
    Yes,
    /// The user did not hear the sound or playback failed.
    No,
}

/// A request to play the speaker test sound and report completion.
#[derive(Clone)]
pub struct ToneRequest {
    /// Selected speaker identifier, if one was chosen.
    pub speaker: Option<String>,
    reply: gui::Callback<bool>,
}

impl ToneRequest {
    /// Announces whether the test sound finished playing.
    pub fn finish(&self, completed: bool) {
        self.reply.call(completed);
    }
}

/// Inputs and callbacks for audio device test.
#[derive(Clone)]
#[non_exhaustive]
pub struct AudioDeviceTestProps {
    microphones: Value<Vec<AudioDevice>>,
    speakers: Value<Vec<AudioDevice>>,
    microphone: gui::Bind<Option<String>>,
    speaker: gui::Bind<Option<String>>,
    input_level: Value<f32>,
    mic_status: Value<DeviceMicStatus>,
    mic_error: Value<MicGateStatus>,
    on_request_microphone: Option<gui::Callback<()>>,
    can_pick_speaker: Value<bool>,
    check: Value<Option<MicCheck>>,
    speaker_check: gui::Bind<SpeakerCheck>,
    on_test_tone: Option<gui::Callback<ToneRequest>>,
    on_continue: Option<gui::Callback<()>>,
    continue_label: Value<String>,
    require_check: Value<bool>,
    on_skip: Option<gui::Callback<()>>,
    skip_label: Value<String>,
    disabled: Value<bool>,
    title: Value<String>,
    description: Value<Option<String>>,
}

impl Default for AudioDeviceTestProps {
    fn default() -> Self {
        Self {
            microphones: Value::Fixed(Vec::new()),
            speakers: Value::Fixed(Vec::new()),
            microphone: gui::Bind::default_value(None),
            speaker: gui::Bind::default_value(None),
            input_level: Value::Fixed(0.0),
            mic_status: Value::Fixed(DeviceMicStatus::Active),
            mic_error: Value::Fixed(MicGateStatus::Denied),
            on_request_microphone: None,
            can_pick_speaker: Value::Fixed(true),
            check: Value::Fixed(None),
            speaker_check: gui::Bind::default_value(SpeakerCheck::Idle),
            on_test_tone: None,
            on_continue: None,
            continue_label: Value::Fixed("Join call".to_owned()),
            require_check: Value::Fixed(true),
            on_skip: None,
            skip_label: Value::Fixed("Skip".to_owned()),
            disabled: Value::Fixed(false),
            title: Value::Fixed("Check your audio".to_owned()),
            description: Value::Fixed(Some("Say a few words, then check your speakers.".to_owned())),
        }
    }
}

impl AudioDeviceTestProps {
    /// Initial microphone value when the component owns it.
    #[must_use]
    pub fn default_microphone(mut self, value: Option<String>) -> Self {
        self.microphone = self.microphone.with_default(value);
        self
    }

    /// Reports a change to microphone.
    #[must_use]
    pub fn on_microphone_change(mut self, callback: impl Into<gui::Callback<Option<String>>>) -> Self {
        self.microphone = self.microphone.on_change(callback);
        self
    }

    /// Initial speaker value when the component owns it.
    #[must_use]
    pub fn default_speaker(mut self, value: Option<String>) -> Self {
        self.speaker = self.speaker.with_default(value);
        self
    }

    /// Reports a change to speaker.
    #[must_use]
    pub fn on_speaker_change(mut self, callback: impl Into<gui::Callback<Option<String>>>) -> Self {
        self.speaker = self.speaker.on_change(callback);
        self
    }

    /// Initial speaker check value when the component owns it.
    #[must_use]
    pub fn default_speaker_check(mut self, value: SpeakerCheck) -> Self {
        self.speaker_check = self.speaker_check.with_default(value);
        self
    }

    /// Reports a change to speaker check.
    #[must_use]
    pub fn on_speaker_check_change(mut self, callback: impl Into<gui::Callback<SpeakerCheck>>) -> Self {
        self.speaker_check = self.speaker_check.on_change(callback);
        self
    }

    /// Sets microphones.
    #[must_use]
    pub fn microphones<M>(mut self, value: impl IntoValue<Vec<AudioDevice>, M>) -> Self {
        self.microphones = value.into_value();
        self
    }

    /// Sets speakers.
    #[must_use]
    pub fn speakers<M>(mut self, value: impl IntoValue<Vec<AudioDevice>, M>) -> Self {
        self.speakers = value.into_value();
        self
    }

    /// Sets microphone.
    #[must_use]
    pub fn microphone(mut self, value: gui::Bind<Option<String>>) -> Self {
        self.microphone = value;
        self
    }

    /// Sets speaker.
    #[must_use]
    pub fn speaker(mut self, value: gui::Bind<Option<String>>) -> Self {
        self.speaker = value;
        self
    }

    /// Sets input level.
    #[must_use]
    pub fn input_level<M>(mut self, value: impl IntoValue<f32, M>) -> Self {
        self.input_level = value.into_value();
        self
    }

    /// Sets mic status.
    #[must_use]
    pub fn mic_status<M>(mut self, value: impl IntoValue<DeviceMicStatus, M>) -> Self {
        self.mic_status = value.into_value();
        self
    }

    /// Sets mic error.
    #[must_use]
    pub fn mic_error<M>(mut self, value: impl IntoValue<MicGateStatus, M>) -> Self {
        self.mic_error = value.into_value();
        self
    }

    /// Sets on request microphone.
    #[must_use]
    pub fn on_request_microphone(mut self, value: impl Into<gui::Callback<()>>) -> Self {
        self.on_request_microphone = Some(value.into());
        self
    }

    /// Sets can pick speaker.
    #[must_use]
    pub fn can_pick_speaker<M>(mut self, value: impl IntoValue<bool, M>) -> Self {
        self.can_pick_speaker = value.into_value();
        self
    }

    /// Sets check.
    #[must_use]
    pub fn check<M>(mut self, value: impl IntoValue<Option<MicCheck>, M>) -> Self {
        self.check = value.into_value();
        self
    }

    /// Sets speaker check.
    #[must_use]
    pub fn speaker_check(mut self, value: gui::Bind<SpeakerCheck>) -> Self {
        self.speaker_check = value;
        self
    }

    /// Sets on test tone.
    #[must_use]
    pub fn on_test_tone(mut self, value: impl Into<gui::Callback<ToneRequest>>) -> Self {
        self.on_test_tone = Some(value.into());
        self
    }

    /// Sets on continue.
    #[must_use]
    pub fn on_continue(mut self, value: impl Into<gui::Callback<()>>) -> Self {
        self.on_continue = Some(value.into());
        self
    }

    /// Sets continue label.
    #[must_use]
    pub fn continue_label<M>(mut self, value: impl IntoValue<String, M>) -> Self {
        self.continue_label = value.into_value();
        self
    }

    /// Sets require check.
    #[must_use]
    pub fn require_check<M>(mut self, value: impl IntoValue<bool, M>) -> Self {
        self.require_check = value.into_value();
        self
    }

    /// Sets on skip.
    #[must_use]
    pub fn on_skip(mut self, value: impl Into<gui::Callback<()>>) -> Self {
        self.on_skip = Some(value.into());
        self
    }

    /// Sets skip label.
    #[must_use]
    pub fn skip_label<M>(mut self, value: impl IntoValue<String, M>) -> Self {
        self.skip_label = value.into_value();
        self
    }

    /// Sets disabled.
    #[must_use]
    pub fn disabled<M>(mut self, value: impl IntoValue<bool, M>) -> Self {
        self.disabled = value.into_value();
        self
    }

    /// Sets title.
    #[must_use]
    pub fn title<M>(mut self, value: impl IntoValue<String, M>) -> Self {
        self.title = value.into_value();
        self
    }

    /// Sets description.
    #[must_use]
    pub fn description<M>(mut self, value: impl IntoValue<Option<String>, M>) -> Self {
        self.description = value.into_value();
        self
    }
}

/// Mounts audio device test.
#[must_use]
pub fn audio_device_test(props: AudioDeviceTestProps) -> Element {
    gui::once::component(move || {
        let microphones = gui::Computed::new(super::parts::live(&props.microphones));
        let speakers = gui::Computed::new(super::parts::live(&props.speakers));
        let microphone = props.microphone;
        let speaker = props.speaker;
        let input_level = gui::Computed::new(super::parts::live(&props.input_level));
        let mic_status = gui::Computed::new(super::parts::live(&props.mic_status));
        let mic_error = gui::Computed::new(super::parts::live(&props.mic_error));
        let on_request_microphone = props.on_request_microphone;
        let can_pick_speaker = gui::Computed::new(super::parts::live(&props.can_pick_speaker));
        let check = gui::Computed::new(super::parts::live(&props.check));
        let speaker_check = props.speaker_check;
        let on_test_tone = props.on_test_tone;
        let on_continue = props.on_continue;
        let continue_label = gui::Computed::new(super::parts::live(&props.continue_label));
        let require_check = gui::Computed::new(super::parts::live(&props.require_check));
        let on_skip = props.on_skip;
        let skip_label = gui::Computed::new(super::parts::live(&props.skip_label));
        let disabled = gui::Computed::new(super::parts::live(&props.disabled));
        let title = gui::Computed::new(super::parts::live(&props.title));
        let description = gui::Computed::new(super::parts::live(&props.description));
        let microphone = gui::once::use_model(microphone);
        let speaker = gui::once::use_model(speaker);
        let speaker_check = gui::once::use_model(speaker_check);
        let has_tone = on_test_tone.is_some();
        let level = move || {
            if disabled.get() || mic_status.get() != DeviceMicStatus::Active {
                0.0
            } else {
                super::waveform::unit(input_level.get())
            }
        };
        let peak = gui::Signal::new(0.0_f32);
        let hold = gui::Signal::new(None::<gui::clock::TimerId>);
        let _peak = gui::watch(level, move |level, _| {
            if *level >= peak.get_untracked() || disabled.get() {
                if let Some(previous) = hold.get_untracked() {
                    gui::clock::cancel(previous);
                    hold.set(None);
                }
                peak.set(*level);
                if *level > 0.0 {
                    hold.set(Some(gui::clock::after(
                        std::time::Duration::from_millis(700),
                        move || {
                            peak.set(0.0);
                            hold.set(None);
                        },
                    )));
                }
            }
        });
        let checked = move || {
            check.get().unwrap_or_else(|| {
                if mic_status.get() != DeviceMicStatus::Active {
                    MicCheck::Waiting
                } else if level() >= 0.97 {
                    MicCheck::Clipping
                } else if level() >= 0.16 {
                    MicCheck::Heard
                } else if level() > 0.015 {
                    MicCheck::Quiet
                } else {
                    MicCheck::Silent
                }
            })
        };
        let speaker_state = move || speaker_check.get().unwrap_or_default();
        let operation = gui::Signal::new(0_u64);
        let waiting = gui::Signal::new(false);
        let _speaker_change = gui::watch(
            move || speaker.get().flatten(),
            move |_, _| {
                operation.set(operation.get_untracked().wrapping_add(1));
                waiting.set(false);
                speaker_check.set(SpeakerCheck::Idle);
            },
        );
        let disconnected = move || {
            microphone
                .get()
                .flatten()
                .is_some_and(|id| microphones.with(|all| all.iter().all(|d| d.device_id != id)))
        };
        let disconnected_speaker = move || {
            speaker
                .get()
                .flatten()
                .is_some_and(|id| speakers.with(|all| all.iter().all(|d| d.device_id != id)))
        };
        let ready =
            move || !disabled.get() && (!require_check.get() || (checked() == MicCheck::Heard && !disconnected()));
        let has_continue = on_continue.is_some();
        let has_skip = on_skip.is_some();
        let play = move || {
            let Some(callback) = &on_test_tone else {
                return;
            };
            let id = operation.get_untracked().wrapping_add(1);
            operation.set(id);
            waiting.set(true);
            speaker_check.set(SpeakerCheck::Playing);
            callback.call(ToneRequest {
                speaker: speaker.get().flatten(),
                reply: gui::Callback::new(move |ok| {
                    if operation.is_alive() && operation.get_untracked() == id && waiting.get_untracked() {
                        waiting.set(false);
                        speaker_check.set(if ok { SpeakerCheck::Asked } else { SpeakerCheck::No });
                    }
                }),
            });
        };
        panel("audio-device-test")
            .child(gui::text_bound(move || title.get()).font_weight(600))
            .child(hint(move || description.get().unwrap_or_default()))
            .child(super::mic_selector::devices(
                gui::Bind::value(move || microphone.get().flatten()).on_change(move |id| microphone.set(id)),
                Value::Bound(std::rc::Rc::new(move || microphones.get())),
                Value::Bound(std::rc::Rc::new(move || disabled.get())),
                "Microphone".to_owned(),
            ))
            .child(gui::component::show(disconnected, || {
                hint(|| "Selected microphone disconnected".to_owned())
            }))
            .child(gui::component::show(
                move || can_pick_speaker.get(),
                move || {
                    super::mic_selector::devices(
                        gui::Bind::value(move || speaker.get().flatten()).on_change(move |id| speaker.set(id)),
                        Value::Bound(std::rc::Rc::new(move || speakers.get())),
                        Value::Bound(std::rc::Rc::new(move || disabled.get())),
                        "Speaker".to_owned(),
                    )
                },
            ))
            .child(gui::component::show(disconnected_speaker, || {
                hint(|| "Selected speaker disconnected".to_owned())
            }))
            .child(gui::component::show(
                move || mic_status.get() != DeviceMicStatus::Active,
                move || {
                    let request = on_request_microphone.clone();
                    let mut gate = MicPermissionGateProps::default()
                        .variant(MicGateVariant::Inline)
                        .disabled(move || disabled.get())
                        .status(move || {
                            Some(match mic_status.get() {
                                DeviceMicStatus::NeedsPermission => MicGateStatus::Prompt,
                                DeviceMicStatus::Requesting => MicGateStatus::Requesting,
                                DeviceMicStatus::Error => mic_error.get(),
                                DeviceMicStatus::Active => MicGateStatus::Granted,
                            })
                        });
                    if let Some(request) = request {
                        gate = gate.on_request(move |_: MicGateRequest| {
                            request.call(());
                        });
                    }
                    mic_permission_gate(gate)
                },
            ))
            .child(shadcn::progress(level).aria_label("Microphone input"))
            .child(shadcn::progress(move || peak.get()).aria_hidden(true).height(2.0))
            .child(status_text(move || {
                match checked() {
                    MicCheck::Waiting => "Waiting for microphone",
                    MicCheck::Heard => "Microphone heard you",
                    MicCheck::Quiet => "Speak a little louder",
                    MicCheck::Silent => "No sound detected",
                    MicCheck::Clipping => "Input is clipping",
                }
                .to_owned()
            }))
            .child(voice_action(
                "audio-device-test-tone",
                move || {
                    if waiting.get() {
                        "Playing tone"
                    } else {
                        "Play test tone"
                    }
                    .to_owned()
                },
                move || has_tone && !disabled.get() && !waiting.get() && !disconnected_speaker(),
                play,
            ))
            .child(gui::component::show(
                move || speaker_state() == SpeakerCheck::Asked,
                move || {
                    crate::observability::parts::row(6.0)
                        .animation(crate::motion::enter(0.18))
                        .child(hint(|| "Did you hear the tone?".to_owned()))
                        .child(voice_action(
                            "audio-device-test-yes",
                            || "Yes".to_owned(),
                            move || !disabled.get(),
                            move || speaker_check.set(SpeakerCheck::Yes),
                        ))
                        .child(voice_action(
                            "audio-device-test-no",
                            || "No".to_owned(),
                            move || !disabled.get(),
                            move || speaker_check.set(SpeakerCheck::No),
                        ))
                },
            ))
            .child(gui::component::show(
                move || matches!(speaker_state(), SpeakerCheck::Yes | SpeakerCheck::No),
                move || {
                    status_text(move || {
                        if speaker_state() == SpeakerCheck::Yes {
                            "Speaker check passed"
                        } else {
                            "Check your speaker and volume"
                        }
                        .to_owned()
                    })
                },
            ))
            .child(has_continue.then(|| {
                voice_action(
                    "audio-device-test-continue",
                    move || continue_label.get(),
                    ready,
                    move || {
                        if let Some(callback) = &on_continue {
                            callback.call(());
                        }
                    },
                )
            }))
            .child(has_skip.then(|| {
                voice_action(
                    "audio-device-test-skip",
                    move || skip_label.get(),
                    move || !disabled.get(),
                    move || {
                        if let Some(callback) = &on_skip {
                            callback.call(());
                        }
                    },
                )
            }))
    })
    .into_element()
}
