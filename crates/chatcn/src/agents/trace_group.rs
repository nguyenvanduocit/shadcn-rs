//! Trace group: consecutive steps folded into one line ("Read 6 files") on the rail, with a line beside it that
//! says what the agent is doing right now while the group runs, and its summary once it is done.
//!
//! The steps mount only while the group is open, inside a compact trace that scrolls past `max_height`, so a group
//! of hundreds stays light. The doing-now line swaps in place with no animation and is not a live region (a reader
//! would hear every file); the finished title is said once, politely. Only the group's own glyph crossfades, once,
//! when it finishes.

use std::rc::Rc;
use std::time::Duration;

use gui::component::once;
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Bind, Callback, Computed, Element, Icon, Model, div};

use crate::agents::glyphs;
use crate::agents::parts::announcer;
use crate::agents::step_timer::{StepTimerProps, step_timer};
use crate::agents::trace::{Row, TraceDensity, TraceEntry, TraceStatus, rail_row, trace};
use crate::theme::use_chatcn;

/// What a group shows.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct TraceGroupProps {
    /// Usually running, then done.
    pub status: TraceStatus,
    /// The summary once finished: "Read 6 files".
    pub title: String,
    /// The label while it runs; the title when `None`.
    pub active_title: Option<String>,
    /// What it is doing now, while it runs.
    pub current: Option<String>,
    /// Shown in place of `current` once finished.
    pub summary: Option<String>,
    /// The glyph at rest; a list tree when `None`.
    pub icon: Option<Icon>,
    /// How long it took; measured while it runs when `None`.
    pub duration: Option<Duration>,
    /// When it started on `gui::clock`; when it started running here when `None`.
    pub started_at: Option<Duration>,
    /// The list's height before it scrolls, in px. 352 (22 rem) by default.
    pub max_height: f32,
}

impl Default for TraceGroupProps {
    fn default() -> Self {
        Self {
            status: TraceStatus::Running,
            title: String::new(),
            active_title: None,
            current: None,
            summary: None,
            icon: None,
            duration: None,
            started_at: None,
            max_height: 352.0,
        }
    }
}

impl TraceGroupProps {
    setters!(
        status: TraceStatus,
        title: String,
        active_title: Option<String>,
        current: Option<String>,
        summary: Option<String>,
        icon: Option<Icon>,
        duration: Option<Duration>,
        started_at: Option<Duration>,
        max_height: f32,
    );

    /// A group titled `title` in `status`.
    #[must_use]
    pub fn new(status: TraceStatus, title: impl Into<String>) -> Self {
        Self {
            status,
            title: title.into(),
            ..Self::default()
        }
    }
}

/// A group being built: collapsed by default; open is the caller's (`open`) or its own (`default_open`).
#[must_use]
pub struct TraceGroup {
    props: Value<TraceGroupProps>,
    open: Bind<bool>,
    steps: Rc<dyn Fn() -> Vec<TraceEntry>>,
    connector: Option<bool>,
}

/// A group showing `props` (a value, or a closure that reads the run), its steps built by `steps` when it opens:
/// `trace_step`s, `trace_item`s, or an element (a keyed list of steps).
pub fn trace_group<M, E: Into<TraceEntry>>(
    props: impl IntoValue<TraceGroupProps, M>,
    steps: impl Fn() -> Vec<E> + 'static,
) -> TraceGroup {
    TraceGroup {
        props: props.into_value(),
        open: Bind::default(),
        steps: Rc::new(move || steps().into_iter().map(Into::into).collect()),
        connector: None,
    }
}

impl TraceGroup {
    /// Whether the steps are shown is the caller's, both ways.
    pub fn open(mut self, open: impl Into<Model<bool>>) -> Self {
        self.open = self.open.with_model(open);
        self
    }

    /// The steps start shown (or not), kept by the group.
    pub fn default_open(mut self, open: bool) -> Self {
        self.open = self.open.with_default(open);
        self
    }

    /// Hears every change of the open state.
    pub fn on_open_change(mut self, f: impl Into<Callback<bool>>) -> Self {
        self.open = self.open.on_change(f);
        self
    }

    /// Draw the rail down to the next entry. On, except for a trace's last entry.
    pub fn connector(mut self, on: bool) -> Self {
        self.connector = Some(on);
        self
    }
}

impl From<TraceGroup> for TraceEntry {
    fn from(group: TraceGroup) -> Self {
        Self::new(move |last| {
            let connector = group.connector.unwrap_or(!last);
            group.connector(connector).into_element()
        })
    }
}

impl IntoElement for TraceGroup {
    fn into_element(self) -> Element {
        let Self {
            props,
            open,
            steps,
            connector,
        } = self;
        let connector = connector.unwrap_or(true);
        once::component(move || {
            let c = use_chatcn();
            let data = Computed::new(move || crate::read(&props));
            let status = Computed::new(move || data.with(|p| p.status));
            let rest = Computed::new(move || data.with(|p| p.icon.unwrap_or_else(glyphs::list_tree)));
            let timer = step_timer(move || {
                data.with(|p| {
                    StepTimerProps::default()
                        .running(p.status.is_running())
                        .started_at(p.started_at)
                        .duration(p.duration)
                })
            })
            .into_element();
            let running = move || status.get().is_running();
            let max_height = move || data.with(|p| p.max_height);
            let list = Rc::new(move || {
                let steps = steps.clone();
                div()
                    .named("trace-group-steps")
                    .max_height(move || Length::Px(max_height()))
                    .overflow(Overflow::Scroll)
                    .child(trace().density(TraceDensity::Compact).children(steps()))
                    .into_element()
            });
            let row = Row {
                name: "trace-group",
                status,
                rest,
                label: Rc::new(move || {
                    data.with(|p| {
                        if p.status.is_running() {
                            p.active_title.clone().unwrap_or_else(|| p.title.clone())
                        } else {
                            p.title.clone()
                        }
                    })
                }),
                detail: Rc::new(move || {
                    data.with(|p| {
                        if p.status.is_running() {
                            p.current.clone()
                        } else {
                            p.summary.clone()
                        }
                    })
                }),
                word: Rc::new(move || {
                    data.with(|p| {
                        matches!(
                            p.status,
                            TraceStatus::Error
                                | TraceStatus::ApprovalRequested
                                | TraceStatus::Denied
                                | TraceStatus::Cancelled
                                | TraceStatus::Skipped
                        )
                        .then(|| p.status.label().to_owned())
                    })
                }),
                timer,
                details: Some(list),
                open,
                connector,
                auto_open: false,
            };
            div()
                .position(Position::Relative)
                .child(rail_row(c, row))
                .child(announcer("trace-group-done", move || {
                    (!running() && status.get() == TraceStatus::Done).then(|| data.with(|p| p.title.clone()))
                }))
        })
        .into_element()
    }
}
