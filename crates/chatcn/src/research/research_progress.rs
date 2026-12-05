//! Research progress: a deep research run from its plan to its report. A status glyph and the question, the time and
//! the sources read, four phases (planning, searching, reading, writing), the page or search happening now, the plan,
//! a collapsed activity log, and Cancel, Open report or Retry research by status.
//!
//! The phases and the plan are ordered lists; the current item is `aria-current="step"` and a done one says so. A
//! polite live region says each phase change and the result once; the source count is never announced. The live line
//! fades in over 150 ms when it changes (opacity only under reduced motion), status glyphs swap with a 150 ms fade,
//! and counters change in place. The log opens over 200 ms and follows new entries only while it is at its bottom.

use std::time::Duration;

use gui::component::{dynamic_view, each, once, show};
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{
    AriaCurrent, Callback, ComponentElement, Computed, Div, Element, Icon, Role, ScrollHandle, Signal, div, icon, text,
    text_bound,
};
use shadcn::{ButtonSize, ButtonVariant, ShimmerExt, button};

use crate::agents::{StepTimerProps, step_timer};
use crate::motion;
use crate::research::glyphs;
use crate::research::parts::{Latest, announcer};
use crate::theme::{ChatcnHandle, use_chatcn};

/// Where a research run is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum ResearchStatus {
    /// Waiting for a slot.
    Queued,
    /// Working through its phases.
    #[default]
    Running,
    /// Finished with a report.
    Complete,
    /// Stopped by the user.
    Cancelled,
    /// Ended with an error.
    Failed,
}

impl ResearchStatus {
    /// Every status, in the order the docs list them.
    pub const ALL: [Self; 5] = [
        Self::Queued,
        Self::Running,
        Self::Complete,
        Self::Cancelled,
        Self::Failed,
    ];

    /// Whether Cancel applies: queued or running.
    #[must_use]
    pub const fn is_live(self) -> bool {
        matches!(self, Self::Queued | Self::Running)
    }
}

/// A phase of a run. Earlier phases than the current one read as done.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
pub enum ResearchPhase {
    /// Making the plan.
    #[default]
    Planning,
    /// Searching for sources.
    Searching,
    /// Reading them.
    Reading,
    /// Writing the report.
    Writing,
}

impl ResearchPhase {
    /// The four phases in order.
    pub const ALL: [Self; 4] = [Self::Planning, Self::Searching, Self::Reading, Self::Writing];

    /// Its word: "Searching".
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Planning => "Planning",
            Self::Searching => "Searching",
            Self::Reading => "Reading",
            Self::Writing => "Writing",
        }
    }
}

/// Where a plan step is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum ResearchStepStatus {
    /// Not reached.
    #[default]
    Pending,
    /// Being worked on.
    Active,
    /// Finished.
    Done,
    /// Passed over.
    Skipped,
}

/// One step of the plan.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct ResearchPlanStep {
    /// Its id, stable across updates.
    pub id: String,
    /// What it does.
    pub title: String,
    /// Where it is.
    pub status: ResearchStepStatus,
}

impl ResearchPlanStep {
    setters!(id: String, title: String, status: ResearchStepStatus);

    /// Step `id` titled `title`, pending.
    #[must_use]
    pub fn new(id: impl Into<String>, title: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            status: ResearchStepStatus::Pending,
        }
    }
}

/// What a live line or a log entry is doing.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum ResearchActivityKind {
    /// A web search; the text is the query.
    #[default]
    Search,
    /// A page being read; the text is its title.
    Read,
    /// Thinking or writing; the text says about what.
    Think,
}

impl ResearchActivityKind {
    /// The words before the text on the live line.
    #[must_use]
    pub const fn verb(self) -> &'static str {
        match self {
            Self::Search => "Searching the web",
            Self::Read => "Reading",
            Self::Think => "Thinking",
        }
    }

    fn glyph(self) -> Icon {
        match self {
            Self::Search => Icon::Search,
            Self::Read => Icon::FileText,
            Self::Think => Icon::Sparkles,
        }
    }
}

/// The live line: what the run does right now.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct ResearchCurrent {
    /// A search, a read or a thought.
    pub kind: ResearchActivityKind,
    /// The query, the page's title, or the thought.
    pub text: String,
    /// The page read, when there is one.
    pub url: Option<String>,
}

