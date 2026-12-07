//! An emergency stop for every running agent: a confirm that names each agent and what it is doing, a stop that
//! swaps each row for a spinner in place, and a receipt of what stopped, what was rolled back, and (in amber, with a
//! glyph and its reason) what could not be undone.
//!
//! The app answers a stop through a [`StopReply`]: [`Reply::done`] with a [`StopAllResult`] (ids missing from
//! `stopped` are reported as still running) or [`Reply::failed`], which shows the error and Try again. The panel
//! title is a polite live region. Enter or Space on the trigger opens the confirm with focus on Stop all; Enter stops;
//! Escape keeps them running.

use gui::component::{after_layout, dynamic_view, once::component, show};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Callback, Computed, Element, FocusHandle, Icon, Live, NamedKey, Role, Signal, div, text, text_bound};
use shadcn::{ButtonSize, ButtonVariant, button};

use super::parts::{Latest, OnePress, Pending, Reply, col, count, glyph, names, row, sr_text, windowed};
use crate::theme::{ChatcnHandle, use_chatcn};
use crate::{motion, read};

/// An agent that is running.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub struct RunningAgent {
    /// Its id, sent to the stop.
    pub id: String,
    /// Its name.
    pub name: String,
    /// What it is doing right now.
    pub activity: String,
}

impl RunningAgent {
    /// An agent `id` named `name`, doing `activity`.
    #[must_use]
    pub fn new(id: impl Into<String>, name: impl Into<String>, activity: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            activity: activity.into(),
        }
    }
}

/// A change a stop could not undo, and why.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub struct KeptChange {
    /// What stays changed.
    pub what: String,
    /// Why it could not be undone.
    pub why: String,
}

impl KeptChange {
    /// `what` stays, because `why`.
    #[must_use]
    pub fn new(what: impl Into<String>, why: impl Into<String>) -> Self {
        Self {
            what: what.into(),
            why: why.into(),
        }
    }
}

/// What a stop did.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub struct StopAllResult {
    /// The ids that stopped; any other id sent is still running.
    pub stopped: Vec<String>,
    /// What was rolled back.
    pub rolled_back: Vec<String>,
    /// What could not be undone, and why.
    pub kept: Vec<KeptChange>,
}

impl StopAllResult {
    /// A result where `stopped` stopped.
    #[must_use]
    pub fn new(stopped: Vec<String>) -> Self {
        Self {
            stopped,
            ..Self::default()
        }
    }

    setters!(rolled_back: Vec<String>, kept: Vec<KeptChange>);
}

/// The answer to a stop.
pub type StopReply = Reply<StopAllResult>;

/// A button with a popover, or a strip that expands.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum StopAllVariant {
    /// A button; the confirm is a popover.
    #[default]
    Button,
    /// A strip across a view; the confirm expands under it.
    Bar,
}

/// The trigger's size.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum StopAllSize {
    /// Small.
    Sm,
    /// The default.
    #[default]
    Md,
}

/// Where a stop all starts.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum StopAllPhase {
    /// Closed.
    #[default]
    Idle,
    /// On the confirm.
    Confirm,
}

/// Every string, for translation. Counts arrive as numbers: `agent` and `agents` are the two forms.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct StopAllLabels {
    /// The trigger and the confirm's button.
    pub stop_all: String,
    /// Close without stopping.
    pub keep_running: String,
    /// The trigger with nothing running.
    pub nothing_running: String,
    /// The confirm's note.
    pub note: String,
    /// One agent.
    pub agent: String,
    /// Several agents.
    pub agents: String,
    /// A row once it stopped.
    pub stopped: String,
    /// A row still running after the stop.
    pub still_running: String,
    /// The prefix of a rolled back line.
    pub rolled_back: String,
    /// The prefix of a line that could not be undone.
    pub could_not_undo: String,
    /// Try the stop again after an error.
    pub try_again: String,
    /// Close the receipt.
    pub done: String,
}

