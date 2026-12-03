//! Trace: every agent step on one vertical rail. A [`trace_step`] is one line: its status glyph on the rail, a
//! label in medium weight, a mono detail that truncates, and at the end its time or its status in a word. Ten
//! statuses. A step with details ([`TraceStep::details`]) is a disclosure; a failure or an approval request opens
//! it by itself, and its chevron shows on hover or focus only, so a long trace is not a column of arrows. A step
//! without details is a plain row with no disclosure machinery, so a trace of hundreds of steps stays light.
//! [`trace_item`] puts anything else (an inline tool call, reasoning) on the rail.
//!
//! The trace is an ordered list. Each row is heard status first ("Failed: Fetch api.tallyline.app"); failure is
//! never colour alone, the word Failed stands at the end of the row. The glyph crossfades only when the status
//! changes on screen: a trace that mounts finished is still.

use std::rc::Rc;
use std::time::Duration;

use gui::component::{dynamic_view, once, show};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{
    Bind, Callback, Computed, Div, Element, Icon, Model, Role, Signal, div, icon, provide, text_bound, use_context,
};
use shadcn::{CollapsibleOptions, collapsible};

use crate::agents::glyphs;
use crate::agents::parts::glyph_layer;
use crate::agents::step_timer::{StepTimerProps, step_timer};
use crate::motion;
use crate::theme::{ChatcnHandle, use_chatcn};

/// Where a step is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum TraceStatus {
    /// Not started: a hollow ring.
    #[default]
    Pending,
    /// Working: the spinner and its elapsed time.
    Running,
    /// Finished: its icon (a check by default) and its duration.
    Done,
    /// Failed: a red cross and the word.
    Error,
    /// Waiting for the user's approval: the hand.
    ApprovalRequested,
    /// Approved and running: the spinner, Approved, then the elapsed time.
    ApprovalResponded,
    /// Denied: the ban.
    Denied,
    /// Stopped before it finished.
    Cancelled,
    /// Trying again: the retry arrow and which attempt.
    Retrying,
    /// Left out: a dash.
    Skipped,
}

impl TraceStatus {
    /// Every status, in the order the docs list them.
    pub const ALL: [Self; 10] = [
        Self::Pending,
        Self::Running,
        Self::Done,
        Self::Error,
        Self::ApprovalRequested,
        Self::ApprovalResponded,
        Self::Denied,
        Self::Cancelled,
        Self::Retrying,
        Self::Skipped,
    ];

    /// The word a reader hears before the row: "Failed".
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Pending => "Pending",
            Self::Running => "Running",
            Self::Done => "Done",
            Self::Error => "Failed",
            Self::ApprovalRequested => "Needs approval",
            Self::ApprovalResponded => "Approved",
            Self::Denied => "Denied",
            Self::Cancelled => "Cancelled",
            Self::Retrying => "Retrying",
            Self::Skipped => "Skipped",
        }
    }

    /// Whether its clock runs: running or approved and running.
    #[must_use]
    pub const fn is_running(self) -> bool {
        matches!(self, Self::Running | Self::ApprovalResponded)
    }

    /// Whether it opens its details by itself: a failure or an approval request.
    #[must_use]
    pub const fn opens_itself(self) -> bool {
        matches!(self, Self::Error | Self::ApprovalRequested)
    }
}

/// Default rows, or the compact 28 px rows with dots that groups use.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum TraceDensity {
    /// 32 px rows with status glyphs.
    #[default]
    Default,
    /// 28 px rows with dots.
    Compact,
}

/// Which attempt a retrying step is on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub struct Attempt {
    /// This attempt, from 1.
    pub current: u32,
    /// How many it may make, when known.
    pub total: Option<u32>,
}

impl Attempt {
    /// Attempt `current` of `total`.
    #[must_use]
    pub const fn new(current: u32, total: Option<u32>) -> Self {
        Self { current, total }
    }
}

/// What a step shows.
#[derive(Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub struct TraceStepProps {
    /// Where it is.
    pub status: TraceStatus,
    /// What it does, in medium weight.
    pub label: String,
    /// A path, query or command, in mono; it truncates.
    pub detail: Option<String>,
    /// The glyph once done; a check when `None`.
    pub icon: Option<Icon>,
    /// Replaces the status words and the timer.
    pub meta: Option<String>,
    /// How long it took; measured while it runs when `None`.
    pub duration: Option<Duration>,
    /// When it started on `gui::clock`; when it started running here when `None`.
    pub started_at: Option<Duration>,
    /// Which attempt, shown while retrying.
    pub attempt: Option<Attempt>,
}

