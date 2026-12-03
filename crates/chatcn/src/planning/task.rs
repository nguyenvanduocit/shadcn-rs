//! Task: one row of work. Its status glyph, its title (the present-continuous form while it runs), a mono detail
//! that truncates first, and on the right a live timer that becomes the duration, or the status in a word.
//! Details hang under it on demand; a failed or blocked task opens them by itself.
//!
//! [`task_status_glyph`] is the 16 px status mark the whole Planning category shares (plan, todo list, subagent,
//! workflow), so a status looks the same everywhere. When a task finishes while it is on screen, its disc swaps in
//! and its check draws itself; a task that mounts finished stays still.
//!
//! The status is spoken before the title ("Failed: Build the docs") and failure is never colour alone: the word
//! Failed stands beside the red cross. The timer is not a live region.

use std::time::Duration;

use gui::component::{dynamic_view, once, show};
use gui::motion::{Keyframe, Pose};
use gui::prelude::*;
use gui::style::Calc;
use gui::value::{IntoValue, Value};
use gui::{
    Animation, Bind, Callback, ComponentElement, Computed, Div, Element, Icon, Model, Signal, div, icon, text_bound,
};
use shadcn::{CollapsibleOptions, collapsible};

use crate::contract::ToolDisplayState;
use crate::hooks::elapsed::use_elapsed;
use crate::motion;
use crate::planning::glyphs;
use crate::theme::{ChatcnHandle, ChatcnTokens, use_chatcn};

/// Where a piece of work is. Claude Code's TodoWrite statuses map one to one: `in_progress` is
/// [`Self::InProgress`], `completed` is [`Self::Done`] ([`Self::from_name`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum TaskStatus {
    /// Waiting its turn: a hollow ring.
    #[default]
    Pending,
    /// Running: the spinner.
    InProgress,
    /// Finished: a disc whose check draws itself.
    Done,
    /// Cannot go on: a circled minus and the reason under it.
    Blocked,
    /// Left out: a dashed ring, struck through.
    Skipped,
    /// Failed: a red cross beside the word.
    Failed,
    /// Stopped before it finished: a stop glyph, dimmed.
    Cancelled,
}

impl TaskStatus {
    /// Every status, in the order the docs list them.
    pub const ALL: [Self; 7] = [
        Self::Pending,
        Self::InProgress,
        Self::Done,
        Self::Blocked,
        Self::Skipped,
        Self::Failed,
        Self::Cancelled,
    ];

    /// The word a reader hears and the row shows: "In progress".
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Pending => "Pending",
            Self::InProgress => "In progress",
            Self::Done => "Done",
            Self::Blocked => "Blocked",
            Self::Skipped => "Skipped",
            Self::Failed => "Failed",
            Self::Cancelled => "Cancelled",
        }
    }

    /// The status a name gives, chatcn's (`in-progress`) or TodoWrite's (`in_progress`, `completed`).
    #[must_use]
    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "pending" => Some(Self::Pending),
            "in-progress" | "in_progress" | "running" => Some(Self::InProgress),
            "done" | "completed" => Some(Self::Done),
            "blocked" => Some(Self::Blocked),
            "skipped" => Some(Self::Skipped),
            "failed" => Some(Self::Failed),
            "cancelled" | "canceled" => Some(Self::Cancelled),
            _ => None,
        }
    }

    /// Whether it will not change again by itself: done, skipped, failed or cancelled.
    #[must_use]
    pub const fn is_settled(self) -> bool {
        matches!(self, Self::Done | Self::Skipped | Self::Failed | Self::Cancelled)
    }

    /// The glyph's colour.
    fn tint(self, t: &ChatcnTokens) -> gui::Color {
        match self {
            Self::InProgress => t.status.blue.fg,
            Self::Blocked => t.status.amber.fg,
            Self::Failed => t.status.red.fg,
            Self::Skipped | Self::Cancelled => t.fg_faint,
            Self::Pending | Self::Done => t.fg_subtle,
        }
    }
}

impl From<ToolDisplayState> for TaskStatus {
    /// A tool call as a row of work: working is in progress, waiting for approval is blocked, a denial is skipped.
    fn from(s: ToolDisplayState) -> Self {
        match s {
            ToolDisplayState::InputStreaming
            | ToolDisplayState::InputAvailable
            | ToolDisplayState::ApprovalResponded => Self::InProgress,
            ToolDisplayState::ApprovalRequested => Self::Blocked,
            ToolDisplayState::OutputAvailable => Self::Done,
            ToolDisplayState::OutputError => Self::Failed,
            ToolDisplayState::OutputDenied => Self::Skipped,
            ToolDisplayState::Cancelled => Self::Cancelled,
        }
    }
}

