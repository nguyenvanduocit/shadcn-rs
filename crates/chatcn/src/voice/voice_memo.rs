//! Record a voice memo and review the host's transcription and actions.
use super::{
    audio_player::{AudioPlayerProps, audio_player},
    transcript::{TranscriptProps, TranscriptSegment, timestamp, transcript},
    waveform::{WaveformProps, waveform},
};
use crate::{read, use_chatcn};
use gui::component::once::component;
use gui::component::{dynamic_view, each};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Callback, Element, div, text, text_bound};
use gui::{Live, Signal};
use shadcn::{ButtonSize, ButtonVariant, button};
/// Visual or interaction state.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum VoiceMemoInput {
    /// Mic.
    #[default]
    Mic,
    /// Simulated.
    Simulated,
}
/// Visual or interaction state.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum VoiceMemoStatus {
    /// Transcribing.
    #[default]
    Transcribing,
    /// Summarizing.
    Summarizing,
    /// Done.
    Done,
    /// Error.
    Error,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Phase {
    Idle,
    Recording,
    Paused,
    Finished,
}

/// A recorded memo, optionally including bytes supplied by the recorder.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct VoiceMemoRecording {
    /// Length in milliseconds.
    pub duration_ms: u64,
    /// Recorded waveform amplitudes.
    pub peaks: Vec<f32>,
    /// Encoded audio bytes when supplied by the host.
    pub blob: Option<Vec<u8>>,
}
/// An action extracted from the memo.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct VoiceMemoAction {
    /// Stable action id.
    pub id: String,
    /// Action description.
    pub text: String,
    /// Whether the action is complete.
    pub done: bool,
    /// Optional detail.
    pub detail: Option<String>,
}
/// Plain or segmented transcription.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum VoiceMemoTranscript {
    /// No result yet.
    #[default]
    Empty,
    /// Plain transcription.
    Text(String),
    /// Time-coded transcription.
    Segments(Vec<TranscriptSegment>),
}
/// Inputs and actions for this element.
#[non_exhaustive]
#[derive(Clone)]
pub struct VoiceMemoProps {
    /// Input.
    pub input: Value<VoiceMemoInput>,
    /// On recording complete.
    pub on_recording_complete: Option<Callback<VoiceMemoRecording>>,
    /// Transcript.
    pub transcript: Value<VoiceMemoTranscript>,
    /// Summary.
    pub summary: Value<String>,
    /// Actions.
    pub actions: Value<Vec<VoiceMemoAction>>,
    /// On action change.
    pub on_action_change: Option<Callback<(String, bool)>>,
    /// Status.
    pub status: Value<Option<VoiceMemoStatus>>,
    /// Recording.
    pub recording: Value<Option<VoiceMemoRecording>>,
    /// Max duration.
    pub max_duration: Value<u64>,
    /// On discard.
    pub on_discard: Option<Callback<()>>,
    /// On reset.
    pub on_reset: Option<Callback<()>>,
    /// On retry.
    pub on_retry: Option<Callback<()>>,
    /// On recording change.
    pub on_recording_change: Option<Callback<bool>>,
}

impl Default for VoiceMemoProps {
    fn default() -> Self {
        Self {
            input: Value::Fixed(VoiceMemoInput::Mic),
            on_recording_complete: None,
            transcript: Value::Fixed(VoiceMemoTranscript::Empty),
            summary: Value::Fixed("".to_owned()),
            actions: Value::Fixed(Vec::new()),
            on_action_change: None,
            status: Value::Fixed(None),
            recording: Value::Fixed(None),
            max_duration: Value::Fixed(300),
            on_discard: None,
            on_reset: None,
            on_retry: None,
            on_recording_change: None,
        }
    }
}

impl VoiceMemoProps {
    /// Bind input to a value or getter.
    pub fn input<M>(mut self, value: impl IntoValue<VoiceMemoInput, M>) -> Self {
        self.input = value.into_value();
        self
    }

    /// Register the recording complete handler.
    pub fn on_recording_complete(mut self, f: impl Fn(VoiceMemoRecording) + 'static) -> Self {
        self.on_recording_complete = Some(Callback::from(f));
        self
    }

    /// Bind transcript to a value or getter.
    pub fn transcript<M>(mut self, value: impl IntoValue<VoiceMemoTranscript, M>) -> Self {
        self.transcript = value.into_value();
        self
    }

    /// Bind summary to a value or getter.
    pub fn summary<M>(mut self, value: impl IntoValue<String, M>) -> Self {
        self.summary = value.into_value();
        self
    }

    /// Bind actions to a value or getter.
    pub fn actions<M>(mut self, value: impl IntoValue<Vec<VoiceMemoAction>, M>) -> Self {
        self.actions = value.into_value();
        self
    }

    /// Register the action change handler.
    pub fn on_action_change(mut self, f: impl Fn((String, bool)) + 'static) -> Self {
        self.on_action_change = Some(Callback::from(f));
        self
    }

    /// Bind status to a value or getter.
    pub fn status<M>(mut self, value: impl IntoValue<Option<VoiceMemoStatus>, M>) -> Self {
        self.status = value.into_value();
        self
    }

