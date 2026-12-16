//! Subagent: a subagent folded to one line that says what it is doing right now. Expand it for its own trace on a
//! rail (its task, its steps or any children, nested subagents included) and its result.
//!
//! The one-line HUD is deliberately not a live region (a reader would hear every file): the old line fades out in
//! 110 ms while the new one fades in over 150 ms in the same spot, and the old one leaves the accessibility tree at
//! once. A polite region says "Explore agent done" once, when it settles. Failed and waiting subagents open their
//! trace by themselves.

use std::time::Duration;

use gui::component::{dynamic_view, each, once, show};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Bind, Callback, Computed, Div, Element, Icon, Live, Model, Role, Signal, div, icon, text, text_bound};
use shadcn::{ButtonSize, ButtonVariant, CollapsibleOptions, button, collapsible};

use crate::hooks::elapsed::use_elapsed;
use crate::motion;
use crate::planning::task::{TaskStatus, task_status_glyph, time_label};
use crate::planning::{Latest, glyphs};
use crate::theme::{ChatcnHandle, use_chatcn};

/// Where a subagent is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum SubagentStatus {
    /// Being started.
    Spawning,
    /// Working.
    #[default]
    Running,
    /// Waiting for the user.
    Waiting,
    /// Finished with a result.
    Done,
    /// Failed.
    Failed,
    /// Stopped before it finished.
    Cancelled,
}

impl SubagentStatus {
    /// Every status.
    pub const ALL: [Self; 6] = [
        Self::Spawning,
        Self::Running,
        Self::Waiting,
        Self::Done,
        Self::Failed,
        Self::Cancelled,
    ];

    /// Whether it will not change again by itself.
    #[must_use]
    pub const fn is_settled(self) -> bool {
        matches!(self, Self::Done | Self::Failed | Self::Cancelled)
    }

    /// The word for it.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Spawning => "Starting",
            Self::Running => "Running",
            Self::Waiting => "Waiting for input",
            Self::Done => "Done",
            Self::Failed => "Failed",
            Self::Cancelled => "Cancelled",
        }
    }

    const fn working(self) -> bool {
        matches!(self, Self::Spawning | Self::Running)
    }
}

/// One step of a subagent's built-in trace.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct SubagentStep {
    /// Its identity.
    pub id: String,
    /// What it did ("Read").
    pub label: String,
    /// Mono context ("src/app/runs/layout.tsx").
    pub detail: Option<String>,
    /// Where it is.
    pub status: TaskStatus,
}

impl SubagentStep {
    setters!(id: String, label: String, detail: Option<String>, status: TaskStatus);

    /// A step `id` labelled `label` in `status`.
    #[must_use]
    pub fn new(id: impl Into<String>, label: impl Into<String>, status: TaskStatus) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            status,
            ..Self::default()
        }
    }
}

/// What a subagent shows.
#[derive(Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub struct SubagentProps {
    /// Its name.
    pub name: String,
    /// Where it is.
    pub status: SubagentStatus,
    /// The one-line HUD: what it is doing now.
    pub activity: Option<String>,
    /// What it was asked, at the top of the trace.
    pub task: Option<String>,
    /// Its result; the first line shows in the folded row once done.
    pub summary: Option<String>,
    /// Overrides the folded line once done.
    pub summary_line: Option<String>,
    /// Why it failed, in the trace.
    pub error: Option<String>,
    /// A compact built-in trace.
    pub steps: Vec<SubagentStep>,
    /// Shown as "8 tools".
    pub tool_count: Option<usize>,
    /// How long it ran; measured while it runs when `None`.
    pub duration: Option<Duration>,
    /// When it started on `gui::clock`; when it turned running when `None`.
    pub started_at: Option<Duration>,
    /// The glyph at rest; a fork when `None`.
    pub icon: Option<Icon>,
    /// Shows Retry on a failure.
    pub on_retry: Option<Callback<()>>,
    /// Shows Open in the trace: opens the subagent's own run.
    pub on_open: Option<Callback<()>>,
}