impl ResearchCurrent {
    setters!(kind: ResearchActivityKind, text: String, url: Option<String>);

    /// `kind` of `text`.
    #[must_use]
    pub fn new(kind: ResearchActivityKind, text: impl Into<String>) -> Self {
        Self {
            kind,
            text: text.into(),
            url: None,
        }
    }
}

/// An entry of the activity log.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct ResearchActivity {
    /// Its id, stable across updates.
    pub id: String,
    /// A search or a read.
    pub kind: ResearchActivityKind,
    /// The query or the page's title.
    pub text: String,
    /// The page, for a read.
    pub url: Option<String>,
}

impl ResearchActivity {
    setters!(id: String, kind: ResearchActivityKind, text: String, url: Option<String>);

    /// Entry `id`: `kind` of `text`.
    #[must_use]
    pub fn new(id: impl Into<String>, kind: ResearchActivityKind, text: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            kind,
            text: text.into(),
            url: None,
        }
    }
}

/// What a research progress card shows.
#[derive(Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub struct ResearchProgressProps {
    /// The question or topic.
    pub title: String,
    /// Where the run is.
    pub status: ResearchStatus,
    /// The phase it is in (or stopped in).
    pub phase: ResearchPhase,
    /// Other words for phases.
    pub phase_labels: Vec<(ResearchPhase, String)>,
    /// The plan.
    pub plan: Vec<ResearchPlanStep>,
    /// Sources read so far, shown as given (no count-up).
    pub sources_read: Option<u64>,
    /// Sources found so far.
    pub sources_found: Option<u64>,
    /// The live line.
    pub current: Option<ResearchCurrent>,
    /// The searches and reads, for the log.
    pub activity: Vec<ResearchActivity>,
    /// When the run started on `gui::clock`; measured from when it started running here when `None`.
    pub started_at: Option<Duration>,
    /// How long it ran; measured when `None`.
    pub duration: Option<Duration>,
    /// What went wrong, for `Failed`.
    pub error: Option<String>,
    /// One line on `Complete`.
    pub summary: Option<String>,
    /// When a queued run will start ("starts when a research slot frees up").
    pub queued_note: Option<String>,
    /// The report button's words; "Open report" (or "Open partial report" when cancelled) by default.
    pub report_label: Option<String>,
    /// Cancel, offered while queued or running.
    pub on_cancel: Option<Callback<()>>,
    /// Open the report, on `Complete` and `Cancelled`.
    pub on_open_report: Option<Callback<()>>,
    /// Retry, on `Failed`.
    pub on_retry: Option<Callback<()>>,
}

impl ResearchProgressProps {
    setters!(
        title: String,
        status: ResearchStatus,
        phase: ResearchPhase,
        phase_labels: Vec<(ResearchPhase, String)>,
        plan: Vec<ResearchPlanStep>,
        sources_read: Option<u64>,
        sources_found: Option<u64>,
        current: Option<ResearchCurrent>,
        activity: Vec<ResearchActivity>,
        started_at: Option<Duration>,
        duration: Option<Duration>,
        error: Option<String>,
        summary: Option<String>,
        queued_note: Option<String>,
        report_label: Option<String>,
    );

    /// A run about `title` in `status`.
    #[must_use]
    pub fn new(title: impl Into<String>, status: ResearchStatus) -> Self {
        Self {
            title: title.into(),
            status,
            ..Self::default()
        }
    }

    /// Set [`on_cancel`](Self::on_cancel).
    #[must_use]
    pub fn on_cancel(mut self, f: impl Fn() + 'static) -> Self {
        self.on_cancel = Some(Callback::new(move |()| f()));
        self
    }

    /// Set [`on_open_report`](Self::on_open_report).
    #[must_use]
    pub fn on_open_report(mut self, f: impl Fn() + 'static) -> Self {
        self.on_open_report = Some(Callback::new(move |()| f()));
        self
    }

    /// Set [`on_retry`](Self::on_retry).
    #[must_use]
    pub fn on_retry(mut self, f: impl Fn() + 'static) -> Self {
        self.on_retry = Some(Callback::new(move |()| f()));
        self
    }

    /// The word shown for `phase`.
    #[must_use]
    pub fn phase_label(&self, phase: ResearchPhase) -> String {
        self.phase_labels
            .iter()
            .find(|(p, _)| *p == phase)
            .map_or_else(|| phase.label().to_owned(), |(_, l)| l.clone())
    }

