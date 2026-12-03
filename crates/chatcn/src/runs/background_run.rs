//! Background run: a card for an agent task that runs detached. What it is and where it runs (set small in mono),
//! the latest step, the elapsed time, a 2 px progress line along the bottom and the actions of its state: Cancel
//! while queued, Cancel and Open while running, Cancel and Respond while it needs input, Open once done, Retry and
//! Open once failed. Without `progress` or `steps` the line is indeterminate.
//!
//! The card is an `article` named by its title. The status word is a polite live region; the step line is not, so
//! it never chatters. The progress line is a `progressbar`, with a value only when determinate. The step line
//! crossfades with a 4 px rise over 200 ms, the glyph swaps over 150 ms, the fill moves over 280 ms; the
//! indeterminate segment slides, and sits still under reduced motion.
//!
//! [`BackgroundRunData`] is a run as Run inbox lists it too.

use std::rc::Rc;
use std::time::Duration;

use gui::component::{dynamic_view, once, show};
use gui::motion::{Keyframe, Pose};
use gui::prelude::*;
use gui::style::Calc;
use gui::value::IntoValue;
use gui::{
    Animation, Callback, Color, ComponentElement, Computed, Div, Element, Icon, Live, Role, Signal, ValueRange, div,
    icon, text, text_bound,
};

use crate::agents::{StepTimerProps, step_timer};
use crate::motion;
use crate::planning::Latest;
use crate::runs::glyphs;
use crate::runs::parts::{Tone, act};
use crate::theme::{ChatcnHandle, use_chatcn};

/// Where a background run is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum BackgroundRunStatus {
    /// Waiting for a slot.
    #[default]
    Queued,
    /// Working.
    Running,
    /// Waiting for you: an approval or an answer.
    NeedsInput,
    /// Finished.
    Done,
    /// Ended with an error.
    Failed,
    /// Stopped by you.
    Cancelled,
}

impl BackgroundRunStatus {
    /// Every status, in the order the docs list them.
    pub const ALL: [Self; 6] = [
        Self::Queued,
        Self::Running,
        Self::NeedsInput,
        Self::Done,
        Self::Failed,
        Self::Cancelled,
    ];

    /// Its word: "Needs input".
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Queued => "Queued",
            Self::Running => "Running",
            Self::NeedsInput => "Needs input",
            Self::Done => "Done",
            Self::Failed => "Failed",
            Self::Cancelled => "Cancelled",
        }
    }

    /// Whether its clock runs and its progress line shows: running or needing input.
    #[must_use]
    pub const fn is_live(self) -> bool {
        matches!(self, Self::Running | Self::NeedsInput)
    }
}

/// Steps done of a total: "3 of 7".
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub struct RunSteps {
    /// How many are done.
    pub done: u16,
    /// How many there are.
    pub total: u16,
}

impl RunSteps {
    /// `done` of `total`.
    #[must_use]
    pub const fn new(done: u16, total: u16) -> Self {
        Self { done, total }
    }
}

/// One background run, as its card and Run inbox's rows show it.
#[derive(Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub struct BackgroundRunData {
    /// Its id.
    pub id: String,
    /// What it is: "Fix flaky checkout test".
    pub title: String,
    /// Where it runs: "tallyline/web · fix/checkout-flake", set small in mono.
    pub context: Option<String>,
    /// Where it is.
    pub status: BackgroundRunStatus,
    /// Its latest step, while running.
    pub step: Option<String>,
    /// What it asks for, while it needs input.
    pub request: Option<String>,
    /// What it did, once done or cancelled.
    pub summary: Option<String>,
    /// What went wrong, once failed: say how to fix it.
    pub error: Option<String>,
    /// How far along, 0 to 1; wins over `steps` for the bar.
    pub progress: Option<f32>,
    /// Steps done of a total: "3 of 7".
    pub steps: Option<RunSteps>,
    /// While queued: how many runs go first ("Starts after 2 runs").
    pub queue_position: Option<u32>,
    /// When it started on `gui::clock`.
    pub started_at: Option<Duration>,
    /// How long it ran, once ended; measured when `None`.
    pub duration: Option<Duration>,
    /// Something new since it was last opened: a static dot.
    pub unread: bool,
}

