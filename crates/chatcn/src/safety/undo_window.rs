//! Undo an agent's action within a short window, with a visible countdown that pauses while the row is hovered or
//! holds focus, and a quiet past tense line once the window closes.
//!
//! One deadline drives the hairline, the seconds and the expiry, so they never drift apart: the deadline is a time on
//! `gui::clock::wall_time`, and Undo is judged against it at the moment of the press, not against the last tick.
//! Hover, focus inside, the caller's `paused`, and an undo waiting for the app all stop the clock; resuming continues
//! from exactly what was left. The row is a status region; the seconds are hidden text for readers, the visible
//! number hidden from them.

use std::time::{Duration, SystemTime};

use gui::clock;
use gui::component::{dynamic_view, once::component, show};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Callback, Computed, Easing, Element, Icon, Live, Role, Signal, div, text, text_bound};
use shadcn::{ButtonSize, ButtonVariant, button};

use super::parts::{Latest, OnePress, Pending, Reply, Timer, col, glyph, row, sr_text};
use crate::theme::{ChatcnHandle, use_chatcn};
use crate::{motion, read};

/// Where an undo window stands.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum UndoState {
    /// The window is open, counting down.
    #[default]
    Counting,
    /// Undone.
    Undone,
    /// The window closed; the action stands.
    Expired,
    /// The undo failed.
    Failed,
}

/// A row in place or a floating toast.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum UndoVariant {
    /// A row in the flow.
    #[default]
    Inline,
    /// A raised toast.
    Toast,
}

/// The row's size.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum UndoSize {
    /// One line.
    Sm,
    /// The default.
    #[default]
    Md,
}

/// The answer to an undo: [`Reply::done`] with `()` when it was reversed, [`Reply::failed`] with why not.
pub type UndoReply = Reply<()>;

/// What an undo window shows.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct UndoWindowProps {
    /// What happened, in the past tense.
    pub message: String,
    /// A second line.
    pub detail: Option<String>,
    /// The window, in seconds.
    pub duration: u32,
    /// The line once undone; none: `Undone: <message>`.
    pub undone_message: Option<String>,
    /// The line once the window closed; none: `Done. <message>`.
    pub expired_message: Option<String>,
    /// A row or a toast.
    pub variant: UndoVariant,
    /// Its size.
    pub size: UndoSize,
    /// Paused from outside (under a dialog).
    pub paused: bool,
    /// A hint on the Undo button (`⌘Z`); the app binds it.
    pub shortcut: Option<String>,
    /// The state at mount, for docs and tests.
    pub default_state: UndoState,
    /// Undo: gets the reply to answer with.
    pub on_undo: Option<Callback<UndoReply>>,
    /// The window closed; commit the action. Told once.
    pub on_expire: Option<Callback<()>>,
}

impl Default for UndoWindowProps {
    fn default() -> Self {
        Self {
            message: String::new(),
            detail: None,
            duration: 10,
            undone_message: None,
            expired_message: None,
            variant: UndoVariant::Inline,
            size: UndoSize::Md,
            paused: false,
            shortcut: None,
            default_state: UndoState::Counting,
            on_undo: None,
            on_expire: None,
        }
    }
}

impl UndoWindowProps {
    /// A window for `message`.
    #[must_use]
    pub fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            ..Self::default()
        }
    }

    setters!(
        message: String,
        detail: Option<String>,
        duration: u32,
        undone_message: Option<String>,
        expired_message: Option<String>,
        variant: UndoVariant,
        size: UndoSize,
        paused: bool,
        shortcut: Option<String>,
        default_state: UndoState
    );

    /// Set [`on_undo`](Self::on_undo).
    #[must_use]
    pub fn on_undo(mut self, f: impl Fn(UndoReply) + 'static) -> Self {
        self.on_undo = Some(Callback::new(f));
        self
    }

    /// Set [`on_expire`](Self::on_expire).
    #[must_use]
    pub fn on_expire(mut self, f: impl Fn() + 'static) -> Self {
        self.on_expire = Some(Callback::new(move |()| f()));
        self
    }

    fn undone_line(&self) -> String {
        self.undone_message
            .clone()
            .unwrap_or_else(|| format!("Undone: {}", self.message))
    }
}

/// Where the window stands, all told.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Phase {
    Counting,
    Undoing,
    Undone,
    Expired,
    Failed(String),
}

/// Milliseconds from `now` to `at`, none past it.
fn until(at: SystemTime, now: SystemTime) -> u64 {
    at.duration_since(now)
        .map_or(0, |d| u64::try_from(d.as_millis()).unwrap_or(u64::MAX))
}