impl Default for StopAllLabels {
    fn default() -> Self {
        Self {
            stop_all: "Stop all".to_owned(),
            keep_running: "Keep running".to_owned(),
            nothing_running: "Nothing running".to_owned(),
            note: "Each one stops at its current step. Changes it can undo are rolled back.".to_owned(),
            agent: "agent".to_owned(),
            agents: "agents".to_owned(),
            stopped: "Stopped".to_owned(),
            still_running: "Still running".to_owned(),
            rolled_back: "Rolled back".to_owned(),
            could_not_undo: "Could not undo".to_owned(),
            try_again: "Try again".to_owned(),
            done: "Done".to_owned(),
        }
    }
}

/// What a stop all shows.
#[derive(Clone, Debug, Default, PartialEq)]
#[non_exhaustive]
pub struct StopAllProps {
    /// The running agents; none disables the trigger in place.
    pub agents: Vec<RunningAgent>,
    /// A button or a bar.
    pub variant: StopAllVariant,
    /// The trigger's size.
    pub size: StopAllSize,
    /// A hint shown in the confirm (`⇧ Esc`); the app binds it.
    pub shortcut: Option<String>,
    /// Start on the confirm.
    pub default_phase: StopAllPhase,
    /// The bar's summary line in place of the agents' names.
    pub bar_label: Option<String>,
    /// Every string.
    pub labels: StopAllLabels,
    /// Stop these ids: gets the reply to answer with.
    pub on_stop: Option<Callback<(Vec<String>, StopReply)>>,
}

impl StopAllProps {
    /// A stop for `agents`.
    #[must_use]
    pub fn new(agents: Vec<RunningAgent>) -> Self {
        Self {
            agents,
            ..Self::default()
        }
    }

    setters!(
        agents: Vec<RunningAgent>,
        variant: StopAllVariant,
        size: StopAllSize,
        shortcut: Option<String>,
        default_phase: StopAllPhase,
        bar_label: Option<String>,
        labels: StopAllLabels
    );

    /// Set [`on_stop`](Self::on_stop).
    #[must_use]
    pub fn on_stop(mut self, f: impl Fn(Vec<String>, StopReply) + 'static) -> Self {
        self.on_stop = Some(Callback::new(move |(ids, reply)| f(ids, reply)));
        self
    }

    fn many(&self, n: usize) -> String {
        count(n, &self.labels.agent, &self.labels.agents)
    }
}

/// Where the panel stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum View {
    Idle,
    Confirm,
    Stopping,
    Receipt,
}

/// The instance's state, shared by its parts.
#[derive(Clone, Copy)]
struct Cx {
    c: ChatcnHandle,
    data: Computed<StopAllProps>,
    latest: Latest<StopAllProps>,
    confirm: Signal<bool>,
    reply: Signal<Pending<StopAllResult>>,
    attempts: Signal<u64>,
    /// The agents the last stop was sent for, as they were then.
    batch: Signal<Vec<RunningAgent>>,
    press: OnePress,
    view: Computed<View>,
}

impl Cx {
    fn open(self) {
        if self.data.with_untracked(|p| p.agents.is_empty()) && self.view.get_untracked() == View::Idle {
            return;
        }
        if self.view.get_untracked() == View::Idle {
            self.confirm.set(true);
        }
    }

    /// Close: from the confirm, keep them running; from the receipt, settle back to the trigger. A stop in flight
    /// keeps going and shows again on the next open.
    fn close(self) {
        match self.view.get_untracked() {
            View::Confirm => {
                self.confirm.set(false);
                if self.reply.with_untracked(|r| matches!(r, Pending::Failed(_))) {
                    self.reply.set(Pending::Idle);
                }
            }
            View::Receipt => {
                self.reply.set(Pending::Idle);
                self.confirm.set(false);
            }
            View::Stopping | View::Idle => {}
        }
    }

    fn stop(self) {
        if self.reply.with_untracked(Pending::busy) {
            return;
        }
        let agents = self.data.with_untracked(|p| p.agents.clone());
        if agents.is_empty() {
            return;
        }
        let ids: Vec<String> = agents.iter().map(|a| a.id.clone()).collect();
        self.batch.set(agents);
        let (reply, attempts, latest) = (self.reply, self.attempts, self.latest);
        self.press.run(move || {
            let r = Reply::start(reply, attempts);
            match latest.now(|p| p.on_stop.clone()) {
                Some(f) => {
                    f.call((ids, r));
                }
                None => r.done(StopAllResult::new(ids)),
            }
        });
    }

