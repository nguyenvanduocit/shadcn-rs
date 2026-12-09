//! Agent heartbeat: how long since the agent last did something, ticking once a second, so a slow agent never
//! looks stuck and a stuck one never looks busy; and a trace of every event as a blip on a monitor line, now at the
//! right edge.
//!
//! - [`agent_heartbeat`]: "Last activity 6 s ago"; past `stale_after` it reads "No activity for 51 s" beside an
//!   amber hourglass, and says so once in a polite live region (the ticking time is never announced). Freeze it
//!   when the run ends.
//! - [`agent_heartbeat_trace`]: tokens are small blips, tool calls tall ones, log lines between, errors red. A busy
//!   agent draws a dense line, a slow one sparse blips, a stuck one goes flat and its head turns amber. One image
//!   named for the agent, "gone quiet" added when stale.
//!
//! Times are on `gui::clock`. Stale is checked four times a second (once under reduced motion); the blips move with
//! a transform.

use std::time::Duration;

use gui::component::{each, once};
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Calc, ComponentElement, Computed, Role, Signal, div, icon, text_bound};

use crate::agents::glyphs;
use crate::agents::parts::{announcer, use_now};
use crate::motion;
use crate::theme::use_chatcn;

/// Every string the heartbeat text shows. `{t}` stands for the time.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct AgentHeartbeatLabels {
    /// Before any event: "No activity yet".
    pub none: String,
    /// Under a second ago: "Last activity just now".
    pub now: String,
    /// Fresh: "Last activity {t} ago".
    pub ago: String,
    /// Stale: "No activity for {t}".
    pub stale: String,
    /// Heard once on going stale, and added to the trace's name: "gone quiet".
    pub gone_quiet: String,
}

impl Default for AgentHeartbeatLabels {
    fn default() -> Self {
        Self {
            none: "No activity yet".to_owned(),
            now: "Last activity just now".to_owned(),
            ago: "Last activity {t} ago".to_owned(),
            stale: "No activity for {t}".to_owned(),
            gone_quiet: "gone quiet".to_owned(),
        }
    }
}

impl AgentHeartbeatLabels {
    setters!(none: String, now: String, ago: String, stale: String, gone_quiet: String);
}

/// The default quiet before stale: 10 s.
pub const HEARTBEAT_STALE_AFTER: Duration = Duration::from_secs(10);

/// What the heartbeat text shows.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct AgentHeartbeatProps {
    /// When the agent's last event came, on `gui::clock`; `None` before any.
    pub last_activity: Option<Duration>,
    /// Quiet before stale. 10 s by default.
    pub stale_after: Duration,
    /// Stops the tick for a finished run.
    pub frozen: bool,
    /// Every string.
    pub labels: AgentHeartbeatLabels,
}

impl Default for AgentHeartbeatProps {
    fn default() -> Self {
        Self {
            last_activity: None,
            stale_after: HEARTBEAT_STALE_AFTER,
            frozen: false,
            labels: AgentHeartbeatLabels::default(),
        }
    }
}

impl AgentHeartbeatProps {
    setters!(
        last_activity: Option<Duration>,
        stale_after: Duration,
        frozen: bool,
        labels: AgentHeartbeatLabels,
    );

    /// A heartbeat whose last event came at `at`.
    #[must_use]
    pub fn new(at: Option<Duration>) -> Self {
        Self {
            last_activity: at,
            ..Self::default()
        }
    }
}

/// The quiet as the heartbeat writes it: "6 s", "2 min 4 s", "1 h 3 min".
#[must_use]
pub fn format_quiet(d: Duration) -> String {
    let s = d.as_secs();
    if s < 60 {
        format!("{s} s")
    } else if s < 3_600 {
        match s % 60 {
            0 => format!("{} min", s / 60),
            r => format!("{} min {r} s", s / 60),
        }
    } else {
        format!("{} h {} min", s / 3_600, (s % 3_600) / 60)
    }
}

/// How often stale is checked: four times a second, once under reduced motion.
fn check_period() -> Duration {
    if motion::reduced() {
        Duration::from_secs(1)
    } else {
        Duration::from_millis(250)
    }
}

