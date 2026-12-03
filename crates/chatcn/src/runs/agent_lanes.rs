//! Agent lanes: parallel agents side by side, each with its monogram, status and time, the step it is on, and its
//! output streaming in a lane of fixed height. Compare lines the lanes' metrics up in rows and marks the best value
//! of each row (a check, and "Best" for a reader); Use this one picks the winner, which rings in ink while the
//! others dim over 200 ms, and Undo takes it back. A failed lane offers Retry.
//!
//! Give every lane the same metrics in the same order. A metric's `score` decides the best: lower wins unless the
//! metric says higher is better. An output follows its streaming text only while it is scrolled to the bottom and
//! never fights a scroll up. The step line crossfades with a 4 px rise.

use std::time::Duration;

use gui::component::{Row, dynamic_view, each, once, show};
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{
    Bind, Callback, Computed, Div, Element, Icon, Model, Role, ScrollHandle, Signal, Toggled, div, icon, text,
    text_bound,
};

use crate::agents::{StepTimerProps, step_timer};
use crate::content::{MarkdownProps, markdown};
use crate::motion;
use crate::runs::BackgroundRunStatus;
use crate::runs::background_run::{rise, status_glyph};
use crate::runs::glyphs;
use crate::runs::parts::{Tone, act};
use crate::theme::{ChatcnHandle, use_chatcn};

use self::LaneStatus as S;

/// Where a lane's agent is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum LaneStatus {
    /// Being set up.
    #[default]
    Spawning,
    /// Working.
    Running,
    /// Waiting on you or on something else.
    Waiting,
    /// Finished.
    Done,
    /// Stopped on an error.
    Failed,
    /// Set aside.
    Discarded,
}

impl LaneStatus {
    /// The word for it: Starting, Running, Waiting, Done, Failed, Discarded.
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::Spawning => "Starting",
            Self::Running => "Running",
            Self::Waiting => "Waiting",
            Self::Done => "Done",
            Self::Failed => "Failed",
            Self::Discarded => "Discarded",
        }
    }

    /// Its time still runs.
    #[must_use]
    pub fn is_live(self) -> bool {
        matches!(self, Self::Spawning | Self::Running | Self::Waiting)
    }

    /// The run status whose glyph it shares.
    fn glyph(self) -> BackgroundRunStatus {
        match self {
            Self::Spawning => BackgroundRunStatus::Queued,
            Self::Running => BackgroundRunStatus::Running,
            Self::Waiting => BackgroundRunStatus::NeedsInput,
            Self::Done => BackgroundRunStatus::Done,
            Self::Failed => BackgroundRunStatus::Failed,
            Self::Discarded => BackgroundRunStatus::Cancelled,
        }
    }
}

/// Which way a metric is better.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum Better {
    /// Less is better: time, cost.
    #[default]
    Lower,
    /// More is better: sources, tests passed.
    Higher,
}

/// One measured value of a lane.
#[derive(Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub struct LaneMetric {
    /// Its row: Duration.
    pub label: String,
    /// As shown: "14 s".
    pub value: String,
    /// What compares it; a row without scores marks no best.
    pub score: Option<f64>,
    /// Which way is better.
    pub better: Better,
}

impl LaneMetric {
    setters!(score: Option<f64>, better: Better);

    /// Metric `label` showing `value`.
    #[must_use]
    pub fn new(label: impl Into<String>, value: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            value: value.into(),
            ..Self::default()
        }
    }
}

/// One lane.
#[derive(Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub struct AgentLane {
    /// Its id.
    pub id: String,
    /// Its name: Attempt A.
    pub name: String,
    /// The letter that tells it apart without colour; the name's first letter by default.
    pub monogram: Option<String>,
    /// A line under the name: Mock the payment API.
    pub description: Option<String>,
    /// Where it is.
    pub status: LaneStatus,
    /// What it is doing, or what it ended on.
    pub step: Option<String>,
    /// Its output, Markdown.
    pub output: Option<String>,
    /// Why it failed.
    pub error: Option<String>,
    /// When it started, on `gui::clock`.
    pub started_at: Option<Duration>,
    /// How long it took, once ended.
    pub duration: Option<Duration>,
    /// Its measured values, in the same order on every lane.
    pub metrics: Vec<LaneMetric>,
}

