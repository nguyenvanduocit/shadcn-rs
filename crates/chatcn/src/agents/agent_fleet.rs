//! Agent fleet: every agent at work, one card each. Agents waiting on a person sort first, then errors, then work in
//! flight, then the queued and the finished. A card shows its task, where it runs, its branch, its last action, a
//! heartbeat and its usage; a waiting card gets an amber edge as well as its badge. A filter by environment appears
//! once agents run in more than one. With `on_open` each card is a button named by its text.
//!
//! The badges in the grid do not announce; the summary line ("2 working, 1 needs you, 1 failed") is the one polite
//! live region.

use std::time::Duration;

use gui::component::{dynamic_view, each, once, show};
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Callback, ComponentElement, Computed, Icon, Live, NamedKey, Role, Signal, Toggled, div, icon, text_bound};

use crate::agents::glyphs;
use crate::agents::parts::{Latest, use_now};
use crate::agents::session_state_badge::{SessionState, state_glyph};
use crate::agents::{HEARTBEAT_STALE_AFTER, format_quiet, format_span, format_tokens_compact};
use crate::theme::{ChatcnHandle, use_chatcn};

/// Where an agent runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
pub enum FleetEnvironment {
    /// This machine.
    #[default]
    Local,
    /// A worktree of this repository.
    Worktree,
    /// A cloud sandbox.
    Cloud,
    /// A remote machine.
    Remote,
}

impl FleetEnvironment {
    /// Every environment, in filter order.
    pub const ALL: [Self; 4] = [Self::Local, Self::Worktree, Self::Cloud, Self::Remote];

    /// Its word.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Local => "Local",
            Self::Worktree => "Worktree",
            Self::Cloud => "Cloud",
            Self::Remote => "Remote",
        }
    }

    fn glyph(self) -> Icon {
        match self {
            Self::Local => glyphs::laptop(),
            Self::Worktree => Icon::FolderCode,
            Self::Cloud => Icon::Cloud,
            Self::Remote => glyphs::server(),
        }
    }
}

/// What an agent has spent.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct FleetUsage {
    /// Tokens.
    pub tokens: u64,
    /// Cost in cents.
    pub cents: u64,
}

impl FleetUsage {
    /// `tokens` for `cents`.
    #[must_use]
    pub const fn new(tokens: u64, cents: u64) -> Self {
        Self { tokens, cents }
    }

    /// "18k tokens, $0.12".
    #[must_use]
    pub fn words(self) -> String {
        format!(
            "{} tokens, ${}.{:02}",
            format_tokens_compact(self.tokens).to_lowercase(),
            self.cents / 100,
            self.cents % 100
        )
    }
}

/// One agent of the fleet.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct FleetAgent {
    /// Its id, sent to `on_open`.
    pub id: String,
    /// Its name.
    pub name: String,
    /// Its task.
    pub task: String,
    /// Where it runs.
    pub environment: FleetEnvironment,
    /// Which one: "eu-west", "build-03".
    pub place: Option<String>,
    /// Its branch.
    pub branch: Option<String>,
    /// Its state.
    pub state: SessionState,
    /// What it did last: "Asked: include the billing changes?".
    pub last_action: Option<String>,
    /// When it last did anything, on the clock `now` is on.
    pub last_activity: Option<Duration>,
    /// What it has spent.
    pub usage: Option<FleetUsage>,
}

impl FleetAgent {
    /// Agent `id` named `name` doing `task` in `state`.
    #[must_use]
    pub fn new(id: impl Into<String>, name: impl Into<String>, task: impl Into<String>, state: SessionState) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            task: task.into(),
            environment: FleetEnvironment::Local,
            place: None,
            branch: None,
            state,
            last_action: None,
            last_activity: None,
            usage: None,
        }
    }

    setters!(
        environment: FleetEnvironment,
        place: Option<String>,
        branch: Option<String>,
        last_action: Option<String>,
        last_activity: Option<Duration>,
        usage: Option<FleetUsage>,
    );

    /// Its place in the grid: waiting, error, working, gone quiet, queued, finished.
    const fn rank(&self) -> u8 {
        match self.state {
            SessionState::AwaitingInput => 0,
            SessionState::Error => 1,
            SessionState::Active => 2,
            SessionState::Stale => 3,
            SessionState::Pending => 4,
            SessionState::Complete => 5,
        }
    }

    /// "Cloud: eu-west".
    fn where_words(&self) -> String {
        match &self.place {
            Some(p) => format!("{}: {p}", self.environment.label()),
            None => self.environment.label().to_owned(),
        }
    }
}

