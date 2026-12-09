//! Review sample quality and confirm consent before creating a voice.

use gui::component::once;
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Computed, Element};

use super::chapter_waveform::{action, field, fraction, panel, row, use_chatcn, window};
use gui::component::show;
use gui::{Bind, Callback, Live, NamedKey, Role, Signal, div, text_bound};

/// Analysis supplied by the audio host.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CloneSampleAnalysis {
    /// Time containing speech.
    pub speech_seconds: f32,
    /// Background noise in dBFS.
    pub noise_floor_db: Option<f32>,
    /// Fraction of clipped samples.
    pub clipped: f32,
    /// Approximate speech amplitude.
    pub level: Option<f32>,
}

/// A recording awaiting review or already analyzed.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CloneSample {
    /// Stable sample id.
    pub id: String,
    /// Visible file name.
    pub name: String,
    /// Host audio identifier.
    pub source: String,
    /// Missing while analysis is pending.
    pub analysis: Option<CloneSampleAnalysis>,
}

/// Stage of the consent flow.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum VoiceCloneStep {
    /// Collect recordings.
    #[default]
    Samples,
    /// Confirm permission.
    Consent,
    /// Waiting for the host.
    Creating,
    /// Voice available.
    Done,
    /// Request failed.
    Error,
}

/// The samples and voice name confirmed by the person creating the voice.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct VoiceCloneRequest {
    /// Name to give the voice.
    pub name: String,
    /// Analyzed recordings.
    pub samples: Vec<CloneSample>,
    /// Name of the person whose voice was recorded.
    pub owner: String,
}

/// Inputs to [voice_clone_flow].
#[derive(Clone, PartialEq)]
#[non_exhaustive]
pub struct VoiceCloneFlowProps {
    /// samples.
    pub samples: Bind<Vec<CloneSample>>,
    /// step.
    pub step: Bind<VoiceCloneStep>,
    /// min seconds.
    pub min_seconds: f32,
    /// ideal seconds.
    pub ideal_seconds: f32,
    /// reading lines.
    pub reading_lines: Vec<String>,
    /// default name.
    pub default_name: String,
    /// error.
    pub error: Option<String>,
    /// result source.
    pub result_source: Option<String>,
    /// on record.
    pub on_record: Option<Callback<()>>,
    /// on upload.
    pub on_upload: Option<Callback<()>>,
    /// on play.
    pub on_play: Option<Callback<CloneSample>>,
    /// on create.
    pub on_create: Option<Callback<VoiceCloneRequest>>,
    /// on use.
    pub on_use: Option<Callback<String>>,
}

impl Default for VoiceCloneFlowProps {
    fn default() -> Self {
        Self {
            samples: Default::default(),
            step: Default::default(),
            min_seconds: 30.0,
            ideal_seconds: 120.0,
            reading_lines: Default::default(),
            default_name: Default::default(),
            error: Default::default(),
            result_source: Default::default(),
            on_record: Default::default(),
            on_upload: Default::default(),
            on_play: Default::default(),
            on_create: Default::default(),
            on_use: Default::default(),
        }
    }
}

impl VoiceCloneFlowProps {
    /// Sets samples.
    #[must_use]
    pub fn samples(mut self, value: Bind<Vec<CloneSample>>) -> Self {
        self.samples = value;
        self
    }

    /// Sets step.
    #[must_use]
    pub fn step(mut self, value: Bind<VoiceCloneStep>) -> Self {
        self.step = value;
        self
    }

    /// Sets min seconds.
    #[must_use]
    pub fn min_seconds(mut self, value: f32) -> Self {
        self.min_seconds = value;
        self
    }

    /// Sets ideal seconds.
    #[must_use]
    pub fn ideal_seconds(mut self, value: f32) -> Self {
        self.ideal_seconds = value;
        self
    }

    /// Sets reading lines.
    #[must_use]
    pub fn reading_lines(mut self, value: Vec<String>) -> Self {
        self.reading_lines = value;
        self
    }

    /// Sets default name.
    #[must_use]
    pub fn default_name(mut self, value: String) -> Self {
        self.default_name = value;
        self
    }

    /// Sets error.
    #[must_use]
    pub fn error(mut self, value: Option<String>) -> Self {
        self.error = value;
        self
    }

    /// Sets result source.
    #[must_use]
    pub fn result_source(mut self, value: Option<String>) -> Self {
        self.result_source = value;
        self
    }

    /// Installs the on record handler.
    #[must_use]
    pub fn on_record(mut self, handler: impl Fn(()) + 'static) -> Self {
        self.on_record = Some(Callback::new(handler));
        self
    }