impl AgentLane {
    setters!(
        monogram: Option<String>,
        description: Option<String>,
        step: Option<String>,
        output: Option<String>,
        error: Option<String>,
        started_at: Option<Duration>,
        duration: Option<Duration>,
        metrics: Vec<LaneMetric>,
    );

    /// Lane `id` named `name`, at `status`.
    #[must_use]
    pub fn new(id: impl Into<String>, name: impl Into<String>, status: LaneStatus) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            status,
            ..Self::default()
        }
    }

    fn letter(&self) -> String {
        self.monogram.clone().unwrap_or_else(|| {
            self.name
                .chars()
                .next()
                .map(|c| c.to_uppercase().collect())
                .unwrap_or_default()
        })
    }
}

/// What the lanes show.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct AgentLanesProps {
    /// The lanes, left to right.
    pub lanes: Vec<AgentLane>,
    /// The task they share: Fix the flaky checkout test.
    pub title: Option<String>,
    /// The lane picked.
    pub winner_id: Option<String>,
    /// A lane's height, in pixels; its output scrolls inside. 416 (26 rem) by default.
    pub lane_height: f32,
}

impl Default for AgentLanesProps {
    fn default() -> Self {
        Self {
            lanes: Vec::new(),
            title: None,
            winner_id: None,
            lane_height: 416.0,
        }
    }
}

impl AgentLanesProps {
    setters!(lanes: Vec<AgentLane>, title: Option<String>, winner_id: Option<String>, lane_height: f32);

    /// Lanes showing `lanes`.
    #[must_use]
    pub fn new(lanes: Vec<AgentLane>) -> Self {
        Self {
            lanes,
            ..Self::default()
        }
    }
}

/// Agent lanes being built.
#[must_use]
pub struct AgentLanes {
    props: gui::value::Value<AgentLanesProps>,
    compare: Bind<bool>,
    on_pick: Option<Callback<String>>,
    on_undo_pick: Option<Callback<()>>,
    on_retry: Option<Callback<String>>,
}

/// Lanes on `props` (a value, or a closure that reads them).
pub fn agent_lanes<M>(props: impl IntoValue<AgentLanesProps, M>) -> AgentLanes {
    AgentLanes {
        props: props.into_value(),
        compare: Bind::default_value(false),
        on_pick: None,
        on_undo_pick: None,
        on_retry: None,
    }
}

impl AgentLanes {
    /// Keep Compare in `model`.
    pub fn compare_model(mut self, model: impl Into<Model<bool>>) -> Self {
        self.compare = self.compare.with_model(model);
        self
    }

    /// Show Compare as `on` (the caller keeps it through `on_compare_change`).
    pub fn compare<M>(mut self, on: impl IntoValue<bool, M>) -> Self {
        self.compare = self.compare.with_value(on);
        self
    }

    /// Start with Compare `on`, kept here.
    pub fn default_compare(mut self, on: bool) -> Self {
        self.compare = self.compare.with_default(on);
        self
    }

    /// Hears Compare turned on or off.
    pub fn on_compare_change(mut self, f: impl Into<Callback<bool>>) -> Self {
        self.compare = self.compare.on_change(f);
        self
    }

    /// Hears Use this one: the lane's id.
    pub fn on_pick(mut self, f: impl Fn(String) + 'static) -> Self {
        self.on_pick = Some(Callback::new(f));
        self
    }

    /// Hears Undo on the winner.
    pub fn on_undo_pick(mut self, f: impl Fn() + 'static) -> Self {
        self.on_undo_pick = Some(Callback::new(move |()| f()));
        self
    }

    /// Hears Retry on a failed lane: its id.
    pub fn on_retry(mut self, f: impl Fn(String) + 'static) -> Self {
        self.on_retry = Some(Callback::new(f));
        self
    }
}

/// A lane as `each` holds it (its metrics hold floats, compared as values).
#[derive(Clone, Debug, PartialEq)]
struct Listed(AgentLane);

impl Eq for Listed {}

