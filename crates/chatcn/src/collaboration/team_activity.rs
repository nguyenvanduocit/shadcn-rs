//! A team feed that holds new rows during reading.

use super::presence_stack::{CollabMember, action, avatar, column, muted, panel, rise, row, windowed_with};
use crate::read;
use gui::component::once::{component, use_model};
use gui::component::show;
use gui::list::ListState;
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Bind, Callback, Computed, Element, Role, Signal, Toggled, text_bound};
use std::collections::BTreeSet;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// The subject of a team event.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TeamActivityKind {
    /// A prompt changed or was used.
    #[default]
    Prompt,
    /// A run worked on a task.
    Run,
    /// Someone requested or gave approval.
    Approval,
    /// Someone commented.
    Comment,
    /// Responsibility moved.
    Handoff,
}
/// Feed filter.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TeamActivityFilter {
    /// Every event.
    #[default]
    All,
    /// Prompt events.
    Prompt,
    /// Run events.
    Run,
    /// Approval events.
    Approval,
}
impl TeamActivityFilter {
    fn includes(self, kind: TeamActivityKind) -> bool {
        match self {
            Self::All => true,
            Self::Prompt => kind == TeamActivityKind::Prompt,
            Self::Run => kind == TeamActivityKind::Run,
            Self::Approval => kind == TeamActivityKind::Approval,
        }
    }
}
/// Execution state of an event.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TeamActivityStatus {
    /// In flight.
    Running,
    /// Finished.
    Done,
    /// Failed.
    Failed,
    /// Needs a response.
    Waiting,
}
/// One team action.
#[derive(Clone, PartialEq)]
pub struct TeamActivityEvent {
    /// Stable id.
    pub id: String,
    /// Who acted.
    pub actor: CollabMember,
    /// Kind of activity.
    pub kind: TeamActivityKind,
    /// Localized verb.
    pub verb: String,
    /// Subject of the activity.
    pub object: String,
    /// Supplemental information.
    pub detail: Option<String>,
    /// Reported status.
    pub status: Option<TeamActivityStatus>,
    /// Who must respond.
    pub waiting_on: Option<String>,
    /// Event time.
    pub at: SystemTime,
    /// Open the event.
    pub on_select: Option<Callback<()>>,
}
impl Default for TeamActivityEvent {
    fn default() -> Self {
        Self {
            id: String::new(),
            actor: CollabMember::default(),
            kind: TeamActivityKind::Prompt,
            verb: String::new(),
            object: String::new(),
            detail: None,
            status: None,
            waiting_on: None,
            at: UNIX_EPOCH,
            on_select: None,
        }
    }
}
/// Localized day-heading formatter.
pub type ActivityDayLabel = gui::Derive<(SystemTime, SystemTime, String), String>;
/// Translatable wording.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TeamActivityLabels {
    /// Text for title.
    pub title: String,
    /// Text for all.
    pub all: String,
    /// Text for prompt.
    pub prompt: String,
    /// Text for run.
    pub run: String,
    /// Text for approval.
    pub approval: String,
    /// Text for new events.
    pub new_events: String,
    /// Text for empty.
    pub empty: String,
    /// Text for filtered empty.
    pub filtered_empty: String,
    /// Text for retry.
    pub retry: String,
    /// Text for today.
    pub today: String,
    /// Text for yesterday.
    pub yesterday: String,
    /// Text for running.
    pub running: String,
    /// Text for done.
    pub done: String,
    /// Text for failed.
    pub failed: String,
    /// Text for waiting.
    pub waiting: String,
    /// Text for waiting on.
    pub waiting_on: String,
    /// Text for agent.
    pub agent: String,
}
impl Default for TeamActivityLabels {
    fn default() -> Self {
        Self {
            title: "Team activity".into(),
            all: "All".into(),
            prompt: "Prompts".into(),
            run: "Runs".into(),
            approval: "Approvals".into(),
            new_events: "new events".into(),
            empty: "No activity yet".into(),
            filtered_empty: "No matching activity".into(),
            retry: "Retry".into(),
            today: "Today".into(),
            yesterday: "Yesterday".into(),
            running: "Running".into(),
            done: "Done".into(),
            failed: "Failed".into(),
            waiting: "Waiting".into(),
            waiting_on: "Waiting on".into(),
            agent: "agent".into(),
        }
    }
}
/// Configures TeamActivity.
#[derive(Clone, PartialEq)]
#[non_exhaustive]
pub struct TeamActivityProps {
    /// The events setting.
    pub events: Vec<TeamActivityEvent>,
    /// The filter setting.
    pub filter: Bind<TeamActivityFilter>,
    /// The filters setting.
    pub filters: bool,
    /// The now setting.
    pub now: Option<SystemTime>,
    /// The locale setting.
    pub locale: String,
    /// The max height setting.
    pub max_height: f32,
    /// The loading setting.
    pub loading: bool,
    /// The error setting.
    pub error: Option<String>,
    /// The on retry setting.
    pub on_retry: Option<Callback<()>>,
    /// The day label setting.
    pub day_label: Option<ActivityDayLabel>,
    /// Localized wording.
    pub labels: TeamActivityLabels,
}
impl Default for TeamActivityProps {
    fn default() -> Self {
        Self {
            events: Default::default(),
            filter: Default::default(),
            filters: true,
            now: Default::default(),
            locale: "en".into(),
            max_height: 420.0,
            loading: Default::default(),
            error: Default::default(),
            on_retry: Default::default(),
            day_label: Default::default(),
            labels: TeamActivityLabels::default(),
        }
    }
}
impl TeamActivityProps {
    setters!(events: Vec<TeamActivityEvent>, filter: Bind<TeamActivityFilter>, filters: bool, now: Option<SystemTime>, locale: String, max_height: f32, loading: bool, error: Option<String>, on_retry: Option<Callback<()>>, day_label: Option<ActivityDayLabel>, labels: TeamActivityLabels);
}