/// Whole seconds a reader is told for `ms` left: up, so the last second shows as 1.
#[must_use]
pub fn seconds_left(ms: u64) -> u64 {
    ms.div_ceil(1000)
}

/// The undo window.
pub fn undo_window<M>(props: impl IntoValue<UndoWindowProps, M>) -> Element {
    let props: Value<UndoWindowProps> = props.into_value();
    component(move || {
        let c = use_chatcn();
        let latest = Latest::new(props.clone());
        let data = Computed::new(move || read(&props));
        let start = data.with_untracked(|p| p.default_state);
        let total = Computed::new(move || u64::from(data.with(|p| p.duration)).saturating_mul(1000).max(1));
        let undo: Signal<Pending<()>> = Signal::new(match start {
            UndoState::Undone => Pending::Done(()),
            UndoState::Failed => Pending::Failed("The change could not be reversed.".to_owned()),
            _ => Pending::Idle,
        });
        let attempts = Signal::new(0_u64);
        let expired = Signal::new(start == UndoState::Expired);
        let phase = Computed::new(move || match undo.get() {
            Pending::Busy(_) => Phase::Undoing,
            Pending::Done(()) => Phase::Undone,
            Pending::Failed(e) => Phase::Failed(e),
            Pending::Idle if expired.get() => Phase::Expired,
            Pending::Idle => Phase::Counting,
        });
        // The clock: a deadline while it runs, what was left while it is paused.
        let deadline: Signal<Option<SystemTime>> = Signal::new(None);
        let left = Signal::new(total.get_untracked());
        let secs = Signal::new(seconds_left(total.get_untracked()));
        let ends = Timer::scoped();
        let ticks = Timer::scoped();
        let i = Interaction::new();
        let paused = Computed::new(move || {
            phase.get() != Phase::Counting || data.with(|p| p.paused) || i.hovered() || i.focus_within()
        });
        let expire = move || {
            if expired.get_untracked() || undo.with_untracked(|u| *u != Pending::Idle) {
                return;
            }
            deadline.set(None);
            left.set(0);
            secs.set(0);
            expired.set(true);
            if let Some(f) = latest.now(|p| p.on_expire.clone()) {
                f.call(());
            }
        };
        // Whether the window is still open on the clock now, closing it when it is not.
        let open_now = move || {
            if phase.get_untracked() != Phase::Counting {
                return false;
            }
            let open = match deadline.get_untracked() {
                Some(at) => clock::wall_time() < at,
                None => left.get_untracked() > 0,
            };
            if !open {
                expire();
            }
            open
        };
        let tick = {
            let ticks = ticks.clone();
            move || {
                fn step(ticks: Timer, deadline: Signal<Option<SystemTime>>, secs: Signal<u64>) {
                    let Some(at) = deadline.get_untracked() else { return };
                    let ms = until(at, clock::wall_time());
                    secs.set(seconds_left(ms));
                    let next = match ms % 1000 {
                        0 => 1000,
                        r => r,
                    };
                    if ms > 0 {
                        let again = ticks.clone();
                        ticks.start(Duration::from_millis(next), move || step(again.clone(), deadline, secs));
                    }
                }
                step(ticks.clone(), deadline, secs);
            }
        };
        let resume = {
            let ends = ends.clone();
            move || {
                let ms = left.get_untracked();
                if ms == 0 {
                    expire();
                    return;
                }
                // A window past the clock's range never ends by itself.
                let Some(at) = clock::wall_time().checked_add(Duration::from_millis(ms)) else {
                    return;
                };
                deadline.set(Some(at));
                fn arm(ends: Timer, at: SystemTime, expire: impl Fn() + Copy + 'static) {
                    let ms = until(at, clock::wall_time());
                    let again = ends.clone();
                    ends.start(Duration::from_millis(ms.max(1)), move || {
                        // Judged by the deadline, not by the timer having fired.
                        if clock::wall_time() >= at {
                            expire();
                        } else {
                            arm(again.clone(), at, expire);
                        }
                    });
                }
                arm(ends.clone(), at, expire);
                tick();
            }
        };
        let pause = {
            move || {
                ends.stop();
                ticks.stop();
                if let Some(at) = deadline.get_untracked() {
                    let ms = until(at, clock::wall_time());
                    left.set(ms);
                    secs.set(seconds_left(ms));
                    deadline.set(None);
                }
            }
        };
        let _clock = {
            let (pause, resume) = (pause.clone(), resume.clone());
            gui::watch(
                move || paused.get(),
                move |&p, _| {
                    if p {
                        pause();
                    } else if phase.get_untracked() == Phase::Counting {
                        resume();
                    }
                },
            )
        };
        // A new duration restarts the window.
        let _duration = {
            let resume = resume.clone();
            gui::watch(
                move || total.get(),
                move |&ms, _| {
                    pause();
                    left.set(ms);
                    secs.set(seconds_left(ms));
                    if !paused.get_untracked() && phase.get_untracked() == Phase::Counting {
                        resume();
                    }
                },
            )
        };
        if !paused.get_untracked() && phase.get_untracked() == Phase::Counting {
            resume();
        }
        let decide = OnePress::new(move || phase.get());
        let retry = OnePress::new(move || ());
        let send = move || {
            let reply = Reply::start(undo, attempts);
            if let Some(f) = latest.now(|p| p.on_undo.clone()) {
                f.call(reply);
            } else {
                reply.done(());
            }
        };
        let press_undo = move || {
            if open_now() && decide.take() {
                send();
            }
        };
        let press_retry = move || {
            if matches!(phase.get_untracked(), Phase::Failed(_)) {
                retry.run(send);
            }
        };
        let running = move || deadline.get().is_some();
        let small = Computed::new(move || data.with(|p| p.size) == UndoSize::Sm);
        let toast = Computed::new(move || data.with(|p| p.variant) == UndoVariant::Toast);
        let theme = c.shadcn();
        let readout = move || {
            let s = secs.get();
            let unit = if s == 1 { "second" } else { "seconds" };
            if paused.get() {
                format!("{s} {unit} left to undo, paused")
            } else {
                format!("{s} {unit} left to undo")
            }
        };
        div()
            .named("undo-window")
            .interaction(i)
            .role(Role::Status)
            .aria_live(Live::Polite)
            .position(Position::Relative)
            .display(Display::Flex)
            .align_items(Align::Center)
            .gap(10.0)
            .min_height(move || if small.get() { 44.0 } else { 52.0 })
            .padding_x(14.0)
            .padding_y(8.0)
            .radius(move || c.get().radius.lg)
            .border(1.0)
            .border_color(move || c.get().border)
            .background(move || Some(c.get().card))
            .shadow(move || {
                if toast.get() {
                    theme.shadow(shadcn::theme::ShadowStep::Lg)
                } else {
                    gui::Shadows::new()
                }
            })
            .text_color(move || c.get().fg)
            .overflow(Overflow::Hidden)
            // Counting and undoing are one branch, so the Undo button keeps its focus while the app answers.
            .child(dynamic_view(
                move || match phase.get() {
                    Phase::Undoing => Phase::Counting,
                    p => p,
                },
                move |p| {
                    settled(
                        c,
                        data,
                        p,
                        phase,
                        small,
                        readout,
                        running,
                        paused,
                        secs,
                        left,
                        total,
                        press_undo,
                        press_retry,
                    )
                },
            ))
    })
    .into_element()
}