impl SubagentProps {
    setters!(
        name: String,
        status: SubagentStatus,
        activity: Option<String>,
        task: Option<String>,
        summary: Option<String>,
        summary_line: Option<String>,
        error: Option<String>,
        steps: Vec<SubagentStep>,
        tool_count: Option<usize>,
        duration: Option<Duration>,
        started_at: Option<Duration>,
        icon: Option<Icon>,
    );

    /// A subagent named `name` in `status`.
    #[must_use]
    pub fn new(name: impl Into<String>, status: SubagentStatus) -> Self {
        Self {
            name: name.into(),
            status,
            ..Self::default()
        }
    }

    /// Set [`on_retry`](Self::on_retry).
    #[must_use]
    pub fn on_retry(mut self, f: impl Fn() + 'static) -> Self {
        self.on_retry = Some(Callback::new(move |()| f()));
        self
    }

    /// Set [`on_open`](Self::on_open).
    #[must_use]
    pub fn on_open(mut self, f: impl Into<Callback<()>>) -> Self {
        self.on_open = Some(f.into());
        self
    }

    /// The folded line: the summary's first line once done, the error once failed, else the activity.
    #[must_use]
    pub fn hud(&self) -> String {
        let first = |s: &Option<String>| s.as_deref().and_then(|s| s.lines().next()).map(str::to_owned);
        match self.status {
            SubagentStatus::Done => self
                .summary_line
                .clone()
                .or_else(|| first(&self.summary))
                .or_else(|| self.activity.clone()),
            SubagentStatus::Failed => first(&self.error).or_else(|| self.activity.clone()),
            SubagentStatus::Spawning => self.activity.clone().or_else(|| Some("Starting".to_owned())),
            _ => self.activity.clone(),
        }
        .unwrap_or_default()
    }
}

/// A subagent being built: its trace's extra children and whether it is open.
#[must_use]
pub struct Subagent {
    props: Value<SubagentProps>,
    children: Vec<Element>,
    open: Bind<bool>,
}

/// A subagent showing `props` (a value, or a closure that reads a run).
pub fn subagent<M>(props: impl IntoValue<SubagentProps, M>) -> Subagent {
    Subagent {
        props: props.into_value(),
        children: Vec::new(),
        open: Bind::default(),
    }
}

impl Subagent {
    /// Anything in its trace after the steps: tool calls, a trace, more subagents.
    pub fn child(mut self, child: impl IntoElement) -> Self {
        self.children.push(child.into_element());
        self
    }

    /// Whether the trace is open is the caller's, both ways.
    pub fn open(mut self, open: impl Into<Model<bool>>) -> Self {
        self.open = self.open.with_model(open);
        self
    }

    /// The trace starts open (or not), kept by the subagent.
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

fn opens_itself(s: SubagentStatus) -> bool {
    matches!(s, SubagentStatus::Failed | SubagentStatus::Waiting)
}

/// The glyph kind, one per look, so a swap animates only when the look changes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Glyph {
    Spinner,
    Hand,
    Rest(Icon),
    Failed,
    Stopped,
}

impl IntoElement for Subagent {
    fn into_element(self) -> Element {
        let Self { props, children, open } = self;
        once::component(move || {
            let c = use_chatcn();
            let latest = Latest::new(props.clone());
            let data = Computed::new(move || crate::read(&props));
            let status = Computed::new(move || data.with(|p| p.status));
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
            let settled = Signal::new(String::new());
            let _say = gui::watch(
                move || status.get(),
                move |s, _| {
                    if s.is_settled() {
                        let name = gui::untrack(|| data.with(|p| p.name.clone()));
                        settled.set(format!("{name} {}", s.label().to_lowercase()));
                    }
                },
            );
            let elapsed = use_elapsed(move || status.get().working());
            let is_open = move || open.get().unwrap_or(false);
            let shown = Bind::value(is_open).on_change(move |v| open.set(v));
            let row = header(c, data, elapsed, is_open);
            let trace = trace(c, data, latest, children);
            div()
                .named("subagent")
                .text_size(14.0)
                .text_color(move || c.get().fg)
                .child(
                    div()
                        .named("subagent-said")
                        .role(Role::Status)
                        .aria_live(Live::Polite)
                        .aria_label(move || Some(settled.get()))
                        .position(Position::Absolute)
                        .size(0.0),
                )
                .child(collapsible(shown, CollapsibleOptions::default(), move |cx| {
                    cx.column([cx.trigger(row), cx.content(trace)])
                }))
        })
        .into_element()
    }
}