    fn title(self) -> String {
        let n = self.data.with(|p| p.agents.len());
        let sent = self.batch.with(Vec::len);
        match self.view.get() {
            View::Idle | View::Confirm => self.data.with(|p| {
                format!(
                    "Stop {} running {}?",
                    n,
                    if n == 1 { &p.labels.agent } else { &p.labels.agents }
                )
            }),
            View::Stopping => self.data.with(|p| format!("Stopping {}", p.many(sent))),
            View::Receipt => {
                let done = self.reply.with(|r| match r {
                    Pending::Done(res) => self
                        .batch
                        .with(|b| b.iter().filter(|a| res.stopped.contains(&a.id)).count()),
                    _ => 0,
                });
                self.data.with(|p| format!("Stopped {done} of {}", p.many(sent)))
            }
        }
    }
}

/// The stop all.
pub fn stop_all<M>(props: impl IntoValue<StopAllProps, M>) -> Element {
    let props: Value<StopAllProps> = props.into_value();
    component(move || {
        let c = use_chatcn();
        let latest = Latest::new(props.clone());
        let data = Computed::new(move || read(&props));
        let confirm = Signal::new(data.with_untracked(|p| p.default_phase) == StopAllPhase::Confirm);
        let reply: Signal<Pending<StopAllResult>> = Signal::new(Pending::Idle);
        let view = Computed::new(move || match reply.get() {
            Pending::Busy(_) => View::Stopping,
            Pending::Done(_) => View::Receipt,
            Pending::Failed(_) => View::Confirm,
            Pending::Idle if confirm.get() => View::Confirm,
            Pending::Idle => View::Idle,
        });
        let cx = Cx {
            c,
            data,
            latest,
            confirm,
            reply,
            attempts: Signal::new(0),
            batch: Signal::new(Vec::new()),
            press: OnePress::new(move || view.get()),
            view,
        };
        // Nothing left to stop closes a confirm that was waiting on it.
        let _empty = gui::watch(
            move || data.with(|p| p.agents.is_empty()),
            move |&empty, _| {
                if empty && view.get_untracked() == View::Confirm && !reply.with_untracked(Pending::busy) {
                    confirm.set(false);
                }
            },
        );
        dynamic_view(
            move || data.with(|p| p.variant),
            move |&variant| match variant {
                StopAllVariant::Button => as_button(cx),
                StopAllVariant::Bar => as_bar(cx),
            },
        )
    })
    .into_element()
}

/// The trigger: the stop glyph, the words and the count; disabled in place with nothing running.
fn trigger(cx: Cx, bar: bool) -> gui::Div {
    let Cx { c, data, .. } = cx;
    let empty = move || data.with(|p| p.agents.is_empty());
    let sm = move || data.with(|p| p.size) == StopAllSize::Sm;
    let i = Interaction::new();
    row(6.0)
        .named("stop-all-trigger")
        .role(Role::Button)
        .focusable()
        .interaction(i)
        .unavailable(empty)
        .aria_label(move || {
            Some(data.with(|p| {
                if p.agents.is_empty() {
                    p.labels.nothing_running.clone()
                } else {
                    format!("{}, {} running", p.labels.stop_all, p.many(p.agents.len()))
                }
            }))
        })
        .aria_expanded(move || Some(cx.view.get() != View::Idle))
        .flex_shrink(0.0)
        .height(move || if sm() { 28.0 } else { 34.0 })
        .padding_x(move || if sm() { 8.0 } else { 11.0 })
        .radius(move || c.get().radius.md)
        .border(1.0)
        .border_color(move || c.get().border)
        .background(move || {
            Some(if i.hovered() && !empty() {
                c.get().fill_hover
            } else {
                c.get().card
            })
        })
        .text_size(move || if sm() { 12.0 } else { 13.0 })
        .font_weight(500)
        .text_color(move || if empty() { c.get().fg_subtle } else { c.get().fg })
        .cursor(move || Some(if empty() { Cursor::Default } else { Cursor::Pointer }))
        .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
        .transition(Properties::COLORS)
        .duration_ms(motion::FAST * 1000.0)
        .child(
            div()
                .text_color(move || {
                    if empty() {
                        c.get().fg_subtle
                    } else {
                        c.get().status.red.fg
                    }
                })
                .child(glyph(crate::research::glyphs::circle_stop(), 14.0)),
        )
        .child(text_bound(move || {
            data.with(|p| {
                if p.agents.is_empty() {
                    p.labels.nothing_running.clone()
                } else {
                    p.labels.stop_all.clone()
                }
            })
        }))
        .child(show(
            move || !bar && !empty(),
            move || {
                text_bound(move || data.with(|p| p.agents.len().to_string()))
                    .aria_hidden(true)
                    .text_color(move || c.get().fg_subtle)
            },
        ))
}