/// The lanes' state. `Copy`.
#[derive(Clone, Copy)]
struct Lanes {
    c: ChatcnHandle,
    data: Computed<AgentLanesProps>,
    compare: once::UseModel<bool>,
    pick: Signal<Option<Callback<String>>>,
    undo: Signal<Option<Callback<()>>>,
    retry: Signal<Option<Callback<String>>>,
}

impl IntoElement for AgentLanes {
    fn into_element(self) -> Element {
        let Self {
            props,
            compare,
            on_pick,
            on_undo_pick,
            on_retry,
        } = self;
        once::component(move || {
            let c = use_chatcn();
            let data = Computed::new(move || crate::read(&props));
            let l = Lanes {
                c,
                data,
                compare: once::use_model(compare),
                pick: Signal::new(on_pick),
                undo: Signal::new(on_undo_pick),
                retry: Signal::new(on_retry),
            };
            div()
                .named("agent-lanes")
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .gap(10.0)
                .text_color(move || c.get().fg)
                .child(header(l))
                .child(div().display(Display::Flex).gap(8.0).child(each(
                    move || data.with(|p| p.lanes.iter().cloned().map(Listed).collect::<Vec<_>>()),
                    |x: &Listed| x.0.id.clone(),
                    move |row| once::component(move || lane(l, row)).into_element(),
                )))
        })
        .into_element()
    }
}

/// The counts of the lanes at each status: "2 done · 1 failed".
fn tally(lanes: &[AgentLane]) -> String {
    [S::Spawning, S::Running, S::Waiting, S::Done, S::Failed, S::Discarded]
        .iter()
        .filter_map(|s| {
            let n = lanes.iter().filter(|l| l.status == *s).count();
            (n > 0).then(|| format!("{n} {}", s.label().to_lowercase()))
        })
        .collect::<Vec<_>>()
        .join(" \u{b7} ")
}

/// The title, the tally and Compare.
fn header(l: Lanes) -> Div {
    let c = l.c;
    let on = move || l.compare.get().unwrap_or(false);
    let on2 = on;
    div()
        .display(Display::Flex)
        .align_items(Align::Center)
        .gap(12.0)
        .min_height(28.0)
        .child(show(
            move || l.data.with(|p| p.title.is_some()),
            move || {
                text_bound(move || l.data.with(|p| p.title.clone().unwrap_or_default()))
                    .role(Role::Heading)
                    .text_size(14.0)
                    .font_weight(500)
            },
        ))
        .child(
            text_bound(move || l.data.with(|p| tally(&p.lanes)))
                .named("agent-lanes-tally")
                .text_size(12.0)
                .text_color(move || c.get().fg_subtle),
        )
        .child(div().flex_grow(1.0))
        .child(
            act(c, "agent-lanes-compare", Tone::Quiet, || false)
                .aria_label("Compare")
                .aria_pressed(move || Some(if on() { Toggled::True } else { Toggled::False }))
                .background(move || on2().then(|| c.get().fill))
                .child(icon(glyphs::columns()))
                .child(text("Compare"))
                .on_click(move |_| l.compare.set(!l.compare.get_untracked().unwrap_or(false))),
        )
}

/// Whether metric `at` of lane `id` is the best of its row (at least two lanes scored).
fn best(lanes: &[AgentLane], id: &str, at: usize) -> bool {
    let scored: Vec<(&str, f64, Better)> = lanes
        .iter()
        .filter_map(|x| {
            x.metrics
                .get(at)
                .and_then(|m| m.score.map(|s| (x.id.as_str(), s, m.better)))
        })
        .collect();
    if scored.len() < 2 {
        return false;
    }
    let top = scored.iter().fold(None::<f64>, |acc, (_, s, b)| match (acc, b) {
        (None, _) => Some(*s),
        (Some(a), Better::Higher) => Some(a.max(*s)),
        (Some(a), Better::Lower) => Some(a.min(*s)),
    });
    scored
        .iter()
        .any(|(k, s, _)| *k == id && top.is_some_and(|t| (t - s).abs() <= f64::EPSILON * t.abs().max(1.0)))
}