impl BackgroundRunData {
    setters!(
        context: Option<String>,
        status: BackgroundRunStatus,
        step: Option<String>,
        request: Option<String>,
        summary: Option<String>,
        error: Option<String>,
        progress: Option<f32>,
        steps: Option<RunSteps>,
        queue_position: Option<u32>,
        started_at: Option<Duration>,
        duration: Option<Duration>,
        unread: bool,
    );

    /// Run `id`, "`title`", in `status`.
    #[must_use]
    pub fn new(id: impl Into<String>, title: impl Into<String>, status: BackgroundRunStatus) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            status,
            ..Self::default()
        }
    }

    /// The line under the title for its state: the step, the request, the summary or the error.
    #[must_use]
    pub fn line(&self) -> Option<String> {
        match self.status {
            BackgroundRunStatus::Queued => self.step.clone().or_else(|| self.queue_position.map(starts_after)),
            BackgroundRunStatus::Running => self.step.clone(),
            BackgroundRunStatus::NeedsInput => self.request.clone().or_else(|| self.step.clone()),
            BackgroundRunStatus::Done | BackgroundRunStatus::Cancelled => self.summary.clone(),
            BackgroundRunStatus::Failed => self.error.clone().or_else(|| self.summary.clone()),
        }
    }

    /// The bar's fill, 0 to 1, when determinate.
    #[must_use]
    pub fn fraction(&self) -> Option<f32> {
        self.progress
            .or_else(|| {
                self.steps
                    .filter(|s| s.total > 0)
                    .map(|s| f32::from(s.done.min(s.total)) / f32::from(s.total))
            })
            .map(|f| f.clamp(0.0, 1.0))
    }
}

/// "Starts after 2 runs".
fn starts_after(n: u32) -> String {
    match n {
        0 => "Starts next".to_owned(),
        1 => "Starts after 1 run".to_owned(),
        n => format!("Starts after {n} runs"),
    }
}

/// The colour of a status's glyph.
pub(crate) fn tint(c: ChatcnHandle, s: BackgroundRunStatus) -> Color {
    let t = c.get();
    match s {
        BackgroundRunStatus::Queued | BackgroundRunStatus::Cancelled => t.fg_subtle,
        BackgroundRunStatus::Running => t.status.blue.fg,
        BackgroundRunStatus::NeedsInput => t.status.amber.fg,
        BackgroundRunStatus::Done => t.status.green.fg,
        BackgroundRunStatus::Failed => t.status.red.fg,
    }
}

/// A status's glyph in a 16 px box that crossfades when `status` changes on screen (not on first paint).
pub(crate) fn status_glyph(c: ChatcnHandle, status: impl Fn() -> BackgroundRunStatus + Clone + 'static) -> Div {
    let changed = Signal::new(false);
    let watched = status.clone();
    let _seen = gui::watch(watched, move |_, _| changed.set(true));
    let tinted = status.clone();
    div()
        .named("background-run-glyph")
        .aria_hidden(true)
        .size(16.0)
        .flex_shrink(0.0)
        .position(Position::Relative)
        .icon_size(14.0)
        .text_color(move || tint(c, tinted()))
        .child(dynamic_view(status, move |s: &BackgroundRunStatus| {
            let layer = div()
                .position(Position::Absolute)
                .inset(0.0)
                .display(Display::Flex)
                .align_items(Align::Center)
                .justify_content(Justify::Center);
            let layer = if gui::untrack(|| changed.get()) {
                layer.animation(motion::fade_in(motion::FAST))
            } else {
                layer
            };
            let (name, glyph): (&'static str, Element) = match s {
                BackgroundRunStatus::Queued => ("run-glyph-queued", icon(Icon::CircleDashed).into_element()),
                BackgroundRunStatus::Running => ("run-glyph-running", shadcn::spinner().size(14.0).into_element()),
                BackgroundRunStatus::NeedsInput => ("run-glyph-needs-input", icon(crate::icons::hand()).into_element()),
                BackgroundRunStatus::Done => ("run-glyph-done", icon(Icon::Check).into_element()),
                BackgroundRunStatus::Failed => ("run-glyph-failed", icon(Icon::CircleX).into_element()),
                BackgroundRunStatus::Cancelled => ("run-glyph-cancelled", icon(glyphs::circle_stop()).into_element()),
            };
            layer.named(name).child(glyph)
        }))
}

/// The static unread dot, 6 px.
pub(crate) fn unread_dot(c: ChatcnHandle) -> Div {
    div()
        .named("background-run-unread")
        .aria_hidden(true)
        .size(6.0)
        .flex_shrink(0.0)
        .radius(999.0)
        .background(move || c.get().fg)
}