    /// Whether `phase` reads as done: every phase on `Complete`, the earlier ones otherwise (none while queued).
    #[must_use]
    pub fn phase_done(&self, phase: ResearchPhase) -> bool {
        match self.status {
            ResearchStatus::Complete => true,
            ResearchStatus::Queued => false,
            _ => phase < self.phase,
        }
    }

    /// Whether `phase` is the current one (the one the run is in, or stopped in).
    #[must_use]
    pub fn phase_current(&self, phase: ResearchPhase) -> bool {
        !matches!(self.status, ResearchStatus::Queued | ResearchStatus::Complete) && phase == self.phase
    }

    /// What the live region says: the phase while running, the result once it ends.
    #[must_use]
    pub fn announcement(&self) -> String {
        match self.status {
            ResearchStatus::Queued => "Research queued".to_owned(),
            ResearchStatus::Running => self.phase_label(self.phase),
            ResearchStatus::Complete => "Research complete".to_owned(),
            ResearchStatus::Cancelled => "Research cancelled".to_owned(),
            ResearchStatus::Failed => "Research failed".to_owned(),
        }
    }
}

/// A research progress card showing `props` (a value, or a closure that reads the run's data part).
#[must_use]
pub fn research_progress<M>(props: impl IntoValue<ResearchProgressProps, M>) -> ComponentElement {
    let props = props.into_value();
    once::component(move || {
        let c = use_chatcn();
        let latest = Latest::new(props.clone());
        let data = Computed::new(move || crate::read(&props));
        let status = Computed::new(move || data.with(|p| p.status));
        // Structure reads the status from `data` itself, not through the deduped `status` (issue 310, GUI-SHOW-DEDUP:
        // a branch under a condition on an equal-deduped Computed misses its own updates).
        let st = move || data.with(|p| p.status);
        // A glyph swaps with a fade only once the status changed on screen, never on first paint.
        let changed = Signal::new(false);
        let _seen = gui::watch(move || status.get(), move |_, _| changed.set(true));
        div()
            .named("research-progress")
            .position(Position::Relative)
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .gap(14.0)
            .padding(16.0)
            .border(1.0)
            .border_color(move || c.get().border)
            .radius(move || c.get().radius.xl)
            .background(move || c.get().card)
            .text_color(move || c.get().fg)
            .text_size(13.0)
            .child(announcer("research-progress-announce", move || {
                Some(data.with(ResearchProgressProps::announcement))
            }))
            .child(header(c, data, status, changed, latest))
            .child(phases(c, data))
            .child(show(
                move || st() == ResearchStatus::Running && data.with(|p| p.current.is_some()),
                move || live_line(c, data),
            ))
            .child(show(
                move || st() == ResearchStatus::Failed && data.with(|p| p.error.is_some()),
                move || {
                    text_bound(move || data.with(|p| p.error.clone().unwrap_or_default()))
                        .named("research-progress-error")
                        .line_height(LineHeight::Px(20.0))
                        .text_color(move || c.get().fg_muted)
                },
            ))
            .child(show(
                move || st() == ResearchStatus::Complete,
                move || done_row(c, data, latest),
            ))
            .child(show(
                move || st() != ResearchStatus::Complete && data.with(|p| !p.plan.is_empty()),
                move || plan(c, data),
            ))
            .child(show(
                move || data.with(|p| !p.activity.is_empty()),
                move || activity_log(c, data),
            ))
            .child(show(
                move || {
                    data.with(|p| {
                        (p.status == ResearchStatus::Cancelled && p.on_open_report.is_some())
                            || (p.status == ResearchStatus::Failed && p.on_retry.is_some())
                    })
                },
                move || footer(data, latest),
            ))
    })
}

