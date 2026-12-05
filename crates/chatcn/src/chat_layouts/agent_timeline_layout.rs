//! Agent timeline layout: a long running agent's thread as a timeline. Each step sits on a rail with its time and a
//! mark for its kind (an update, a tool, a wait for someone, a human reply, a milestone, an error) in the kit's
//! status colours, always with an icon and words. When more than `gap` passes between two steps the rail turns
//! dashed and says how long ("3 h later"); a new day gets a label. While the run works, the latest step shows as in
//! progress and the header counts how long it has run. Waits carry their actions inline (Approve). The composer
//! always sends, so a steer never stops the run; Stop is its own button in the header.
//!
//! The timeline is an ordered list whose steps name their full date. A new step rises in at the bottom, and the
//! list stays at the latest step unless the reader scrolled up; under reduced motion steps appear in place.

use std::rc::Rc;
use std::time::{Duration, SystemTime};

use gui::component::{each, once, show};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Callback, Element, Icon, Role, Signal, TextField, div, icon, text, text_bound};
use shadcn::{
    ButtonSize, ButtonVariant, MessageScrollerDefaultScrollPosition, MessageScrollerProps, button, message_scroller,
    message_scroller_provider,
};

use super::core::{Chat, ComposerParts, Sender, call, chat_setters, composer};
use super::glyphs;
use crate::composer::{PromptInputVariant, ScheduleZone};
use crate::hooks::elapsed::use_elapsed;
use crate::stream::StreamStatus;
use crate::theme::{ChatcnHandle, use_chatcn};

/// What a step is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum TimelineKind {
    /// A progress note.
    #[default]
    Update,
    /// A tool ran.
    Tool,
    /// The run waits for someone.
    Wait,
    /// A person replied or steered.
    Human,
    /// A milestone was reached.
    Milestone,
    /// A step failed.
    Error,
}

/// Where a step is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum TimelineState {
    /// Finished.
    #[default]
    Done,
    /// Still going.
    Running,
    /// Failed.
    Failed,
}

/// An action on a step (Approve, Retry).
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct TimelineAction {
    /// Its id, given back to `on_action`.
    pub id: String,
    /// Its words.
    pub label: String,
    /// The primary action of its step.
    pub primary: bool,
}

impl TimelineAction {
    /// Action `id` reading `label`.
    #[must_use]
    pub fn new(id: impl Into<String>, label: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            primary: false,
        }
    }

    setters!(primary: bool);
}

/// One step on the rail.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct TimelineEvent {
    /// Its id.
    pub id: String,
    /// When it happened.
    pub at: SystemTime,
    /// What it is.
    pub kind: TimelineKind,
    /// Its line.
    pub title: String,
    /// More, under the title.
    pub detail: Option<String>,
    /// Where it is; the latest step of a working run shows as running.
    pub state: Option<TimelineState>,
    /// Actions inline, for a wait.
    pub actions: Vec<TimelineAction>,
}

impl TimelineEvent {
    /// Step `id` of `kind` at `at`, titled `title`.
    #[must_use]
    pub fn new(id: impl Into<String>, at: SystemTime, kind: TimelineKind, title: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            at,
            kind,
            title: title.into(),
            detail: None,
            state: None,
            actions: Vec::new(),
        }
    }

    setters!(detail: Option<String>, state: Option<TimelineState>, actions: Vec<TimelineAction>);
}

/// Every string an agent timeline says.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct AgentTimelineLabels {
    /// The steer box's placeholder.
    pub placeholder: String,
    /// Stop run.
    pub stop: String,
    /// The header while running: `{elapsed}` is replaced.
    pub running: String,
    /// The latest step while the run works.
    pub in_progress: String,
    /// A gap: `{gap}` is replaced.
    pub later: String,
    /// The list's name.
    pub timeline: String,
    /// Each kind in words.
    pub kinds: [String; 6],
}

