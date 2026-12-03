//! Schedule send (Pro): run a prompt later or on a schedule. The clock beside Send ("Send later") opens a panel of
//! presets, each with the real time it means ("Tomorrow morning  Thu 09:00"; a preset that makes no sense now is
//! not offered), a custom date and time that refuses the past and says what it will take, and Repeat (once, daily,
//! weekdays, weekly: a radio group the arrows move through). Once a time is set it sits above the text as a line
//! that changes it or drops it, and Send becomes Schedule. After scheduling the message leaves the field and a notice
//! says when it runs, with Undo until a hairline runs out; the pointer over it or focus in it holds the clock.
//!
//! Times are read and written in the given zone, always named in the panel. gui has no time-zone database (filed):
//! a zone is a name and a fixed offset from UTC. The clock is gui's wall clock, or `now` for previews and tests.
//! Escape closes the panel and puts focus back in the text. Scheduling is said politely.

use std::rc::Rc;
use std::time::{Duration, SystemTime};

use gui::component::{once, show};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{
    Bind, Callback, Div, Element, FocusHandle, Icon, Model, Role, Signal, TextField, div, icon, text, text_bound,
    text_input,
};

use super::files::call;
use super::glyphs;
use super::picker_parts::announcer;
use super::prompt_input::{PromptEditor, PromptInputHandle, PromptInputProps, prompt_input, use_prompt_input};
use super::reasoning_effort::{EffortOption, ReasoningEffortProps, ReasoningEffortSize, reasoning_effort};
use super::send_button::{SendButtonLabels, SendButtonProps, SendStatus, send_button};
use crate::primitives::popover::popover;
use crate::theme::{ChatcnHandle, use_chatcn};

/// How often a scheduled prompt runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum Repeat {
    /// Once.
    #[default]
    None,
    /// Every day.
    Daily,
    /// Monday to Friday.
    Weekdays,
    /// Every week.
    Weekly,
}

impl Repeat {
    const ALL: [Self; 4] = [Self::None, Self::Daily, Self::Weekdays, Self::Weekly];

    fn id(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Daily => "daily",
            Self::Weekdays => "weekdays",
            Self::Weekly => "weekly",
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::None => "Once",
            Self::Daily => "Daily",
            Self::Weekdays => "Weekdays",
            Self::Weekly => "Weekly",
        }
    }

    fn of(id: &str) -> Self {
        Self::ALL.into_iter().find(|r| r.id() == id).unwrap_or_default()
    }
}

/// When a prompt runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub struct Schedule {
    /// The first run.
    pub at: SystemTime,
    /// How it repeats.
    pub repeat: Repeat,
}

impl Schedule {
    /// A run at `at`, repeating as `repeat`.
    #[must_use]
    pub const fn new(at: SystemTime, repeat: Repeat) -> Self {
        Self { at, repeat }
    }
}

/// A time zone: its name and its offset from UTC in minutes (no daylight-saving rules; see the module docs).
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct ScheduleZone {
    /// Its name, as shown: Europe/Lisbon.
    pub name: String,
    /// Minutes ahead of UTC.
    pub offset_minutes: i32,
}

impl ScheduleZone {
    /// Zone `name`, `offset_minutes` ahead of UTC.
    #[must_use]
    pub fn new(name: impl Into<String>, offset_minutes: i32) -> Self {
        Self {
            name: name.into(),
            offset_minutes,
        }
    }
}

impl Default for ScheduleZone {
    fn default() -> Self {
        Self::new("UTC", 0)
    }
}

/// Wall-clock parts of a moment in a zone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Local {
    /// Days since 1970-01-01 in the zone.
    day: i64,
    /// Seconds into that day.
    second: i64,
}

fn seconds_of(t: SystemTime) -> i64 {
    match t.duration_since(SystemTime::UNIX_EPOCH) {
        Ok(d) => i64::try_from(d.as_secs()).unwrap_or(i64::MAX),
        Err(e) => i64::try_from(e.duration().as_secs())
            .ok()
            .and_then(i64::checked_neg)
            .unwrap_or(i64::MIN),
    }
}

fn time_of(seconds: i64) -> SystemTime {
    let epoch = SystemTime::UNIX_EPOCH;
    let moved = if seconds >= 0 {
        epoch.checked_add(Duration::from_secs(seconds.unsigned_abs()))
    } else {
        epoch.checked_sub(Duration::from_secs(seconds.unsigned_abs()))
    };
    moved.unwrap_or(epoch)
}

fn local(t: SystemTime, zone: &ScheduleZone) -> Local {
    let s = seconds_of(t).saturating_add(i64::from(zone.offset_minutes).saturating_mul(60));
    Local {
        day: s.div_euclid(86_400),
        second: s.rem_euclid(86_400),
    }
}