impl TeamActivityProps {
    /// Set the initial filter.
    pub fn default_filter(self, filter: TeamActivityFilter) -> Self {
        self.filter(Bind::default_value(filter))
    }
}

fn day(at: SystemTime) -> i64 {
    match at.duration_since(UNIX_EPOCH) {
        Ok(delta) => i64::try_from(delta.as_secs() / 86_400).unwrap_or(i64::MAX),
        Err(error) => {
            let delta = error.duration();
            let whole = delta.as_secs() / 86_400;
            let extra = u64::from(delta.as_secs() % 86_400 != 0 || delta.subsec_nanos() != 0);
            i64::try_from(whole.saturating_add(extra))
                .unwrap_or(i64::MAX)
                .saturating_neg()
        }
    }
}

fn date_label(at: SystemTime, now: SystemTime, props: &TeamActivityProps) -> String {
    if let Some(format) = &props.day_label {
        return format.call((at, now, props.locale.clone()));
    }
    let date = day(at);
    let today = day(now);
    if date == today {
        props.labels.today.clone()
    } else if date == today.saturating_sub(1) {
        props.labels.yesterday.clone()
    } else {
        date_from_days(date)
    }
}

fn date_from_days(days: i64) -> String {
    let (year, m, d) = crate::composer::zone::civil(days);
    format!("{year:04}-{m:02}-{d:02}")
}

fn time_of_day(at: SystemTime, locale: &str) -> String {
    let seconds = crate::composer::zone::seconds_of(at).rem_euclid(86_400);
    let hour = seconds / 3600;
    let minute = seconds % 3600 / 60;
    if locale == "en" || locale.eq_ignore_ascii_case("en-US") {
        let half = hour % 12;
        let hour12 = if half == 0 { 12 } else { half };
        let meridiem = if hour < 12 { "AM" } else { "PM" };
        format!("{hour12}:{minute:02} {meridiem}")
    } else {
        format!("{hour:02}:{minute:02}")
    }
}

#[derive(Clone, Default, PartialEq)]
struct FeedRow {
    event: TeamActivityEvent,
    header: bool,
}