    /// Installs the on upload handler.
    #[must_use]
    pub fn on_upload(mut self, handler: impl Fn(()) + 'static) -> Self {
        self.on_upload = Some(Callback::new(handler));
        self
    }

    /// Installs the on play handler.
    #[must_use]
    pub fn on_play(mut self, handler: impl Fn(CloneSample) + 'static) -> Self {
        self.on_play = Some(Callback::new(handler));
        self
    }

    /// Installs the on create handler.
    #[must_use]
    pub fn on_create(mut self, handler: impl Fn(VoiceCloneRequest) + 'static) -> Self {
        self.on_create = Some(Callback::new(handler));
        self
    }

    /// Installs the on use handler.
    #[must_use]
    pub fn on_use(mut self, handler: impl Fn(String) + 'static) -> Self {
        self.on_use = Some(Callback::new(handler));
        self
    }
}

/// Review sample quality and confirm consent before creating a voice.
pub fn voice_clone_flow<M>(props: impl IntoValue<VoiceCloneFlowProps, M>) -> Element {
    let props: Value<VoiceCloneFlowProps> = props.into_value();
    once::component(move || {
        let props = props.clone();
        let source = crate::agents::parts::Latest::new(props.clone());
        let data = Computed::new(move || crate::read(&props));
        let c = use_chatcn();
        let samples = once::use_model(data.with_untracked(|p| p.samples.clone()));
        let step = once::use_model(data.with_untracked(|p| p.step.clone()));
        let current = move || step.get().unwrap_or_default();
        let list = Computed::new(move || samples.get().unwrap_or_default());
        let seconds = move || {
            list.with(|list| {
                list.iter()
                    .filter_map(|sample| sample.analysis.as_ref())
                    .map(|a| {
                        if a.speech_seconds.is_finite() {
                            a.speech_seconds.max(0.0)
                        } else {
                            0.0
                        }
                    })
                    .sum::<f32>()
            })
        };
        let eligible = move || {
            seconds() >= data.with(|p| p.min_seconds.max(0.0))
                && list.with(|s| !s.is_empty() && s.iter().all(|s| s.analysis.is_some()))
        };
        panel(c, "voice-clone-flow")
            .padding(12.0)
            .gap(8.0)
            .child(div().aria_live(Live::Polite).child(text_bound(move || {
                match current() {
                    VoiceCloneStep::Samples => "1. Samples",
                    VoiceCloneStep::Consent => "2. Consent",
                    VoiceCloneStep::Creating => "3. Creating voice…",
                    VoiceCloneStep::Done => "Voice ready",
                    VoiceCloneStep::Error => "Could not create the voice",
                }
                .into()
            })))
            .child(show(
                move || current() == VoiceCloneStep::Samples,
                move || {
                    div()
                        .child(
                            row(6.0)
                                .child(action(
                                    "voice-clone-flow-record",
                                    || "Record".into(),
                                    move || data.with(|p| p.on_record.is_none()),
                                    move || {
                                        source.now(|p| {
                                            if let Some(record) = &p.on_record {
                                                record.call(());
                                            }
                                        })
                                    },
                                ))
                                .child(action(
                                    "voice-clone-flow-upload",
                                    || "Upload".into(),
                                    move || data.with(|p| p.on_upload.is_none()),
                                    move || {
                                        source.now(|p| {
                                            if let Some(upload) = &p.on_upload {
                                                upload.call(());
                                            }
                                        })
                                    },
                                )),
                        )
                        .child(text_bound(move || data.with(|p| p.reading_lines.join(" "))))
                        .child(window(
                            list,
                            |s| s.id.clone(),
                            320.0,
                            move |sample| {
                                row(6.0)
                                    .child(text_bound(move || {
                                        sample.with(|s| {
                                            let state = match &s.analysis {
                                                None => "Checking sample…",
                                                Some(a) if a.clipped > 0.005 => "Clipping · lower input gain",
                                                Some(a) if a.noise_floor_db.is_some_and(|db| db > -35.0) => {
                                                    "Background noise · try a quieter room"
                                                }
                                                Some(a) if a.level.is_some_and(|level| level < 0.04) => {
                                                    "Low level · move closer to the microphone"
                                                }
                                                Some(_) => "Ready",
                                            };
                                            format!("{} · {state}", s.name)
                                        })
                                    }))
                                    .child(action(
                                        "voice-clone-flow-play",
                                        || "Play".into(),
                                        move || data.with(|p| p.on_play.is_none()),
                                        move || {
                                            source.now(|p| {
                                                if let Some(play) = &p.on_play {
                                                    play.call(sample.get_untracked());
                                                }
                                            })
                                        },
                                    ))
                                    .child(action(
                                        "voice-clone-flow-remove",
                                        || "Remove".into(),
                                        || false,
                                        move || {
                                            let id = sample.with_untracked(|s| s.id.clone());
                                            let mut next = samples.get_untracked().unwrap_or_default();
                                            next.retain(|s| s.id != id);
                                            samples.set(next);
                                        },
                                    ))
                            },
                        ))
                        .child(
                            div()
                                .role(Role::ProgressIndicator)
                                .aria_value_range(move || {
                                    gui::ValueRange::default().min(0.0).max(100.0).now(Some(f64::from(
                                        data.with(|p| fraction(seconds(), p.ideal_seconds)) * 100.0,
                                    )))
                                })
                                .child(text_bound(move || {
                                    format!(
                                        "{:.0} s recorded · {:.0} s needed",
                                        seconds(),
                                        (data.with(|p| p.min_seconds) - seconds()).max(0.0)
                                    )
                                })),
                        )
                        .child(action(
                            "voice-clone-flow-continue",
                            || "Continue".into(),
                            move || !eligible(),
                            move || {
                                if gui::untrack(eligible) {
                                    step.set(VoiceCloneStep::Consent);
                                }
                            },
                        ))
                },
            ))
            .child(show(
                move || current() == VoiceCloneStep::Consent,
                move || {
                    let name = Signal::new(String::new());
                    let owner = Signal::new(String::new());
                    let consent = Signal::new(false);
                    let valid = move || {
                        eligible()
                            && consent.get()
                            && !name.with(|s| s.trim().is_empty())
                            && !owner.with(|s| s.trim().is_empty())
                            && data.with(|p| p.on_create.is_some())
                    };
                    let create = move || {
                        source.now(|p| {
                            if gui::untrack(valid)
                                && let Some(create) = &p.on_create
                            {
                                let request = VoiceCloneRequest {
                                    name: name.get_untracked(),
                                    owner: owner.get_untracked(),
                                    samples: list.get_untracked(),
                                };
                                step.set(VoiceCloneStep::Creating);
                                create.call(request);
                            }
                        })
                    };
                    div()
                        .child(field(
                            shadcn::input()
                                .named("voice-clone-flow-name")
                                .placeholder(move || {
                                    data.with(|p| {
                                        if p.default_name.is_empty() {
                                            "Voice name".into()
                                        } else {
                                            p.default_name.clone()
                                        }
                                    })
                                })
                                .map(move |el| {
                                    el.on_key_down(move |ev| {
                                        if ev.is(NamedKey::Enter) {
                                            create();
                                            true
                                        } else {
                                            false
                                        }
                                    })
                                }),
                            move || name.get(),
                            move |text| name.set(text),
                        ))
                        .child(
                            shadcn::input()
                                .named("voice-clone-flow-owner")
                                .placeholder("Speaker’s name".to_owned())
                                .model(owner),
                        )
                        .child(
                            action(
                                "voice-clone-flow-consent",
                                move || {
                                    if consent.get() {
                                        "Consent confirmed"
                                    } else {
                                        "I have permission to use these recordings"
                                    }
                                    .into()
                                },
                                || false,
                                move || consent.set(!consent.get_untracked()),
                            )
                            .role(Role::CheckBox)
                            .aria_checked(move || {
                                Some(if consent.get() {
                                    gui::Toggled::True
                                } else {
                                    gui::Toggled::False
                                })
                            }),
                        )
                        .child(action(
                            "voice-clone-flow-create",
                            || "Create voice".into(),
                            move || !valid(),
                            create,
                        ))
                        .child(action(
                            "voice-clone-flow-back",
                            || "Back".into(),
                            || false,
                            move || step.set(VoiceCloneStep::Samples),
                        ))
                },
            ))
            .child(show(
                move || current() == VoiceCloneStep::Error,
                move || {
                    row(6.0)
                        .child(div().role(Role::Alert).child(text_bound(move || {
                            data.with(|p| {
                                p.error
                                    .clone()
                                    .unwrap_or_else(|| "Try again after checking the samples.".into())
                            })
                        })))
                        .child(action(
                            "voice-clone-flow-retry",
                            || "Review consent".into(),
                            || false,
                            move || step.set(VoiceCloneStep::Consent),
                        ))
                },
            ))
            .child(show(
                move || current() == VoiceCloneStep::Done,
                move || {
                    action(
                        "voice-clone-flow-use",
                        || "Use voice".into(),
                        move || data.with(|p| p.on_use.is_none() || p.result_source.is_none()),
                        move || {
                            source.now(|p| {
                                if let (Some(use_voice), Some(result)) = (&p.on_use, &p.result_source) {
                                    use_voice.call(result.clone());
                                }
                            })
                        },
                    )
                },
            ))
    })
    .into_element()
}
