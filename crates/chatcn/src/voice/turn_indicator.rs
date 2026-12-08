//! Turn indicator.

use super::live_captions::{hint, panel, status_text};
use gui::Element;
use gui::prelude::*;
use gui::value::{IntoValue, Value};
/// Identifies who is speaking.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum TurnSpeaker {
    /// Neither participant is speaking.
    #[default]
    None,
    /// The user is speaking.
    User,
    /// The agent is speaking.
    Agent,
    /// Both participants are speaking.
    Both,
}

use gui::Computed;

fn lane(label: Computed<String>, level: Computed<f32>, active: impl Fn() -> bool + Copy + 'static) -> gui::Div {
    let theme = crate::theme::use_chatcn();
    crate::observability::parts::col(4.0)
        .flex_grow(1.0)
        .padding(8.0)
        .radius(move || theme.get().radius.md)
        .background(move || if active() { theme.get().fill } else { theme.get().inset })
        .transition(Properties::BACKGROUND)
        .duration_ms(move || if crate::motion::reduced() { 0.0 } else { 280.0 })
        .ease(crate::motion::EASE_IN_OUT)
        .child(hint(move || label.get()))
        .child(
            shadcn::progress(move || {
                if active() {
                    super::waveform::unit(level.get())
                } else {
                    0.0
                }
            })
            .aria_hidden(true),
        )
}

/// A timed interval of speech in the turn timeline.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct VoiceTurn {
    /// Turn identifier.
    pub id: String,
    /// Speaker for this turn.
    pub speaker: TurnSpeaker,
    /// Turn start in milliseconds.
    pub start: u64,
    /// Turn end in milliseconds, if known.
    pub end: Option<u64>,
}

/// An overlap between a user turn and an agent turn.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BargeIn {
    /// Identifier of the overlap.
    pub id: String,
    /// Identifier of the overlapping user turn.
    pub user: String,
    /// Identifier of the overlapping agent turn.
    pub agent: String,
    /// Start of the overlap in milliseconds.
    pub start: u64,
    /// End of the overlap in milliseconds.
    pub end: u64,
}

/// Inputs and callbacks for the turn timeline.
#[derive(Clone)]
#[non_exhaustive]
pub struct TurnTimelineProps {
    turns: Value<Vec<VoiceTurn>>,
    duration: Value<u64>,
    live: Value<bool>,
    active_barge_in: Value<Option<String>>,
    on_select_barge_in: Option<gui::Callback<BargeIn>>,
    user_label: Value<String>,
    agent_label: Value<String>,
}

impl Default for TurnTimelineProps {
    fn default() -> Self {
        Self {
            turns: Value::Fixed(Vec::new()),
            duration: Value::Fixed(0),
            live: Value::Fixed(false),
            active_barge_in: Value::Fixed(None),
            on_select_barge_in: None,
            user_label: Value::Fixed("You".to_owned()),
            agent_label: Value::Fixed("Assistant".to_owned()),
        }
    }
}

impl TurnTimelineProps {
    /// Sets the speech intervals shown in the timeline.
    pub fn turns<M>(mut self, v: impl IntoValue<Vec<VoiceTurn>, M>) -> Self {
        self.turns = v.into_value();
        self
    }
    /// Sets the timeline duration in milliseconds.
    pub fn duration<M>(mut self, v: impl IntoValue<u64, M>) -> Self {
        self.duration = v.into_value();
        self
    }
    /// Sets whether the timeline is live.
    pub fn live<M>(mut self, v: impl IntoValue<bool, M>) -> Self {
        self.live = v.into_value();
        self
    }
    /// Sets the identifier of the highlighted overlap.
    pub fn active_barge_in<M>(mut self, v: impl IntoValue<Option<String>, M>) -> Self {
        self.active_barge_in = v.into_value();
        self
    }
    /// Sets the label for the user’s lane.
    pub fn user_label<M>(mut self, v: impl IntoValue<String, M>) -> Self {
        self.user_label = v.into_value();
        self
    }
    /// Sets the label for the agent’s lane.
    pub fn agent_label<M>(mut self, v: impl IntoValue<String, M>) -> Self {
        self.agent_label = v.into_value();
        self
    }
    /// Registers a callback for selecting an overlap.
    pub fn on_select_barge_in(mut self, callback: impl Into<gui::Callback<BargeIn>>) -> Self {
        self.on_select_barge_in = Some(callback.into());
        self
    }
}