/// A run's elapsed time: ticking once a second while live, its duration once ended.
pub(crate) fn elapsed(data: Computed<BackgroundRunData>) -> ComponentElement {
    step_timer(move || {
        data.with(|p| {
            StepTimerProps::default()
                .running(p.status.is_live())
                .started_at(p.started_at)
                .duration(p.duration)
                .precise(false)
        })
    })
}

/// What a background run card shows and the handlers that show its actions.
#[derive(Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub struct BackgroundRunProps {
    /// The run.
    pub run: BackgroundRunData,
    /// Open (running, done, failed, cancelled).
    pub on_open: Option<Callback<()>>,
    /// Cancel (queued, running, needs input).
    pub on_cancel: Option<Callback<()>>,
    /// Retry (failed).
    pub on_retry: Option<Callback<()>>,
    /// Respond (needs input).
    pub on_respond: Option<Callback<()>>,
}

macro_rules! handler {
    ($($name:ident),*) => {
        $(
            #[doc = concat!("Set [`", stringify!($name), "`](Self::", stringify!($name), ").")]
            #[must_use]
            pub fn $name(mut self, f: impl Fn() + 'static) -> Self {
                self.$name = Some(Callback::new(move |()| f()));
                self
            }
        )*
    };
}

impl BackgroundRunProps {
    handler!(on_open, on_cancel, on_retry, on_respond);

    /// A card for `run`.
    #[must_use]
    pub fn new(run: BackgroundRunData) -> Self {
        Self { run, ..Self::default() }
    }
}

/// A background run card being built.
#[must_use]
pub struct BackgroundRun {
    props: gui::value::Value<BackgroundRunProps>,
    actions: Option<Rc<dyn Fn() -> Element>>,
}

/// A card showing `props` (a value, or a closure that reads the run).
pub fn background_run<M>(props: impl IntoValue<BackgroundRunProps, M>) -> BackgroundRun {
    BackgroundRun {
        props: props.into_value(),
        actions: None,
    }
}

impl BackgroundRun {
    /// Your own actions in place of the ones its state shows.
    pub fn actions<E: IntoElement>(mut self, f: impl Fn() -> E + 'static) -> Self {
        self.actions = Some(Rc::new(move || f().into_element()));
        self
    }
}

/// Which action.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Action {
    Cancel,
    Retry,
    Respond,
    Open,
}

impl Action {
    fn handler(self, p: &BackgroundRunProps) -> Option<Callback<()>> {
        match self {
            Self::Cancel => p.on_cancel.clone(),
            Self::Retry => p.on_retry.clone(),
            Self::Respond => p.on_respond.clone(),
            Self::Open => p.on_open.clone(),
        }
    }

    fn shown(self, p: &BackgroundRunProps) -> bool {
        use BackgroundRunStatus as S;
        let s = p.run.status;
        let fits = match self {
            Self::Cancel => matches!(s, S::Queued | S::Running | S::NeedsInput),
            Self::Retry => s == S::Failed,
            Self::Respond => s == S::NeedsInput,
            Self::Open => !matches!(s, S::Queued | S::NeedsInput),
        };
        fits && self.handler(p).is_some()
    }
}