/// The moment `hour:minute` on local `day` in `zone`.
#[expect(
    clippy::arithmetic_side_effects,
    reason = "calendar sums of a day from a SystemTime (|day| < 2^37), an hour, a minute and an offset: far from i64's ends"
)]
fn at_local(day: i64, hour: i64, minute: i64, zone: &ScheduleZone) -> SystemTime {
    time_of(day * 86_400 + hour * 3600 + minute * 60 - i64::from(zone.offset_minutes) * 60)
}

/// An hour after `now` (`now` itself at the end of time).
fn in_an_hour(now: SystemTime) -> SystemTime {
    now.checked_add(Duration::from_secs(3600)).unwrap_or(now)
}

/// 0 is Sunday.
fn weekday(day: i64) -> i64 {
    day.saturating_add(4).rem_euclid(7)
}

const DAYS: [&str; 7] = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];

/// The civil date of `day` (days since 1970-01-01): year, month, day of month (Howard Hinnant's algorithm).
#[expect(
    clippy::arithmetic_side_effects,
    reason = "Hinnant's civil algorithm on a day from a SystemTime (|day| < 2^37); its divisors are nonzero constants"
)]
fn civil(day: i64) -> (i64, i64, i64) {
    let z = day + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (yoe + era * 400 + i64::from(m <= 2), m, d)
}

/// Days since 1970-01-01 of a civil date.
#[expect(
    clippy::arithmetic_side_effects,
    reason = "Hinnant's inverse on a year, month and day a date field parsed (four digit years); constant divisors"
)]
fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y.rem_euclid(400);
    let mp = if m > 2 { m - 3 } else { m + 9 };
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// "15:05".
fn clock_text(t: SystemTime, zone: &ScheduleZone) -> String {
    let l = local(t, zone);
    format!("{:02}:{:02}", l.second / 3600, (l.second / 60) % 60)
}

/// "Thu 09:00", or "15:05" today.
#[must_use]
pub fn when_text(t: SystemTime, now: SystemTime, zone: &ScheduleZone) -> String {
    let (l, n) = (local(t, zone), local(now, zone));
    if l.day == n.day {
        clock_text(t, zone)
    } else {
        let name = DAYS
            .get(usize::try_from(weekday(l.day)).unwrap_or(0))
            .copied()
            .unwrap_or("");
        format!("{name} {}", clock_text(t, zone))
    }
}

/// A schedule as words: "Thu 09:00", "Thu 09:00, weekly".
fn schedule_text(s: &Schedule, now: SystemTime, zone: &ScheduleZone) -> String {
    let when = when_text(s.at, now, zone);
    match s.repeat {
        Repeat::None => when,
        r => format!("{when}, {}", r.label().to_lowercase()),
    }
}

/// When a preset runs from `now` in a zone; `None` hides it.
pub type PresetAt = Rc<dyn Fn(SystemTime, &ScheduleZone) -> Option<SystemTime>>;

/// A preset of the panel.
#[derive(Clone)]
#[non_exhaustive]
pub struct SchedulePreset {
    /// Its id.
    pub id: String,
    /// Its label: Tomorrow morning.
    pub label: String,
    /// When it means now; `None` hides it.
    pub at: PresetAt,
}

impl SchedulePreset {
    /// Preset `id` labelled `label`, running at what `at` gives.
    #[must_use]
    pub fn new(
        id: impl Into<String>,
        label: impl Into<String>,
        at: impl Fn(SystemTime, &ScheduleZone) -> Option<SystemTime> + 'static,
    ) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            at: Rc::new(at),
        }
    }

    /// In 1 hour, This evening (18:00, gone from 17:00), Tomorrow morning (09:00), Monday morning (09:00).
    #[must_use]
    pub fn defaults() -> Vec<Self> {
        vec![
            Self::new("hour", "In 1 hour", |now, _| Some(in_an_hour(now))),
            Self::new("evening", "This evening", |now, z| {
                let l = local(now, z);
                (l.second < 17 * 3600).then(|| at_local(l.day, 18, 0, z))
            }),
            Self::new("tomorrow", "Tomorrow morning", |now, z| {
                Some(at_local(local(now, z).day.saturating_add(1), 9, 0, z))
            }),
            Self::new("monday", "Monday morning", |now, z| {
                let d = local(now, z).day;
                let ahead = 8_i64.saturating_sub(weekday(d)).rem_euclid(7);
                Some(at_local(d.saturating_add(if ahead == 0 { 7 } else { ahead }), 9, 0, z))
            }),
        ]
    }
}

