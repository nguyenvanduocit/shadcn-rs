//! Call detail.

use super::audio_player::{AudioPlayerProps, audio_player};
use super::live_captions::{hint, panel, status_text, voice_action};
use super::transcript::{TranscriptRole, timestamp};
use super::turn_indicator::{TurnSpeaker, TurnTimelineProps, VoiceTurn, turn_timeline};
use super::turn_latency_bar::{
    LatencyStages, LatencyStatus, TurnLatency, TurnLatencyChartProps, turn_latency_chart, windowed,
};
use gui::Element;
use gui::prelude::*;
use gui::value::{IntoValue, Value};
/// Availability of playback for a call recording.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum CallRecording {
    /// The recording is ready to play.
    #[default]
    Ready,
    /// The recording is loading.
    Loading,
    /// Playback is unavailable.
    Unavailable,
}
/// Visual tone of the call outcome label.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum CallOutcomeTone {
    /// Use an informational tone.
    #[default]
    Info,
    /// Use a success tone.
    Success,
    /// Use an error tone.
    Error,
    /// Use a warning tone.
    Warning,
}
/// Execution status of a tool call.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum CallToolStatus {
    /// The tool is still running.
    #[default]
    Running,
    /// The tool completed successfully.
    Success,
    /// The tool failed.
    Error,
}
/// Outcome shown in the call detail header.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CallOutcome {
    /// Text shown for the outcome.
    pub label: String,
    /// Visual tone of the outcome text.
    pub tone: CallOutcomeTone,
}
/// A transcript turn and its timing details.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CallTurn {
    /// Turn identifier.
    pub id: String,
    /// Role of the speaker for this turn.
    pub speaker: TranscriptRole,
    /// Turn start in milliseconds from the beginning of the call.
    pub start: u64,
    /// Turn end in milliseconds from the beginning of the call, if known.
    pub end: Option<u64>,
    /// Transcript text for the turn.
    pub text: String,
    /// Whether the speaker was interrupted.
    pub interrupted: bool,
    /// Text that was left unspoken when the turn was interrupted.
    pub unspoken: String,
    /// Measured latency for each stage of the turn.
    pub latency: LatencyStages,
    /// Overall latency status for the turn.
    pub latency_status: LatencyStatus,
    /// Stage where the turn failed, if known.
    pub failed_at: Option<super::turn_latency_bar::LatencyStage>,
}
/// A tool invocation recorded during a call.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CallToolCall {
    /// Tool invocation identifier.
    pub id: String,
    /// Name of the invoked tool.
    pub name: String,
    /// Optional JSON arguments supplied to the tool.
    pub args: Option<crate::Json>,
    /// Invocation time in milliseconds from the beginning of the call.
    pub at: u64,
    /// Tool execution duration in milliseconds, if known.
    pub duration: Option<u64>,
    /// Execution status of the invocation.
    pub status: CallToolStatus,
    /// Optional JSON result returned by the tool.
    pub result: Option<crate::Json>,
}
/// An event shown in the call timeline.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CallEvent {
    /// Event identifier.
    pub id: String,
    /// Event time in milliseconds from the beginning of the call.
    pub at: u64,
    /// Description of the event.
    pub text: String,
    /// Whether to display the event as an error.
    pub error: bool,
}

fn seconds(ms: u64) -> f64 {
    ms.to_string().parse::<f64>().unwrap_or_default() / 1000.0
}

fn from_seconds(seconds: f64) -> u64 {
    if seconds.is_finite() && seconds >= 0.0 {
        format!("{:.0}", seconds * 1000.0).parse::<u64>().unwrap_or(u64::MAX)
    } else {
        0
    }
}

fn generated_peaks(turns: &[CallTurn], duration: u64) -> Vec<f32> {
    (0..120_u64)
        .map(|bin| {
            let at = duration.saturating_mul(bin).checked_div(120).unwrap_or_default();
            if turns
                .iter()
                .any(|turn| turn.start <= at && turn.end.unwrap_or(duration) > at)
            {
                let wobble = u8::try_from(bin.wrapping_mul(31) % 73).unwrap_or_default();
                f32::from(wobble).mul_add(0.007, 0.28)
            } else {
                0.04
            }
        })
        .collect()
}

