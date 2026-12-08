//! A live score and an accessible match strip.
use super::b31_parts::{AppWidgetStatus, list, shell, unit_action};
use super::widget_skeletons::{action, column, heading, line, row, toggle};
use gui::prelude::*;
use gui::{Computed, Element, Signal};

/// A team's score and optional penalty tally.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ScoreTeam {
    /// Full team name.
    pub name: String,
    /// Short name.
    pub short: String,
    /// Optional emblem text.
    pub mark: String,
    /// Goals or points.
    pub score: Option<u16>,
    /// Shootout score.
    pub penalties: Option<u16>,
}

/// Phase of the event or data feed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ScorePhase {
    /// Waiting for kickoff.
    Scheduled,
    /// In play.
    #[default]
    Live,
    /// At the interval.
    Halftime,
    /// Final score.
    Finished,
    /// Match postponed.
    Postponed,
    /// Feed data is loading.
    Loading,
    /// Feed data failed.
    Error,
}
/// Supported match moments.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScoreEventKind {
    /// Goal.
    Goal,
    /// Penalty.
    Penalty,
    /// Own goal.
    OwnGoal,
    /// Yellow card.
    Yellow,
    /// Red card.
    Red,
    /// Substitution.
    Sub,
    /// Video review.
    Var,
}
impl ScoreEventKind {
    fn label(self) -> &'static str {
        match self {
            Self::Goal => "Goal",
            Self::Penalty => "Penalty",
            Self::OwnGoal => "Own goal",
            Self::Yellow => "Yellow card",
            Self::Red => "Red card",
            Self::Sub => "Substitution",
            Self::Var => "Video review",
        }
    }
}

/// A discrete moment keyed by the feed's event ID.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScoreEvent {
    /// Stable event identity.
    pub id: String,
    /// Clock minute.
    pub minute: u16,
    /// Stoppage minutes.
    pub added: u16,
    /// True for the home side.
    pub home: bool,
    /// Type of the event.
    pub kind: ScoreEventKind,
    /// Player name.
    pub player: String,
    /// Optional explanation.
    pub detail: String,
}

/// Match feed and follow controls.
#[derive(Clone)]
#[non_exhaustive]
pub struct ScoreCardProps {
    /// Competition.
    pub competition: String,
    /// Venue.
    pub venue: String,
    /// Home.
    pub home: gui::value::Value<ScoreTeam>,
    /// Away.
    pub away: gui::value::Value<ScoreTeam>,
    /// Phase.
    pub phase: gui::value::Value<ScorePhase>,
    /// Minute.
    pub minute: gui::value::Value<u16>,
    /// Added.
    pub added: gui::value::Value<u16>,
    /// Duration.
    pub duration: u16,
    /// Halftime at.
    pub halftime_at: Option<u16>,
    /// Kickoff.
    pub kickoff: String,
    /// Note.
    pub note: String,
    /// Events.
    pub events: gui::value::Value<Vec<ScoreEvent>>,
    /// Visible events.
    pub visible_events: usize,
    /// Following.
    pub following: gui::Bind<bool>,
    /// On retry.
    pub on_retry: Option<gui::Callback<()>>,
    /// On expand.
    pub on_expand: Option<gui::Callback<()>>,
    /// Follow label.
    pub follow_label: String,
    /// Error.
    pub error: String,
}
impl Default for ScoreCardProps {
    fn default() -> Self {
        Self {
            competition: "Match".to_owned(),
            venue: "".to_owned(),
            home: gui::value::Value::Fixed(ScoreTeam::default()),
            away: gui::value::Value::Fixed(ScoreTeam::default()),
            phase: gui::value::Value::Fixed(ScorePhase::Live),
            minute: gui::value::Value::Fixed(0),
            added: gui::value::Value::Fixed(0),
            duration: 90,
            halftime_at: Default::default(),
            kickoff: "".to_owned(),
            note: "".to_owned(),
            events: gui::value::Value::Fixed(Vec::new()),
            visible_events: 5,
            following: Default::default(),
            on_retry: None,
            on_expand: None,
            follow_label: "Follow".to_owned(),
            error: "The match feed did not load.".to_owned(),
        }
    }
}
impl ScoreCardProps {
    setters!(competition: String, venue: String, duration: u16, halftime_at: Option<u16>, kickoff: String, note: String, visible_events: usize, follow_label: String, error: String);
    /// Set the home.
    pub fn home<M>(mut self, v: impl gui::value::IntoValue<ScoreTeam, M>) -> Self {
        self.home = v.into_value();
        self
    }
    /// Set the away.
    pub fn away<M>(mut self, v: impl gui::value::IntoValue<ScoreTeam, M>) -> Self {
        self.away = v.into_value();
        self
    }
    /// Set the phase.
    pub fn phase<M>(mut self, v: impl gui::value::IntoValue<ScorePhase, M>) -> Self {
        self.phase = v.into_value();
        self
    }
    /// Set the minute.
    pub fn minute<M>(mut self, v: impl gui::value::IntoValue<u16, M>) -> Self {
        self.minute = v.into_value();
        self
    }
    /// Set the added.
    pub fn added<M>(mut self, v: impl gui::value::IntoValue<u16, M>) -> Self {
        self.added = v.into_value();
        self
    }
    /// Set the events.
    pub fn events<M>(mut self, v: impl gui::value::IntoValue<Vec<ScoreEvent>, M>) -> Self {
        self.events = v.into_value();
        self
    }
    /// Set the controlled or default following.
    pub fn following(mut self, v: impl Into<gui::Bind<bool>>) -> Self {
        self.following = v.into();
        self
    }
    /// Set the on retry callback.
    pub fn on_retry(mut self, f: impl Fn(()) + 'static) -> Self {
        self.on_retry = Some(gui::Callback::new(f));
        self
    }
    /// Set the on expand callback.
    pub fn on_expand(mut self, f: impl Fn(()) + 'static) -> Self {
        self.on_expand = Some(gui::Callback::new(f));
        self
    }
}