/// Every string, for translation.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct ScheduleSendLabels {
    /// The clock button.
    pub send_later: String,
    /// Before the time on the time line's button.
    pub change: String,
    /// The time line's remove button.
    pub clear: String,
    /// Send while a time is set.
    pub schedule: String,
    /// The custom time's button.
    pub set_time: String,
    /// Over the custom date and time.
    pub pick: String,
    /// The repeat group.
    pub repeat: String,
    /// Before the zone's name.
    pub zone: String,
    /// The notice, before the time.
    pub scheduled: String,
    /// The notice's button.
    pub undo: String,
    /// Under a time in the past, before the earliest time it takes.
    pub past: String,
}

impl Default for ScheduleSendLabels {
    fn default() -> Self {
        Self {
            send_later: "Send later".to_owned(),
            change: "Change the time".to_owned(),
            clear: "Send now instead".to_owned(),
            schedule: "Schedule message".to_owned(),
            set_time: "Set time".to_owned(),
            pick: "Pick a date and time".to_owned(),
            repeat: "Repeat".to_owned(),
            zone: "Times in".to_owned(),
            scheduled: "Scheduled for".to_owned(),
            undo: "Undo".to_owned(),
            past: "That time has passed. Pick one after".to_owned(),
        }
    }
}

impl ScheduleSendLabels {
    setters!(
        send_later: String,
        change: String,
        clear: String,
        schedule: String,
        set_time: String,
        pick: String,
        repeat: String,
        zone: String,
        scheduled: String,
        undo: String,
        past: String,
    );
}

/// What was sent: the text and, when scheduled, when.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct ScheduleSubmit {
    /// The message.
    pub text: String,
    /// When it runs; `None` when it was sent right away.
    pub schedule: Option<Schedule>,
}

/// What the schedule-send composer does.
#[derive(Clone)]
#[non_exhaustive]
pub struct ScheduleSendProps {
    /// The zone times are read and written in.
    pub zone: ScheduleZone,
    /// The presets; [`SchedulePreset::defaults`] by default.
    pub presets: Vec<SchedulePreset>,
    /// A fixed clock (previews, tests); gui's wall clock when `None`.
    pub now: Option<SystemTime>,
    /// The Undo window, milliseconds.
    pub undo_ms: u64,
    /// Open the panel on mount (previews).
    pub default_panel_open: bool,
    /// Idle, sending or streaming: Send becomes Stop (a value or a closure).
    pub status: Value<SendStatus>,
    /// Off (a value or a closure).
    pub disabled: Value<bool>,
    /// The placeholder.
    pub placeholder: String,
    /// Every string.
    pub labels: ScheduleSendLabels,
    /// The message and its schedule.
    pub on_submit: Option<Callback<ScheduleSubmit>>,
    /// Undo pressed on the notice.
    pub on_undo: Option<Callback<ScheduleSubmit>>,
    /// Stop.
    pub on_stop: Option<Callback<()>>,
}

impl Default for ScheduleSendProps {
    fn default() -> Self {
        Self {
            zone: ScheduleZone::default(),
            presets: SchedulePreset::defaults(),
            now: None,
            undo_ms: 6000,
            default_panel_open: false,
            status: Value::Fixed(SendStatus::Idle),
            disabled: Value::Fixed(false),
            placeholder: "Ask anything\u{2026}".to_owned(),
            labels: ScheduleSendLabels::default(),
            on_submit: None,
            on_undo: None,
            on_stop: None,
        }
    }
}

impl ScheduleSendProps {
    setters!(
        zone: ScheduleZone,
        presets: Vec<SchedulePreset>,
        now: Option<SystemTime>,
        undo_ms: u64,
        default_panel_open: bool,
        placeholder: String,
        labels: ScheduleSendLabels,
    );

    /// Set [`status`](Self::status): a value or a closure.
    #[must_use]
    pub fn status<M>(mut self, status: impl IntoValue<SendStatus, M>) -> Self {
        self.status = status.into_value();
        self
    }

    /// Set [`disabled`](Self::disabled): a value or a closure.
    #[must_use]
    pub fn disabled<M>(mut self, disabled: impl IntoValue<bool, M>) -> Self {
        self.disabled = disabled.into_value();
        self
    }

    /// Set [`on_submit`](Self::on_submit).
    #[must_use]
    pub fn on_submit(mut self, f: impl Fn(ScheduleSubmit) + 'static) -> Self {
        self.on_submit = Some(Callback::new(f));
        self
    }

    /// Set [`on_undo`](Self::on_undo).
    #[must_use]
    pub fn on_undo(mut self, f: impl Fn(ScheduleSubmit) + 'static) -> Self {
        self.on_undo = Some(Callback::new(f));
        self
    }