/// What an agent fleet shows.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct AgentFleetProps {
    /// The agents.
    pub agents: Vec<FleetAgent>,
    /// Makes each card a button: `f(id)`.
    pub on_open: Option<Callback<String>>,
    /// How long a working agent may be quiet before its heartbeat warns. Default 10 s.
    pub stale_after: Duration,
    /// Now, on the agents' clock; `None` is gui's clock, read each second.
    pub now: Option<Duration>,
}

impl AgentFleetProps {
    /// A fleet of `agents`.
    #[must_use]
    pub fn new(agents: Vec<FleetAgent>) -> Self {
        Self {
            agents,
            on_open: None,
            stale_after: HEARTBEAT_STALE_AFTER,
            now: None,
        }
    }

    setters!(stale_after: Duration, now: Option<Duration>);

    /// Set [`on_open`](Self::on_open): `f(id)`.
    #[must_use]
    pub fn on_open(mut self, f: impl Fn(String) + 'static) -> Self {
        self.on_open = Some(Callback::new(f));
        self
    }

    /// "2 working, 1 needs you, 1 failed": what needs attention first, then the rest in flight.
    #[must_use]
    pub fn summary(&self) -> String {
        let n = |s: SessionState| self.agents.iter().filter(|a| a.state == s).count();
        let parts: Vec<String> = [
            (n(SessionState::Active), "working", "working"),
            (n(SessionState::AwaitingInput), "needs you", "need you"),
            (n(SessionState::Error), "failed", "failed"),
        ]
        .into_iter()
        .filter(|(k, _, _)| *k > 0)
        .map(|(k, one, many)| format!("{k} {}", if k == 1 { one } else { many }))
        .collect();
        if parts.is_empty() {
            if self.agents.is_empty() {
                "No agents running.".to_owned()
            } else {
                "Nothing in flight.".to_owned()
            }
        } else {
            parts.join(", ")
        }
    }
}