fn overlaps(turns: &[VoiceTurn], duration: u64) -> Vec<BargeIn> {
    let mut result = Vec::new();
    for user in turns.iter().filter(|turn| turn.speaker == TurnSpeaker::User) {
        for agent in turns.iter().filter(|turn| turn.speaker == TurnSpeaker::Agent) {
            let start = user.start.max(agent.start);
            let end = user
                .end
                .unwrap_or(duration)
                .min(agent.end.unwrap_or(duration))
                .min(duration);
            if start < end {
                result.push(BargeIn {
                    id: format!("{}:{}{}", user.id.len(), user.id, agent.id),
                    user: user.id.clone(),
                    agent: agent.id.clone(),
                    start,
                    end,
                });
            }
        }
    }
    result.sort_by_key(|overlap| overlap.start);
    result
}

fn fraction(value: u64, duration: u64) -> f32 {
    let n = value.min(duration).to_string().parse::<f32>().unwrap_or_default();
    let d = duration.max(1).to_string().parse::<f32>().unwrap_or(1.0);
    (n / d).clamp(0.0, 1.0)
}

/// Draws the overlap lanes and names the selectable barge-in moments.
#[must_use]
pub fn turn_timeline(props: TurnTimelineProps) -> Element {
    gui::once::component(move || {
        let turns = Computed::new(super::parts::live(&props.turns));
        let duration = Computed::new(super::parts::live(&props.duration));
        let live = Computed::new(super::parts::live(&props.live));
        let active = Computed::new(super::parts::live(&props.active_barge_in));
        let user = Computed::new(super::parts::live(&props.user_label));
        let agent = Computed::new(super::parts::live(&props.agent_label));
        let c = crate::theme::use_chatcn();
        let selected = props.on_select_barge_in;
        let events = Computed::new(move || turns.with(|turns| overlaps(turns, duration.get())));
        panel("turn-timeline")
            .aria_label("Turn timeline")
            .child(
                crate::observability::parts::row(8.0)
                    .child(hint(move || user.get()))
                    .child(hint(move || agent.get()))
                    .child(status_text(move || {
                        if live.get() {
                            "Live".to_owned()
                        } else {
                            super::transcript::timestamp(duration.get())
                        }
                    })),
            )
            .child(
                crate::observability::parts::sketch(move || {
                    use crate::observability::parts::{Mark, Sketch};
                    let theme = c.get();
                    let marks = turns.with(|turns| {
                        turns
                            .iter()
                            .filter(|t| matches!(t.speaker, TurnSpeaker::User | TurnSpeaker::Agent))
                            .map(|t| {
                                let y = if t.speaker == TurnSpeaker::User { 0.25 } else { 0.75 };
                                Mark::Line {
                                    pts: vec![
                                        (fraction(t.start, duration.get()), y),
                                        (fraction(t.end.unwrap_or(duration.get()), duration.get()), y),
                                    ],
                                    color: if t.speaker == TurnSpeaker::User {
                                        theme.accent
                                    } else {
                                        theme.fg
                                    },
                                    width: 5.0,
                                    dash: None,
                                }
                            })
                            .collect()
                    });
                    Sketch { marks, relative: true }
                })
                .width(pct(100.0))
                .height(28.0)
                .aria_hidden(true),
            )
            .child(super::turn_latency_bar::windowed(
                move || events.with(|all| all.iter().map(|b| b.id.clone()).collect()),
                move |id| {
                    let event = Computed::new(move || events.with(|all| all.iter().find(|b| b.id == id).cloned()));
                    let selected = selected.clone();
                    let message = move || {
                        event.get().map_or_else(String::new, |b| {
                            format!("Barge-in at {}", super::transcript::timestamp(b.start))
                        })
                    };
                    shadcn::button(shadcn::ButtonVariant::Ghost, shadcn::ButtonSize::Sm)
                        .named("turn-timeline-barge-in")
                        .disabled(selected.is_none())
                        .aria_checked(move || {
                            super::voice_controls::toggle(
                                event.get().is_some_and(|b| active.get().as_ref() == Some(&b.id)),
                            )
                        })
                        .on_click(move |_| {
                            if let (Some(event), Some(f)) = (event.get(), &selected) {
                                f.call(event);
                            }
                        })
                        .child(gui::text_bound(message))
                },
            ))
    })
    .into_element()
}