impl IntoElement for BackgroundRun {
    fn into_element(self) -> Element {
        let Self { props, actions } = self;
        once::component(move || {
            let c = use_chatcn();
            let source = Latest::new(props.clone());
            let all = Computed::new(move || crate::read(&props));
            let data = Computed::new(move || all.with(|p| p.run.clone()));
            let status = Computed::new(move || data.with(|r| r.status));
            let action = move |a: Action, name: &'static str, label: &'static str| {
                let tone = match a {
                    Action::Cancel | Action::Retry => Tone::Quiet,
                    Action::Respond => Tone::Solid,
                    Action::Open => Tone::Outline,
                };
                show(
                    move || all.with(|p| a.shown(p)),
                    move || {
                        let b = act(c, name, tone, || false).aria_label(label);
                        let b = if a == Action::Retry {
                            b.child(icon(Icon::RotateCcw))
                        } else {
                            b
                        };
                        b.child(text(label)).on_click(move |_| {
                            if let Some(f) = source.now(|p| a.handler(p)) {
                                let _ = f.call(());
                            }
                        })
                    },
                )
            };
            let footer = match actions {
                Some(f) => div().child(f()),
                None => div()
                    .display(Display::Flex)
                    .align_items(Align::Center)
                    .gap(6.0)
                    .child(action(Action::Cancel, "background-run-cancel", "Cancel"))
                    .child(action(Action::Retry, "background-run-retry", "Retry"))
                    .child(action(Action::Respond, "background-run-respond", "Respond"))
                    .child(action(Action::Open, "background-run-open", "Open")),
            };
            div()
                .named("background-run")
                .role(Role::Article)
                .aria_label(move || Some(data.with(|r| r.title.clone())))
                .position(Position::Relative)
                .overflow(Overflow::Hidden)
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .gap(10.0)
                .padding(16.0)
                .padding_bottom(14.0)
                .radius(move || c.get().radius.xl)
                .border(1.0)
                .border_color(move || c.get().border)
                .background(move || c.get().card)
                .text_color(move || c.get().fg)
                .child(header(c, data, status))
                .child(show(
                    move || data.with(|r| r.line().is_some()),
                    move || step_line(c, data, status),
                ))
                .child(div().display(Display::Flex).justify_content(Justify::End).child(footer))
                // Conditions read `data`, not the deduped `status`: the bar reads `data` too, and a show whose
                // condition is a computed that recomputes to the same value drops its children's updates (gui
                // issue filed by CHATCN-B06; regression test background_run_progress_line_swaps_*).
                .child(show(move || data.with(|r| r.status.is_live()), move || bar(c, data)))
        })
        .into_element()
    }
}

/// Glyph, title, unread dot and time; under them the status word, the steps and the context.
fn header(c: ChatcnHandle, data: Computed<BackgroundRunData>, status: Computed<BackgroundRunStatus>) -> Div {
    let dot = move || show(move || data.with(|r| r.unread), move || unread_dot(c).margin_left(8.0));
    div()
        .display(Display::Flex)
        .align_items(Align::Start)
        .gap(10.0)
        .child(div().padding_top(2.0).child(status_glyph(c, move || status.get())))
        .child(
            div()
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .gap(2.0)
                .flex_grow(1.0)
                .min_width(0.0)
                .child(
                    div()
                        .display(Display::Flex)
                        .align_items(Align::Center)
                        .min_width(0.0)
                        .child(
                            text_bound(move || data.with(|r| r.title.clone()))
                                .named("background-run-title")
                                .text_size(14.0)
                                .font_weight(500)
                                .nowrap(true)
                                .truncate(true)
                                .min_width(0.0),
                        )
                        .child(dot()),
                )
                .child(meta(c, data, status)),
        )
        .child(show(
            move || data.with(|r| r.status != BackgroundRunStatus::Queued),
            move || {
                div()
                    .named("background-run-time")
                    .flex_shrink(0.0)
                    .text_size(12.0)
                    .child(elapsed(data))
            },
        ))
}

/// "Needs input · 3 of 7 · tallyline/web · fix/checkout-flake".
pub(crate) fn meta(c: ChatcnHandle, data: Computed<BackgroundRunData>, status: Computed<BackgroundRunStatus>) -> Div {
    let sep = move || text(" \u{b7} ").text_color(move || c.get().fg_faint).flex_shrink(0.0);
    div()
        .display(Display::Flex)
        .align_items(Align::Baseline)
        .min_width(0.0)
        .text_size(12.0)
        .nowrap(true)
        .child(
            text_bound(move || status.get().label().to_owned())
                .named("background-run-status")
                .role(Role::Status)
                .aria_live(Live::Polite)
                .aria_label(move || Some(status.get().label().to_owned()))
                .font_weight(500)
                .flex_shrink(0.0)
                .text_color(move || {
                    if status.get() == BackgroundRunStatus::Failed {
                        c.get().status.red.fg
                    } else {
                        c.get().fg
                    }
                }),
        )
        .child(show(
            move || data.with(|r| r.steps.is_some()),
            move || {
                div().display(Display::Flex).flex_shrink(0.0).child(sep()).child(
                    text_bound(move || {
                        data.with(|r| {
                            r.steps
                                .map(|s| format!("{} of {}", s.done, s.total))
                                .unwrap_or_default()
                        })
                    })
                    .named("background-run-steps")
                    .tabular_nums(true)
                    .text_color(move || c.get().fg_muted),
                )
            },
        ))
        .child(show(
            move || data.with(|r| r.context.is_some()),
            move || {
                div().display(Display::Flex).min_width(0.0).child(sep()).child(
                    text_bound(move || data.with(|r| r.context.clone().unwrap_or_default()))
                        .named("background-run-context")
                        .font_family(move || c.mono())
                        .truncate(true)
                        .min_width(0.0)
                        .text_color(move || c.get().fg_subtle),
                )
            },
        ))
}