#[expect(
    clippy::too_many_arguments,
    reason = "the row's state, passed whole to the branch that shows it"
)]
fn settled(
    c: ChatcnHandle,
    data: Computed<UndoWindowProps>,
    kind: &Phase,
    phase: Computed<Phase>,
    small: Computed<bool>,
    readout: impl Fn() -> String + 'static,
    running: impl Fn() -> bool + Copy + 'static,
    paused: Computed<bool>,
    secs: Signal<u64>,
    left: Signal<u64>,
    total: Computed<u64>,
    press_undo: impl Fn() + Copy + 'static,
    press_retry: impl Fn() + Copy + 'static,
) -> Element {
    let lead = |g: Icon, tone: fn(&crate::theme::ChatcnTokens) -> gui::Color| {
        div().text_color(move || tone(&c.get())).child(glyph(g, 15.0))
    };
    match kind {
        Phase::Counting | Phase::Undoing => {
            let undoing = move || phase.get() == Phase::Undoing;
            row(10.0)
                .flex_grow(1.0)
                .child(lead(Icon::Check, |t| t.fg_muted))
                .child(lines(
                    c,
                    move || data.with(|p| p.message.clone()),
                    move || {
                        if small.get() {
                            None
                        } else {
                            data.with(|p| p.detail.clone())
                        }
                    },
                ))
                .child(sr_text(readout))
                .child(
                    div()
                        .named("undo-window-seconds")
                        .aria_hidden(true)
                        .text_size(12.0)
                        .tabular_nums(true)
                        .text_color(move || c.get().fg_subtle)
                        .child(dynamic_view(
                            move || paused.get() && !undoing(),
                            move |&p| {
                                if p {
                                    glyph(crate::composer::glyphs::pause(), 13.0)
                                        .named("undo-window-paused")
                                        .into_element()
                                } else {
                                    text_bound(move || format!("{} s", secs.get()))
                                        .nowrap(true)
                                        .into_element()
                                }
                            },
                        )),
                )
                .child(
                    button(ButtonVariant::Outline, ButtonSize::Sm)
                        .disabled(undoing)
                        .child(text_bound(move || {
                            if undoing() { "Undoing" } else { "Undo" }.to_owned()
                        }))
                        .child(show(
                            move || data.with(|p| p.shortcut.is_some()),
                            move || {
                                text_bound(move || data.with(|p| p.shortcut.clone()).unwrap_or_default())
                                    .aria_hidden(true)
                                    .text_size(11.0)
                                    .text_color(move || c.get().fg_subtle)
                                    .font_family(c.mono())
                            },
                        ))
                        .into_div()
                        .named("undo-window-undo")
                        .on_click(move |_| press_undo()),
                )
                .child(
                    div()
                        .named("undo-window-hairline")
                        .aria_hidden(true)
                        .position(Position::Absolute)
                        .left(Length::Px(0.0))
                        .bottom(Length::Px(0.0))
                        .height(1.0)
                        .width(move || {
                            let share = if running() {
                                0.0
                            } else {
                                crate::observability::parts::narrow(
                                    crate::observability::parts::fd64(left.get())
                                        / crate::observability::parts::fd64(total.get()),
                                )
                            };
                            pct(share.clamp(0.0, 1.0) * 100.0)
                        })
                        .background(move || Some(c.get().fg_muted))
                        .transition(Properties::WIDTH)
                        .duration_ms(move || {
                            if running() {
                                crate::observability::parts::narrow(crate::observability::parts::fd64(left.get()))
                            } else {
                                0.0
                            }
                        })
                        .ease(Easing::Linear),
                )
                .into_element()
        }
        Phase::Undone => row(10.0)
            .flex_grow(1.0)
            .animation(motion::enter(motion::POPOVER))
            .child(lead(crate::composer::glyphs::undo_2(), |t| t.fg_muted))
            .child(
                text_bound(move || data.with(UndoWindowProps::undone_line))
                    .named("undo-window-line")
                    .font_weight(600)
                    .text_size(14.0),
            )
            .into_element(),
        Phase::Expired => row(10.0)
            .flex_grow(1.0)
            .animation(motion::enter(motion::POPOVER))
            .child(lead(Icon::Check, |t| t.fg_subtle))
            .child(
                row(4.0)
                    .named("undo-window-line")
                    .flex_wrap(true)
                    .text_size(14.0)
                    .text_color(move || c.get().fg_muted)
                    .child(show(
                        move || data.with(|p| p.expired_message.is_none()),
                        move || text("Done.").text_color(move || c.get().fg),
                    ))
                    .child(text_bound(move || {
                        data.with(|p| p.expired_message.clone().unwrap_or_else(|| p.message.clone()))
                    })),
            )
            .into_element(),
        Phase::Failed(e) => {
            let e = Signal::new(e.clone());
            row(10.0)
                .flex_grow(1.0)
                .role(Role::Alert)
                .child(lead(Icon::CircleAlert, |t| t.status.red.fg))
                .child(lines(c, || "Could not undo".to_owned(), move || Some(e.get())))
                .child(
                    button(ButtonVariant::Outline, ButtonSize::Sm)
                        .child(text("Try again"))
                        .into_div()
                        .named("undo-window-retry")
                        .on_click(move |_| press_retry()),
                )
                .into_element()
        }
    }
}

/// The bold line and the muted one under it.
fn lines(
    c: ChatcnHandle,
    first: impl Fn() -> String + 'static,
    second: impl Fn() -> Option<String> + Copy + 'static,
) -> gui::Div {
    col(2.0)
        .flex_grow(1.0)
        .flex_basis(0.0)
        .child(
            text_bound(first)
                .named("undo-window-message")
                .font_weight(600)
                .text_size(14.0),
        )
        .child(show(
            move || second().is_some(),
            move || {
                text_bound(move || second().unwrap_or_default())
                    .text_size(12.0)
                    .text_color(move || c.get().fg_muted)
            },
        ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seconds_round_up_so_the_last_second_shows() {
        assert_eq!(seconds_left(10_000), 10);
        assert_eq!(seconds_left(9_001), 10);
        assert_eq!(seconds_left(1), 1);
        assert_eq!(seconds_left(0), 0);
    }
}