/// A duration as the Planning rows show it: `"8.4 s"` under ten seconds, `"18 s"` under a minute, `"2 m 5 s"`.
pub(crate) fn time_label(d: Duration) -> String {
    let ms = d.as_millis();
    if ms < 10_000 {
        let tenths = ms / 100;
        format!("{}.{} s", tenths / 10, tenths % 10)
    } else if ms < 60_000 {
        format!("{} s", ms / 1000)
    } else {
        let s = ms / 1000;
        format!("{} m {} s", s / 60, s % 60)
    }
}

/// The 16 px status mark of `status` (a value or a closure), hidden from readers: the row says the status in words.
/// A change swaps the glyph in place; reaching [`TaskStatus::Done`] on screen draws the check over 180 ms.
#[must_use]
pub fn task_status_glyph<M>(status: impl IntoValue<TaskStatus, M>) -> ComponentElement {
    let status = status.into_value();
    once::component(move || {
        let c = use_chatcn();
        let status = Computed::new(move || crate::read(&status));
        // A glyph that changes while mounted animates; the one it mounted with does not.
        let changed = Signal::new(false);
        let _seen = gui::watch(move || status.get(), move |_, _| changed.set(true));
        div()
            .named("task-status")
            .aria_hidden(true)
            .size(16.0)
            .flex_shrink(0.0)
            .position(Position::Relative)
            .text_color(move || status.get().tint(&c.get()))
            .child(dynamic_view(
                move || status.get(),
                move |s| status_layer(c, *s, gui::untrack(|| changed.get())),
            ))
    })
}

/// One status glyph, a layer over the glyph box so a swap crossfades in place.
fn status_layer(c: ChatcnHandle, s: TaskStatus, animate: bool) -> Div {
    let layer = div()
        .position(Position::Absolute)
        .inset(0.0)
        .display(Display::Flex)
        .align_items(Align::Center)
        .justify_content(Justify::Center)
        .icon_size(14.0)
        .exit_animation(motion::exit(motion::exit_of(motion::FAST)))
        .when(animate, |d| d.animation(motion::swap_in(0.9)));
    let (name, child): (&'static str, Element) = match s {
        TaskStatus::Pending => (
            "task-status-pending",
            div()
                .size(14.0)
                .radius(7.0)
                .border(1.5)
                .border_color(move || c.get().border_strong)
                .into_element(),
        ),
        TaskStatus::InProgress => ("task-status-spinner", shadcn::spinner().size(14.0).into_element()),
        TaskStatus::Done => ("task-status-done", done_disc(c, animate).into_element()),
        TaskStatus::Blocked => ("task-status-blocked", icon(glyphs::circle_minus()).into_element()),
        TaskStatus::Skipped => ("task-status-skipped", icon(Icon::CircleDashed).into_element()),
        TaskStatus::Failed => ("task-status-failed", icon(Icon::CircleX).into_element()),
        TaskStatus::Cancelled => (
            "task-status-cancelled",
            icon(Icon::Square).icon_size(12.0).into_element(),
        ),
    };
    layer.named(name).child(child)
}

/// The done disc: a green disc and a check in the page colour. `draw` reveals the check left to right over 180 ms
/// (a cover in the disc's colour slides off it); under reduced motion it is drawn at once.
fn done_disc(c: ChatcnHandle, draw: bool) -> Div {
    let draw = draw && !motion::reduced();
    div()
        .size(14.0)
        .radius(7.0)
        .overflow(Overflow::Hidden)
        .position(Position::Relative)
        .display(Display::Flex)
        .align_items(Align::Center)
        .justify_content(Justify::Center)
        .background(move || c.get().status.green.fg)
        .text_color(move || c.get().bg)
        .icon_size(10.0)
        .child(icon(Icon::Check))
        .when(draw, |d| {
            d.child(
                div()
                    .named("task-status-draw")
                    .aria_hidden(true)
                    .position(Position::Absolute)
                    .top(0.0)
                    .bottom(0.0)
                    .left(2.0)
                    .width(10.0)
                    .background(move || c.get().status.green.fg)
                    .translate_x(12.0)
                    .animation(Animation::new(
                        vec![Keyframe::new(0.0, Pose::default().translate_x(Some(Calc::px(0.0))))],
                        0.18,
                        motion::EASE_OUT,
                    )),
            )
        })
}