    /// Set [`on_stop`](Self::on_stop).
    #[must_use]
    pub fn on_stop(mut self, f: impl Fn() + 'static) -> Self {
        self.on_stop = Some(Callback::new(move |()| f()));
        self
    }
}

/// A part the caller adds to the composer.
type Part = Rc<dyn Fn() -> Element>;

/// A schedule-send composer being built.
#[must_use]
pub struct ScheduleSend {
    props: ScheduleSendProps,
    schedule: Bind<Option<Schedule>>,
    draft: Option<Model<String>>,
    default_draft: Option<String>,
    tools: Option<Part>,
}

/// A composer that sends now or later.
pub fn schedule_send(props: ScheduleSendProps) -> ScheduleSend {
    ScheduleSend {
        props,
        schedule: Bind::default_value(None),
        draft: None,
        default_draft: None,
        tools: None,
    }
}

impl ScheduleSend {
    /// The schedule is the caller's, both ways.
    pub fn model(mut self, model: impl Into<Model<Option<Schedule>>>) -> Self {
        self.schedule = self.schedule.with_model(model);
        self
    }

    /// The schedule is the caller's value (a closure or a value); a change only calls `on_change`.
    pub fn value<M>(mut self, value: impl IntoValue<Option<Schedule>, M>) -> Self {
        self.schedule = self.schedule.with_value(value);
        self
    }

    /// The schedule at first, kept by the composer.
    pub fn default_value(mut self, schedule: Option<Schedule>) -> Self {
        self.schedule = self.schedule.with_default(schedule);
        self
    }

    /// Hears every change of the schedule (`onScheduleChange`).
    pub fn on_change(mut self, f: impl Into<Callback<Option<Schedule>>>) -> Self {
        self.schedule = self.schedule.on_change(f);
        self
    }

    /// The draft is the caller's, both ways.
    pub fn draft(mut self, model: impl Into<Model<String>>) -> Self {
        self.draft = Some(model.into());
        self
    }

    /// The draft starts as `text`.
    pub fn default_draft(mut self, text: impl Into<String>) -> Self {
        self.default_draft = Some(text.into());
        self
    }

    /// The toolbar's start.
    pub fn tools<E: IntoElement>(mut self, part: impl Fn() -> E + 'static) -> Self {
        self.tools = Some(Rc::new(move || part().into_element()));
        self
    }
}

impl IntoElement for ScheduleSend {
    fn into_element(self) -> Element {
        let Self {
            props,
            schedule,
            draft,
            default_draft,
            tools,
        } = self;
        once::component(move || {
            let c = use_chatcn();
            let schedule = once::use_model(schedule);
            let set = move || schedule.get().flatten();
            let zone = Rc::new(props.zone.clone());
            let fixed = props.now;
            let now = move || fixed.unwrap_or_else(gui::clock::wall_time);
            let labels = props.labels.clone();
            let panel_open = Signal::new(props.default_panel_open);
            // The notice after scheduling: what was sent, until Undo or the window ends.
            let notice: Signal<Option<ScheduleSubmit>> = Signal::new(None);
            let said = Signal::new(String::new());
            let uncontrolled = draft.is_none();
            // The draft is always a model here, so Undo can put the message back: the caller's, or one kept from
            // `default_draft`.
            let text = draft
                .clone()
                .unwrap_or_else(|| Model::local(default_draft.clone().unwrap_or_default()));
            // The field starts with the composer's text: the composer's render must not write it.
            let field = TextField::new(text.get_untracked());
            let cleared = text.clone();
            let (on_submit, on_undo) = (props.on_submit.clone(), props.on_undo.clone());
            let submit_zone = zone.clone();
            let scheduled_word = labels.scheduled.clone();
            let composer_props = PromptInputProps {
                status: props.status.clone(),
                disabled: props.disabled.clone(),
                ..PromptInputProps::default()
            };
            let composer_props = composer_props
                .placeholder(props.placeholder.clone())
                .on_submit(move |p| {
                    let when = gui::untrack(set);
                    let sent = ScheduleSubmit {
                        text: p.text,
                        schedule: when,
                    };
                    call(on_submit.as_ref(), sent.clone());
                    if let Some(s) = when {
                        said.set(format!("{scheduled_word} {}", schedule_text(&s, now(), &submit_zone)));
                        notice.set(Some(sent));
                        schedule.set(None);
                    }
                    if uncontrolled {
                        cleared.set(String::new());
                    }
                });
            let composer_props = match props.on_stop.clone() {
                Some(f) => composer_props.on_stop(move || {
                    let _ = f.call(());
                }),
                None => composer_props,
            };
            // Escape out of the panel puts focus back in the text.
            gui::watch(
                move || panel_open.get(),
                move |o, _| {
                    if !*o {
                        field.focus.focus();
                    }
                },
            );
            let line_zone = zone.clone();
            let line_labels = labels.clone();
            let actions_labels = labels.clone();
            let panel_zone = zone.clone();
            let presets = Rc::new(props.presets.clone());
            let mut composer = prompt_input(composer_props)
                .editor(PromptEditor::default().field(field))
                .header(
                    move || set().is_some(),
                    move || time_line(c, schedule, &line_zone, now, panel_open, &line_labels),
                )
                .actions(move || {
                    let h = use_prompt_input();
                    div()
                        .display(Display::Flex)
                        .align_items(Align::Center)
                        .gap(4.0)
                        .child(panel(
                            c,
                            &actions_labels,
                            schedule,
                            panel_zone.clone(),
                            presets.clone(),
                            now,
                            panel_open,
                        ))
                        .child(later_send(h, actions_labels.schedule.clone(), set))
                });
            if let Some(t) = tools.clone() {
                composer = composer.tools(move || t());
            }
            composer = composer.model(text.clone());
            let undo_ms = props.undo_ms;
            let notice_zone = zone;
            let notice_labels = labels;
            div()
                .named("schedule-send")
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .gap(8.0)
                .width(pct(100.0))
                .child(show(
                    move || notice.with(Option::is_some),
                    move || {
                        let sent = gui::untrack(|| notice.get());
                        let on_undo = on_undo.clone();
                        let text = text.clone();
                        undo_notice(
                            c,
                            sent,
                            &notice_zone,
                            now,
                            undo_ms,
                            notice,
                            &notice_labels,
                            move |s: ScheduleSubmit| {
                                call(on_undo.as_ref(), s.clone());
                                text.set(s.text.clone());
                                schedule.set(s.schedule);
                                notice.set(None);
                                field.focus.focus();
                            },
                        )
                    },
                ))
                .child(composer)
                .child(announcer("schedule-send-said", move || said.get()))
        })
        .into_element()
    }
}

