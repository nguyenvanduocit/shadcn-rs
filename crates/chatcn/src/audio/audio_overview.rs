//! Listen to a two-host summary and ask a follow-up question.

use gui::component::once;
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Computed, Element};

use super::chapter_waveform::{action, panel, range, row, time, use_chatcn, window};
use crate::observability::parts::narrow;
use gui::component::{each, show};
use gui::{Callback, Live, NamedKey, Role, Signal, div, text_bound};

/// A host of the episode.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct OverviewHost {
    /// Stable speaker id.
    pub id: String,
    /// Host name.
    pub name: String,
}
/// A document summarized in the episode.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct OverviewSource {
    /// Stable source id.
    pub id: String,
    /// Display name.
    pub title: String,
}
/// One timed caption.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct OverviewTurn {
    /// Stable turn id.
    pub id: String,
    /// Host id.
    pub speaker: String,
    /// Caption.
    pub text: String,
    /// Start time in seconds.
    pub start: f32,
    /// End time in seconds.
    pub end: f32,
}
/// Overview generation state.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AudioOverviewStatus {
    /// Waiting for sources.
    Empty,
    /// Making the episode.
    Generating,
    /// Ready for playback.
    #[default]
    Ready,
    /// Generation failed.
    Error,
}
/// A follow-up request at a concrete position.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct OverviewQuestion {
    /// Request sequence in this component.
    pub id: u64,
    /// Question text.
    pub question: String,
    /// Time to resume in the episode.
    pub at: f32,
}
/// Follow-up result from the host, with turn timings relative to zero.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct OverviewAnswer {
    /// Id of the request this answers.
    pub id: u64,
    /// Answer captions.
    pub turns: Vec<OverviewTurn>,
    /// Optional failure message.
    pub error: Option<String>,
    /// Whether answer playback has finished.
    pub finished: bool,
}
/// An instruction to the audio host.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum OverviewTransport {
    /// Change whether the episode is playing.
    Play(bool),
    /// Seek within the episode.
    Seek(f32),
    /// Set playback speed.
    Rate(f32),
    /// Start the answer identified by the request.
    Answer(u64),
}

/// Inputs to [audio_overview].
#[derive(Clone, PartialEq)]
#[non_exhaustive]
pub struct AudioOverviewProps {
    /// hosts.
    pub hosts: Vec<OverviewHost>,
    /// sources.
    pub sources: Vec<OverviewSource>,
    /// turns.
    pub turns: Vec<OverviewTurn>,
    /// status.
    pub status: AudioOverviewStatus,
    /// stage.
    pub stage: u8,
    /// on generate.
    pub on_generate: Option<Callback<()>>,
    /// error.
    pub error: Option<String>,
    /// on ask.
    pub on_ask: Option<Callback<OverviewQuestion>>,
    /// answer.
    pub answer: Option<OverviewAnswer>,
    /// rates.
    pub rates: Vec<f32>,
    /// title.
    pub title: String,
    /// disabled.
    pub disabled: bool,
    /// locale.
    pub locale: String,
    /// on transport.
    pub on_transport: Option<Callback<OverviewTransport>>,
    /// position.
    pub position: f32,
    /// playing.
    pub playing: bool,
}

impl Default for AudioOverviewProps {
    fn default() -> Self {
        Self {
            hosts: Default::default(),
            sources: Default::default(),
            turns: Default::default(),
            status: Default::default(),
            stage: Default::default(),
            on_generate: Default::default(),
            error: Default::default(),
            on_ask: Default::default(),
            answer: Default::default(),
            rates: vec![1.0, 1.25, 1.5, 2.0],
            title: "Audio overview".into(),
            disabled: Default::default(),
            locale: Default::default(),
            on_transport: Default::default(),
            position: Default::default(),
            playing: Default::default(),
        }
    }
}

impl AudioOverviewProps {
    /// Sets hosts.
    #[must_use]
    pub fn hosts(mut self, value: Vec<OverviewHost>) -> Self {
        self.hosts = value;
        self
    }