/// What a task shows. Build it by hand, then hand it to [`task`] as a value or a closure; it compares equal by
/// value, so a closure giving props re-renders only what changed.
#[derive(Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub struct TaskProps {
    /// One of the seven statuses.
    pub status: TaskStatus,
    /// What to do, imperative ("Run the test suite").
    pub title: String,
    /// The present-continuous form shown while it runs ("Running the test suite").
    pub active_title: Option<String>,
    /// Mono context beside the title; it truncates first.
    pub detail: Option<String>,
    /// Replaces the timer or the status word.
    pub meta: Option<String>,
    /// How long it took; measured while it runs when `None`.
    pub duration: Option<Duration>,
    /// When it started on `gui::clock`, for the live timer; when it turned in progress when `None`.
    pub started_at: Option<Duration>,
}

impl TaskProps {
    setters!(
        status: TaskStatus,
        title: String,
        active_title: Option<String>,
        detail: Option<String>,
        meta: Option<String>,
        duration: Option<Duration>,
        started_at: Option<Duration>,
    );

    /// A task titled `title` in `status`.
    #[must_use]
    pub fn new(title: impl Into<String>, status: TaskStatus) -> Self {
        Self {
            title: title.into(),
            status,
            ..Self::default()
        }
    }

    /// The title shown: the active title while in progress, else the title.
    #[must_use]
    pub fn shown_title(&self) -> String {
        match (&self.active_title, self.status) {
            (Some(a), TaskStatus::InProgress) => a.clone(),
            _ => self.title.clone(),
        }
    }
}

/// A task being built: its details (optional) and whether they are open, the caller's (`open`) or its own.
#[must_use]
pub struct Task {
    props: Value<TaskProps>,
    details: Option<Element>,
    open: Bind<bool>,
}

/// A task row showing `props` (a value, or a closure that reads a run).
pub fn task<M>(props: impl IntoValue<TaskProps, M>) -> Task {
    Task {
        props: props.into_value(),
        details: None,
        open: Bind::default(),
    }
}

impl Task {
    /// Details shown under the row on demand; the row becomes a disclosure button.
    pub fn details(mut self, details: impl IntoElement) -> Self {
        self.details = Some(details.into_element());
        self
    }

    /// Whether the details are open is the caller's, both ways.
    pub fn open(mut self, open: impl Into<Model<bool>>) -> Self {
        self.open = self.open.with_model(open);
        self
    }

    /// The details start open (or not), kept by the task.
    pub fn default_open(mut self, open: bool) -> Self {
        self.open = self.open.with_default(open);
        self
    }

    /// Hears every change of the open state.
    pub fn on_open_change(mut self, f: impl Into<Callback<bool>>) -> Self {
        self.open = self.open.on_change(f);
        self
    }
}

/// Whether a status opens the details by itself.
fn opens_itself(s: TaskStatus) -> bool {
    matches!(s, TaskStatus::Failed | TaskStatus::Blocked)
}

impl IntoElement for Task {
    fn into_element(self) -> Element {
        let Self { props, details, open } = self;
        once::component(move || {
            let c = use_chatcn();
            let data = Computed::new(move || crate::read(&props));
            let status = Computed::new(move || data.with(|p| p.status));
            let elapsed = use_elapsed(move || status.get() == TaskStatus::InProgress);
            let right = move || {
                data.with(|p| {
                    if let Some(meta) = &p.meta {
                        return meta.clone();
                    }
                    match p.status {
                        TaskStatus::InProgress => {
                            let seconds = elapsed.seconds();
                            let secs = p
                                .started_at
                                .map_or(seconds, |at| gui::clock::current_time().saturating_sub(at).as_secs());
                            format!("{secs} s")
                        }
                        TaskStatus::Done => p
                            .duration
                            .or_else(|| elapsed.took())
                            .map(time_label)
                            .unwrap_or_default(),
                        TaskStatus::Pending => String::new(),
                        other => other.label().to_owned(),
                    }
                })
            };
            let Some(details) = details else {
                return div()
                    .named("task")
                    .text_size(14.0)
                    .text_color(move || c.get().fg)
                    .child(header(c, data, right, None));
            };
            let open = once::use_model(open);
            let _auto = gui::watch(
                move || status.get(),
                move |s, _| {
                    if opens_itself(*s) {
                        open.set(true);
                    }
                },
            );
            if opens_itself(gui::untrack(|| status.get())) && open.get_untracked() != Some(true) {
                open.set(true);
            }
            let is_open = move || open.get().unwrap_or(false);
            let shown = Bind::value(is_open).on_change(move |v| open.set(v));
            let row = header(c, data, right, Some(Box::new(is_open)));
            let body = div()
                .named("task-details")
                .padding_left(34.0)
                .padding_right(8.0)
                .padding_top(2.0)
                .padding_bottom(10.0)
                .text_size(13.0)
                .text_color(move || c.get().fg_muted)
                .animation(motion::fade_in(motion::DISCLOSE))
                .child(details);
            div()
                .named("task")
                .text_size(14.0)
                .text_color(move || c.get().fg)
                .child(collapsible(shown, CollapsibleOptions::default(), move |cx| {
                    cx.column([cx.trigger(row), cx.content(body)])
                }))
        })
        .into_element()
    }
}