/// The line for the state; a request carries a bar on its left. It crossfades with a 4 px rise when it changes.
fn step_line(c: ChatcnHandle, data: Computed<BackgroundRunData>, status: Computed<BackgroundRunStatus>) -> Div {
    let changed = Signal::new(false);
    let line = Computed::new(move || data.with(BackgroundRunData::line).unwrap_or_default());
    let _seen = gui::watch(move || line.get(), move |_, _| changed.set(true));
    div()
        .named("background-run-line")
        .padding_left(26.0)
        .min_height(20.0)
        .position(Position::Relative)
        .child(dynamic_view(
            move || line.get(),
            move |words: &String| {
                let request = move || status.get() == BackgroundRunStatus::NeedsInput;
                let t = text(words.clone())
                    .named("background-run-step")
                    .text_size(13.0)
                    .line_height(LineHeight::Px(20.0))
                    .line_clamp(2)
                    .text_color(move || if request() { c.get().fg } else { c.get().fg_muted });
                let row = div()
                    .display(Display::Flex)
                    .gap(8.0)
                    .margin_left(move || if request() { -10.0 } else { 0.0 })
                    .child(show(request, move || {
                        div()
                            .named("background-run-request-bar")
                            .aria_hidden(true)
                            .width(2.0)
                            .flex_shrink(0.0)
                            .radius(1.0)
                            .background(move || c.get().fg)
                    }))
                    .child(t);
                if gui::untrack(|| changed.get()) {
                    row.animation(rise())
                } else {
                    row
                }
            },
        ))
}

/// A line rising 4 px into place as it fades in, 200 ms (the fade only under reduced motion).
pub(crate) fn rise() -> Animation {
    let from = Pose::default().opacity(Some(0.0));
    let from = if motion::reduced() {
        from
    } else {
        from.translate_y(Some(Calc::px(4.0)))
    };
    Animation::new(vec![Keyframe::new(0.0, from)], motion::DISCLOSE, motion::EASE_OUT)
}

/// The 2 px progress line along the card's bottom: a fill that moves over 280 ms, or a sliding segment.
fn bar(c: ChatcnHandle, data: Computed<BackgroundRunData>) -> Div {
    let fraction = Computed::new(move || data.with(BackgroundRunData::fraction));
    div()
        .named("background-run-progress")
        .role(Role::ProgressIndicator)
        .aria_label(move || Some(data.with(|r| format!("{} progress", r.title))))
        .aria_value_range(move || {
            ValueRange::default()
                .min(0.0)
                .max(100.0)
                .now(fraction.get().map(|f| f64::from((f * 100.0).round())))
        })
        .position(Position::Absolute)
        .left(0.0)
        .right(0.0)
        .bottom(0.0)
        .height(2.0)
        .overflow(Overflow::Hidden)
        .child(show(
            move || fraction.get().is_some(),
            move || {
                div()
                    .named("background-run-fill")
                    .width(Length::Fraction(1.0))
                    .height(2.0)
                    .background(move || c.get().fg)
                    .translate_x(move || Calc::fraction(fraction.get().unwrap_or(0.0) - 1.0))
                    .transition(Properties::TRANSFORM)
                    .duration_ms(280.0)
                    .ease(motion::EASE_OUT)
            },
        ))
        .child(show(
            move || fraction.get().is_none(),
            move || {
                let seg = div()
                    .named("background-run-indeterminate")
                    .position(Position::Absolute)
                    .top(0.0)
                    .left(0.0)
                    .width(Length::Fraction(0.3))
                    .height(2.0)
                    .background(move || c.get().fg);
                if motion::reduced() {
                    seg
                } else {
                    seg.translate_x(Calc::fraction(-1.0)).animation(
                        Animation::new(
                            vec![Keyframe::new(
                                1.0,
                                Pose::default().translate_x(Some(Calc::fraction(3.4))),
                            )],
                            1.4,
                            motion::EASE_IN_OUT,
                        )
                        .infinite(),
                    )
                }
            },
        ))
}