    /// Sets sources.
    #[must_use]
    pub fn sources(mut self, value: Vec<OverviewSource>) -> Self {
        self.sources = value;
        self
    }

    /// Sets turns.
    #[must_use]
    pub fn turns(mut self, value: Vec<OverviewTurn>) -> Self {
        self.turns = value;
        self
    }

    /// Sets status.
    #[must_use]
    pub fn status(mut self, value: AudioOverviewStatus) -> Self {
        self.status = value;
        self
    }

    /// Sets stage.
    #[must_use]
    pub fn stage(mut self, value: u8) -> Self {
        self.stage = value;
        self
    }

    /// Installs the on generate handler.
    #[must_use]
    pub fn on_generate(mut self, handler: impl Fn(()) + 'static) -> Self {
        self.on_generate = Some(Callback::new(handler));
        self
    }

    /// Sets error.
    #[must_use]
    pub fn error(mut self, value: Option<String>) -> Self {
        self.error = value;
        self
    }

    /// Installs the on ask handler.
    #[must_use]
    pub fn on_ask(mut self, handler: impl Fn(OverviewQuestion) + 'static) -> Self {
        self.on_ask = Some(Callback::new(handler));
        self
    }

    /// Sets answer.
    #[must_use]
    pub fn answer(mut self, value: Option<OverviewAnswer>) -> Self {
        self.answer = value;
        self
    }

    /// Sets rates.
    #[must_use]
    pub fn rates(mut self, value: Vec<f32>) -> Self {
        self.rates = value;
        self
    }

    /// Sets title.
    #[must_use]
    pub fn title(mut self, value: String) -> Self {
        self.title = value;
        self
    }

    /// Sets disabled.
    #[must_use]
    pub fn disabled(mut self, value: bool) -> Self {
        self.disabled = value;
        self
    }

    /// Sets locale.
    #[must_use]
    pub fn locale(mut self, value: String) -> Self {
        self.locale = value;
        self
    }

    /// Installs the on transport handler.
    #[must_use]
    pub fn on_transport(mut self, handler: impl Fn(OverviewTransport) + 'static) -> Self {
        self.on_transport = Some(Callback::new(handler));
        self
    }

    /// Sets position.
    #[must_use]
    pub fn position(mut self, value: f32) -> Self {
        self.position = value;
        self
    }

    /// Sets playing.
    #[must_use]
    pub fn playing(mut self, value: bool) -> Self {
        self.playing = value;
        self
    }
}