/// Inputs and callbacks for call detail.
#[derive(Clone)]
#[non_exhaustive]
pub struct CallDetailProps {
    title: Value<String>,
    subtitle: Value<String>,
    agent_name: Value<String>,
    caller_name: Value<String>,
    date: Value<String>,
    duration: Value<u64>,
    outcome: Value<Option<CallOutcome>>,
    cost: Value<String>,
    turns: Value<Vec<CallTurn>>,
    tool_calls: Value<Vec<CallToolCall>>,
    events: Value<Vec<CallEvent>>,
    peaks: Value<Vec<f32>>,
    src: Value<String>,
    recording: Value<CallRecording>,
    recording_message: Value<String>,
    budget: Value<Option<u64>>,
    loading: Value<bool>,
    default_time: u64,
    time: Value<Option<u64>>,
    on_time_change: Option<gui::Callback<u64>>,
    on_play_change: Option<gui::Callback<bool>>,
}

impl Default for CallDetailProps {
    fn default() -> Self {
        Self {
            title: Value::Fixed("Call review".to_owned()),
            subtitle: Value::Fixed("".to_owned()),
            agent_name: Value::Fixed("Assistant".to_owned()),
            caller_name: Value::Fixed("Caller".to_owned()),
            date: Value::Fixed("".to_owned()),
            duration: Value::Fixed(0),
            outcome: Value::Fixed(None),
            cost: Value::Fixed("".to_owned()),
            turns: Value::Fixed(Vec::new()),
            tool_calls: Value::Fixed(Vec::new()),
            events: Value::Fixed(Vec::new()),
            peaks: Value::Fixed(Vec::new()),
            src: Value::Fixed("".to_owned()),
            recording: Value::Fixed(CallRecording::Ready),
            recording_message: Value::Fixed(
                "The recording is unavailable. You can still review the transcript.".to_owned(),
            ),
            budget: Value::Fixed(Some(800)),
            loading: Value::Fixed(false),
            default_time: 0,
            time: Value::Fixed(None),
            on_time_change: None,
            on_play_change: None,
        }
    }
}

impl CallDetailProps {
    /// Sets title.
    #[must_use]
    pub fn title<M>(mut self, value: impl IntoValue<String, M>) -> Self {
        self.title = value.into_value();
        self
    }

    /// Sets subtitle.
    #[must_use]
    pub fn subtitle<M>(mut self, value: impl IntoValue<String, M>) -> Self {
        self.subtitle = value.into_value();
        self
    }

    /// Sets agent name.
    #[must_use]
    pub fn agent_name<M>(mut self, value: impl IntoValue<String, M>) -> Self {
        self.agent_name = value.into_value();
        self
    }

    /// Sets caller name.
    #[must_use]
    pub fn caller_name<M>(mut self, value: impl IntoValue<String, M>) -> Self {
        self.caller_name = value.into_value();
        self
    }

    /// Sets date.
    #[must_use]
    pub fn date<M>(mut self, value: impl IntoValue<String, M>) -> Self {
        self.date = value.into_value();
        self
    }

    /// Sets duration.
    #[must_use]
    pub fn duration<M>(mut self, value: impl IntoValue<u64, M>) -> Self {
        self.duration = value.into_value();
        self
    }

    /// Sets outcome.
    #[must_use]
    pub fn outcome<M>(mut self, value: impl IntoValue<Option<CallOutcome>, M>) -> Self {
        self.outcome = value.into_value();
        self
    }

    /// Sets cost.
    #[must_use]
    pub fn cost<M>(mut self, value: impl IntoValue<String, M>) -> Self {
        self.cost = value.into_value();
        self
    }

    /// Sets turns.
    #[must_use]
    pub fn turns<M>(mut self, value: impl IntoValue<Vec<CallTurn>, M>) -> Self {
        self.turns = value.into_value();
        self
    }