fn as_button(cx: Cx) -> Element {
    let shown = Signal::new(cx.view.get_untracked() != View::Idle);
    // The popover follows the panel: open while there is something to show.
    let _follow = gui::watch(move || cx.view.get() != View::Idle, move |&open, _| shown.set(open));
    let t = trigger(cx, false).on_key_down(move |e| {
        if e.is(NamedKey::Enter) || e.is(NamedKey::Space) {
            cx.open();
            return true;
        }
        false
    });
    crate::primitives::popover::popover(t, move |p| p.padding(0.0).child(panel(cx).width(420.0)))
        .open(shown)
        .on_open_change(move |v: bool| {
            if v {
                cx.open();
            } else {
                cx.close();
            }
            shown.set(cx.view.get_untracked() != View::Idle);
        })
        .into_element()
}

fn as_bar(cx: Cx) -> Element {
    let Cx { c, data, view, .. } = cx;
    let toggle = move || {
        if view.get_untracked() == View::Idle {
            cx.open();
        } else {
            cx.close();
        }
    };
    col(0.0)
        .named("stop-all-bar")
        .radius(move || c.get().radius.xl)
        .border(1.0)
        .border_color(move || c.get().border)
        .background(move || Some(c.get().card))
        .text_color(move || c.get().fg)
        .overflow(Overflow::Hidden)
        .on_key_down(move |e| {
            if e.is(NamedKey::Escape) && view.get_untracked() == View::Confirm {
                cx.close();
                return true;
            }
            false
        })
        .child(
            row(12.0)
                .height(48.0)
                .padding_left(16.0)
                .padding_right(8.0)
                .child(
                    text("")
                        .flex_grow(1.0)
                        .flex_basis(0.0)
                        .text_size(13.0)
                        .text_color(move || c.get().fg_muted)
                        .truncate(true)
                        .child(show(
                            move || data.with(|p| p.bar_label.is_none() && !p.agents.is_empty()),
                            move || {
                                text_bound(move || data.with(|p| p.many(p.agents.len())))
                                    .font_weight(600)
                                    .text_color(move || c.get().fg)
                            },
                        ))
                        .child(text_bound(move || {
                            data.with(|p| match &p.bar_label {
                                Some(l) => l.clone(),
                                None if p.agents.is_empty() => p.labels.nothing_running.clone(),
                                None => {
                                    let all: Vec<String> = p.agents.iter().map(|a| a.name.clone()).collect();
                                    format!(" running: {}", names(&all, 3))
                                }
                            })
                        })),
                )
                .child(trigger(cx, true).on_click(move |_| toggle()).on_key_down(move |e| {
                    if e.is(NamedKey::Enter) || e.is(NamedKey::Space) {
                        toggle();
                        return true;
                    }
                    false
                })),
        )
        .child(show(
            move || view.get() != View::Idle,
            move || {
                panel(cx)
                    .border_top(1.0)
                    .border_color(move || c.get().border)
                    .animation(motion::enter(motion::POPOVER))
            },
        ))
        .into_element()
}