/// The time since the last event, as the heartbeat text says it; `stale` when quiet past the threshold.
fn heartbeat_words(p: &AgentHeartbeatProps, now: Duration) -> (String, bool) {
    let l = &p.labels;
    match p.last_activity {
        None => (l.none.clone(), false),
        Some(at) => {
            let quiet = now.saturating_sub(at);
            if quiet >= p.stale_after {
                (l.stale.replace("{t}", &format_quiet(quiet)), true)
            } else if quiet < Duration::from_secs(1) {
                (l.now.clone(), false)
            } else {
                (l.ago.replace("{t}", &format_quiet(quiet)), false)
            }
        }
    }
}

/// The heartbeat text showing `props` (a value, or a closure that reads the run).
#[must_use]
pub fn agent_heartbeat<M>(props: impl IntoValue<AgentHeartbeatProps, M>) -> ComponentElement {
    let props = props.into_value();
    once::component(move || {
        let c = use_chatcn();
        let data = Computed::new(move || crate::read(&props));
        let now = use_now(check_period(), move || !data.with(|p| p.frozen));
        let words = Computed::new(move || {
            let at = now.get();
            data.with(|p| heartbeat_words(p, at))
        });
        let stale = Computed::new(move || words.with(|w| w.1));
        div()
            .named("agent-heartbeat")
            .position(Position::Relative)
            .display(Display::Flex)
            .align_items(Align::Center)
            .gap(6.0)
            .text_size(12.0)
            .child(
                div()
                    .named("agent-heartbeat-stale")
                    .aria_hidden(true)
                    .display(move || if stale.get() { Display::Flex } else { Display::None })
                    .icon_size(13.0)
                    .text_color(move || c.get().status.amber.fg)
                    .child(icon(glyphs::hourglass())),
            )
            .child(
                text_bound(move || words.with(|w| w.0.clone()))
                    .named("agent-heartbeat-text")
                    .tabular_nums(true)
                    .text_color(move || if stale.get() { c.get().fg } else { c.get().fg_muted }),
            )
            .child(announcer("agent-heartbeat-live", move || {
                stale.get().then(|| data.with(|p| p.labels.gone_quiet.clone()))
            }))
    })
}

/// What an event was.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum HeartbeatKind {
    /// A token: a small blip.
    #[default]
    Token,
    /// A tool call: a tall blip.
    Tool,
    /// A log line.
    Log,
    /// An error: a red blip.
    Error,
}

/// One event on the trace.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct HeartbeatEvent {
    /// When, on `gui::clock`.
    pub at: Duration,
    /// What it was.
    pub kind: HeartbeatKind,
}

impl HeartbeatEvent {
    /// An event of `kind` at `at`.
    #[must_use]
    pub const fn new(at: Duration, kind: HeartbeatKind) -> Self {
        Self { at, kind }
    }

    /// A token at `at`.
    #[must_use]
    pub const fn token(at: Duration) -> Self {
        Self::new(at, HeartbeatKind::Token)
    }
}

/// What the trace shows.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct AgentHeartbeatTraceProps {
    /// Every event, oldest first.
    pub events: Vec<HeartbeatEvent>,
    /// Quiet before stale. 10 s by default.
    pub stale_after: Duration,
    /// How much history shows. 30 s by default.
    pub window: Duration,
    /// Stops the scroll for a finished run.
    pub frozen: bool,
    /// The agent, for the name: "Checkout fix".
    pub name: Option<String>,
    /// Added to the name when stale.
    pub gone_quiet: String,
}

impl Default for AgentHeartbeatTraceProps {
    fn default() -> Self {
        Self {
            events: Vec::new(),
            stale_after: HEARTBEAT_STALE_AFTER,
            window: Duration::from_secs(30),
            frozen: false,
            name: None,
            gone_quiet: "gone quiet".to_owned(),
        }
    }
}

impl AgentHeartbeatTraceProps {
    setters!(
        events: Vec<HeartbeatEvent>,
        stale_after: Duration,
        window: Duration,
        frozen: bool,
        name: Option<String>,
        gone_quiet: String,
    );

    /// A trace of `events`.
    #[must_use]
    pub fn new(events: Vec<HeartbeatEvent>) -> Self {
        Self {
            events,
            ..Self::default()
        }
    }

    /// Whether the agent has been quiet past the threshold at `now` (an agent with no events is not stale).
    #[must_use]
    pub fn is_stale(&self, now: Duration) -> bool {
        self.events
            .iter()
            .map(|e| e.at)
            .max()
            .is_some_and(|last| now.saturating_sub(last) >= self.stale_after)
    }
}

/// A blip's height and how far it sits from now, as a fraction of the window (0 is now).
fn blip_height(kind: HeartbeatKind) -> f32 {
    match kind {
        HeartbeatKind::Token => 5.0,
        HeartbeatKind::Log => 9.0,
        HeartbeatKind::Tool | HeartbeatKind::Error => 16.0,
    }
}