    /// Sets tool calls.
    #[must_use]
    pub fn tool_calls<M>(mut self, value: impl IntoValue<Vec<CallToolCall>, M>) -> Self {
        self.tool_calls = value.into_value();
        self
    }

    /// Sets events.
    #[must_use]
    pub fn events<M>(mut self, value: impl IntoValue<Vec<CallEvent>, M>) -> Self {
        self.events = value.into_value();
        self
    }

    /// Sets peaks.
    #[must_use]
    pub fn peaks<M>(mut self, value: impl IntoValue<Vec<f32>, M>) -> Self {
        self.peaks = value.into_value();
        self
    }

    /// Sets src.
    #[must_use]
    pub fn src<M>(mut self, value: impl IntoValue<String, M>) -> Self {
        self.src = value.into_value();
        self
    }

    /// Sets recording.
    #[must_use]
    pub fn recording<M>(mut self, value: impl IntoValue<CallRecording, M>) -> Self {
        self.recording = value.into_value();
        self
    }

    /// Sets recording message.
    #[must_use]
    pub fn recording_message<M>(mut self, value: impl IntoValue<String, M>) -> Self {
        self.recording_message = value.into_value();
        self
    }

    /// Sets budget.
    #[must_use]
    pub fn budget<M>(mut self, value: impl IntoValue<Option<u64>, M>) -> Self {
        self.budget = value.into_value();
        self
    }

    /// Sets loading.
    #[must_use]
    pub fn loading<M>(mut self, value: impl IntoValue<bool, M>) -> Self {
        self.loading = value.into_value();
        self
    }

    /// Sets default time.
    #[must_use]
    pub fn default_time(mut self, value: u64) -> Self {
        self.default_time = value;
        self
    }

    /// Sets time.
    #[must_use]
    pub fn time<M>(mut self, value: impl IntoValue<Option<u64>, M>) -> Self {
        self.time = value.into_value();
        self
    }

    /// Sets on time change.
    #[must_use]
    pub fn on_time_change(mut self, value: impl Into<gui::Callback<u64>>) -> Self {
        self.on_time_change = Some(value.into());
        self
    }

    /// Sets on play change.
    #[must_use]
    pub fn on_play_change(mut self, value: impl Into<gui::Callback<bool>>) -> Self {
        self.on_play_change = Some(value.into());
        self
    }
}