/// Inputs and callbacks for turn indicator.
#[derive(Clone)]
#[non_exhaustive]
pub struct TurnIndicatorProps {
    speaker: Value<TurnSpeaker>,
    thinking: Value<bool>,
    user_level: Value<f32>,
    agent_level: Value<f32>,
    user_label: Value<String>,
    agent_label: Value<String>,
}

impl Default for TurnIndicatorProps {
    fn default() -> Self {
        Self {
            speaker: Value::Fixed(TurnSpeaker::None),
            thinking: Value::Fixed(false),
            user_level: Value::Fixed(0.0),
            agent_level: Value::Fixed(0.0),
            user_label: Value::Fixed("You".to_owned()),
            agent_label: Value::Fixed("Assistant".to_owned()),
        }
    }
}

impl TurnIndicatorProps {
    /// Sets speaker.
    #[must_use]
    pub fn speaker<M>(mut self, value: impl IntoValue<TurnSpeaker, M>) -> Self {
        self.speaker = value.into_value();
        self
    }

    /// Sets thinking.
    #[must_use]
    pub fn thinking<M>(mut self, value: impl IntoValue<bool, M>) -> Self {
        self.thinking = value.into_value();
        self
    }

    /// Sets user level.
    #[must_use]
    pub fn user_level<M>(mut self, value: impl IntoValue<f32, M>) -> Self {
        self.user_level = value.into_value();
        self
    }

    /// Sets agent level.
    #[must_use]
    pub fn agent_level<M>(mut self, value: impl IntoValue<f32, M>) -> Self {
        self.agent_level = value.into_value();
        self
    }

    /// Sets user label.
    #[must_use]
    pub fn user_label<M>(mut self, value: impl IntoValue<String, M>) -> Self {
        self.user_label = value.into_value();
        self
    }

    /// Sets agent label.
    #[must_use]
    pub fn agent_label<M>(mut self, value: impl IntoValue<String, M>) -> Self {
        self.agent_label = value.into_value();
        self
    }
}

/// Mounts turn indicator.
#[must_use]
pub fn turn_indicator(props: TurnIndicatorProps) -> Element {
    gui::once::component(move || {
        let speaker = gui::Computed::new(super::parts::live(&props.speaker));
        let thinking = gui::Computed::new(super::parts::live(&props.thinking));
        let user_level = gui::Computed::new(super::parts::live(&props.user_level));
        let agent_level = gui::Computed::new(super::parts::live(&props.agent_level));
        let user_label = gui::Computed::new(super::parts::live(&props.user_label));
        let agent_label = gui::Computed::new(super::parts::live(&props.agent_label));
        let user_on = move || matches!(speaker.get(), TurnSpeaker::User | TurnSpeaker::Both);
        let agent_on = move || matches!(speaker.get(), TurnSpeaker::Agent | TurnSpeaker::Both);
        panel("turn-indicator")
            .child(status_text(move || match speaker.get() {
                TurnSpeaker::None if thinking.get() => format!("{} is thinking", agent_label.get()),
                TurnSpeaker::None => "No one speaking".to_owned(),
                TurnSpeaker::User => format!("{} speaking", user_label.get()),
                TurnSpeaker::Agent => format!("{} speaking", agent_label.get()),
                TurnSpeaker::Both => "Both speaking · barge-in".to_owned(),
            }))
            .child(
                crate::observability::parts::row(8.0)
                    .child(lane(user_label, user_level, user_on))
                    .child(lane(agent_label, agent_level, agent_on)),
            )
    })
    .into_element()
}