/// The panel: the confirm, the stop in progress, or the receipt.
fn panel(cx: Cx) -> gui::Div {
    let Cx {
        c, data, view, reply, ..
    } = cx;
    col(10.0)
        .named("stop-all-panel")
        .padding(16.0)
        .child(
            text_bound(move || cx.title())
                .named("stop-all-title")
                .role(Role::Heading)
                .aria_live(Live::Polite)
                .text_size(14.0)
                .font_weight(600),
        )
        .child(show(
            move || matches!(view.get(), View::Confirm | View::Idle),
            move || {
                text_bound(move || data.with(|p| p.labels.note.clone()))
                    .text_size(13.0)
                    .text_color(move || c.get().fg_muted)
            },
        ))
        .child(rows(cx))
        .child(show(move || view.get() == View::Receipt, move || receipt_lines(cx)))
        .child(show(
            move || reply.with(|r| r.error().is_some()),
            move || {
                row(6.0)
                    .named("stop-all-error")
                    .role(Role::Alert)
                    .text_size(13.0)
                    .text_color(move || c.get().status.red.fg)
                    .child(glyph(Icon::CircleAlert, 14.0))
                    .child(text_bound(move || reply.with(Pending::error).unwrap_or_default()))
            },
        ))
        .child(footer(cx))
}

/// The agents as rows: live on the confirm, the ones sent while stopping and on the receipt.
fn rows(cx: Cx) -> gui::Div {
    let Cx {
        c,
        data,
        view,
        reply,
        batch,
        ..
    } = cx;
    let list = Computed::new(move || {
        if matches!(view.get(), View::Stopping | View::Receipt) {
            batch.get()
        } else {
            data.with(|p| p.agents.clone())
        }
    });
    windowed(
        32.0,
        260.0,
        list,
        |a: &RunningAgent| a.id.clone(),
        move |agent| {
            let stopped = move || {
                reply.with(|r| match r {
                    Pending::Done(res) => agent.with(|a| res.stopped.contains(&a.id)),
                    _ => false,
                })
            };
            let state = move || match view.get() {
                View::Stopping => 1_u8,
                View::Receipt if stopped() => 2,
                View::Receipt => 3,
                _ => 0,
            };
            row(10.0)
                .named("stop-all-row")
                .role(Role::ListItem)
                .min_height(32.0)
                .child(
                    div()
                        .size(14.0)
                        .display(Display::Flex)
                        .align_items(Align::Center)
                        .justify_content(Justify::Center)
                        .text_color(move || match state() {
                            3 => c.get().status.amber.fg,
                            _ => c.get().fg_muted,
                        })
                        .child(dynamic_view(state, move |s| match s {
                            1 => glyph(Icon::LoaderCircle, 13.0).named("stop-all-spinner").into_element(),
                            2 => glyph(Icon::Check, 13.0)
                                .named("stop-all-tick")
                                .animation(motion::swap_in(0.6))
                                .into_element(),
                            3 => glyph(Icon::TriangleAlert, 13.0).into_element(),
                            _ => div()
                                .size(8.0)
                                .radius(4.0)
                                .border(1.0)
                                .border_color(move || c.get().fg_muted)
                                .into_element(),
                        })),
                )
                .child(
                    text_bound(move || agent.with(|a| a.name.clone()))
                        .named("stop-all-name")
                        .width(130.0)
                        .flex_shrink(0.0)
                        .truncate(true)
                        .font_weight(500)
                        .text_size(13.0)
                        .line_through(move || state() == 2)
                        .text_color(move || if state() == 2 { c.get().fg_subtle } else { c.get().fg }),
                )
                .child(
                    text_bound(move || agent.with(|a| a.activity.clone()))
                        .flex_grow(1.0)
                        .flex_basis(0.0)
                        .truncate(true)
                        .text_size(13.0)
                        .line_through(move || state() == 2)
                        .text_color(move || c.get().fg_muted),
                )
                .child(show(
                    move || state() == 3,
                    move || {
                        text_bound(move || data.with(|p| p.labels.still_running.clone()))
                            .named("stop-all-still-running")
                            .text_size(12.0)
                            .text_color(move || c.get().status.amber.fg)
                    },
                ))
                .child(sr_text(move || {
                    if state() == 2 {
                        data.with(|p| p.labels.stopped.clone())
                    } else {
                        String::new()
                    }
                }))
        },
    )
    .role(Role::List)
}