/// Mounts call detail.
#[must_use]
pub fn call_detail(props: CallDetailProps) -> Element {
    gui::once::component(move || {
        let title = gui::Computed::new(super::parts::live(&props.title));
        let subtitle = gui::Computed::new(super::parts::live(&props.subtitle));
        let agent_name = gui::Computed::new(super::parts::live(&props.agent_name));
        let caller_name = gui::Computed::new(super::parts::live(&props.caller_name));
        let date = gui::Computed::new(super::parts::live(&props.date));
        let duration = gui::Computed::new(super::parts::live(&props.duration));
        let outcome = gui::Computed::new(super::parts::live(&props.outcome));
        let cost = gui::Computed::new(super::parts::live(&props.cost));
        let turns = gui::Computed::new(super::parts::live(&props.turns));
        let tool_calls = gui::Computed::new(super::parts::live(&props.tool_calls));
        let events = gui::Computed::new(super::parts::live(&props.events));
        let peaks = gui::Computed::new(super::parts::live(&props.peaks));
        let src = gui::Computed::new(super::parts::live(&props.src));
        let recording = gui::Computed::new(super::parts::live(&props.recording));
        let recording_message = gui::Computed::new(super::parts::live(&props.recording_message));
        let budget = gui::Computed::new(super::parts::live(&props.budget));
        let loading = gui::Computed::new(super::parts::live(&props.loading));
        let default_time = props.default_time;
        let time = gui::Computed::new(super::parts::live(&props.time));
        let on_time_change = props.on_time_change;
        let on_play_change = props.on_play_change;
        let play = gui::Signal::new(false);
        let local = gui::Signal::new(default_time);
        let focus = gui::FocusHandle::new();
        let current = move || time.get().unwrap_or_else(|| local.get()).min(duration.get());
        let recording_ready = move || recording.get() == CallRecording::Ready && !loading.get() && duration.get() > 0;
        let seek = {
            let report = on_time_change;
            std::rc::Rc::new(move |requested: u64| {
                let next = requested.min(duration.get());
                if time.get().is_none() {
                    local.set(next);
                }
                if let Some(report) = &report {
                    report.call(next);
                }
            })
        };
        let _stop = gui::watch(recording_ready, move |ready, _| {
            if !*ready {
                play.set(false);
            }
        });
        let _notify = gui::watch(
            move || play.get(),
            move |playing, _| {
                if let Some(callback) = &on_play_change {
                    callback.call(*playing);
                }
            },
        );
        let active = gui::Computed::new(move || {
            turns.with(|all| {
                all.iter()
                    .rev()
                    .find(|turn| turn.start <= current() && turn.end.is_none_or(|end| current() < end))
                    .map(|turn| turn.id.clone())
            })
        });
        let follow = gui::Signal::new(true);
        let keys = seek.clone();
        let seek_player = seek.clone();
        let seek_turns = seek.clone();
        let seek_timeline = seek.clone();
        let seek_tools = seek.clone();
        let seek_events = seek;
        let latency = move || {
            turns.with(|turns| {
                turns
                    .iter()
                    .map(|turn| TurnLatency {
                        id: turn.id.clone(),
                        label: Some(format!(
                            "{} · {}",
                            if turn.speaker == TranscriptRole::Assistant {
                                agent_name.get()
                            } else {
                                caller_name.get()
                            },
                            timestamp(turn.start)
                        )),
                        stages: turn.latency.clone(),
                        status: turn.latency_status,
                        failed_at: turn.failed_at,
                    })
                    .collect::<Vec<_>>()
            })
        };
        let wave = move || {
            let supplied = peaks.get();
            if !supplied.is_empty() {
                return supplied;
            }
            turns.with(|rows| generated_peaks(rows, duration.get()))
        };
        let c = crate::theme::use_chatcn();
        panel("call-detail")
            .role(gui::Role::Region)
            .aria_label(move || Some(title.get()))
            .focusable()
            .track_focus(focus)
            .on_key_down(move |event| {
                let key = super::voice_widget::letter;
                if event.modifiers.alt || event.modifiers.control || event.modifiers.command {
                    return false;
                }
                if (key(event, "k") || (event.is(gui::NamedKey::Space) && focus.is_focused())) && recording_ready() {
                    if !event.repeat {
                        play.set(!play.get_untracked());
                    }
                    true
                } else if key(event, "j") || event.is(gui::NamedKey::ArrowLeft) {
                    keys(current().saturating_sub(5000));
                    true
                } else if key(event, "l") || event.is(gui::NamedKey::ArrowRight) {
                    keys(current().saturating_add(5000));
                    true
                } else {
                    false
                }
            })
            .child(gui::text_bound(move || title.get()).font_weight(600).text_size(20.0))
            .child(hint(move || subtitle.get()))
            .child(
                crate::observability::parts::row(8.0)
                    .child(hint(move || date.get()))
                    .child(hint(move || timestamp(duration.get())))
                    .child(hint(move || cost.get()))
                    .child(gui::component::show(
                        move || outcome.get().is_some(),
                        move || {
                            status_text(move || outcome.get().map_or_else(String::new, |outcome| outcome.label))
                                .text_color(move || {
                                    outcome.get().map_or_else(
                                        || c.get().fg,
                                        |o| match o.tone {
                                            CallOutcomeTone::Success => c.get().status.green.fg,
                                            CallOutcomeTone::Error => c.get().status.red.fg,
                                            CallOutcomeTone::Warning => c.get().status.amber.fg,
                                            CallOutcomeTone::Info => c.get().status.blue.fg,
                                        },
                                    )
                                })
                        },
                    )),
            )
            .child(gui::component::show(
                move || loading.get(),
                || {
                    crate::observability::parts::row(6.0)
                        .child(shadcn::spinner())
                        .child(status_text(|| "Loading call".to_owned()))
                },
            ))
            .child(gui::component::show(
                move || !loading.get(),
                move || {
                    let seek_player = seek_player.clone();
                    let seek_turns = seek_turns.clone();
                    let select_transcript = seek_turns.clone();
                    let seek_timeline = seek_timeline.clone();
                    let seek_tools = seek_tools.clone();
                    let seek_events = seek_events.clone();
                    let list = gui::list::ListState::new(58.0);
                    list.fit_rows(Some(300.0));
                    let ids = gui::Computed::new(move || {
                        super::live_captions::ordered_ids(
                            turns.with(|rows| rows.iter().map(|t| t.id.clone()).collect()),
                        )
                    });
                    let _follow = gui::watch(
                        move || (active.get(), follow.get()),
                        move |(id, follow), _| {
                            if *follow
                                && let Some(row) = id
                                    .as_ref()
                                    .and_then(|id| ids.with(|ids| ids.iter().position(|candidate| candidate == id)))
                                && let Ok(index) = u64::try_from(row)
                            {
                                list.scroll_into_view(index);
                            }
                        },
                    );
                    crate::observability::parts::col(10.0)
                        .child(gui::component::show(
                            move || recording.get() == CallRecording::Loading,
                            || status_text(|| "Loading recording".to_owned()),
                        ))
                        .child(gui::component::show(
                            move || recording.get() == CallRecording::Unavailable,
                            move || gui::text_bound(move || recording_message.get()).role(gui::Role::Alert),
                        ))
                        .child(gui::component::show(recording_ready, move || {
                            let seek_player = seek_player.clone();
                            audio_player(
                                AudioPlayerProps::default()
                                    .src(move || src.get())
                                    .title("Call recording".to_owned())
                                    .playing(gui::Bind::from(gui::Model::bind(play)))
                                    .current_time(move || seconds(current()))
                                    .duration(move || seconds(duration.get()))
                                    .skip(Some(5.0))
                                    .peaks(wave)
                                    .on_seek(move |seconds| seek_player(from_seconds(seconds))),
                            )
                        }))
                        .child(gui::component::show(
                            move || ids.with(Vec::is_empty),
                            || hint(|| "No speech in this call".to_owned()),
                        ))
                        .child(gui::component::show(
                            move || !ids.with(Vec::is_empty),
                            move || {
                                voice_action(
                                    "call-detail-follow",
                                    move || {
                                        if follow.get() {
                                            "Pause follow"
                                        } else {
                                            "Follow playback"
                                        }
                                        .to_owned()
                                    },
                                    || true,
                                    move || follow.set(!follow.get_untracked()),
                                )
                            },
                        ))
                        .child(gui::list::virtual_each(
                            &list,
                            move || u64::try_from(ids.with(Vec::len)).unwrap_or(u64::MAX),
                            move |i| {
                                ids.with(|all| {
                                    usize::try_from(i)
                                        .ok()
                                        .and_then(|i| all.get(i))
                                        .map_or(0, |id| gui::key_of(id))
                                })
                            },
                            move |row| {
                                let index = usize::try_from(row.index_untracked()).unwrap_or(usize::MAX);
                                let id = ids.with_untracked(|all| all.get(index).cloned()).unwrap_or_default();
                                let data = gui::Computed::new(move || {
                                    turns.with(|all| all.iter().find(|turn| turn.id == id).cloned().unwrap_or_default())
                                });
                                let selected = move || active.get().as_ref() == Some(&data.get().id);
                                let seek = select_transcript.clone();
                                crate::observability::parts::col(4.0)
                                    .padding(7.0)
                                    .radius(move || c.get().radius.md)
                                    .background(move || if selected() { c.get().fill } else { c.get().card })
                                    .transition(Properties::BACKGROUND)
                                    .duration_ms(150.0)
                                    .child(
                                        crate::observability::parts::row(8.0)
                                            .child(voice_action(
                                                "call-detail-turn-time",
                                                move || timestamp(data.get().start),
                                                || true,
                                                move || seek(data.get().start),
                                            ))
                                            .child(hint(move || {
                                                if data.get().speaker == TranscriptRole::Assistant {
                                                    agent_name.get()
                                                } else {
                                                    caller_name.get()
                                                }
                                            })),
                                    )
                                    .child(gui::text_bound(move || data.get().text))
                                    .child(gui::component::show(
                                        move || data.get().interrupted,
                                        move || {
                                            hint(move || format!("Interrupted · Unspoken: {}", data.get().unspoken))
                                        },
                                    ))
                            },
                        ))
                        .child(turn_timeline(
                            TurnTimelineProps::default()
                                .duration(move || duration.get())
                                .turns(move || {
                                    turns.with(|all| {
                                        all.iter()
                                            .map(|t| VoiceTurn {
                                                id: t.id.clone(),
                                                speaker: if t.speaker == TranscriptRole::Assistant {
                                                    TurnSpeaker::Agent
                                                } else if t.speaker == TranscriptRole::User {
                                                    TurnSpeaker::User
                                                } else {
                                                    TurnSpeaker::None
                                                },
                                                start: t.start,
                                                end: t.end,
                                            })
                                            .collect::<Vec<_>>()
                                    })
                                })
                                .on_select_barge_in(move |b: super::turn_indicator::BargeIn| seek_timeline(b.start)),
                        ))
                        .child(turn_latency_chart(
                            TurnLatencyChartProps::default()
                                .turns(latency)
                                .budget(move || budget.get())
                                .active_turn_id(move || active.get())
                                .on_select_turn({
                                    let seek = seek_turns;
                                    move |turn: TurnLatency| {
                                        if let Some(at) = turns.with(|all| {
                                            all.iter().find(|item| item.id == turn.id).map(|item| item.start)
                                        }) {
                                            seek(at);
                                        }
                                    }
                                }),
                        ))
                        .child(windowed(
                            move || tool_calls.with(|all| all.iter().map(|t| t.id.clone()).collect()),
                            move |id| {
                                let data = gui::Computed::new(move || {
                                    tool_calls.with(|all| all.iter().find(|t| t.id == id).cloned().unwrap_or_default())
                                });
                                let seek = seek_tools.clone();
                                crate::observability::parts::col(4.0)
                                    .child(voice_action(
                                        "call-detail-tool-time",
                                        move || timestamp(data.get().at),
                                        || true,
                                        move || seek(data.get().at),
                                    ))
                                    .child(hint(move || data.with(|t| format!("{} · {:?}", t.name, t.status))))
                                    .child(hint(move || {
                                        data.with(|t| t.args.as_ref().map_or_else(String::new, crate::Json::to_string))
                                    }))
                                    .child(hint(move || {
                                        data.with(|t| {
                                            t.result.as_ref().map_or_else(String::new, crate::Json::to_string)
                                        })
                                    }))
                            },
                        ))
                        .child(windowed(
                            move || events.with(|events| events.iter().map(|t| t.id.clone()).collect()),
                            move |id| {
                                let data = gui::Computed::new(move || {
                                    events.with(|all| all.iter().find(|t| t.id == id).cloned().unwrap_or_default())
                                });
                                let seek = seek_events.clone();
                                crate::observability::parts::row(8.0)
                                    .child(voice_action(
                                        "call-detail-event-time",
                                        move || timestamp(data.get().at),
                                        || true,
                                        move || seek(data.get().at),
                                    ))
                                    .child(hint(move || data.get().text).text_color(move || {
                                        if data.get().error {
                                            c.get().status.red.fg
                                        } else {
                                            c.get().fg_muted
                                        }
                                    }))
                            },
                        ))
                },
            ))
    })
    .into_element()
}