impl TraceStepProps {
    setters!(
        status: TraceStatus,
        label: String,
        detail: Option<String>,
        icon: Option<Icon>,
        meta: Option<String>,
        duration: Option<Duration>,
        started_at: Option<Duration>,
        attempt: Option<Attempt>,
    );

    /// A step labelled `label` in `status`.
    #[must_use]
    pub fn new(status: TraceStatus, label: impl Into<String>) -> Self {
        Self {
            status,
            label: label.into(),
            ..Self::default()
        }
    }
}

/// The density in scope, provided by [`trace`].
#[derive(Clone, Copy)]
struct TraceScope(Computed<bool>);

/// Whether the trace around is compact (tracked).
fn compact() -> impl Fn() -> bool + Copy + 'static {
    let scope = use_context::<TraceScope>().map(|s| s.0);
    move || scope.is_some_and(|s| s.get())
}

/// A rail of steps being built.
#[must_use]
pub struct Trace {
    density: Value<TraceDensity>,
    entries: Vec<TraceEntry>,
}

/// A trace: an ordered list of steps on one rail. Its last step draws no rail below itself.
pub fn trace() -> Trace {
    Trace {
        density: Value::Fixed(TraceDensity::Default),
        entries: Vec::new(),
    }
}

/// One entry of a trace: a step, an item, a group, or any element (a keyed list of steps).
pub struct TraceEntry(Box<dyn FnOnce(bool) -> Element>);

impl TraceEntry {
    /// An entry built knowing whether it is the trace's last (it then draws no rail below unless told to).
    pub(crate) fn new(f: impl FnOnce(bool) -> Element + 'static) -> Self {
        Self(Box::new(f))
    }
}

impl From<Element> for TraceEntry {
    fn from(e: Element) -> Self {
        Self::new(move |_| e)
    }
}

impl Trace {
    /// Default or compact rows (a value or a closure).
    pub fn density<M>(mut self, density: impl IntoValue<TraceDensity, M>) -> Self {
        self.density = density.into_value();
        self
    }

    /// Add an entry: a [`trace_step`], a [`trace_item`], a `trace_group`, or an element.
    pub fn child(mut self, entry: impl Into<TraceEntry>) -> Self {
        self.entries.push(entry.into());
        self
    }

    /// Add entries.
    pub fn children<E: Into<TraceEntry>>(mut self, entries: impl IntoIterator<Item = E>) -> Self {
        self.entries.extend(entries.into_iter().map(Into::into));
        self
    }
}

impl IntoElement for Trace {
    fn into_element(self) -> Element {
        let Self { density, entries } = self;
        let last = entries.len().saturating_sub(1);
        let entries: Vec<Element> = entries.into_iter().enumerate().map(|(i, e)| (e.0)(i == last)).collect();
        once::component(move || {
            let compact = Computed::new(move || crate::read(&density) == TraceDensity::Compact);
            provide(TraceScope(compact));
            div()
                .named("trace")
                .role(Role::List)
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .text_size(13.0)
                .children(entries)
        })
        .into_element()
    }
}

/// A step being built: its open state is the caller's (`open`) or its own (`default_open`).
#[must_use]
pub struct TraceStep {
    props: Value<TraceStepProps>,
    open: Bind<bool>,
    details: Option<Rc<dyn Fn() -> Element>>,
    connector: Option<bool>,
}

/// A step showing `props` (a value, or a closure that reads the run).
pub fn trace_step<M>(props: impl IntoValue<TraceStepProps, M>) -> TraceStep {
    TraceStep {
        props: props.into_value(),
        open: Bind::default(),
        details: None,
        connector: None,
    }
}

impl TraceStep {
    /// Whether the details are open is the caller's, both ways.
    pub fn open(mut self, open: impl Into<Model<bool>>) -> Self {
        self.open = self.open.with_model(open);
        self
    }

    /// The details start open (or not), kept by the step.
    pub fn default_open(mut self, open: bool) -> Self {
        self.open = self.open.with_default(open);
        self
    }

    /// Hears every change of the open state.
    pub fn on_open_change(mut self, f: impl Into<Callback<bool>>) -> Self {
        self.open = self.open.on_change(f);
        self
    }

    /// Details under the row, which make it a disclosure; built when it opens.
    pub fn details<E: IntoElement>(mut self, f: impl Fn() -> E + 'static) -> Self {
        self.details = Some(Rc::new(move || f().into_element()));
        self
    }