/// One lane: an article named by its lane.
fn lane(l: Lanes, row: Row<Listed, String>) -> Div {
    let c = l.c;
    let id = row.key();
    let me = Computed::new(move || row.with_item(|x| x.0.clone()));
    let status = Computed::new(move || me.with(|x| x.status));
    let winner = {
        let id = id.clone();
        move || l.data.with(|p| p.winner_id.as_deref() == Some(id.as_str()))
    };
    let dimmed = {
        let id = id.clone();
        move || l.data.with(|p| p.winner_id.as_ref().is_some_and(|w| *w != id)) || status.get() == S::Discarded
    };
    let (winner2, winner3) = (winner.clone(), winner);
    let height = move || l.data.with(|p| p.lane_height);
    div()
        .named("agent-lane")
        .role(Role::Article)
        .aria_label(move || Some(me.with(|x| x.name.clone())))
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .flex_grow(1.0)
        .flex_basis(Length::Px(0.0))
        .min_width(0.0)
        .height(move || Length::Px(height()))
        .radius(move || c.get().radius.lg)
        .border(1.0)
        .border_color(move || c.get().border)
        .background(move || c.get().card)
        .overflow(Overflow::Hidden)
        .ring(move || winner2().then(|| Ring::new(2.0, c.get().fg)))
        .opacity(move || if dimmed() { 0.5 } else { 1.0 })
        .transition(Properties::OPACITY)
        .duration_ms(motion::DISCLOSE * 1000.0)
        .child(lane_header(c, me, status))
        .child(show(
            move || me.with(|x| x.step.is_some()),
            move || {
                div()
                    .named("agent-lane-step")
                    .padding_x(12.0)
                    .padding_y(8.0)
                    .border_bottom(1.0)
                    .border_color(move || c.get().border)
                    .text_size(12.0)
                    .text_color(move || c.get().fg_muted)
                    .child(dynamic_view(
                        move || me.with(|x| x.step.clone().unwrap_or_default()),
                        |s: &String| text(s.clone()).nowrap(true).truncate(true).animation(rise()),
                    ))
            },
        ))
        .child(show(
            move || l.compare.get().unwrap_or(false) && me.with(|x| !x.metrics.is_empty()),
            {
                let id = id.clone();
                move || metrics_table(l, me, id.clone())
            },
        ))
        .child(output(c, me, status))
        .child(lane_footer(l, me, status, id, winner3))
}

/// The monogram, the name and description, and the status with its time.
fn lane_header(c: ChatcnHandle, me: Computed<AgentLane>, status: Computed<LaneStatus>) -> Div {
    let failed = move || status.get() == S::Failed;
    div()
        .display(Display::Flex)
        .align_items(Align::Start)
        .gap(10.0)
        .padding(12.0)
        .border_bottom(1.0)
        .border_color(move || c.get().border)
        .child(
            div()
                .named("agent-lane-monogram")
                .aria_hidden(true)
                .display(Display::Flex)
                .align_items(Align::Center)
                .justify_content(Justify::Center)
                .flex_shrink(0.0)
                .size(24.0)
                .radius(move || c.get().radius.sm)
                .background(move || c.get().inset)
                .text_size(12.0)
                .font_weight(500)
                .child(text_bound(move || me.with(AgentLane::letter))),
        )
        .child(
            div()
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .gap(2.0)
                .flex_grow(1.0)
                .min_width(0.0)
                .child(
                    text_bound(move || me.with(|x| x.name.clone()))
                        .text_size(14.0)
                        .font_weight(500)
                        .nowrap(true)
                        .truncate(true),
                )
                .child(show(
                    move || me.with(|x| x.description.is_some()),
                    move || {
                        text_bound(move || me.with(|x| x.description.clone().unwrap_or_default()))
                            .text_size(12.0)
                            .nowrap(true)
                            .truncate(true)
                            .text_color(move || c.get().fg_muted)
                    },
                )),
        )
        .child(
            div()
                .display(Display::Flex)
                .align_items(Align::Center)
                .gap(6.0)
                .flex_shrink(0.0)
                .text_size(12.0)
                .child(status_glyph(c, move || status.get().glyph()))
                .child(
                    text_bound(move || status.get().label().to_owned())
                        .named("agent-lane-status")
                        .font_weight(500)
                        .text_color(move || {
                            if failed() {
                                c.get().status.red.fg
                            } else {
                                c.get().fg_muted
                            }
                        }),
                )
                .child(div().text_color(move || c.get().fg_subtle).child(step_timer(move || {
                    me.with(|x| {
                        StepTimerProps::default()
                            .running(x.status.is_live())
                            .started_at(x.started_at)
                            .duration(x.duration)
                            .precise(false)
                    })
                }))),
        )
}