/// The glyph, the title, the meta line and Cancel.
fn header(
    c: ChatcnHandle,
    data: Computed<ResearchProgressProps>,
    status: Computed<ResearchStatus>,
    changed: Signal<bool>,
    latest: Latest<ResearchProgressProps>,
) -> Div {
    // Structure reads the status from `data` (see the component).
    let st = move || data.with(|p| p.status);
    let timer = move || {
        step_timer(move || {
            data.with(|p| {
                StepTimerProps::default()
                    .running(p.status == ResearchStatus::Running)
                    .started_at(p.started_at)
                    .duration(p.duration)
                    .show_after(Duration::ZERO)
                    .placeholder(Some("0 s".to_owned()))
                    .precise(false)
            })
        })
    };
    div()
        .display(Display::Flex)
        .align_items(Align::Start)
        .gap(10.0)
        .child(
            div()
                .named("research-progress-glyph")
                .aria_hidden(true)
                .size(16.0)
                .margin_top(2.0)
                .flex_shrink(0.0)
                .position(Position::Relative)
                .icon_size(16.0)
                .text_color(move || match status.get() {
                    ResearchStatus::Failed => c.get().status.red.fg,
                    ResearchStatus::Running | ResearchStatus::Complete => c.get().fg,
                    ResearchStatus::Queued | ResearchStatus::Cancelled => c.get().fg_muted,
                })
                .child(dynamic_view(st, move |s| glyph(*s, gui::untrack(|| changed.get())))),
        )
        .child(
            div()
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .gap(2.0)
                .flex_grow(1.0)
                .min_width(0.0)
                .child(
                    text_bound(move || data.with(|p| p.title.clone()))
                        .named("research-progress-title")
                        .role(Role::Heading)
                        .text_size(14.0)
                        .font_weight(500),
                )
                .child(
                    div()
                        .named("research-progress-meta")
                        .display(Display::Flex)
                        .flex_wrap(true)
                        .align_items(Align::Center)
                        .gap(6.0)
                        .text_size(12.0)
                        .text_color(move || c.get().fg_subtle)
                        .tabular_nums(true)
                        .child(show(
                            move || st() != ResearchStatus::Running,
                            move || {
                                text_bound(move || data.with(status_words))
                                    .named("research-progress-status")
                                    .text_color(move || {
                                        if status.get() == ResearchStatus::Failed {
                                            c.get().status.red.fg
                                        } else {
                                            c.get().fg_muted
                                        }
                                    })
                            },
                        ))
                        .child(show(
                            move || !matches!(st(), ResearchStatus::Queued),
                            move || {
                                div()
                                    .display(Display::Flex)
                                    .gap(6.0)
                                    .child(show(move || st() != ResearchStatus::Running, dot))
                                    .child(div().named("research-progress-time").child(timer()))
                                    .child(dot())
                                    .child(
                                        text_bound(move || data.with(sources_words)).named("research-progress-sources"),
                                    )
                            },
                        )),
                ),
        )
        .child(show(
            move || st().is_live() && data.with(|p| p.on_cancel.is_some()),
            move || {
                button(ButtonVariant::Ghost, ButtonSize::Sm)
                    .named("research-progress-cancel")
                    .child("Cancel")
                    .on_click(move |_| {
                        if let Some(f) = latest.now(|p| p.status.is_live().then(|| p.on_cancel.clone()).flatten()) {
                            let _ = f.call(());
                        }
                    })
            },
        ))
}

fn dot() -> gui::Text {
    text("\u{b7}").aria_hidden(true)
}

/// The status word for a run that is not running.
fn status_words(p: &ResearchProgressProps) -> String {
    match p.status {
        ResearchStatus::Queued => p.queued_note.clone().unwrap_or_else(|| "Queued".to_owned()),
        ResearchStatus::Running => String::new(),
        ResearchStatus::Complete => "Research complete".to_owned(),
        ResearchStatus::Cancelled => "Cancelled".to_owned(),
        ResearchStatus::Failed => "Failed".to_owned(),
    }
}

/// "0 of 96 sources read" while running, "64 sources read" after.
fn sources_words(p: &ResearchProgressProps) -> String {
    let read = p.sources_read.unwrap_or(0);
    match (p.status, p.sources_found) {
        (ResearchStatus::Running, Some(found)) => format!("{read} of {found} sources read"),
        _ if read == 1 => "1 source read".to_owned(),
        _ => format!("{read} sources read"),
    }
}