    /// Draw the rail down to the next entry. On, except for a trace's last entry.
    pub fn connector(mut self, on: bool) -> Self {
        self.connector = Some(on);
        self
    }
}

impl From<TraceStep> for TraceEntry {
    fn from(step: TraceStep) -> Self {
        Self::new(move |last| {
            let connector = step.connector.unwrap_or(!last);
            step.connector(connector).into_element()
        })
    }
}

/// The word at the end of a row, when the status has one instead of a time.
fn end_word(p: &TraceStepProps) -> Option<String> {
    if let Some(meta) = &p.meta {
        return Some(meta.clone());
    }
    match p.status {
        TraceStatus::Pending | TraceStatus::Running | TraceStatus::Done | TraceStatus::ApprovalResponded => None,
        TraceStatus::Retrying => Some(match p.attempt {
            Some(Attempt {
                current,
                total: Some(total),
            }) => format!("Retry {current} of {total}"),
            Some(Attempt { current, total: None }) => format!("Retry {current}"),
            None => "Retrying".to_owned(),
        }),
        s => Some(s.label().to_owned()),
    }
}

/// The glyph's colour.
fn tint(c: ChatcnHandle, s: TraceStatus) -> gui::Color {
    let t = c.get();
    match s {
        TraceStatus::Error => t.status.red.fg,
        TraceStatus::ApprovalRequested => t.status.amber.fg,
        TraceStatus::Retrying | TraceStatus::Running | TraceStatus::ApprovalResponded => t.status.blue.fg,
        TraceStatus::Done => t.fg_muted,
        TraceStatus::Pending | TraceStatus::Denied | TraceStatus::Cancelled | TraceStatus::Skipped => t.fg_subtle,
    }
}

/// One status glyph in its layer. `icon` is the glyph at rest (done).
pub(crate) fn status_glyph(c: ChatcnHandle, s: TraceStatus, rest: Icon, dots: bool, animate: bool) -> Div {
    if dots && matches!(s, TraceStatus::Done | TraceStatus::Pending | TraceStatus::Skipped) {
        let filled = s == TraceStatus::Done;
        return glyph_layer("trace-dot", animate).child(
            div()
                .size(6.0)
                .radius(3.0)
                .border(move || if filled { 0.0 } else { 1.0 })
                .border_color(move || c.get().border_strong)
                .background(move || filled.then(|| c.get().fg_subtle)),
        );
    }
    let (name, child): (&'static str, Element) = match s {
        TraceStatus::Pending => (
            "trace-pending",
            div()
                .size(8.0)
                .radius(4.0)
                .border(1.5)
                .border_color(move || c.get().fg_subtle)
                .into_element(),
        ),
        TraceStatus::Running | TraceStatus::ApprovalResponded => {
            ("trace-spinner", shadcn::spinner().size(13.0).into_element())
        }
        TraceStatus::Done => ("trace-done", icon(rest).into_element()),
        TraceStatus::Error => ("trace-failed", icon(Icon::CircleX).into_element()),
        TraceStatus::ApprovalRequested => ("trace-hand", icon(crate::icons::hand()).into_element()),
        TraceStatus::Denied => ("trace-denied", icon(crate::icons::ban()).into_element()),
        TraceStatus::Cancelled => ("trace-cancelled", icon(glyphs::circle_stop()).into_element()),
        TraceStatus::Retrying => ("trace-retrying", icon(Icon::RotateCw).into_element()),
        TraceStatus::Skipped => ("trace-skipped", icon(Icon::Minus).into_element()),
    };
    glyph_layer(name, animate).child(child)
}

/// What a row of the rail draws, shared by a step and a group.
pub(crate) struct Row {
    pub(crate) name: &'static str,
    pub(crate) status: Computed<TraceStatus>,
    /// The glyph at rest.
    pub(crate) rest: Computed<Icon>,
    pub(crate) label: Rc<dyn Fn() -> String>,
    pub(crate) detail: Rc<dyn Fn() -> Option<String>>,
    /// The word at the end, else the timer shows.
    pub(crate) word: Rc<dyn Fn() -> Option<String>>,
    pub(crate) timer: Element,
    pub(crate) details: Option<Rc<dyn Fn() -> Element>>,
    pub(crate) open: Bind<bool>,
    pub(crate) connector: bool,
    /// Whether the row opens itself on a failure or an approval request.
    pub(crate) auto_open: bool,
}