/// Listen to a two-host summary and ask a follow-up question.
pub fn audio_overview<M>(props: impl IntoValue<AudioOverviewProps, M>) -> Element {
    let props: Value<AudioOverviewProps> = props.into_value();
    once::component(move || {
        let props = props.clone();
        let source = crate::agents::parts::Latest::new(props.clone());
        let data = Computed::new(move || crate::read(&props));
        let c = use_chatcn();
        let pending = Signal::new(None::<(u64, f32, bool)>);
        let sequence = Signal::new(0_u64);
        let answering = Signal::new(false);
        let ask_open = Signal::new(false);
        let was_playing = Signal::new(false);
        let question = Signal::new(String::new());
        let transcript = Signal::new(false);
        let off = move || data.with(|p| p.disabled || p.status != AudioOverviewStatus::Ready);
        let duration = move || data.with(|p| p.turns.iter().fold(0.0_f32, |d, t| d.max(t.end)));
        let transport = move |command| {
            source.now(|p| {
                if !p.disabled
                    && let Some(call) = &p.on_transport
                {
                    call.call(command);
                }
            })
        };
        let answer = Computed::new(move || data.with(|p| p.answer.clone()));
        gui::watch(
            move || answer.get(),
            move |answer, _| {
                if let (Some(answer), Some((id, at, resume))) = (answer, pending.get_untracked())
                    && answer.id == id
                {
                    if answer.finished || answer.error.is_some() {
                        pending.set(None);
                        answering.set(false);
                        transport(OverviewTransport::Seek(at));
                        transport(OverviewTransport::Play(resume));
                    } else if !answering.get_untracked() && !answer.turns.is_empty() {
                        answering.set(true);
                        transport(OverviewTransport::Answer(id));
                    }
                }
            },
        );
        let submit = move || {
            source.now(|p| {
                let text = question.get_untracked();
                if p.disabled
                    || p.status != AudioOverviewStatus::Ready
                    || text.trim().is_empty()
                    || pending.get_untracked().is_some()
                {
                    return;
                }
                if let Some(ask) = &p.on_ask {
                    let id = sequence.get_untracked().saturating_add(1);
                    sequence.set(id);
                    let at = time(p.position, gui::untrack(duration));
                    pending.set(Some((id, at, was_playing.get_untracked())));
                    ask_open.set(false);
                    question.set(String::new());
                    ask.call(OverviewQuestion { id, question: text, at });
                }
            })
        };
        let turns = Computed::new(move || data.with(|p| p.turns.clone()));
        let active = Computed::new(move || {
            data.with(|p| {
                let shown = if answering.get() {
                    p.answer.as_ref().map_or(p.turns.as_slice(), |a| &a.turns)
                } else {
                    &p.turns
                };
                shown.iter().find(|t| (t.start..t.end).contains(&p.position)).cloned()
            })
        });
        let caption = move |turn: &OverviewTurn| {
            data.with(|p| {
                format!(
                    "{} · {}",
                    p.hosts
                        .iter()
                        .find(|h| h.id == turn.speaker)
                        .map_or(turn.speaker.as_str(), |h| h.name.as_str()),
                    turn.text
                )
            })
        };
        panel(c, "audio-overview")
            .padding(12.0)
            .gap(8.0)
            .child(text_bound(move || data.with(|p| p.title.clone())))
            .child(
                row(6.0)
                    .child(each(
                        move || data.with(|p| p.sources.iter().take(3).cloned().collect::<Vec<_>>()),
                        |s| s.id.clone(),
                        move |s| text_bound(move || s.with_item(|s| s.title.clone())),
                    ))
                    .child(text_bound(move || {
                        data.with(|p| {
                            if p.sources.len() > 3 {
                                format!("+{}", p.sources.len().saturating_sub(3))
                            } else {
                                String::new()
                            }
                        })
                    })),
            )
            .child(show(
                move || data.with(|p| p.status != AudioOverviewStatus::Ready),
                move || {
                    row(6.0)
                        .child(div().aria_live(Live::Polite).child(text_bound(move || {
                            data.with(|p| match p.status {
                                AudioOverviewStatus::Empty => "Add sources to get started".into(),
                                AudioOverviewStatus::Generating => match p.stage {
                                    0 => "Reading sources",
                                    1 => "Writing the episode",
                                    _ => "Voicing the hosts",
                                }
                                .into(),
                                AudioOverviewStatus::Error => p
                                    .error
                                    .clone()
                                    .unwrap_or_else(|| "Could not generate the overview".into()),
                                AudioOverviewStatus::Ready => String::new(),
                            })
                        })))
                        .child(action(
                            "audio-overview-generate",
                            move || {
                                if data.with(|p| p.status == AudioOverviewStatus::Error) {
                                    "Retry"
                                } else {
                                    "Generate"
                                }
                                .into()
                            },
                            move || {
                                data.with(|p| {
                                    p.disabled
                                        || p.sources.is_empty()
                                        || p.on_generate.is_none()
                                        || p.status == AudioOverviewStatus::Generating
                                })
                            },
                            move || {
                                source.now(|p| {
                                    if !p.disabled
                                        && let Some(generate) = &p.on_generate
                                    {
                                        generate.call(());
                                    }
                                })
                            },
                        ))
                },
            ))
            .child(show(
                move || data.with(|p| p.status == AudioOverviewStatus::Ready),
                move || {
                    div()
                        .child(div().aria_live(Live::Polite).child(text_bound(move || {
                            if pending.get().is_some() && !answering.get() {
                                return "Hosts are considering your question…".into();
                            }
                            active.with(|t| t.as_ref().map_or_else(|| "No caption at this position".into(), caption))
                        })))
                        .child(
                            row(6.0)
                                .child(action(
                                    "audio-overview-play",
                                    move || if data.with(|p| p.playing) { "Pause" } else { "Play" }.into(),
                                    off,
                                    move || transport(OverviewTransport::Play(!data.with_untracked(|p| p.playing))),
                                ))
                                .child(range(
                                    "audio-overview-position",
                                    move || f64::from(data.with(|p| p.position)),
                                    || 0.0,
                                    move || f64::from(duration()),
                                    1.0,
                                    off,
                                    move |at| transport(OverviewTransport::Seek(narrow(at))),
                                ))
                                .child(action(
                                    "audio-overview-transcript",
                                    move || {
                                        if transcript.get() {
                                            "Hide transcript"
                                        } else {
                                            "Transcript"
                                        }
                                        .into()
                                    },
                                    off,
                                    move || transcript.set(!transcript.get_untracked()),
                                )),
                        )
                        .child(row(6.0).child(each(
                            move || {
                                data.with(|p| {
                                    p.rates
                                        .iter()
                                        .filter(|r| r.is_finite() && **r > 0.0)
                                        .map(|r| r.to_bits())
                                        .collect::<Vec<_>>()
                                })
                            },
                            |bits| *bits,
                            move |rate| {
                                let rate = f32::from_bits(rate.key());
                                action(
                                    "audio-overview-rate",
                                    move || format!("{rate}×"),
                                    off,
                                    move || transport(OverviewTransport::Rate(rate)),
                                )
                            },
                        )))
                        .child(show(
                            move || transcript.get(),
                            move || {
                                window(
                                    turns,
                                    |t| t.id.clone(),
                                    260.0,
                                    move |turn| {
                                        row(6.0).child(action(
                                            "audio-overview-turn",
                                            move || turn.with(|t| format!("{:.1} s · {}", t.start, caption(t))),
                                            off,
                                            move || {
                                                transport(OverviewTransport::Seek(turn.with_untracked(|t| t.start)))
                                            },
                                        ))
                                    },
                                )
                            },
                        ))
                        .child(show(
                            move || data.with(|p| p.on_ask.is_some()),
                            move || {
                                action(
                                    "audio-overview-ask",
                                    || "Ask a question".into(),
                                    move || off() || ask_open.get() || pending.get().is_some(),
                                    move || {
                                        was_playing.set(data.with_untracked(|p| p.playing));
                                        ask_open.set(true);
                                        transport(OverviewTransport::Play(false));
                                    },
                                )
                            },
                        ))
                        .child(show(
                            move || ask_open.get(),
                            move || {
                                row(6.0)
                                    .child(
                                        shadcn::input()
                                            .named("audio-overview-question")
                                            .model(question)
                                            .placeholder("Ask the hosts".to_owned())
                                            .map(move |el| {
                                                el.on_key_down(move |ev| {
                                                    if ev.is(NamedKey::Enter) {
                                                        submit();
                                                        true
                                                    } else {
                                                        false
                                                    }
                                                })
                                            }),
                                    )
                                    .child(action(
                                        "audio-overview-submit",
                                        || "Ask".into(),
                                        move || off() || question.with(|q| q.trim().is_empty()),
                                        submit,
                                    ))
                                    .child(action(
                                        "audio-overview-cancel",
                                        || "Cancel".into(),
                                        || false,
                                        move || {
                                            ask_open.set(false);
                                            transport(OverviewTransport::Play(was_playing.get_untracked()));
                                        },
                                    ))
                            },
                        ))
                        .child(show(
                            move || answer.with(|a| a.as_ref().is_some_and(|a| a.error.is_some())),
                            move || {
                                div().role(Role::Alert).child(text_bound(move || {
                                    answer.with(|a| a.as_ref().and_then(|a| a.error.clone()).unwrap_or_default())
                                }))
                            },
                        ))
                },
            ))
    })
    .into_element()
}