/// The folded row: glyph, name, the HUD line, tools and time, the chevron.
fn header(
    c: ChatcnHandle,
    data: Computed<SubagentProps>,
    elapsed: crate::hooks::Elapsed,
    is_open: impl Fn() -> bool + Copy + 'static,
) -> Div {
    let i = Interaction::new();
    let status = move || data.with(|p| p.status);
    let glyph = move || {
        data.with(|p| match p.status {
            SubagentStatus::Spawning | SubagentStatus::Running => Glyph::Spinner,
            SubagentStatus::Waiting => Glyph::Hand,
            SubagentStatus::Done => Glyph::Rest(p.icon.unwrap_or_else(glyphs::git_fork)),
            SubagentStatus::Failed => Glyph::Failed,
            SubagentStatus::Cancelled => Glyph::Stopped,
        })
    };
    let meta = move || {
        data.with(|p| {
            let mut parts = Vec::new();
            if let Some(n) = p.tool_count {
                parts.push(if n == 1 {
                    "1 tool".to_owned()
                } else {
                    format!("{n} tools")
                });
            }
            match p.status {
                SubagentStatus::Spawning | SubagentStatus::Running => {
                    let secs = p.started_at.map_or_else(
                        || elapsed.seconds(),
                        |at| {
                            let _tick = elapsed.seconds();
                            gui::clock::current_time().saturating_sub(at).as_secs()
                        },
                    );
                    parts.push(format!("{secs} s"));
                }
                SubagentStatus::Done => {
                    if let Some(d) = p.duration.or_else(|| elapsed.took()) {
                        parts.push(time_label(d));
                    }
                }
                other => parts.push(other.label().to_owned()),
            }
            parts.join(" · ")
        })
    };
    div()
        .named("subagent-row")
        .interaction(i)
        .aria_label(move || data.with(|p| Some(format!("{}, {}: {}", p.name, p.status.label(), p.hud()))))
        .display(Display::Flex)
        .align_items(Align::Center)
        .gap(10.0)
        .min_height(34.0)
        .padding_x(8.0)
        .padding_y(6.0)
        .radius(move || c.get().radius.md)
        .background(move || i.hovered().then(|| c.get().fill_hover))
        .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
        .cursor(Cursor::Pointer)
        .child(
            div()
                .named("subagent-glyph")
                .size(16.0)
                .flex_shrink(0.0)
                .position(Position::Relative)
                .icon_size(15.0)
                .text_color(move || {
                    let t = c.get();
                    match status() {
                        SubagentStatus::Spawning | SubagentStatus::Running => t.status.blue.fg,
                        SubagentStatus::Waiting => t.status.amber.fg,
                        SubagentStatus::Failed => t.status.red.fg,
                        _ => t.fg_subtle,
                    }
                })
                .child(dynamic_view(glyph, |g| glyph_layer(*g))),
        )
        .child(
            text_bound(move || data.with(|p| p.name.clone()))
                .named("subagent-name")
                .font_weight(500)
                .nowrap(true)
                .flex_shrink(0.0),
        )
        .child(
            div()
                .named("subagent-hud")
                .position(Position::Relative)
                .flex_grow(1.0)
                .flex_shrink(1.0)
                .min_width(0.0)
                .height(20.0)
                .text_color(move || c.get().fg_muted)
                .child(dynamic_view(
                    move || data.with(SubagentProps::hud),
                    move |line| hud_layer(line.clone()),
                )),
        )
        .child(
            text_bound(meta)
                .named("subagent-meta")
                .text_size(12.0)
                .tabular_nums(true)
                .nowrap(true)
                .flex_shrink(0.0)
                .text_color(move || {
                    let t = c.get();
                    if status() == SubagentStatus::Failed {
                        t.status.red.fg
                    } else {
                        t.fg_subtle
                    }
                }),
        )
        .child(
            icon(Icon::ChevronDown)
                .named("subagent-chevron")
                .size(14.0)
                .text_color(move || c.get().fg_subtle)
                .rotate(move || if is_open() { 180.0 } else { 0.0 })
                .transition(Properties::TRANSFORM)
                .duration_ms(motion::DISCLOSE * 1000.0)
                .ease(motion::EASE_OUT),
        )
}