impl Default for AgentTimelineLabels {
    fn default() -> Self {
        Self {
            placeholder: "Steer the agent\u{2026}".to_owned(),
            stop: "Stop run".to_owned(),
            running: "Running for {elapsed}".to_owned(),
            in_progress: "In progress".to_owned(),
            later: "{gap} later".to_owned(),
            timeline: "Run timeline".to_owned(),
            kinds: ["Update", "Tool", "Waiting", "Reply", "Milestone", "Error"].map(str::to_owned),
        }
    }
}

/// An agent timeline being built.
#[must_use]
pub struct AgentTimelineLayout {
    chat: Chat,
    events: Value<Vec<TimelineEvent>>,
    title: Value<String>,
    started_at: Value<Option<SystemTime>>,
    gap: Duration,
    now: Option<SystemTime>,
    zone: ScheduleZone,
    locale: Option<TimelineLocale>,
    on_send: Option<Callback<String>>,
    on_action: Option<Callback<(String, String)>>,
    labels: AgentTimelineLabels,
}

/// The labels for a timestamp in the application's locale.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TimelineTimestamp {
    /// The heading for the event's calendar day.
    pub day: String,
    /// The time alongside the event.
    pub time: String,
    /// A full timestamp for assistive technology.
    pub accessible: String,
}

type TimelineLocale = Rc<dyn Fn(&ScheduleZone, SystemTime) -> TimelineTimestamp>;

/// An agent timeline over `events` (a value or a closure, oldest first).
pub fn agent_timeline_layout<M>(events: impl IntoValue<Vec<TimelineEvent>, M>) -> AgentTimelineLayout {
    AgentTimelineLayout {
        chat: Chat::default(),
        events: events.into_value(),
        title: Value::Fixed(String::new()),
        started_at: Value::Fixed(None),
        gap: Duration::from_secs(20 * 60),
        now: None,
        zone: ScheduleZone::fixed("UTC", 0),
        locale: None,
        on_send: None,
        on_action: None,
        labels: AgentTimelineLabels::default(),
    }
}

impl AgentTimelineLayout {
    chat_setters!();

    /// The run's name (a value or a closure).
    pub fn title<M>(mut self, title: impl IntoValue<String, M>) -> Self {
        self.title = title.into_value();
        self
    }

    /// When the run started, for the elapsed time in the header (a value or a closure).
    pub fn started_at<M>(mut self, at: impl IntoValue<Option<SystemTime>, M>) -> Self {
        self.started_at = at.into_value();
        self
    }

    /// Longer gaps between steps show as dashed stretches. Default 20 minutes.
    pub fn gap(mut self, gap: Duration) -> Self {
        self.gap = gap;
        self
    }

    /// A fixed clock, for previews; the wall clock otherwise.
    pub fn now(mut self, now: SystemTime) -> Self {
        self.now = Some(now);
        self
    }

    /// The zone times and days are shown in, as a rule (offset and summer time). Default UTC.
    pub fn time_zone(mut self, zone: ScheduleZone) -> Self {
        self.zone = zone;
        self
    }

    /// Format dates and times with the application's locale and this timeline's time-zone rules.
    pub fn locale(mut self, format: impl Fn(&ScheduleZone, SystemTime) -> TimelineTimestamp + 'static) -> Self {
        self.locale = Some(Rc::new(format));
        self
    }

    /// Hears a steer.
    pub fn on_send(mut self, f: impl Fn(String) + 'static) -> Self {
        self.on_send = Some(Callback::new(f));
        self
    }

    /// Hears an inline action: `(event id, action id)`, once per step until the step leaves the data.
    pub fn on_action(mut self, f: impl Fn(String, String) + 'static) -> Self {
        self.on_action = Some(Callback::new(move |(e, a)| f(e, a)));
        self
    }

    /// Every string, for translation.
    pub fn labels(mut self, labels: AgentTimelineLabels) -> Self {
        self.labels = labels;
        self
    }
}