fn glyph(s: ResearchStatus, animate: bool) -> Div {
    let (name, child): (&'static str, Element) = match s {
        ResearchStatus::Queued => ("research-progress-queued", icon(Icon::Circle).into_element()),
        ResearchStatus::Running => ("research-progress-spinner", shadcn::spinner().size(14.0).into_element()),
        ResearchStatus::Complete => ("research-progress-complete", icon(Icon::CircleCheck).into_element()),
        ResearchStatus::Cancelled => (
            "research-progress-cancelled",
            icon(glyphs::circle_stop()).into_element(),
        ),
        ResearchStatus::Failed => ("research-progress-failed", icon(Icon::CircleX).into_element()),
    };
    let layer = div()
        .named(name)
        .position(Position::Absolute)
        .inset(0.0)
        .display(Display::Flex)
        .align_items(Align::Center)
        .justify_content(Justify::Center)
        .exit_animation(motion::exit(motion::exit_of(motion::FAST)))
        .child(child);
    if animate {
        layer.animation(motion::swap_in(0.9))
    } else {
        layer
    }
}

/// The four phases as an ordered list: a rule over each, done ones with a check.
fn phases(c: ChatcnHandle, data: Computed<ResearchProgressProps>) -> Div {
    div()
        .named("research-progress-phases")
        .role(Role::List)
        .aria_label("Phases".to_owned())
        .display(Display::Flex)
        .gap(6.0)
        .children(ResearchPhase::ALL.map(|phase| {
            let done = move || data.with(|p| p.phase_done(phase));
            let current = move || data.with(|p| p.phase_current(phase));
            div()
                .named("research-progress-phase")
                .role(Role::ListItem)
                .aria_current(move || current().then_some(AriaCurrent::Step))
                .aria_label(move || {
                    data.with(|p| {
                        let word = p.phase_label(phase);
                        Some(if p.phase_done(phase) {
                            format!("{word}, done")
                        } else {
                            word
                        })
                    })
                })
                .flex_basis(Length::Px(0.0))
                .flex_grow(1.0)
                .min_width(0.0)
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .gap(8.0)
                .child(div().aria_hidden(true).height(2.0).radius(1.0).background(move || {
                    let t = c.get();
                    if current() {
                        t.fg
                    } else if done() {
                        t.fg_subtle
                    } else {
                        t.border
                    }
                }))
                .child(
                    div()
                        .aria_hidden(true)
                        .display(Display::Flex)
                        .align_items(Align::Center)
                        .gap(4.0)
                        .text_size(12.0)
                        .icon_size(12.0)
                        .font_weight(move || if current() { 500 } else { 400 })
                        .text_color(move || {
                            let t = c.get();
                            if current() {
                                t.fg
                            } else if done() {
                                t.fg_muted
                            } else {
                                t.fg_subtle
                            }
                        })
                        .child(text_bound(move || data.with(|p| p.phase_label(phase))).nowrap(true))
                        .child(show(done, || icon(Icon::Check))),
                )
        }))
}

/// The live line: the verb shimmering, the glyph, and the text, fading in when it changes.
fn live_line(c: ChatcnHandle, data: Computed<ResearchProgressProps>) -> Div {
    let current = Computed::new(move || data.with(|p| p.current.clone().unwrap_or_default()));
    // The line fades in when it changes on screen, not on first paint.
    let changed = Signal::new(false);
    let _seen = gui::watch(move || current.get(), move |_, _| changed.set(true));
    div()
        .named("research-progress-live")
        .min_height(20.0)
        .child(dynamic_view(
            move || current.get(),
            move |now: &ResearchCurrent| {
                let animate = gui::untrack(|| changed.get());
                let line = div()
                    .named("research-progress-current")
                    .display(Display::Flex)
                    .align_items(Align::Center)
                    .gap(8.0)
                    .min_width(0.0)
                    .child(
                        text(now.kind.verb())
                            .nowrap(true)
                            .text_color(move || c.get().fg_subtle)
                            .shimmer(motion::shimmer()),
                    )
                    .child(
                        div()
                            .aria_hidden(true)
                            .icon_size(13.0)
                            .text_color(move || c.get().fg_subtle)
                            .child(icon(now.kind.glyph())),
                    )
                    .child(
                        text(now.text.clone())
                            .named("research-progress-current-text")
                            .line_clamp(1)
                            .min_width(0.0),
                    );
                if animate {
                    line.animation(motion::fade_in(motion::FAST))
                } else {
                    line
                }
            },
        ))
}