/// One HUD line, a layer of its own so the old one fades out (110 ms, already hidden from readers) under the new
/// one fading in (150 ms), in the same spot.
fn hud_layer(line: String) -> Div {
    div()
        .named("subagent-activity")
        .position(Position::Absolute)
        .inset(0.0)
        .display(Display::Flex)
        .align_items(Align::Center)
        .animation(motion::fade_in(motion::FAST))
        .exit_animation(motion::exit(0.11))
        .child(text(line).truncate(true).min_width(0.0))
}

fn glyph_layer(g: Glyph) -> Div {
    let layer = div()
        .position(Position::Absolute)
        .inset(0.0)
        .display(Display::Flex)
        .align_items(Align::Center)
        .justify_content(Justify::Center)
        .animation(motion::swap_in(0.9))
        .exit_animation(motion::exit(motion::exit_of(motion::FAST)));
    let (name, child): (&'static str, Element) = match g {
        Glyph::Spinner => ("subagent-spinner", shadcn::spinner().size(14.0).into_element()),
        Glyph::Hand => ("subagent-hand", icon(crate::icons::hand()).into_element()),
        Glyph::Rest(i) => ("subagent-icon", icon(i).into_element()),
        Glyph::Failed => ("subagent-failed", icon(Icon::CircleX).into_element()),
        Glyph::Stopped => ("subagent-stopped", icon(glyphs::circle_stop()).into_element()),
    };
    layer.named(name).child(child)
}

/// A small label over a section of the trace.
fn label(c: ChatcnHandle, s: &'static str) -> gui::Text {
    text(s)
        .text_size(12.0)
        .font_weight(500)
        .text_color(move || c.get().fg_subtle)
}