/// An agent fleet showing `props` (a value, or a closure).
#[must_use]
pub fn agent_fleet<M>(props: impl IntoValue<AgentFleetProps, M>) -> ComponentElement {
    let props = props.into_value();
    once::component(move || {
        let c = use_chatcn();
        let latest = Latest::new(props.clone());
        let data = Computed::new(move || crate::read(&props));
        let ticking = use_now(Duration::from_secs(1), move || {
            data.with(|p| p.now.is_none() && p.agents.iter().any(|a| a.state == SessionState::Active))
        });
        let now = Computed::new(move || data.with(|p| p.now).unwrap_or_else(|| ticking.get()));
        let filter: Signal<Option<FleetEnvironment>> = Signal::new(None);
        // Equal columns, as many as fit at the card's least width.
        let columns = Signal::new(1usize);
        let envs = Computed::new(move || {
            data.with(|p| {
                FleetEnvironment::ALL
                    .into_iter()
                    .filter(|e| p.agents.iter().any(|a| a.environment == *e))
                    .collect::<Vec<_>>()
            })
        });
        // A filter on an environment no agent is in any more (or with one environment left) goes back to All.
        gui::watch(
            move || envs.get(),
            move |now, _| {
                if filter
                    .get_untracked()
                    .is_some_and(|f| now.len() < 2 || !now.contains(&f))
                {
                    filter.set(None);
                }
            },
        );
        let shown = move || {
            let f = filter.get();
            let mut v: Vec<FleetAgent> = data.with(|p| {
                p.agents
                    .iter()
                    .filter(|a| f.is_none_or(|f| a.environment == f))
                    .cloned()
                    .collect()
            });
            v.sort_by_key(FleetAgent::rank);
            v
        };
        div()
            .named("agent-fleet")
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .gap(16.0)
            .child(
                div()
                    .display(Display::Flex)
                    .align_items(Align::End)
                    .justify_content(Justify::Between)
                    .gap(12.0)
                    .child(
                        div()
                            .display(Display::Flex)
                            .flex_direction(FlexDirection::Column)
                            .gap(4.0)
                            .child(
                                div()
                                    .display(Display::Flex)
                                    .align_items(Align::Baseline)
                                    .gap(8.0)
                                    .child(
                                        text_bound(|| "Agents".to_owned())
                                            .text_size(14.0)
                                            .font_weight(600)
                                            .text_color(move || c.get().fg),
                                    )
                                    .child(
                                        text_bound(move || data.with(|p| p.agents.len()).to_string())
                                            .named("agent-fleet-total")
                                            .text_size(13.0)
                                            .text_color(move || c.get().fg_subtle),
                                    ),
                            )
                            .child(
                                text_bound(move || data.with(AgentFleetProps::summary))
                                    .named("agent-fleet-summary")
                                    .role(Role::Status)
                                    .aria_live(Live::Polite)
                                    .text_size(13.0)
                                    .text_color(move || c.get().fg_muted),
                            ),
                    )
                    .child(show(
                        move || envs.with(|e| e.len() > 1),
                        move || env_filter(c, envs, filter),
                    )),
            )
            .child(show(
                move || data.with(|p| p.agents.is_empty()),
                move || {
                    text_bound(|| "No agents yet. Start one and it shows up here.".to_owned())
                        .named("agent-fleet-empty")
                        .padding_y(24.0)
                        .text_size(13.0)
                        .text_color(move || c.get().fg_subtle)
                },
            ))
            .child(
                div()
                    .named("agent-fleet-grid")
                    .role(Role::List)
                    .aria_label("Agents")
                    .display(Display::Grid)
                    .grid_columns(move || gui::Tracks::repeat(columns.get(), gui::Track::Fr(1.0)))
                    .gap(CARD_GAP)
                    .on_measured(move |gui::Placed { bounds: r, .. }| {
                        let n = columns_that_fit(r.width);
                        if gui::untrack(|| columns.get()) != n {
                            columns.set(n);
                        }
                    })
                    .child(each(
                        shown,
                        |a: &FleetAgent| a.id.clone(),
                        move |row| fleet_card(c, latest, data, now, row),
                    )),
            )
    })
}

/// The gap between cards.
const CARD_GAP: f32 = 10.0;
/// A card's least width.
const CARD_MIN: f32 = 240.0;
/// The most columns the grid makes.
const MOST_COLUMNS: usize = 8;

/// How many equal columns of at least [`CARD_MIN`] fit in `width`, at least one.
fn columns_that_fit(width: f32) -> usize {
    let mut n = 1usize;
    let mut need = CARD_MIN.mul_add(2.0, CARD_GAP);
    while n < MOST_COLUMNS && need <= width {
        n = n.saturating_add(1);
        need += CARD_MIN + CARD_GAP;
    }
    n
}

/// All, then one button per environment present.
fn env_filter(
    c: ChatcnHandle,
    envs: Computed<Vec<FleetEnvironment>>,
    filter: Signal<Option<FleetEnvironment>>,
) -> gui::Div {
    let choice = move |label: String, to: Option<FleetEnvironment>| {
        let on = move || filter.get() == to;
        let i = Interaction::new();
        div()
            .named("agent-fleet-filter")
            .role(Role::Button)
            .focusable()
            .interaction(i)
            .aria_pressed(move || Some(Toggled::from(on())))
            .padding_x(10.0)
            .padding_y(4.0)
            .radius(move || c.get().radius.md)
            .text_size(12.0)
            .font_weight(500)
            .cursor(Cursor::Pointer)
            .background(move || on().then(|| c.get().bg))
            .text_color(move || if on() { c.get().fg } else { c.get().fg_muted })
            .ring(move || i.focus_visible().then(|| gui::Ring::new(2.0, c.get().accent)))
            .on_click(move |_| filter.set(to))
            .on_key_down(move |ev| {
                let hit = ev.is(NamedKey::Enter) || ev.is(NamedKey::Space);
                if hit {
                    filter.set(to);
                }
                hit
            })
            .child(text_bound(move || label.clone()))
    };
    div()
        .named("agent-fleet-filters")
        .role(Role::Group)
        .aria_label("Environment")
        .display(Display::Flex)
        .gap(2.0)
        .padding(3.0)
        .radius(move || c.get().radius.lg)
        .background(move || c.get().fill)
        .child(choice("All".to_owned(), None))
        .child(each(
            move || envs.get(),
            |e: &FleetEnvironment| *e,
            move |row| choice(row.item_untracked().label().to_owned(), Some(row.key())),
        ))
}