/// The row: glyph, title, detail, the right-hand label and, with details, the chevron.
fn header(
    c: ChatcnHandle,
    data: Computed<TaskProps>,
    right: impl Fn() -> String + 'static,
    chevron: Option<Box<dyn Fn() -> bool>>,
) -> Div {
    let i = Interaction::new();
    let button = chevron.is_some();
    let status = move || data.with(|p| p.status);
    div()
        .named("task-row")
        .interaction(i)
        .display(Display::Flex)
        .align_items(Align::Center)
        .gap(10.0)
        .min_height(36.0)
        .padding_x(8.0)
        .padding_y(6.0)
        .aria_label(move || {
            data.with(|p| {
                let mut s = format!("{}: {}", p.status.label(), p.shown_title());
                if let Some(d) = &p.detail {
                    s.push_str(", ");
                    s.push_str(d);
                }
                Some(s)
            })
        })
        .when(button, |d| {
            d.radius(move || c.get().radius.md)
                .background(move || i.hovered().then(|| c.get().fill_hover))
                .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
                .cursor(Cursor::Pointer)
                .transition(Properties::COLORS)
                .duration_ms(motion::FAST * 1000.0)
        })
        .child(task_status_glyph(status))
        .child(
            div()
                .display(Display::Flex)
                .align_items(Align::Baseline)
                .gap(8.0)
                .flex_grow(1.0)
                .flex_shrink(1.0)
                .min_width(0.0)
                .child(
                    text_bound(move || data.with(TaskProps::shown_title))
                        .named("task-title")
                        .truncate(true)
                        .min_width(0.0)
                        .font_weight(move || if status() == TaskStatus::InProgress { 500 } else { 400 })
                        .line_through(move || status() == TaskStatus::Skipped)
                        .text_color(move || {
                            let t = c.get();
                            match status() {
                                TaskStatus::Done => t.fg_muted,
                                TaskStatus::Pending | TaskStatus::Skipped | TaskStatus::Cancelled => t.fg_subtle,
                                _ => t.fg,
                            }
                        }),
                )
                .child(show(
                    move || data.with(|p| p.detail.is_some()),
                    move || {
                        text_bound(move || data.with(|p| p.detail.clone().unwrap_or_default()))
                            .named("task-detail")
                            .font_family(move || c.mono())
                            .text_size(12.0)
                            .text_color(move || c.get().fg_subtle)
                            .truncate(true)
                            .min_width(0.0)
                            .flex_shrink(2.0)
                    },
                )),
        )
        .child(
            text_bound(right)
                .named("task-meta")
                .text_size(12.0)
                .tabular_nums(true)
                .nowrap(true)
                .flex_shrink(0.0)
                .text_color(move || {
                    let t = c.get();
                    if status() == TaskStatus::Failed {
                        t.status.red.fg
                    } else {
                        t.fg_subtle
                    }
                }),
        )
        .when_some(chevron, |d, is_open| {
            d.child(
                icon(Icon::ChevronDown)
                    .named("task-chevron")
                    .size(14.0)
                    .text_color(move || c.get().fg_subtle)
                    .rotate(move || if is_open() { 180.0 } else { 0.0 })
                    .transition(Properties::TRANSFORM)
                    .duration_ms(motion::DISCLOSE * 1000.0)
                    .ease(motion::EASE_OUT),
            )
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn todo_write_statuses_map_one_to_one() {
        assert_eq!(TaskStatus::from_name("in_progress"), Some(TaskStatus::InProgress));
        assert_eq!(TaskStatus::from_name("completed"), Some(TaskStatus::Done));
        assert_eq!(TaskStatus::from_name("pending"), Some(TaskStatus::Pending));
        assert_eq!(TaskStatus::from_name("nope"), None);
    }

    #[test]
    fn times_read_with_a_space_before_the_unit() {
        assert_eq!(time_label(Duration::from_millis(8_400)), "8.4 s");
        assert_eq!(time_label(Duration::from_secs(18)), "18 s");
        assert_eq!(time_label(Duration::from_secs(125)), "2 m 5 s");
    }
}