/// A gap in words: 45 min, 3 h, 3 h 20 min, 2 d.
#[must_use]
pub fn format_gap(d: Duration) -> String {
    let m = d.as_secs() / 60;
    let (days, hours, mins) = (m / 1_440, (m / 60) % 24, m % 60);
    match (days, hours, mins) {
        (0, 0, m) => format!("{m} min"),
        (0, h, 0) => format!("{h} h"),
        (0, h, m) => format!("{h} h {m} min"),
        (d, 0, _) => format!("{d} d"),
        (d, h, _) => format!("{d} d {h} h"),
    }
}

/// `seconds` since 1970 in `zone`: (days since 1970, hour, minute).
fn local(zone: &ScheduleZone, at: SystemTime) -> (i64, i64, i64) {
    let s = zone.local_seconds(crate::composer::zone::seconds_of(at));
    let (days, rest) = (s.div_euclid(86_400), s.rem_euclid(86_400));
    (days, rest / 3_600, (rest / 60) % 60)
}

const WEEKDAYS: [&str; 7] = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
const MONTHS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

/// The day label: Tue 4 Nov.
#[must_use]
pub fn day_label(zone: &ScheduleZone, at: SystemTime) -> String {
    let (days, _, _) = local(zone, at);
    let (_, month, day) = crate::composer::zone::civil(days);
    let wd = WEEKDAYS
        .get(usize::try_from(crate::composer::zone::weekday(days)).unwrap_or(0))
        .copied()
        .unwrap_or("");
    let mo = MONTHS
        .get(usize::try_from(month.saturating_sub(1)).unwrap_or(0))
        .copied()
        .unwrap_or("");
    format!("{wd} {day} {mo}")
}

/// The time label: 09:41.
#[must_use]
pub fn time_label(zone: &ScheduleZone, at: SystemTime) -> String {
    let (_, h, m) = local(zone, at);
    format!("{h:02}:{m:02}")
}

/// One row of the rail: a step, with the gap and the new day before it.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct TimelineRow {
    /// The step.
    pub event: TimelineEvent,
    /// The time since the step before, when it is longer than the gap.
    pub gap: Option<Duration>,
    /// A new day starts here (its label).
    pub day: Option<String>,
    /// The latest step of a working run.
    pub live: bool,
}

/// The rows of `events`: gaps longer than `gap` and new days (in `zone`) marked, the latest live while `working`.
#[must_use]
pub fn timeline_rows(events: &[TimelineEvent], gap: Duration, zone: &ScheduleZone, working: bool) -> Vec<TimelineRow> {
    let n = events.len();
    let mut prev: Option<&TimelineEvent> = None;
    let mut out = Vec::with_capacity(n);
    for (i, e) in events.iter().enumerate() {
        let since = prev.and_then(|p| e.at.duration_since(p.at).ok());
        let new_day = prev.is_none_or(|p| local(zone, p.at).0 != local(zone, e.at).0);
        out.push(TimelineRow {
            event: e.clone(),
            gap: since.filter(|d| *d > gap),
            day: new_day.then(|| day_label(zone, e.at)),
            live: working && i.saturating_add(1) == n,
        });
        prev = Some(e);
    }
    out
}

fn kind_look(c: ChatcnHandle, kind: TimelineKind, state: Option<TimelineState>) -> (Icon, gui::Color) {
    let t = c.get();
    if state == Some(TimelineState::Failed) || kind == TimelineKind::Error {
        return (Icon::CircleAlert, t.status.red.fg);
    }
    match kind {
        TimelineKind::Update => (Icon::Sparkles, t.fg_subtle),
        TimelineKind::Tool => (Icon::Terminal, t.status.blue.fg),
        TimelineKind::Wait => (glyphs::hourglass(), t.status.amber.fg),
        TimelineKind::Human => (Icon::User, t.fg),
        TimelineKind::Milestone => (glyphs::flag(), t.status.green.fg),
        TimelineKind::Error => (Icon::CircleAlert, t.status.red.fg),
    }
}