/// One agent's card.
fn fleet_card(
    c: ChatcnHandle,
    latest: Latest<AgentFleetProps>,
    data: Computed<AgentFleetProps>,
    now: Computed<Duration>,
    row: gui::component::Row<FleetAgent, String>,
) -> gui::Div {
    let state = move || row.with_item(|a| a.state);
    let opens = move || data.with(|p| p.on_open.is_some());
    let quiet = move || row.with_item(|a| a.last_activity.map(|t| now.get().saturating_sub(t)));
    let stale = move || state() == SessionState::Active && quiet().is_some_and(|q| q >= data.with(|p| p.stale_after));
    let pulse = move || match state() {
        SessionState::AwaitingInput => format!("Waiting on you for {}", format_span(quiet().unwrap_or_default())),
        SessionState::Error => "Stopped".to_owned(),
        SessionState::Complete => "Finished".to_owned(),
        SessionState::Pending => "No activity yet".to_owned(),
        SessionState::Active | SessionState::Stale => match quiet() {
            Some(q) if stale() => format!("No activity for {}", format_quiet(q)),
            Some(q) => format!("Last activity {} ago", format_quiet(q)),
            None => "No activity yet".to_owned(),
        },
    };
    let usage = move || row.with_item(|a| a.usage.map_or_else(|| "None yet".to_owned(), FleetUsage::words));
    let open = move || {
        if let Some(f) = latest.now(|p| p.on_open.clone()) {
            let _ = f.call(row.key());
        }
    };
    let i = Interaction::new();
    div()
        .named("agent-fleet-card")
        .role(Role::ListItem)
        .min_width(0.0)
        .display(Display::Flex)
        .child(
            div()
                .named("agent-fleet-face")
                .role(move || if opens() { Role::Button } else { Role::Group })
                .focusable()
                .tab_stop(opens)
                .interaction(i)
                .aria_label(move || {
                    Some(row.with_item(|a| {
                        let mut words = vec![
                            a.name.clone(),
                            a.state.label().to_owned(),
                            a.task.clone(),
                            a.where_words(),
                        ];
                        words.extend(a.branch.clone());
                        words.extend(a.last_action.clone());
                        words.push(pulse());
                        words.push(usage());
                        words.join(", ")
                    }))
                })
                .flex_grow(1.0)
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .gap(10.0)
                .padding(14.0)
                .radius(move || c.get().radius.xl)
                .border(1.0)
                .border_color(move || {
                    if state() == SessionState::AwaitingInput {
                        c.get().status.amber.fg
                    } else {
                        c.get().border
                    }
                })
                .background(move || {
                    if i.hovered() && opens() {
                        c.get().fill
                    } else {
                        c.get().card
                    }
                })
                .cursor(move || if opens() { Cursor::Pointer } else { Cursor::Default })
                .ring(move || i.focus_visible().then(|| gui::Ring::new(2.0, c.get().accent)))
                .on_click(move |_| open())
                .on_key_down(move |ev| {
                    let hit = gui::untrack(opens) && (ev.is(NamedKey::Enter) || ev.is(NamedKey::Space));
                    if hit {
                        open();
                    }
                    hit
                })
                .child(
                    div()
                        .display(Display::Flex)
                        .align_items(Align::Center)
                        .justify_content(Justify::Between)
                        .gap(8.0)
                        .child(
                            text_bound(move || row.with_item(|a| a.name.clone()))
                                .text_size(14.0)
                                .font_weight(600)
                                .truncate(true)
                                .text_color(move || c.get().fg),
                        )
                        .child(
                            div()
                                .named("agent-fleet-badge")
                                .aria_hidden(true)
                                .display(Display::Flex)
                                .align_items(Align::Center)
                                .gap(6.0)
                                .padding_x(8.0)
                                .padding_y(2.0)
                                .radius(999.0)
                                .background(move || c.get().fill)
                                .child(state_glyph(c, "agent-fleet-glyph", state, 13.0))
                                .child(
                                    text_bound(move || state().label().to_owned())
                                        .named("agent-fleet-state")
                                        .text_size(12.0)
                                        .font_weight(600)
                                        .text_color(move || {
                                            if state() == SessionState::Error {
                                                state().tint(c)
                                            } else {
                                                c.get().fg
                                            }
                                        }),
                                ),
                        ),
                )
                .child(
                    text_bound(move || row.with_item(|a| a.task.clone()))
                        .text_size(13.0)
                        .line_height(gui::LineHeight::Px(20.0))
                        .text_color(move || c.get().fg),
                )
                .child(
                    div()
                        .display(Display::Flex)
                        .align_items(Align::Center)
                        .flex_wrap(true)
                        .gap(12.0)
                        .icon_size(13.0)
                        .text_size(12.0)
                        .text_color(move || c.get().fg_muted)
                        .child(
                            div()
                                .display(Display::Flex)
                                .align_items(Align::Center)
                                .gap(6.0)
                                .child(dynamic_view(
                                    move || row.with_item(|a| a.environment),
                                    |e: &FleetEnvironment| icon(e.glyph()),
                                ))
                                .child(text_bound(move || row.with_item(FleetAgent::where_words))),
                        )
                        .child(show(
                            move || row.with_item(|a| a.branch.is_some()),
                            move || {
                                div()
                                    .display(Display::Flex)
                                    .align_items(Align::Center)
                                    .gap(6.0)
                                    .child(icon(Icon::GitBranch))
                                    .child(
                                        text_bound(move || row.with_item(|a| a.branch.clone().unwrap_or_default()))
                                            .named("agent-fleet-branch")
                                            .font_family(move || c.mono()),
                                    )
                            },
                        )),
                )
                .child(
                    div()
                        .display(Display::Flex)
                        .flex_direction(FlexDirection::Column)
                        .gap(4.0)
                        .margin_top(Length::Auto)
                        .padding_top(10.0)
                        .border_top(1.0)
                        .border_color(move || c.get().border)
                        .text_size(12.0)
                        .child(show(
                            move || row.with_item(|a| a.last_action.is_some()),
                            move || {
                                text_bound(move || row.with_item(|a| a.last_action.clone().unwrap_or_default()))
                                    .named("agent-fleet-action")
                                    .truncate(true)
                                    .text_color(move || c.get().fg_muted)
                            },
                        ))
                        .child(
                            div()
                                .display(Display::Flex)
                                .align_items(Align::Center)
                                .gap(6.0)
                                .child(show(stale, move || {
                                    div()
                                        .named("agent-fleet-stale")
                                        .aria_hidden(true)
                                        .icon_size(13.0)
                                        .text_color(move || c.get().status.amber.fg)
                                        .child(icon(glyphs::hourglass()))
                                }))
                                .child(text_bound(pulse).named("agent-fleet-pulse").flex_grow(1.0).text_color(
                                    move || {
                                        if state() == SessionState::AwaitingInput || stale() {
                                            c.get().fg
                                        } else {
                                            c.get().fg_muted
                                        }
                                    },
                                ))
                                .child(
                                    text_bound(usage)
                                        .named("agent-fleet-usage")
                                        .tabular_nums(true)
                                        .text_color(move || c.get().fg_muted),
                                ),
                        ),
                ),
        )
}