/// A row on the rail: the rail column (glyph, then the line down to the next entry) beside the line and its
/// details. Make it in an instance's setup.
pub(crate) fn rail_row(c: ChatcnHandle, row: Row) -> Div {
    let Row {
        name,
        status,
        rest,
        label,
        detail,
        word,
        timer,
        details,
        open,
        connector,
        auto_open,
    } = row;
    let dots = compact();
    let height = move || if dots() { 28.0 } else { 32.0 };
    let changed = Signal::new(false);
    let _seen = gui::watch(move || status.get(), move |_, _| changed.set(true));
    let spoken = {
        let (label, detail) = (label.clone(), detail.clone());
        move || {
            let detail = detail().map(|d| format!(" {d}")).unwrap_or_default();
            Some(format!("{}: {}{detail}", status.get().label(), label()))
        }
    };
    let glyph = div()
        .named("trace-glyph")
        .aria_hidden(true)
        .size(16.0)
        .flex_shrink(0.0)
        .position(Position::Relative)
        .icon_size(14.0)
        .text_color(move || tint(c, status.get()))
        .child(dynamic_view(
            move || (status.get(), rest.get(), dots()),
            move |(s, rest, dots)| status_glyph(c, *s, *rest, *dots, gui::untrack(|| changed.get())),
        ));
    let rail = div()
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .align_items(Align::Center)
        .width(16.0)
        .flex_shrink(0.0)
        .padding_top(move || (height() - 16.0) / 2.0)
        .child(glyph)
        .child(
            div()
                .named("trace-connector")
                .width(1.0)
                .flex_grow(1.0)
                .min_height(move || if connector { (height() - 16.0) / 2.0 } else { 0.0 })
                .margin_top(2.0)
                .background(move || connector.then(|| c.get().border)),
        );
    let line = move |chevron: Option<Rc<dyn Fn() -> bool>>, hover: Option<Interaction>| {
        let word_shown = word.clone();
        let word_text = word.clone();
        let detail_shown = detail.clone();
        let detail_text = detail.clone();
        let label = label.clone();
        div()
            .display(Display::Flex)
            .align_items(Align::Center)
            .gap(8.0)
            .height(height)
            .min_width(0.0)
            .child(
                text_bound(move || label())
                    .named("trace-label")
                    .font_weight(500)
                    .nowrap(true)
                    .text_color(move || match status.get() {
                        TraceStatus::Denied | TraceStatus::Cancelled | TraceStatus::Skipped => c.get().fg_muted,
                        _ => c.get().fg,
                    }),
            )
            .child(
                text_bound(move || detail_text().unwrap_or_default())
                    .named("trace-detail")
                    .display(move || {
                        if detail_shown().is_some() {
                            Display::Flex
                        } else {
                            Display::None
                        }
                    })
                    .font_family(move || c.mono())
                    .text_size(12.0)
                    .text_color(move || c.get().fg_subtle)
                    .truncate(true)
                    .flex_shrink(1.0)
                    .min_width(0.0),
            )
            .child(div().flex_grow(1.0))
            .child(
                div()
                    .named("trace-end")
                    .display(Display::Flex)
                    .text_size(12.0)
                    .nowrap(true)
                    .tabular_nums(true)
                    .text_color(move || {
                        if status.get() == TraceStatus::Error {
                            c.get().status.red.fg
                        } else {
                            c.get().fg_subtle
                        }
                    })
                    .child(
                        text_bound(move || word_text().unwrap_or_default())
                            .named("trace-word")
                            .display(move || {
                                if word_shown().is_some() {
                                    Display::Flex
                                } else {
                                    Display::None
                                }
                            }),
                    )
                    .child(
                        div()
                            .display(move || {
                                if word.clone()().is_some() {
                                    Display::None
                                } else {
                                    Display::Flex
                                }
                            })
                            .child(timer),
                    ),
            )
            .when_some(chevron, |d, is_open| {
                let shown = is_open.clone();
                d.child(
                    icon(Icon::ChevronDown)
                        .named("trace-chevron")
                        .size(14.0)
                        .flex_shrink(0.0)
                        .text_color(move || c.get().fg_subtle)
                        .opacity(move || {
                            let near = hover.is_some_and(|i| i.hovered() || i.focused());
                            if near || shown() { 1.0 } else { 0.0 }
                        })
                        .rotate(move || if is_open() { 180.0 } else { 0.0 })
                        .transition(Properties::TRANSFORM | Properties::OPACITY)
                        .duration_ms(motion::DISCLOSE * 1000.0)
                        .ease(motion::EASE_OUT),
                )
            })
    };
    let item = div()
        .named(name)
        .role(Role::ListItem)
        .aria_label(spoken)
        .display(Display::Flex)
        .gap(8.0)
        .child(rail);
    let Some(details) = details else {
        // A plain row: no disclosure machinery.
        return item.child(div().flex_grow(1.0).min_width(0.0).child(line(None, None)));
    };
    let open = once::use_model(open);
    if auto_open {
        let _auto = gui::watch(
            move || status.get(),
            move |s, _| {
                if s.opens_itself() {
                    open.set(true);
                }
            },
        );
        if gui::untrack(|| status.get()).opens_itself() && open.get_untracked() != Some(true) {
            open.set(true);
        }
    }
    let i = Interaction::new();
    let is_open: Rc<dyn Fn() -> bool> = Rc::new(move || open.get().unwrap_or(false));
    let header = line(Some(is_open), Some(i))
        .named("trace-header")
        .interaction(i)
        .cursor(Cursor::Pointer)
        .radius(move || c.get().radius.sm)
        .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)));
    let body = div()
        .named("trace-details")
        .padding_bottom(8.0)
        .text_color(move || c.get().fg)
        .animation(motion::fade_in(motion::DISCLOSE))
        .exit_animation(motion::exit(motion::FAST))
        .child(once::component(move || details()));
    let shown = Bind::value(move || open.get().unwrap_or(false)).on_change(move |v| open.set(v));
    let disclosure = collapsible(shown, CollapsibleOptions::default(), move |cx| {
        cx.column([cx.trigger(header), cx.content(body)])
    });
    item.child(div().flex_grow(1.0).min_width(0.0).child(disclosure))
}