    /// Bind recording to a value or getter.
    pub fn recording<M>(mut self, value: impl IntoValue<Option<VoiceMemoRecording>, M>) -> Self {
        self.recording = value.into_value();
        self
    }

    /// Bind max duration to a value or getter.
    pub fn max_duration<M>(mut self, value: impl IntoValue<u64, M>) -> Self {
        self.max_duration = value.into_value();
        self
    }

    /// Register the discard handler.
    pub fn on_discard(mut self, f: impl Fn() + 'static) -> Self {
        self.on_discard = Some(Callback::from(move |()| f()));
        self
    }

    /// Register the reset handler.
    pub fn on_reset(mut self, f: impl Fn() + 'static) -> Self {
        self.on_reset = Some(Callback::from(move |()| f()));
        self
    }

    /// Register the retry handler.
    pub fn on_retry(mut self, f: impl Fn() + 'static) -> Self {
        self.on_retry = Some(Callback::from(move |()| f()));
        self
    }

    /// Register the recording change handler.
    pub fn on_recording_change(mut self, f: impl Fn(bool) + 'static) -> Self {
        self.on_recording_change = Some(Callback::from(f));
        self
    }
}

fn capture(p: &VoiceMemoProps, elapsed: u64) -> VoiceMemoRecording {
    let simulation = read(&p.input) == VoiceMemoInput::Simulated;
    let peaks = if simulation {
        (0..32)
            .map(|i| 0.25 + (super::waveform::fraction(i, 32) * 32.0).sin().abs() * 0.65)
            .collect()
    } else {
        Vec::new()
    };
    VoiceMemoRecording {
        duration_ms: elapsed,
        peaks,
        blob: None,
    }
}
fn millis() -> u64 {
    u64::try_from(gui::clock::current_time().as_millis()).unwrap_or(u64::MAX)
}