/// The plan as an ordered list.
fn plan(c: ChatcnHandle, data: Computed<ResearchProgressProps>) -> Div {
    div()
        .named("research-progress-plan")
        .role(Role::List)
        .aria_label("Plan".to_owned())
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(10.0)
        .child(each(
            move || data.with(|p| p.plan.clone()),
            |s| s.id.clone(),
            move |row| {
                let st = move || row.with_item(|s| s.status);
                div()
                    .named("research-progress-step")
                    .role(Role::ListItem)
                    .aria_current(move || (st() == ResearchStepStatus::Active).then_some(AriaCurrent::Step))
                    .aria_label(move || {
                        row.with_item(|s| {
                            Some(match s.status {
                                ResearchStepStatus::Done => format!("{}, done", s.title),
                                ResearchStepStatus::Skipped => format!("{}, skipped", s.title),
                                _ => s.title.clone(),
                            })
                        })
                    })
                    .display(Display::Flex)
                    .align_items(Align::Center)
                    .gap(10.0)
                    .child(
                        div()
                            .aria_hidden(true)
                            .size(14.0)
                            .position(Position::Relative)
                            .icon_size(14.0)
                            .text_color(move || match st() {
                                ResearchStepStatus::Active => c.get().fg,
                                _ => c.get().fg_subtle,
                            })
                            .child(dynamic_view(st, |s: &ResearchStepStatus| {
                                let g = match s {
                                    ResearchStepStatus::Pending => icon(Icon::Circle),
                                    ResearchStepStatus::Active => icon(Icon::CircleDot),
                                    ResearchStepStatus::Done => icon(Icon::CircleCheck),
                                    ResearchStepStatus::Skipped => icon(glyphs::circle_slash()),
                                };
                                div()
                                    .position(Position::Absolute)
                                    .inset(0.0)
                                    .animation(motion::fade_in(motion::FAST))
                                    .child(g)
                            })),
                    )
                    .child(
                        text_bound(move || row.with_item(|s| s.title.clone()))
                            .aria_hidden(true)
                            .font_weight(move || if st() == ResearchStepStatus::Active { 500 } else { 400 })
                            .line_through(move || st() == ResearchStepStatus::Skipped)
                            .text_color(move || match st() {
                                ResearchStepStatus::Active => c.get().fg,
                                _ => c.get().fg_muted,
                            }),
                    )
            },
        ))
}

/// Complete: the summary and Open report.
fn done_row(c: ChatcnHandle, data: Computed<ResearchProgressProps>, latest: Latest<ResearchProgressProps>) -> Div {
    div()
        .display(Display::Flex)
        .align_items(Align::Center)
        .gap(12.0)
        .child(
            text_bound(move || data.with(|p| p.summary.clone().unwrap_or_default()))
                .named("research-progress-summary")
                .flex_grow(1.0)
                .min_width(0.0)
                .line_height(LineHeight::Px(20.0))
                .text_color(move || c.get().fg_muted),
        )
        .child(show(
            move || data.with(|p| p.on_open_report.is_some()),
            move || report_button(data, latest, ButtonVariant::Default),
        ))
}

fn report_button(
    data: Computed<ResearchProgressProps>,
    latest: Latest<ResearchProgressProps>,
    variant: ButtonVariant,
) -> shadcn::Button {
    button(variant, ButtonSize::Sm)
        .named("research-progress-report")
        .icon_end(icon(Icon::ArrowRight))
        .child(text_bound(move || {
            data.with(|p| {
                p.report_label.clone().unwrap_or_else(|| {
                    if p.status == ResearchStatus::Cancelled {
                        "Open partial report".to_owned()
                    } else {
                        "Open report".to_owned()
                    }
                })
            })
        }))
        .on_click(move |_| {
            let f = latest.now(|p| {
                matches!(p.status, ResearchStatus::Complete | ResearchStatus::Cancelled)
                    .then(|| p.on_open_report.clone())
                    .flatten()
            });
            if let Some(f) = f {
                let _ = f.call(());
            }
        })
}

/// Cancelled: Open partial report. Failed: Retry research.
fn footer(data: Computed<ResearchProgressProps>, latest: Latest<ResearchProgressProps>) -> Div {
    div()
        .display(Display::Flex)
        .justify_content(Justify::End)
        .child(dynamic_view(
            move || data.with(|p| p.status),
            move |s: &ResearchStatus| {
                if *s == ResearchStatus::Failed {
                    button(ButtonVariant::Outline, ButtonSize::Sm)
                        .named("research-progress-retry")
                        .icon_start(icon(Icon::RotateCcw))
                        .child("Retry research")
                        .on_click(move |_| {
                            let f = latest.now(|p| (p.status == ResearchStatus::Failed).then(|| p.on_retry.clone()));
                            if let Some(f) = f.flatten() {
                                let _ = f.call(());
                            }
                        })
                        .into_element()
                } else {
                    report_button(data, latest, ButtonVariant::Outline).into_element()
                }
            },
        ))
}