impl IntoElement for TraceStep {
    fn into_element(self) -> Element {
        let Self {
            props,
            open,
            details,
            connector,
        } = self;
        let connector = connector.unwrap_or(true);
        once::component(move || {
            let c = use_chatcn();
            let data = Computed::new(move || crate::read(&props));
            let status = Computed::new(move || data.with(|p| p.status));
            let rest = Computed::new(move || data.with(|p| p.icon.unwrap_or(Icon::Check)));
            let timer = step_timer(move || {
                data.with(|p| {
                    StepTimerProps::default()
                        .running(p.status.is_running())
                        .started_at(p.started_at)
                        .duration(p.duration)
                        .placeholder(Some(
                            if p.status == TraceStatus::ApprovalResponded {
                                "Approved"
                            } else if p.status == TraceStatus::Running {
                                "Running"
                            } else {
                                ""
                            }
                            .to_owned(),
                        ))
                })
            })
            .into_element();
            let row = Row {
                name: "trace-step",
                status,
                rest,
                label: Rc::new(move || data.with(|p| p.label.clone())),
                detail: Rc::new(move || data.with(|p| p.detail.clone())),
                word: Rc::new(move || data.with(end_word)),
                timer,
                details,
                open,
                connector,
                auto_open: true,
            };
            rail_row(c, row)
        })
        .into_element()
    }
}

/// Anything on the rail (an inline tool call, reasoning), with the rail drawn on to the next entry.
#[must_use]
pub struct TraceItem {
    child: Element,
    connector: Option<bool>,
}

/// `child` on the rail.
pub fn trace_item(child: impl IntoElement) -> TraceItem {
    TraceItem {
        child: child.into_element(),
        connector: None,
    }
}

impl TraceItem {
    /// Draw the rail down to the next entry. On, except for a trace's last entry.
    pub fn connector(mut self, on: bool) -> Self {
        self.connector = Some(on);
        self
    }
}

impl From<TraceItem> for TraceEntry {
    fn from(item: TraceItem) -> Self {
        Self::new(move |last| {
            let connector = item.connector.unwrap_or(!last);
            item.connector(connector).into_element()
        })
    }
}

impl IntoElement for TraceItem {
    fn into_element(self) -> Element {
        let connector = self.connector.unwrap_or(true);
        let child = self.child;
        once::component(move || {
            let c = use_chatcn();
            div()
                .named("trace-item")
                .role(Role::ListItem)
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .child(child)
                .child(show(
                    move || connector,
                    move || {
                        div()
                            .width(16.0)
                            .height(8.0)
                            .display(Display::Flex)
                            .justify_content(Justify::Center)
                            .child(
                                div()
                                    .named("trace-connector")
                                    .width(1.0)
                                    .height(8.0)
                                    .background(move || c.get().border),
                            )
                    },
                ))
        })
        .into_element()
    }
}