fn minute(minute: u16, added: u16) -> String {
    if added == 0 {
        format!("{minute}′")
    } else {
        format!("{minute}+{added}′")
    }
}
/// Build the live score.
pub fn score_card(props: ScoreCardProps) -> Element {
    gui::component::once::component(move || {
        let p = props;
        let home = Computed::new(move || crate::read(&p.home));
        let away = Computed::new(move || crate::read(&p.away));
        let phase = Computed::new(move || crate::read(&p.phase));
        let clock = Computed::new(move || (crate::read(&p.minute), crate::read(&p.added)));
        let events = Computed::new(move || {
            let mut events = crate::read(&p.events);
            events.sort_by_key(|event| (event.minute, event.added));
            events
        });
        let following = gui::use_model(p.following);
        let expanded = Signal::new(false);
        let selected = Signal::new(None::<String>);
        let cap = p.visible_events;
        let chosen = Computed::new(move || {
            selected.with(|id| {
                id.as_ref()
                    .and_then(|id| events.with(|events| events.iter().find(|e| &e.id == id).cloned()))
            })
        });
        let shown = Computed::new(move || {
            events.with(|events| {
                if expanded.get() {
                    events.clone()
                } else {
                    events.iter().rev().take(cap).rev().cloned().collect()
                }
            })
        });
        let team = move |home_side| {
            if home_side {
                home.with(|team| team.name.clone())
            } else {
                away.with(|team| team.name.clone())
            }
        };
        let spoken = move |event: &ScoreEvent| {
            format!(
                "{} · {} · {} · {}",
                minute(event.minute, event.added),
                event.kind.label(),
                event.player,
                team(event.home)
            )
        };
        let c = crate::use_chatcn();
        let duration = f32::from(p.duration.max(1));
        let half = f32::from(p.halftime_at.unwrap_or(p.duration / 2));
        let strip = gui::div()
            .position(Position::Relative)
            .height(38.0)
            .child(
                gui::div()
                    .position(Position::Absolute)
                    .left(px(0.0))
                    .right(px(0.0))
                    .top(px(18.0))
                    .height(2.0)
                    .background(move || c.get().border),
            )
            .child(
                gui::div()
                    .position(Position::Absolute)
                    .left(px(0.0))
                    .top(px(18.0))
                    .height(2.0)
                    .width(move || pct(100.0 * (f32::from(clock.get().0) / duration).clamp(0.0, 1.0)))
                    .background(move || c.get().primary)
                    .transition(Properties::WIDTH)
                    .duration_ms(300.0),
            )
            .child(
                gui::div()
                    .position(Position::Absolute)
                    .left(pct(100.0 * (half / duration).clamp(0.0, 1.0)))
                    .top(px(13.0))
                    .height(12.0)
                    .width(1.0)
                    .background(move || c.get().border),
            )
            .child(gui::component::each(
                move || shown.get(),
                |event| event.id.clone(),
                move |event| {
                    let id = event.key();
                    action(
                        "score-event-mark",
                        move || {
                            event.with_item(|e| {
                                match e.kind {
                                    ScoreEventKind::Yellow => "▮",
                                    ScoreEventKind::Red => "▮",
                                    _ => "•",
                                }
                                .to_owned()
                            })
                        },
                        move || selected.set(Some(id.clone())),
                    )
                    .position(Position::Absolute)
                    .left(move || {
                        let at = (f32::from(event.with_item(|e| e.minute)) / duration).clamp(0.0, 1.0);
                        Length::calc(at, -24.0 * at)
                    })
                    .top(px(2.0))
                    .width(24.0)
                    .height(32.0)
                    .aria_label(move || Some(event.with_item(spoken)))
                },
            ));
        let events_list = list(
            shown,
            |event| event.id.clone(),
            34.0,
            200.0,
            move |event| line(move || event.with(|event| event.as_ref().map_or_else(String::new, spoken))),
        );
        let score_text = move || {
            let score = |team: Computed<ScoreTeam>| {
                team.with(|team| {
                    format!(
                        "{} {}",
                        team.name,
                        team.score.map_or_else(|| "–".to_owned(), |score| score.to_string())
                    )
                })
            };
            format!("{} · {}", score(home), score(away))
        };
        let kickoff = p.kickoff;
        let note = p.note;
        let follow_label = p.follow_label;
        let mut body = column()
            .child(heading(move || p.competition.clone()))
            .child(gui::text(p.venue))
            .child(row().child(toggle(
                "score-follow",
                move || follow_label.clone(),
                move || following.get() == Some(true),
                move || following.set(following.get_untracked() != Some(true)),
            )))
            .child(
                gui::div()
                    .aria_live(gui::Live::Polite)
                    .child(gui::text_bound(score_text).text_size(26.0)),
            )
            .child(line(move || match phase.get() {
                ScorePhase::Scheduled => format!("Scheduled · {kickoff}"),
                ScorePhase::Postponed => format!("Postponed · {note}"),
                ScorePhase::Live => {
                    let (m, a) = clock.get();
                    format!("Live · {}", minute(m, a))
                }
                ScorePhase::Halftime => "Halftime".to_owned(),
                ScorePhase::Finished => "Full time".to_owned(),
                _ => String::new(),
            }))
            .child(line(move || {
                match (home.with(|t| t.penalties), away.with(|t| t.penalties)) {
                    (Some(a), Some(b)) => format!("Penalties {a}–{b}"),
                    _ => String::new(),
                }
            }))
            .child(strip)
            .child(super::widget_skeletons::status("score-event-detail", move || {
                chosen.with(|e| e.as_ref().map(|e| format!("{} {}", spoken(e), e.detail)))
            }))
            .child(events_list)
            .child(gui::component::show(
                move || events.with(|e| e.len() > cap),
                move || {
                    action(
                        "score-fold",
                        move || {
                            if expanded.get() {
                                "Show fewer moments"
                            } else {
                                "Show all moments"
                            }
                            .to_owned()
                        },
                        move || expanded.set(!expanded.get_untracked()),
                    )
                    .aria_expanded(move || Some(expanded.get()))
                },
            ));
        if p.on_expand.is_some() {
            body = body.child(unit_action("score-expand", "Expand", p.on_expand));
        }
        shell(
            "score-card",
            move || match phase.get() {
                ScorePhase::Loading => AppWidgetStatus::Loading,
                ScorePhase::Error => AppWidgetStatus::Error,
                _ => AppWidgetStatus::Ready,
            },
            move || p.error.clone(),
            p.on_retry,
            body,
        )
    })
    .into_element()
}