/// The activity log: a toggle with the count, and the entries in a box that follows its bottom.
fn activity_log(c: ChatcnHandle, data: Computed<ResearchProgressProps>) -> Div {
    let open = Signal::new(false);
    div()
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(8.0)
        .child(
            div()
                .named("research-progress-activity-toggle")
                .role(Role::Button)
                .focusable()
                .aria_expanded(move || Some(open.get()))
                .aria_label(move || Some(format!("Activity, {}", data.with(|p| p.activity.len()))))
                .with_interaction(|d, i| {
                    d.ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
                        .text_color(move || if i.hovered() { c.get().fg } else { c.get().fg_muted })
                })
                .cursor(Cursor::Pointer)
                .align_self(Align::Start)
                .display(Display::Flex)
                .align_items(Align::Center)
                .gap(6.0)
                .radius(move || c.get().radius.xs)
                .text_size(12.0)
                .icon_size(12.0)
                .on_click(move |_| open.update(|o| *o = !*o))
                .on_key_down(move |ev| {
                    if ev.is(gui::NamedKey::Enter) || ev.is(gui::NamedKey::Space) {
                        open.update(|o| *o = !*o);
                        true
                    } else {
                        false
                    }
                })
                .child(text("Activity"))
                .child(
                    text_bound(move || data.with(|p| p.activity.len().to_string()))
                        .tabular_nums(true)
                        .text_color(move || c.get().fg_subtle),
                )
                .child(
                    div()
                        .rotate(move || if open.get() { 180.0 } else { 0.0 })
                        .transition(Properties::TRANSFORM)
                        .duration_ms(motion::DISCLOSE * 1000.0)
                        .child(icon(Icon::ChevronDown)),
                ),
        )
        .child(show(move || open.get(), move || log(c, data)))
}

fn log(c: ChatcnHandle, data: Computed<ResearchProgressProps>) -> Div {
    let scroll = ScrollHandle::new();
    follow(scroll);
    div()
        .named("research-progress-activity")
        .role(Role::Log)
        .track_scroll(&scroll)
        .focusable()
        .aria_label("Activity".to_owned())
        .max_height(180.0)
        .overflow(Overflow::Scroll)
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(6.0)
        .padding(10.0)
        .radius(move || c.get().radius.md)
        .background(move || c.get().inset)
        .text_size(12.0)
        .animation(motion::enter(motion::DISCLOSE))
        .child(each(
            move || data.with(|p| p.activity.clone()),
            |a| a.id.clone(),
            move |row| {
                div()
                    .named("research-progress-entry")
                    .display(Display::Flex)
                    .align_items(Align::Center)
                    .gap(8.0)
                    .min_width(0.0)
                    .child(
                        div()
                            .aria_hidden(true)
                            .icon_size(12.0)
                            .text_color(move || c.get().fg_subtle)
                            .child(dynamic_view(
                                move || row.with_item(|a| a.kind),
                                |k: &ResearchActivityKind| icon(k.glyph()),
                            )),
                    )
                    .child(
                        text_bound(move || row.with_item(|a| a.text.clone()))
                            .line_clamp(1)
                            .min_width(0.0)
                            .text_color(move || c.get().fg_muted),
                    )
            },
        ))
}

/// Follow the bottom while the reader is there: entries added while it is at the bottom scroll it to the end.
pub(crate) fn follow(scroll: ScrollHandle) {
    let following = Signal::new(true);
    let last_max = Signal::new(0.0_f32);
    scroll.on_layout(move |l| {
        let max = l.max.1;
        let at_bottom = l.offset.1 >= max - 2.0;
        let grew = max > last_max.get_untracked() + 0.5;
        last_max.set(max);
        if !grew {
            following.set(at_bottom);
            return false;
        }
        if following.get_untracked() && !at_bottom {
            scroll.scroll_to((0.0, f32::MAX));
            return true;
        }
        false
    });
}