/// Send, named Schedule while a time is set; Stop while a reply is in flight.
fn later_send(
    h: Option<PromptInputHandle>,
    schedule_word: String,
    set: impl Fn() -> Option<Schedule> + 'static,
) -> Element {
    let Some(h) = h else {
        return Element::Empty;
    };
    gui::component::dynamic_view(
        move || set().is_some(),
        move |later| {
            let names = if *later {
                SendButtonLabels::default().send(schedule_word.clone())
            } else {
                SendButtonLabels::default()
            };
            let (st, empty, send, stop) = (h.clone(), h.clone(), h.clone(), h.clone());
            send_button(
                SendButtonProps::default()
                    .labels(names)
                    .status(move || st.status())
                    .empty(move || empty.is_empty() || empty.disabled())
                    .on_send(move || {
                        send.submit();
                    })
                    .on_stop(move || {
                        stop.stop();
                    }),
            )
            .into_element()
        },
    )
    .into_element()
}

/// The time line above the text: its time (a button that opens the panel) and a button that drops it.
fn time_line(
    c: ChatcnHandle,
    schedule: once::UseModel<Option<Schedule>>,
    zone: &Rc<ScheduleZone>,
    now: impl Fn() -> SystemTime + Copy + 'static,
    panel_open: Signal<bool>,
    labels: &ScheduleSendLabels,
) -> Div {
    let zone = zone.clone();
    let words = move || {
        schedule
            .get()
            .flatten()
            .map(|s| schedule_text(&s, now(), &zone))
            .unwrap_or_default()
    };
    let said = words.clone();
    let change = labels.change.clone();
    let clear = labels.clear.clone();
    let i = Interaction::new();
    div()
        .named("schedule-line")
        .display(Display::Flex)
        .align_items(Align::Center)
        .gap(4.0)
        .padding_x(4.0)
        .text_size(13.0)
        .icon_size(14.0)
        .child(
            div()
                .named("schedule-line-change")
                .interaction(i)
                .focusable()
                .role(Role::Button)
                .aria_label(move || Some(format!("{change}, {}", said())))
                .display(Display::Flex)
                .align_items(Align::Center)
                .gap(6.0)
                .height(26.0)
                .padding_x(8.0)
                .radius(move || c.get().radius.sm)
                .cursor(Cursor::Pointer)
                .text_color(move || c.get().status.blue.fg)
                .background(move || {
                    if i.hovered() {
                        c.get().fill_hover
                    } else {
                        c.get().status.blue.bg
                    }
                })
                .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
                .on_click(move |_| panel_open.set(true))
                .child(icon(glyphs::calendar_clock()).aria_hidden(true))
                .child(text_bound(words).named("schedule-line-time")),
        )
        .child(
            div()
                .named("schedule-line-clear")
                .with_interaction(|d, i| {
                    d.text_color(move || if i.hovered() { c.get().fg } else { c.get().fg_subtle })
                        .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
                })
                .focusable()
                .role(Role::Button)
                .aria_label(clear)
                .size(24.0)
                .hit_slop(10.0)
                .display(Display::Flex)
                .align_items(Align::Center)
                .justify_content(Justify::Center)
                .radius(move || c.get().radius.sm)
                .cursor(Cursor::Pointer)
                .on_click(move |_| schedule.set(None))
                .child(icon(Icon::X)),
        )
}