fn kind_index(k: TimelineKind) -> usize {
    match k {
        TimelineKind::Update => 0,
        TimelineKind::Tool => 1,
        TimelineKind::Wait => 2,
        TimelineKind::Human => 3,
        TimelineKind::Milestone => 4,
        TimelineKind::Error => 5,
    }
}

impl IntoElement for AgentTimelineLayout {
    fn into_element(self) -> Element {
        let Self {
            chat,
            events,
            title,
            started_at,
            gap,
            now,
            zone,
            locale,
            on_send,
            on_action,
            labels,
        } = self;
        once::component(move || {
            let c = use_chatcn();
            let labels = Rc::new(labels);
            let busy = chat.busy();
            let zone = Rc::new(zone);
            let rows = {
                let (events, zone, busy) = (events.clone(), zone.clone(), busy.clone());
                move || timeline_rows(&crate::read(&events), gap, &zone, busy())
            };
            // Actions reported, by step: once per step until it leaves the data.
            let acted: Signal<Vec<String>> = Signal::new(Vec::new());
            let ids = events.clone();
            let _prune = gui::watch(
                move || crate::read(&ids).into_iter().map(|e| e.id).collect::<Vec<_>>(),
                move |now, _| {
                    if acted.get_untracked().iter().any(|a| !now.contains(a)) {
                        acted.update(|a| a.retain(|x| now.contains(x)));
                    }
                },
            );
            let elapsed = use_elapsed(busy.clone());
            let header_status = {
                let (labels, busy, started_at) = (labels.clone(), busy.clone(), started_at.clone());
                move || {
                    if !busy() {
                        return String::new();
                    }
                    let _tick = elapsed.seconds();
                    let clock = now.unwrap_or_else(gui::clock::wall_time);
                    let since = crate::read(&started_at)
                        .and_then(|s| clock.duration_since(s).ok())
                        .unwrap_or_default();
                    labels.running.replace("{elapsed}", &format_gap(since))
                }
            };
            let stop_chat = chat.clone();
            let has_stop = chat.on_stop.is_some();
            let header = div()
                .display(Display::Flex)
                .align_items(Align::Center)
                .gap(10.0)
                .height(48.0)
                .padding_x(16.0)
                .border_bottom(1.0)
                .border_color(move || c.get().border)
                .child(
                    text_bound(move || crate::read(&title))
                        .named("agent-timeline-title")
                        .font_weight(600)
                        .text_size(14.0)
                        .min_width(0.0)
                        .line_clamp(1),
                )
                .child(
                    text_bound(header_status)
                        .named("agent-timeline-elapsed")
                        .flex_grow(1.0)
                        .text_size(12.0)
                        .text_color(move || c.get().fg_muted),
                )
                .child(show(move || has_stop && busy(), {
                    let stop = labels.stop.clone();
                    move || {
                        let chat = stop_chat.clone();
                        button(ButtonVariant::Outline, ButtonSize::Xs)
                            .named("agent-timeline-stop")
                            .child(icon(Icon::Square).size(10.0))
                            .child(stop.clone())
                            .on_click(move |_| {
                                let _ = chat.stop();
                            })
                    }
                }));
            let row = {
                let labels = labels.clone();
                let on_action = on_action.clone();
                let events = events.clone();
                move |_: gui::list::ListRow, r: gui::Computed<TimelineRow>| {
                    let labels = labels.clone();
                    let zone = zone.clone();
                    let locale = locale.clone();
                    let (rg, rd, re, rl) = (r, r, r, r);
                    let stamp = gui::Computed::new(move || {
                        let at = re.with(|row| row.event.at);
                        if let Some(format) = &locale {
                            return format(&zone, at);
                        }
                        let day = day_label(&zone, at);
                        let time = time_label(&zone, at);
                        let (days, _, _) = local(&zone, at);
                        let (year, _, _) = crate::composer::zone::civil(days);
                        let accessible = format!("{day} {year}, {time}");
                        TimelineTimestamp { day, time, accessible }
                    });
                    let mark = move || r.with(|x| kind_look(c, x.event.kind, x.event.state));
                    let mark_icon = move || mark().0;
                    let labels_kind = labels.clone();
                    let in_progress = labels.in_progress.clone();
                    let later = labels.later.clone();
                    let on_action = on_action.clone();
                    let events = events.clone();
                    div()
                        .named("agent-timeline-step")
                        .role(Role::ListItem)
                        .display(Display::Flex)
                        .flex_direction(FlexDirection::Column)
                        .padding_x(16.0)
                        .animation(crate::conversation::parts::rise(6.0, crate::motion::DISCLOSE))
                        .child(show(
                            move || rd.with(|x| x.day.is_some()),
                            move || {
                                text_bound(move || stamp.with(|label| label.day.clone()))
                                    .named("agent-timeline-day")
                                    .padding_y(8.0)
                                    .text_size(11.0)
                                    .font_weight(600)
                                    .text_color(move || c.get().fg_muted)
                            },
                        ))
                        .child(show(
                            move || rg.with(|x| x.gap.is_some()),
                            move || {
                                let later = later.clone();
                                div()
                                    .display(Display::Flex)
                                    .align_items(Align::Center)
                                    .gap(12.0)
                                    .height(32.0)
                                    .child(
                                        div()
                                            .named("agent-timeline-gap-rail")
                                            .margin_left(11.0)
                                            .width(0.0)
                                            .height(pct(100.0))
                                            .border_left(2.0)
                                            .border_color(move || c.get().border_strong)
                                            .opacity(0.6),
                                    )
                                    .child(
                                        text_bound(move || {
                                            later.replace(
                                                "{gap}",
                                                &rg.with(|x| x.gap.map(format_gap).unwrap_or_default()),
                                            )
                                        })
                                        .named("agent-timeline-gap")
                                        .text_size(11.0)
                                        .text_color(move || c.get().fg_subtle),
                                    )
                            },
                        ))
                        .child(
                            div()
                                .display(Display::Flex)
                                .gap(12.0)
                                .child(
                                    div()
                                        .size(24.0)
                                        .flex_shrink(0.0)
                                        .display(Display::Flex)
                                        .align_items(Align::Center)
                                        .justify_content(Justify::Center)
                                        .radius(12.0)
                                        .border(1.0)
                                        .border_color(move || c.get().border)
                                        .background(move || Some(c.get().bg))
                                        .text_color(move || mark().1)
                                        .child(gui::component::dynamic_view(mark_icon, |g| icon(*g).size(12.0))),
                                )
                                .child(
                                    div()
                                        .display(Display::Flex)
                                        .flex_direction(FlexDirection::Column)
                                        .gap(2.0)
                                        .flex_grow(1.0)
                                        .min_width(0.0)
                                        .padding_bottom(14.0)
                                        .child(
                                            div()
                                                .display(Display::Flex)
                                                .gap(8.0)
                                                .align_items(Align::Center)
                                                .child(
                                                    text_bound(move || re.with(|x| x.event.title.clone()))
                                                        .named("agent-timeline-step-title")
                                                        .text_size(13.0)
                                                        .font_weight(500),
                                                )
                                                .child(
                                                    text_bound(move || {
                                                        let k = rl.with(|x| x.event.kind);
                                                        labels_kind
                                                            .kinds
                                                            .get(kind_index(k))
                                                            .cloned()
                                                            .unwrap_or_default()
                                                    })
                                                    .text_size(11.0)
                                                    .text_color(move || mark().1),
                                                )
                                                .child(
                                                    text_bound(move || stamp.with(|label| label.time.clone()))
                                                        .named("agent-timeline-time")
                                                        .role(Role::Time)
                                                        .aria_label(move || {
                                                            Some(stamp.with(|label| label.accessible.clone()))
                                                        })
                                                        .margin_left(Length::Auto)
                                                        .text_size(11.0)
                                                        .text_color(move || c.get().fg_subtle),
                                                ),
                                        )
                                        .child(show(
                                            move || rl.with(|x| x.event.detail.is_some()),
                                            move || {
                                                text_bound(move || {
                                                    rl.with(|x| x.event.detail.clone().unwrap_or_default())
                                                })
                                                .text_size(12.0)
                                                .text_color(move || c.get().fg_muted)
                                            },
                                        ))
                                        .child(show(
                                            move || rl.with(|x| x.live),
                                            move || {
                                                text(in_progress.clone())
                                                    .named("agent-timeline-live")
                                                    .text_size(11.0)
                                                    .text_color(move || c.get().status.blue.fg)
                                            },
                                        ))
                                        .child(div().display(Display::Flex).gap(6.0).margin_top(4.0).child(each(
                                            move || rl.with(|x| x.event.actions.clone()),
                                            |a: &TimelineAction| a.id.clone(),
                                            move |a| {
                                                let on_action = on_action.clone();
                                                let events = events.clone();
                                                let (a1, a2) = (a, a);
                                                button(
                                                    move || {
                                                        if a1.with_item(|x| x.primary) {
                                                            ButtonVariant::Default
                                                        } else {
                                                            ButtonVariant::Outline
                                                        }
                                                    },
                                                    ButtonSize::Xs,
                                                )
                                                .named("agent-timeline-action")
                                                .disabled(move || {
                                                    let id = rl.with(|x| x.event.id.clone());
                                                    acted.get().contains(&id)
                                                })
                                                .child(text_bound(move || a2.with_item(|x| x.label.clone())))
                                                .on_click(move |_| {
                                                    let step = gui::untrack(|| rl.with(|x| x.event.id.clone()));
                                                    let still = gui::untrack(|| {
                                                        crate::read(&events).iter().any(|e| e.id == step)
                                                    });
                                                    if !still || acted.get_untracked().contains(&step) {
                                                        return;
                                                    }
                                                    acted.update(|v| v.push(step.clone()));
                                                    call(on_action.as_ref(), (step, a.key()));
                                                })
                                            },
                                        ))),
                                ),
                        )
                }
            };
            let list_label = labels.timeline.clone();
            let list = message_scroller_provider(
                MessageScrollerProps::default()
                    .auto_scroll(true)
                    .default_scroll_position(MessageScrollerDefaultScrollPosition::End),
                move |scroller| {
                    let rows = rows.clone();
                    let row = row.clone();
                    let label = list_label;
                    message_scroller()
                        .named("agent-timeline")
                        .flex_grow(1.0)
                        .min_height(0.0)
                        .child(
                            scroller
                                .viewport(rows, |r: &TimelineRow| (r.event.id.as_str(), false), row)
                                .viewport(move |v| {
                                    v.named("agent-timeline-list")
                                        .role(Role::List)
                                        .aria_label(label.clone())
                                        .focusable()
                                        .padding_y(12.0)
                                }),
                        )
                },
            );
            let count = events.clone();
            let send = on_send.clone();
            let sender = Sender::watching(
                &chat,
                move || crate::read(&count).len(),
                move |t| call(send.as_ref(), t),
            )
            .steering();
            let steer_chat = Chat {
                status: Value::Fixed(StreamStatus::Ready),
                ..chat
            };
            div()
                .named("agent-timeline-layout")
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .width(pct(100.0))
                .height(pct(100.0))
                .text_color(move || c.get().fg)
                .child(header)
                .child(list)
                .child(div().padding(12.0).child(composer(
                    &steer_chat,
                    ComposerParts {
                        label: labels.placeholder.clone(),
                        placeholder: Value::Fixed(labels.placeholder.clone()),
                        variant: PromptInputVariant::Minimal,
                        field: TextField::new(""),
                    },
                    &sender,
                )))
        })
        .into_element()
    }
}