/// Each metric in a row, the best of its row marked with a check and "Best".
fn metrics_table(l: Lanes, me: Computed<AgentLane>, id: String) -> Div {
    let c = l.c;
    let n = me.with_untracked(|x| x.metrics.len());
    (0..n).fold(
        div()
            .named("agent-lane-metrics")
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .gap(10.0)
            .padding(12.0)
            .border_bottom(1.0)
            .border_color(move || c.get().border)
            .text_size(13.0)
            .animation(motion::fade_in(motion::FAST)),
        |table, at| {
            let id = id.clone();
            let top = move || l.data.with(|p| best(&p.lanes, &id, at));
            let (top2, top3) = (top.clone(), top.clone());
            let metric = move || me.with(|x| x.metrics.get(at).cloned().unwrap_or_default());
            let metric2 = metric;
            table.child(
                div()
                    .named("agent-lane-metric")
                    .display(Display::Flex)
                    .align_items(Align::Center)
                    .gap(6.0)
                    .child(
                        text_bound(move || metric().label)
                            .flex_grow(1.0)
                            .text_color(move || c.get().fg_muted),
                    )
                    .child(show(top, move || {
                        div()
                            .named("agent-lane-best")
                            .display(Display::Flex)
                            .align_items(Align::Center)
                            .icon_size(12.0)
                            .text_color(move || c.get().fg_muted)
                            .child(div().aria_hidden(true).child(icon(Icon::Check)))
                            .child(
                                // Read, not seen: the check says it to the eye.
                                text("Best: ")
                                    .position(Position::Absolute)
                                    .size(1.0)
                                    .overflow(Overflow::Hidden)
                                    .opacity(0.0),
                            )
                    }))
                    .child(
                        text_bound(move || metric2().value)
                            .font_weight(move || if top2() { 500 } else { 400 })
                            .text_color(move || if top3() { c.get().fg } else { c.get().fg_muted }),
                    ),
            )
        },
    )
}

/// The output, Markdown in a box that scrolls and follows the bottom while it streams; the error under it.
fn output(c: ChatcnHandle, me: Computed<AgentLane>, status: Computed<LaneStatus>) -> Div {
    let scroll = ScrollHandle::new();
    follow(scroll, move || status.get().is_live());
    div()
        .named("agent-lane-output")
        .track_scroll(&scroll)
        .focusable()
        .aria_label(move || Some(format!("{} output", me.with(|x| x.name.clone()))))
        .flex_grow(1.0)
        .min_height(0.0)
        .overflow(Overflow::Scroll)
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(10.0)
        .padding(12.0)
        .child(markdown(
            MarkdownProps::default()
                .text(move || me.with(|x| x.output.clone().unwrap_or_default()))
                .streaming(move || status.get() == S::Running)
                .announce(false),
        ))
        .child(show(
            move || me.with(|x| x.error.is_some()),
            move || {
                div()
                    .named("agent-lane-error")
                    .display(Display::Flex)
                    .align_items(Align::Start)
                    .gap(8.0)
                    .text_size(13.0)
                    .line_height(LineHeight::Px(20.0))
                    .child(
                        div()
                            .aria_hidden(true)
                            .padding_top(3.0)
                            .icon_size(14.0)
                            .text_color(move || c.get().status.red.fg)
                            .child(icon(Icon::CircleX)),
                    )
                    .child(text_bound(move || me.with(|x| x.error.clone().unwrap_or_default())))
            },
        ))
}