/// The clock button and its panel: presets, the custom date and time, repeat, Set time, the zone.
fn panel(
    c: ChatcnHandle,
    labels: &ScheduleSendLabels,
    schedule: once::UseModel<Option<Schedule>>,
    zone: Rc<ScheduleZone>,
    presets: Rc<Vec<SchedulePreset>>,
    now: impl Fn() -> SystemTime + Copy + 'static,
    open: Signal<bool>,
) -> Element {
    let start = gui::untrack(|| schedule.get().flatten());
    let repeat = Signal::new(start.map_or(Repeat::None, |s| s.repeat).id().to_owned());
    let first = start.map_or_else(|| in_an_hour(now()), |s| s.at);
    let l = local(first, &zone);
    let (y, m, d) = civil(l.day);
    let date = TextField::new(format!("{y:04}-{m:02}-{d:02}"));
    let clock = TextField::new(format!("{:02}:{:02}", l.second / 3600, (l.second / 60) % 60));
    let custom_zone = zone.clone();
    let custom = move || -> Option<SystemTime> {
        let dt = date.text();
        let tt = clock.text();
        let mut parts = dt.trim().split('-').map(|p| p.parse::<i64>().ok());
        let (y, m, d) = (parts.next()??, parts.next()??, parts.next()??);
        let mut hm = tt.trim().split(':').map(|p| p.parse::<i64>().ok());
        let (h, mi) = (hm.next()??, hm.next()??);
        // Four digit years only: a typed year far out of range is refused, never overflowed.
        ((1..=9999).contains(&y)
            && (1..=12).contains(&m)
            && (1..=31).contains(&d)
            && (0..24).contains(&h)
            && (0..60).contains(&mi))
        .then(|| at_local(days_from_civil(y, m, d), h, mi, &custom_zone))
    };
    let past = {
        let custom = custom.clone();
        move || custom().is_none_or(|t| t <= now())
    };
    let chosen = move || Repeat::of(&repeat.get());
    let past_zone = zone.clone();
    let past_word = labels.past.clone();
    let trigger = div()
        .named("schedule-send-later")
        .with_interaction(|d, i| {
            d.text_color(move || {
                if i.hovered() || open.get() {
                    c.get().fg
                } else {
                    c.get().fg_muted
                }
            })
            .background(move || (i.hovered() || open.get()).then(|| c.get().fill_hover))
            .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
        })
        .focusable()
        .role(Role::Button)
        .aria_label(labels.send_later.clone())
        .size(32.0)
        .display(Display::Flex)
        .align_items(Align::Center)
        .justify_content(Justify::Center)
        .radius(move || c.get().radius.md)
        .icon_size(16.0)
        .cursor(Cursor::Pointer)
        .child(icon(glyphs::calendar_clock()));
    let preset_zone = zone.clone();
    let list = presets.iter().fold(
        div()
            .named("schedule-presets")
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column),
        |d, p| {
            let at = p.at.clone();
            let shown_at = p.at.clone();
            let (z1, z2, z3) = (preset_zone.clone(), preset_zone.clone(), preset_zone.clone());
            let i = Interaction::new();
            d.child(show(move || at(now(), &z1).is_some(), {
                let label = p.label.clone();
                move || {
                    let at = shown_at.clone();
                    let (z2, z3, z4) = (z2.clone(), z3.clone(), z3.clone());
                    let pick_at = at.clone();
                    let label = label.clone();
                    let said = label.clone();
                    div()
                        .named("schedule-preset")
                        .interaction(i)
                        .focusable()
                        .role(Role::Button)
                        .aria_label({
                            let at = at.clone();
                            move || {
                                Some(format!(
                                    "{said}, {}",
                                    at(now(), &z2).map(|t| when_text(t, now(), &z2)).unwrap_or_default()
                                ))
                            }
                        })
                        .display(Display::Flex)
                        .align_items(Align::Center)
                        .justify_content(Justify::Between)
                        .gap(12.0)
                        .height(32.0)
                        .padding_x(8.0)
                        .radius(move || c.get().radius.sm)
                        .cursor(Cursor::Pointer)
                        .background(move || (i.hovered() || i.focus_visible()).then(|| c.get().fill_hover))
                        .on_click(move |_| {
                            if let Some(t) = pick_at(now(), &z4) {
                                schedule.set(Some(Schedule::new(t, gui::untrack(chosen))));
                                open.set(false);
                            }
                        })
                        .child(text(label))
                        .child(
                            text_bound(move || at(now(), &z3).map(|t| when_text(t, now(), &z3)).unwrap_or_default())
                                .tabular_nums(true)
                                .text_color(move || c.get().fg_subtle),
                        )
                }
            }))
        },
    );
    let input = |f: &TextField, name: &'static str, label: &'static str, width: f32, bad: Rc<dyn Fn() -> bool>| {
        let bad2 = bad.clone();
        text_input(f)
            .named(name)
            .aria_label(label)
            .aria_invalid(move || bad())
            .width(width)
            .height(32.0)
            .padding_x(8.0)
            .radius(move || c.get().radius.sm)
            .border(1.0)
            .border_color(move || if bad2() { c.get().status.red.fg } else { c.get().border })
            .text_size(13.0)
            .tabular_nums(true)
    };
    let bad: Rc<dyn Fn() -> bool> = Rc::new(past.clone());
    let set_custom = custom;
    let set_past = past.clone();
    let set_labels = labels.set_time.clone();
    let zone_name = zone.name.clone();
    let zone_word = labels.zone.clone();
    let pick_word = labels.pick.clone();
    let repeat_label = labels.repeat.clone();
    let custom = set_custom;
    let blocked = set_past;
    {
        popover(trigger, move |p| {
            p.side(gui::Side::Top)
                .align(gui::SideAlign::End)
                .padding(8.0)
                .width(300.0)
                .child(
                    div()
                        .named("schedule-panel")
                        .display(Display::Flex)
                        .flex_direction(FlexDirection::Column)
                        .gap(8.0)
                        .text_size(13.0)
                        .child(list)
                        .child(div().height(1.0).background(move || c.get().border))
                        .child(caption(c, &pick_word))
                        .child(
                            div()
                                .display(Display::Flex)
                                .gap(6.0)
                                .padding_x(8.0)
                                .child(input(&date, "schedule-date", "Date", 132.0, bad.clone()))
                                .child(input(&clock, "schedule-time", "Time", 80.0, bad.clone())),
                        )
                        .child(show(past.clone(), move || {
                            let z = past_zone.clone();
                            let w = past_word.clone();
                            text_bound(move || format!("{w} {}.", when_text(now(), now(), &z)))
                                .named("schedule-past")
                                .role(Role::Alert)
                                .padding_x(8.0)
                                .text_size(12.0)
                                .text_color(move || c.get().status.red.fg)
                        }))
                        .child(caption(c, &repeat_label))
                        .child(
                            div().padding_x(8.0).child(
                                reasoning_effort(
                                    ReasoningEffortProps::default()
                                        .options(
                                            Repeat::ALL
                                                .iter()
                                                .map(|r| EffortOption::new(r.id(), r.label()))
                                                .collect(),
                                        )
                                        .label(repeat_label.clone())
                                        .size(ReasoningEffortSize::Sm),
                                )
                                .model(repeat),
                            ),
                        )
                        .child(
                            div()
                                .display(Display::Flex)
                                .align_items(Align::Center)
                                .justify_content(Justify::Between)
                                .padding_x(8.0)
                                .child(
                                    text(format!("{zone_word} {zone_name}"))
                                        .named("schedule-zone")
                                        .text_size(12.0)
                                        .text_color(move || c.get().fg_subtle),
                                )
                                .child(
                                    div()
                                        .named("schedule-set")
                                        .with_interaction(|d, i| {
                                            d.background(move || {
                                                if i.hovered() {
                                                    c.get().primary_hover
                                                } else {
                                                    c.get().primary
                                                }
                                            })
                                            .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
                                        })
                                        .focusable()
                                        .role(Role::Button)
                                        .unavailable(blocked.clone())
                                        .height(28.0)
                                        .padding_x(10.0)
                                        .display(Display::Flex)
                                        .align_items(Align::Center)
                                        .radius(move || c.get().radius.sm)
                                        .font_weight(500)
                                        .text_color(move || c.get().primary_fg)
                                        .cursor(Cursor::Pointer)
                                        .on_click({
                                            let custom = custom.clone();
                                            let blocked = blocked.clone();
                                            move |_| {
                                                if gui::untrack(&blocked) {
                                                    return;
                                                }
                                                if let Some(t) = gui::untrack(&custom) {
                                                    schedule.set(Some(Schedule::new(t, gui::untrack(chosen))));
                                                    open.set(false);
                                                }
                                            }
                                        })
                                        .child(text(set_labels.clone())),
                                ),
                        ),
                )
        })
        .open(open)
        .into_element()
    }
}