/// Mount a voice memo recorder and its processing results.
pub fn voice_memo(p: VoiceMemoProps) -> Element {
    component(move || {
        let c = use_chatcn();
        let phase = Signal::new(Phase::Idle);
        let began = Signal::new(0_u64);
        let prior = Signal::new(0_u64);
        let local = Signal::new(None::<VoiceMemoRecording>);
        let active = move || phase.get() == Phase::Recording;
        let time = crate::hooks::use_elapsed(active);
        let complete = p.clone();
        let stop = move || {
            if !matches!(phase.get_untracked(), Phase::Recording | Phase::Paused) {
                return;
            }
            let ms = if phase.get_untracked() == Phase::Recording {
                prior
                    .get_untracked()
                    .saturating_add(millis().saturating_sub(began.get_untracked()))
            } else {
                prior.get_untracked()
            };
            let recording = capture(&complete, ms.min(read(&complete.max_duration).saturating_mul(1000)));
            phase.set(Phase::Finished);
            local.set(Some(recording.clone()));
            if let Some(f) = &complete.on_recording_change {
                f.call(false);
            }
            if let Some(f) = &complete.on_recording_complete {
                f.call(recording);
            }
        };
        let deadline = p.max_duration.clone();
        let automatic = stop.clone();
        gui::watch(
            move || {
                phase.get() == Phase::Recording
                    && prior.get().saturating_add(time.seconds().saturating_mul(1000))
                        >= read(&deadline).saturating_mul(1000)
            },
            move |reached, _| {
                if *reached {
                    automatic();
                }
            },
        );
        let record = p.recording.clone();
        div()
            .named("voice-memo")
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .gap(8.0)
            .padding(16.0)
            .radius(move || c.get().radius.xl)
            .background(move || Some(c.get().card))
            .child(dynamic_view(
                move || {
                    if read(&record).is_some() {
                        Phase::Finished
                    } else {
                        phase.get()
                    }
                },
                move |&state| {
                    let p = p.clone();
                    let stop = stop.clone();
                    match state {
                        Phase::Idle => button(ButtonVariant::Default, ButtonSize::Sm)
                            .named("voice-memo-record")
                            .child(text("Record"))
                            .on_click(move |_| {
                                prior.set(0);
                                began.set(millis());
                                phase.set(Phase::Recording);
                                if let Some(f) = &p.on_recording_change {
                                    f.call(true);
                                }
                            })
                            .into_element(),
                        Phase::Recording | Phase::Paused => div()
                            .display(Display::Flex)
                            .gap(8.0)
                            .align_items(Align::Center)
                            .child(waveform(WaveformProps::default().active(active).level(move || {
                                if read(&p.input) == VoiceMemoInput::Simulated {
                                    0.55
                                } else {
                                    0.0
                                }
                            })))
                            .child(text_bound(move || {
                                timestamp(prior.get().saturating_add(if active() {
                                    time.seconds().saturating_mul(1000)
                                } else {
                                    0
                                }))
                            }))
                            .child(
                                button(ButtonVariant::Outline, ButtonSize::Sm)
                                    .named("voice-memo-pause")
                                    .child(text(if state == Phase::Recording { "Pause" } else { "Resume" }))
                                    .on_click(move |_| {
                                        if phase.get_untracked() == Phase::Recording {
                                            prior.set(
                                                prior
                                                    .get_untracked()
                                                    .saturating_add(millis().saturating_sub(began.get_untracked())),
                                            );
                                            phase.set(Phase::Paused);
                                        } else {
                                            began.set(millis());
                                            phase.set(Phase::Recording);
                                        }
                                        if let Some(f) = &p.on_recording_change {
                                            f.call(phase.get_untracked() == Phase::Recording);
                                        }
                                    }),
                            )
                            .child(
                                button(ButtonVariant::Destructive, ButtonSize::Sm)
                                    .named("voice-memo-stop")
                                    .child(text("Stop"))
                                    .on_click(move |_| stop()),
                            )
                            .into_element(),
                        Phase::Finished => {
                            let (record, summary, trans, checks, status) = (
                                p.recording.clone(),
                                p.summary.clone(),
                                p.transcript.clone(),
                                p.actions.clone(),
                                p.clone(),
                            );
                            let playback = move || read(&record).or_else(|| local.get()).unwrap_or_default();
                            let waveform = playback.clone();
                            let action = p.on_action_change.clone();
                            let discard = p.on_discard.clone();
                            let reset = p.on_reset.clone();
                            div()
                                .display(Display::Flex)
                                .flex_direction(FlexDirection::Column)
                                .gap(8.0)
                                .child(audio_player(
                                    AudioPlayerProps::default()
                                        .title("Voice memo".to_owned())
                                        .peaks(move || waveform().peaks)
                                        .duration(move || {
                                            std::time::Duration::from_millis(playback().duration_ms).as_secs_f64()
                                        }),
                                ))
                                .child(div().aria_live(Live::Polite).child(text_bound(move || {
                                    match read(&status.status) {
                                        Some(VoiceMemoStatus::Error) => "Could not process recording".into(),
                                        Some(VoiceMemoStatus::Summarizing) => "Summarizing".into(),
                                        Some(VoiceMemoStatus::Done) => "Memo ready".into(),
                                        Some(VoiceMemoStatus::Transcribing) => "Transcribing".into(),
                                        None if !read(&status.summary).is_empty() => "Memo ready".into(),
                                        None if read(&status.transcript) != VoiceMemoTranscript::Empty => {
                                            "Summarizing".into()
                                        }
                                        None => "Transcribing".into(),
                                    }
                                })))
                                .child(text_bound({
                                    let v = trans.clone();
                                    move || {
                                        if let VoiceMemoTranscript::Text(s) = read(&v) {
                                            s
                                        } else {
                                            String::new()
                                        }
                                    }
                                }))
                                .child(gui::component::show(
                                    {
                                        let v = trans.clone();
                                        move || matches!(read(&v), VoiceMemoTranscript::Segments(_))
                                    },
                                    move || {
                                        let v = trans.clone();
                                        transcript(TranscriptProps::default().segments(move || {
                                            if let VoiceMemoTranscript::Segments(s) = read(&v) {
                                                s
                                            } else {
                                                Vec::new()
                                            }
                                        }))
                                    },
                                ))
                                .child(text_bound(move || read(&summary)))
                                .child(each(
                                    move || read(&checks),
                                    |r| r.id.clone(),
                                    move |r| {
                                        let action = action.clone();
                                        button(ButtonVariant::Ghost, ButtonSize::Sm)
                                            .role(gui::Role::CheckBox)
                                            .aria_checked(move || super::voice_controls::toggle(r.item().done))
                                            .child(text_bound(move || {
                                                let a = r.item();
                                                format!("{} {}", a.text, a.detail.unwrap_or_default())
                                            }))
                                            .on_click(move |_| {
                                                if let Some(f) = &action {
                                                    let a = r.item();
                                                    f.call((a.id, !a.done));
                                                }
                                            })
                                    },
                                ))
                                .child(
                                    button(ButtonVariant::Outline, ButtonSize::Sm)
                                        .child(text("Discard"))
                                        .on_click(move |_| {
                                            local.set(None);
                                            phase.set(Phase::Idle);
                                            if let Some(f) = &discard {
                                                f.call(());
                                            }
                                        }),
                                )
                                .child(
                                    button(ButtonVariant::Outline, ButtonSize::Sm)
                                        .child(text("Record another"))
                                        .on_click(move |_| {
                                            local.set(None);
                                            phase.set(Phase::Idle);
                                            if let Some(f) = &reset {
                                                f.call(());
                                            }
                                        }),
                                )
                                .child(gui::component::show(
                                    {
                                        let s = p.status.clone();
                                        move || read(&s) == Some(VoiceMemoStatus::Error)
                                    },
                                    move || {
                                        let f = p.on_retry.clone();
                                        button(ButtonVariant::Outline, ButtonSize::Sm)
                                            .child(text("Retry"))
                                            .on_click(move |_| {
                                                if let Some(f) = &f {
                                                    f.call(());
                                                }
                                            })
                                    },
                                ))
                                .into_element()
                        }
                    }
                },
            ))
    })
    .into_element()
}