/// Follow the bottom while the reader is there: content that grows while it follows scrolls to the end; a scroll up
/// lets go, and coming back to the bottom follows again.
fn follow(scroll: ScrollHandle, live: impl Fn() -> bool + 'static) {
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
        if following.get_untracked() && gui::untrack(&live) && !at_bottom {
            scroll.scroll_to((0.0, f32::MAX));
            return true;
        }
        false
    });
}

/// The time and metric values (off while comparing), and Use this one, Undo or Retry.
fn lane_footer(
    l: Lanes,
    me: Computed<AgentLane>,
    status: Computed<LaneStatus>,
    id: String,
    winner: impl Fn() -> bool + Clone + 'static,
) -> Div {
    let c = l.c;
    let comparing = move || l.compare.get().unwrap_or(false);
    let picked = move || l.data.with(|p| p.winner_id.is_some());
    let (w1, w2) = (winner.clone(), winner);
    let can_use = move || status.get() == S::Done && !picked() && l.pick.with(Option::is_some);
    let can_retry = move || status.get() == S::Failed && l.retry.with(Option::is_some);
    let (use_id, retry_id) = (id.clone(), id);
    div()
        .display(Display::Flex)
        .align_items(Align::Center)
        .gap(8.0)
        .flex_shrink(0.0)
        .height(48.0)
        .padding_x(12.0)
        .border_top(1.0)
        .border_color(move || c.get().border)
        .child(show(
            move || !comparing(),
            move || {
                text_bound(move || {
                    me.with(|x| {
                        let time = x.duration.map(|d| crate::agents::format_step_duration(d, false));
                        time.into_iter()
                            .chain(x.metrics.iter().map(|m| m.value.clone()))
                            .collect::<Vec<_>>()
                            .join(" \u{b7} ")
                    })
                })
                .named("agent-lane-meta")
                .text_size(12.0)
                .nowrap(true)
                .truncate(true)
                .min_width(0.0)
                .text_color(move || c.get().fg_subtle)
            },
        ))
        .child(div().flex_grow(1.0))
        .child(show(w1, move || {
            act(c, "agent-lane-undo", Tone::Quiet, || false)
                .child(text("Undo"))
                .on_click(move |_| {
                    if let Some(f) = l.undo.get_untracked() {
                        let _ = f.call(());
                    }
                })
        }))
        .child(show(
            move || w2() && l.undo.with(Option::is_none),
            move || {
                div()
                    .display(Display::Flex)
                    .align_items(Align::Center)
                    .gap(6.0)
                    .text_size(12.0)
                    .font_weight(500)
                    .icon_size(14.0)
                    .child(icon(Icon::Check))
                    .child(text("Picked"))
            },
        ))
        .child(show(can_use, move || {
            let id = use_id.clone();
            act(c, "agent-lane-use", Tone::Outline, || false)
                .child(text("Use this one"))
                .on_click(move |_| {
                    if let Some(f) = l.pick.get_untracked() {
                        let _ = f.call(id.clone());
                    }
                })
        }))
        .child(show(can_retry, move || {
            let id = retry_id.clone();
            act(c, "agent-lane-retry", Tone::Outline, || false)
                .child(icon(Icon::RotateCcw))
                .child(text("Retry"))
                .on_click(move |_| {
                    if let Some(f) = l.retry.get_untracked() {
                        let _ = f.call(id.clone());
                    }
                })
        }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn with(id: &str, score: f64, better: Better) -> AgentLane {
        AgentLane::new(id, id, S::Done).metrics(vec![LaneMetric::new("m", "v").score(Some(score)).better(better)])
    }

    #[test]
    fn best_is_the_lowest_unless_higher_is_better_and_needs_two_scores() {
        let lanes = vec![with("a", 14.0, Better::Lower), with("b", 96.0, Better::Lower)];
        assert!(best(&lanes, "a", 0) && !best(&lanes, "b", 0));
        let lanes = vec![with("a", 6.0, Better::Higher), with("b", 23.0, Better::Higher)];
        assert!(best(&lanes, "b", 0) && !best(&lanes, "a", 0));
        assert!(!best(&lanes[..1], "a", 0), "one score marks nothing");
        assert_eq!(tally(&[with("a", 1.0, Better::Lower)]), "1 done");
    }
}