/// The trace showing `props` (a value, or a closure that reads the run).
#[must_use]
pub fn agent_heartbeat_trace<M>(props: impl IntoValue<AgentHeartbeatTraceProps, M>) -> ComponentElement {
    let props = props.into_value();
    once::component(move || {
        let c = use_chatcn();
        let data = Computed::new(move || crate::read(&props));
        let now = use_now(check_period(), move || !data.with(|p| p.frozen));
        let width = Signal::new(0.0_f32);
        let stale = Computed::new(move || {
            let at = now.get();
            data.with(|p| p.is_stale(at))
        });
        // The events inside the window, keyed by their place in the list (events only arrive at its end).
        let shown = move || {
            let at = now.get();
            data.with(|p| {
                p.events
                    .iter()
                    .enumerate()
                    .filter(|(_, e)| at.saturating_sub(e.at) <= p.window && e.at <= at)
                    .map(|(i, e)| (i, *e))
                    .collect::<Vec<_>>()
            })
        };
        let height = 24.0;
        div()
            .named("agent-heartbeat-trace")
            .role(Role::Image)
            .aria_label(move || {
                let name = data.with(|p| p.name.clone().unwrap_or_else(|| "Agent".to_owned()));
                Some(if stale.get() {
                    format!("{name} activity, {}", data.with(|p| p.gone_quiet.clone()))
                } else {
                    format!("{name} activity")
                })
            })
            .position(Position::Relative)
            .height(height)
            .flex_grow(1.0)
            .min_width(64.0)
            .overflow(Overflow::Hidden)
            .on_measured(move |gui::Placed { bounds: b, .. }| {
                if (b.width - width.get_untracked()).abs() > 0.5 {
                    width.set(b.width);
                }
            })
            .child(
                div()
                    .aria_hidden(true)
                    .position(Position::Absolute)
                    .left(0.0)
                    .right(2.0)
                    .top(height / 2.0)
                    .height(1.0)
                    .background(move || c.get().fg_muted),
            )
            .child(each(
                shown,
                |(i, _)| *i,
                move |row| {
                    let event = move || row.with_item(|(_, e)| *e);
                    // How far from now, as a share of the window.
                    let age = move || {
                        let at = now.get();
                        let window = data.with(|p| p.window).as_secs_f32().max(0.001);
                        (at.saturating_sub(event().at).as_secs_f32() / window).clamp(0.0, 1.0)
                    };
                    div()
                        .named("agent-heartbeat-blip")
                        .aria_hidden(true)
                        .position(Position::Absolute)
                        .left(0.0)
                        .width(1.5)
                        .height(move || blip_height(event().kind))
                        .top(move || (height - blip_height(event().kind)) / 2.0)
                        .radius(1.0)
                        .background(move || {
                            if event().kind == HeartbeatKind::Error {
                                c.get().status.red.fg
                            } else {
                                c.get().fg
                            }
                        })
                        .opacity(move || 1.0 - 0.75 * age())
                        .translate_x(move || Calc::px((1.0 - age()) * (width.get() - 3.0).max(0.0)))
                },
            ))
            .child(
                div()
                    .named("agent-heartbeat-head")
                    .aria_hidden(true)
                    .position(Position::Absolute)
                    .right(0.0)
                    .top(height / 2.0 - 8.0)
                    .width(2.0)
                    .height(16.0)
                    .radius(1.0)
                    .background(move || {
                        if stale.get() {
                            c.get().status.amber.fg
                        } else {
                            c.get().fg
                        }
                    }),
            )
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quiet_reads_in_seconds_then_minutes() {
        assert_eq!(format_quiet(Duration::from_secs(51)), "51 s");
        assert_eq!(format_quiet(Duration::from_secs(124)), "2 min 4 s");
        assert_eq!(format_quiet(Duration::from_secs(120)), "2 min");
        let p = AgentHeartbeatProps::new(Some(Duration::from_secs(10)));
        assert_eq!(heartbeat_words(&p, Duration::from_secs(16)).0, "Last activity 6 s ago");
        assert_eq!(
            heartbeat_words(&p, Duration::from_secs(61)),
            ("No activity for 51 s".to_owned(), true)
        );
        assert_eq!(
            heartbeat_words(&p, Duration::from_millis(10_400)).0,
            "Last activity just now"
        );
    }
}