/// Show team events, retaining newly added rows while the reader is away from the top.
pub fn team_activity<M>(props: impl IntoValue<TeamActivityProps, M>) -> Element {
    let props = props.into_value();
    component(move || {
        let initial = gui::untrack(|| read(&props));
        let latest = crate::agents::parts::Latest::new(props.clone());
        let data = Computed::new(move || read(&props));
        let filter = use_model(initial.filter);
        let hovering = Signal::new(false);
        let held = Signal::new(BTreeSet::<String>::new());
        let list = ListState::new(52.0);
        let at_top = move || {
            let a = list.anchor();
            a.row == 0 && a.offset <= 0.0
        };
        let _incoming = gui::watch(
            move || data.with(|p| p.events.iter().map(|e| e.id.clone()).collect::<BTreeSet<_>>()),
            move |new, old| {
                if hovering.get_untracked() || !at_top() {
                    held.update(|held| {
                        held.retain(|id| new.contains(id));
                        held.extend(new.difference(old).cloned());
                    });
                }
            },
        );
        let _release = gui::watch(
            move || (at_top(), hovering.get()),
            move |&(top, hover), &(was_top, _)| {
                if top && (!hover || !was_top) {
                    held.set(BTreeSet::new());
                }
            },
        );
        let tick = crate::agents::parts::use_now(Duration::from_secs(1), move || data.with(|p| p.now.is_none()));
        let now = move || {
            tick.get();
            gui::clock::wall_time()
        };
        let rows = Computed::new(move || {
            data.with(|p| {
                let filter = filter.get().unwrap_or_default();
                let mut seen = BTreeSet::new();
                let mut output: Vec<_> = p
                    .events
                    .iter()
                    .rev()
                    .filter(|event| {
                        filter.includes(event.kind)
                            && !held.with(|h| h.contains(&event.id))
                            && seen.insert(event.id.as_str())
                    })
                    .map(|event| FeedRow {
                        event: event.clone(),
                        header: false,
                    })
                    .collect();
                output.reverse();
                let mut last = output.first().map(|row| day(row.event.at));
                for row in &mut output {
                    let date = day(row.event.at);
                    row.header = last != Some(date);
                    last = Some(date);
                }
                output
            })
        });
        let c = crate::use_chatcn();
        panel()
            .named("team-activity")
            .child(text_bound(move || data.with(|p| p.labels.title.clone())).font_weight(600))
            .child(show(
                move || data.with(|p| p.filters),
                move || {
                    row(5.0).children(
                        [
                            TeamActivityFilter::All,
                            TeamActivityFilter::Prompt,
                            TeamActivityFilter::Run,
                            TeamActivityFilter::Approval,
                        ]
                        .map(|choice| {
                            gui::div()
                                .named("team-activity-filter")
                                .focusable()
                                .role(Role::Button)
                                .padding(5.0)
                                .radius(move || c.get().radius.sm)
                                .background(move || {
                                    (filter.get().unwrap_or_default() == choice).then(|| c.get().fill_active)
                                })
                                .aria_pressed(move || {
                                    Some(if filter.get().unwrap_or_default() == choice {
                                        Toggled::True
                                    } else {
                                        Toggled::False
                                    })
                                })
                                .on_click(move |_| {
                                    filter.set(choice);
                                    list.scroll_to_row(0);
                                })
                                .child(text_bound(move || {
                                    data.with(|p| match choice {
                                        TeamActivityFilter::All => p.labels.all.clone(),
                                        TeamActivityFilter::Prompt => p.labels.prompt.clone(),
                                        TeamActivityFilter::Run => p.labels.run.clone(),
                                        TeamActivityFilter::Approval => p.labels.approval.clone(),
                                    })
                                }))
                        }),
                    )
                },
            ))
            .child(show(
                move || !held.with(BTreeSet::is_empty),
                move || {
                    row(4.0).role(Role::Status).animation(rise(0.2, -4.0)).child(action(
                        "team-activity-new",
                        move || {
                            format!(
                                "{} {}",
                                held.with(BTreeSet::len),
                                data.with(|p| p.labels.new_events.clone())
                            )
                        },
                        || false,
                        move || {
                            held.set(BTreeSet::new());
                            list.scroll_to_row(0);
                        },
                    ))
                },
            ))
            .child(show(move || data.with(|p| p.loading), || shadcn::spinner().size(18.0)))
            .child(show(
                move || data.with(|p| p.error.is_some()),
                move || {
                    row(8.0)
                        .role(Role::Alert)
                        .child(muted(move || data.with(|p| p.error.clone().unwrap_or_default())))
                        .child(show(
                            move || data.with(|p| p.on_retry.is_some()),
                            move || {
                                action(
                                    "team-activity-retry",
                                    move || data.with(|p| p.labels.retry.clone()),
                                    || false,
                                    move || {
                                        if let Some(retry) = latest.now(|p| p.on_retry.clone()) {
                                            retry.call(());
                                        }
                                    },
                                )
                            },
                        ))
                },
            ))
            .child(show(
                move || data.with(|p| !p.loading && p.error.is_none()),
                move || {
                    column(0.0)
                        .on_hover(move |on| hovering.set(on))
                        .child(show(
                            move || rows.with(|r| !r.is_empty()),
                            move || {
                                row(0.0)
                                    .named("team-activity-current-day")
                                    .padding_y(4.0)
                                    .background(move || c.get().card)
                                    .child(
                                        muted(move || {
                                            let entry = usize::try_from(list.anchor().row).unwrap_or(usize::MAX);
                                            rows.with(|items| {
                                                items.get(entry).or_else(|| items.first()).map_or_else(
                                                    String::new,
                                                    |row| {
                                                        data.with(|p| {
                                                            date_label(row.event.at, p.now.unwrap_or_else(now), p)
                                                        })
                                                    },
                                                )
                                            })
                                        })
                                        .font_weight(600),
                                    )
                            },
                        ))
                        .child(show(
                            move || rows.with(Vec::is_empty),
                            move || {
                                muted(move || {
                                    data.with(|p| {
                                        if p.events.is_empty() {
                                            p.labels.empty.clone()
                                        } else {
                                            p.labels.filtered_empty.clone()
                                        }
                                    })
                                })
                            },
                        ))
                        .child(windowed_with(
                            &list,
                            rows,
                            |r| &r.event.id,
                            initial.max_height,
                            move |entry| {
                                let words = move || {
                                    entry.with(|entry| {
                                        data.with(|p| {
                                            let e = &entry.event;
                                            let icon = match e.kind {
                                                TeamActivityKind::Prompt => "▤",
                                                TeamActivityKind::Run => "▷",
                                                TeamActivityKind::Approval => "◇",
                                                TeamActivityKind::Comment => "▢",
                                                TeamActivityKind::Handoff => "↳",
                                            };
                                            format!(
                                                "{}{} {} {icon} {}",
                                                e.actor.name,
                                                if e.actor.agent {
                                                    format!(" · {}", p.labels.agent)
                                                } else {
                                                    String::new()
                                                },
                                                e.verb,
                                                e.object
                                            )
                                        })
                                    })
                                };
                                let selectable = move || entry.with(|e| e.event.on_select.is_some());
                                column(3.0)
                                    .padding_y(4.0)
                                    .animation(rise(0.2, -4.0))
                                    .child(show(
                                        move || entry.with(|e| e.header),
                                        move || {
                                            muted(move || {
                                                entry.with(|e| {
                                                    data.with(|p| date_label(e.event.at, p.now.unwrap_or_else(now), p))
                                                })
                                            })
                                            .font_weight(600)
                                        },
                                    ))
                                    .child(
                                        row(6.0)
                                            .child(avatar(move || entry.with(|e| e.event.actor.clone()), 22.0))
                                            .child(show(move || !selectable(), move || text_bound(words)))
                                            .child(show(selectable, move || {
                                                action(
                                                    "team-activity-event",
                                                    words,
                                                    || false,
                                                    move || {
                                                        let id = entry.with_untracked(|e| e.event.id.clone());
                                                        if let Some(cb) = latest.now(|p| {
                                                            p.events
                                                                .iter()
                                                                .rev()
                                                                .find(|event| event.id == id)
                                                                .and_then(|event| event.on_select.clone())
                                                        }) {
                                                            cb.call(());
                                                        }
                                                    },
                                                )
                                            }))
                                            .child(gui::div().flex_grow(1.0))
                                            .child(
                                                muted(move || {
                                                    entry
                                                        .with(|row| data.with(|p| time_of_day(row.event.at, &p.locale)))
                                                })
                                                .nowrap(true),
                                            ),
                                    )
                                    .child(
                                        row(5.0)
                                            .child(show(
                                                move || {
                                                    entry.with(|r| r.event.status == Some(TeamActivityStatus::Running))
                                                },
                                                move || {
                                                    shadcn::spinner()
                                                        .size(12.0)
                                                        .text_color(move || c.get().status.blue.fg)
                                                },
                                            ))
                                            .child(
                                                muted(move || {
                                                    entry.with(|entry| {
                                                        data.with(|p| {
                                                            let e = &entry.event;
                                                            let status = match e.status {
                                                                Some(TeamActivityStatus::Running) => &p.labels.running,
                                                                Some(TeamActivityStatus::Done) => &p.labels.done,
                                                                Some(TeamActivityStatus::Failed) => &p.labels.failed,
                                                                Some(TeamActivityStatus::Waiting) => &p.labels.waiting,
                                                                None => return e.detail.clone().unwrap_or_default(),
                                                            };
                                                            let who =
                                                                e.waiting_on.as_ref().map_or(String::new(), |who| {
                                                                    format!(" · {} {who}", p.labels.waiting_on)
                                                                });
                                                            let detail = e
                                                                .detail
                                                                .as_ref()
                                                                .map_or(String::new(), |d| format!(" · {d}"));
                                                            format!("{status}{who}{detail}")
                                                        })
                                                    })
                                                })
                                                .text_color(
                                                    move || {
                                                        entry.with(|r| match r.event.status {
                                                            Some(TeamActivityStatus::Failed) => c.get().status.red.fg,
                                                            Some(TeamActivityStatus::Waiting) => {
                                                                c.get().status.amber.fg
                                                            }
                                                            Some(TeamActivityStatus::Running) => c.get().status.blue.fg,
                                                            _ => c.get().fg_muted,
                                                        })
                                                    },
                                                ),
                                            ),
                                    )
                            },
                        ))
                },
            ))
    })
    .into_element()
}