/// The trace on its rail: task, steps, children, result or error.
fn trace(c: ChatcnHandle, data: Computed<SubagentProps>, latest: Latest<SubagentProps>, children: Vec<Element>) -> Div {
    div()
        .named("subagent-trace")
        .margin_left(15.0)
        .padding_left(18.0)
        .padding_y(6.0)
        .margin_bottom(6.0)
        .border_left(1.0)
        .border_color(move || c.get().border)
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(10.0)
        .animation(motion::fade_in(motion::DISCLOSE))
        .child(show(
            move || data.with(|p| p.task.is_some()),
            move || {
                div()
                    .display(Display::Flex)
                    .flex_direction(FlexDirection::Column)
                    .gap(4.0)
                    .child(label(c, "Task"))
                    .child(
                        text_bound(move || data.with(|p| p.task.clone().unwrap_or_default()))
                            .named("subagent-task")
                            .text_size(13.0),
                    )
            },
        ))
        .child(show(
            move || data.with(|p| !p.steps.is_empty()),
            move || {
                div()
                    .named("subagent-steps")
                    .role(Role::List)
                    .display(Display::Flex)
                    .flex_direction(FlexDirection::Column)
                    .gap(4.0)
                    .child(each(
                        move || data.with(|p| p.steps.clone()),
                        |s| s.id.clone(),
                        move |row| {
                            div()
                                .named("subagent-step")
                                .role(Role::ListItem)
                                .aria_label(move || {
                                    row.with_item(|s| {
                                        Some(match &s.detail {
                                            Some(d) => format!("{}: {} {d}", s.status.label(), s.label),
                                            None => format!("{}: {}", s.status.label(), s.label),
                                        })
                                    })
                                })
                                .display(Display::Flex)
                                .align_items(Align::Center)
                                .gap(10.0)
                                .min_height(24.0)
                                .child(task_status_glyph(move || row.with_item(|s| s.status)))
                                .child(
                                    text_bound(move || row.with_item(|s| s.label.clone()))
                                        .text_size(13.0)
                                        .nowrap(true)
                                        .flex_shrink(0.0),
                                )
                                .child(
                                    text_bound(move || row.with_item(|s| s.detail.clone().unwrap_or_default()))
                                        .font_family(move || c.mono())
                                        .text_size(12.0)
                                        .text_color(move || c.get().fg_subtle)
                                        .truncate(true)
                                        .min_width(0.0),
                                )
                        },
                    ))
            },
        ))
        .children(children)
        .child(show(
            move || data.with(|p| p.summary.is_some() && p.status == SubagentStatus::Done),
            move || {
                div()
                    .display(Display::Flex)
                    .flex_direction(FlexDirection::Column)
                    .gap(4.0)
                    .child(label(c, "Result"))
                    .child(
                        text_bound(move || data.with(|p| p.summary.clone().unwrap_or_default()))
                            .named("subagent-summary")
                            .text_size(13.0)
                            .text_color(move || c.get().fg_muted),
                    )
            },
        ))
        .child(show(
            move || data.with(|p| p.status == SubagentStatus::Failed),
            move || failure(c, data, latest),
        ))
        .child(show(
            move || data.with(|p| p.on_open.is_some()),
            move || {
                div().margin_left(-8.0).child(
                    button(ButtonVariant::Ghost, ButtonSize::Xs)
                        .named("subagent-open")
                        .icon_start(icon(Icon::ExternalLink))
                        .child("Open")
                        .on_click(move |_| {
                            if let Some(f) = latest.now(|p| p.on_open.clone()) {
                                let _ = f.call(());
                            }
                        }),
                )
            },
        ))
}

/// The failure: the error and, when the caller gave one, Retry.
fn failure(c: ChatcnHandle, data: Computed<SubagentProps>, latest: Latest<SubagentProps>) -> Div {
    div()
        .named("subagent-error")
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(4.0)
        .child(label(c, "Error"))
        .child(
            text_bound(move || data.with(|p| p.error.clone().unwrap_or_else(|| "It stopped on an error.".to_owned())))
                .text_size(13.0),
        )
        .child(show(
            move || data.with(|p| p.on_retry.is_some()),
            move || {
                div().margin_left(-8.0).child(
                    button(ButtonVariant::Ghost, ButtonSize::Xs)
                        .named("subagent-retry")
                        .icon_start(icon(Icon::RotateCcw))
                        .child("Retry")
                        .on_click(move |_| {
                            if let Some(f) = latest.now(|p| p.on_retry.clone()) {
                                let _ = f.call(());
                            }
                        }),
                )
            },
        ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_folded_line_follows_the_status() {
        let p = SubagentProps::new("Explore agent", SubagentStatus::Running).activity(Some("Reading a.ts".into()));
        assert_eq!(p.hud(), "Reading a.ts");
        let done = p
            .clone()
            .status(SubagentStatus::Done)
            .summary(Some("Found it.\nMore.".into()));
        assert_eq!(done.hud(), "Found it.");
        let failed = p.status(SubagentStatus::Failed).error(Some("eslint exited".into()));
        assert_eq!(failed.hud(), "eslint exited");
    }
}