/// The receipt's rolled back and could-not-undo lines.
fn receipt_lines(cx: Cx) -> gui::Div {
    let Cx { c, data, reply, .. } = cx;
    let result = Computed::new(move || {
        reply.with(|r| match r {
            Pending::Done(res) => res.clone(),
            _ => StopAllResult::default(),
        })
    });
    col(6.0)
        .named("stop-all-receipt")
        .text_size(13.0)
        .child(gui::component::each(
            move || result.with(|r| r.rolled_back.clone()),
            |s: &String| s.clone(),
            move |item| {
                row(8.0)
                    .named("stop-all-rolled-back")
                    .text_color(move || c.get().fg_muted)
                    .child(glyph(crate::composer::glyphs::undo_2(), 13.0))
                    .child(sr_text(move || {
                        format!("{}:", data.with(|p| p.labels.rolled_back.clone()))
                    }))
                    .child(text_bound(move || item.with_item(Clone::clone)))
            },
        ))
        .child(gui::component::each(
            move || result.with(|r| r.kept.clone()),
            |k: &KeptChange| k.what.clone(),
            move |item| {
                row(8.0)
                    .named("stop-all-kept")
                    .align_items(Align::Start)
                    .text_color(move || c.get().status.amber.fg)
                    .child(glyph(Icon::TriangleAlert, 13.0).margin_top(2.0))
                    .child(sr_text(move || {
                        format!("{}:", data.with(|p| p.labels.could_not_undo.clone()))
                    }))
                    .child(
                        col(2.0)
                            .flex_grow(1.0)
                            .flex_basis(0.0)
                            .child(text_bound(move || item.with_item(|k| k.what.clone())))
                            .child(
                                text_bound(move || item.with_item(|k| k.why.clone()))
                                    .text_size(12.0)
                                    .text_color(move || c.get().fg_muted),
                            ),
                    )
            },
        ))
}

/// The confirm's buttons, or the receipt's Done.
fn footer(cx: Cx) -> gui::Div {
    let Cx {
        c, data, view, reply, ..
    } = cx;
    row(8.0)
        .justify_content(Justify::End)
        .padding_top(4.0)
        .child(show(
            move || data.with(|p| p.shortcut.is_some()) && view.get() == View::Confirm,
            move || {
                text_bound(move || data.with(|p| p.shortcut.clone()).unwrap_or_default())
                    .named("stop-all-shortcut")
                    .margin_right(Length::Auto)
                    .font_family(c.mono())
                    .text_size(11.0)
                    .text_color(move || c.get().fg_subtle)
            },
        ))
        .child(dynamic_view(
            move || view.get(),
            move |&v| match v {
                View::Confirm | View::Idle => {
                    let focus = FocusHandle::new();
                    after_layout(move || focus.focus());
                    row(8.0)
                        .child(
                            button(ButtonVariant::Ghost, ButtonSize::Sm)
                                .child(text_bound(move || data.with(|p| p.labels.keep_running.clone())))
                                .into_div()
                                .named("stop-all-keep")
                                .on_click(move |_| cx.close()),
                        )
                        .child(
                            button(ButtonVariant::Default, ButtonSize::Sm)
                                .track_focus(focus)
                                .child(text_bound(move || {
                                    data.with(|p| {
                                        if reply.with(|r| r.error().is_some()) {
                                            p.labels.try_again.clone()
                                        } else {
                                            p.labels.stop_all.clone()
                                        }
                                    })
                                }))
                                .into_div()
                                .named("stop-all-confirm")
                                .on_click(move |_| cx.stop()),
                        )
                        .into_element()
                }
                View::Stopping => text_bound(move || data.with(|p| p.labels.stop_all.clone()))
                    .text_size(13.0)
                    .text_color(move || c.get().fg_subtle)
                    .into_element(),
                View::Receipt => button(ButtonVariant::Outline, ButtonSize::Sm)
                    .child(text_bound(move || data.with(|p| p.labels.done.clone())))
                    .into_div()
                    .named("stop-all-done")
                    .on_click(move |_| cx.close())
                    .into_element(),
            },
        ))
}