/// A small muted heading inside the panel.
fn caption(c: ChatcnHandle, words: &str) -> gui::Text {
    text(words.to_owned())
        .padding_x(8.0)
        .text_size(12.0)
        .font_weight(500)
        .text_color(move || c.get().fg_muted)
}

/// The notice after scheduling: when it runs, Undo, and a hairline that drains over the window. The pointer over it
/// or focus in it holds the window; leaving starts it again.
#[expect(clippy::too_many_arguments, reason = "one notice, each input distinct")]
fn undo_notice(
    c: ChatcnHandle,
    sent: Option<ScheduleSubmit>,
    zone: &Rc<ScheduleZone>,
    now: impl Fn() -> SystemTime + Copy + 'static,
    undo_ms: u64,
    notice: Signal<Option<ScheduleSubmit>>,
    labels: &ScheduleSendLabels,
    undo: impl Fn(ScheduleSubmit) + 'static,
) -> Div {
    let Some(sent) = sent else {
        return div();
    };
    let words = sent
        .schedule
        .map(|s| format!("{} {}", labels.scheduled, schedule_text(&s, now(), zone)))
        .unwrap_or_default();
    // Each run of the window has its own number; a newer run (or a hold) makes an older timer do nothing.
    let run = Signal::new(0_u64);
    let held = Signal::new(false);
    let full = Signal::new(true);
    let restart = move || {
        let r = run.get_untracked().wrapping_add(1);
        run.set(r);
        full.set(true);
        let _ = gui::clock::after(Duration::from_millis(16), move || {
            if run.get_untracked() == r {
                full.set(false);
            }
        });
        let _ = gui::clock::after(Duration::from_millis(undo_ms), move || {
            if run.is_alive() && run.get_untracked() == r && !held.get_untracked() {
                notice.set(None);
            }
        });
    };
    restart();
    let hold = move |on: bool| {
        held.set(on);
        if on {
            run.set(run.get_untracked().wrapping_add(1));
            full.set(true);
        } else {
            restart();
        }
    };
    let over = Signal::new(false);
    let undo_focus = FocusHandle::new();
    let rise = crate::motion::enter(crate::motion::POPOVER);
    let el = div()
        .named("schedule-notice")
        .on_hover(move |h| over.set(h))
        .role(Role::Status)
        .position(Position::Relative)
        .overflow(Overflow::Hidden)
        .display(Display::Flex)
        .align_items(Align::Center)
        .justify_content(Justify::Between)
        .gap(12.0)
        .padding_x(12.0)
        .height(40.0)
        .radius(move || c.get().radius.lg)
        .background(move || c.get().card)
        .border(1.0)
        .border_color(move || c.get().border)
        .text_size(13.0)
        .animation(rise)
        .child(
            div()
                .display(Display::Flex)
                .align_items(Align::Center)
                .gap(6.0)
                .icon_size(14.0)
                .child(icon(glyphs::calendar_clock()).aria_hidden(true))
                .child(text(words).named("schedule-notice-text")),
        )
        .child(
            div()
                .named("schedule-undo")
                .with_interaction(|d, u| {
                    d.background(move || u.hovered().then(|| c.get().fill_hover))
                        .ring(move || u.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
                })
                .track_focus(undo_focus)
                .role(Role::Button)
                .aria_label(labels.undo.clone())
                .height(28.0)
                .padding_x(10.0)
                .display(Display::Flex)
                .align_items(Align::Center)
                .radius(move || c.get().radius.sm)
                .font_weight(500)
                .cursor(Cursor::Pointer)
                .on_click(move |_| undo(sent.clone()))
                .child(text(labels.undo.clone())),
        )
        .child(
            div()
                .named("schedule-hairline")
                .aria_hidden(true)
                .position(Position::Absolute)
                .left(0.0)
                .bottom(0.0)
                .height(2.0)
                .display(move || {
                    if crate::motion::reduced() {
                        Display::None
                    } else {
                        Display::Block
                    }
                })
                .background(move || c.get().fg_faint)
                .width(move || if full.get() { pct(100.0) } else { Length::Px(0.0) })
                .transition(Properties::WIDTH)
                .duration_ms(move || {
                    if full.get() {
                        0.0
                    } else {
                        Duration::from_millis(undo_ms).as_secs_f32() * 1000.0
                    }
                })
                .ease(Easing::Linear),
        );
    // The pointer over the notice or focus on Undo (its one stop) holds the window.
    gui::watch(move || over.get() || undo_focus.is_focused(), move |h, _| hold(*h));
    el
}
