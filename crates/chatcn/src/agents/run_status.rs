//! Run status: where a whole agent run is, for a header or a thread row: idle, running, waiting for input, done,
//! failed or stopped, each with its glyph and its word, and the elapsed time beside them.
//!
//! The word is a polite live region ("Waiting for input" and "Failed" are heard); the ticking time is not. Failed
//! is red words beside a red cross, never colour alone. The glyph crossfades when the status changes on screen,
//! never on first paint.

use std::time::Duration;

use gui::component::{dynamic_view, once};
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{ComponentElement, Computed, Element, Icon, Live, Role, Signal, div, icon, text_bound};

use crate::agents::glyphs;
use crate::agents::parts::glyph_layer;
use crate::agents::step_timer::{StepTimerProps, step_timer};
use crate::theme::{ChatcnHandle, use_chatcn};

/// Where a run is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum RunState {
    /// Not started.
    #[default]
    Idle,
    /// Working.
    Running,
    /// Waiting for the user (an approval, an answer).
    Waiting,
    /// Finished.
    Done,
    /// Ended with an error.
    Failed,
    /// Stopped by the user.
    Stopped,
}

impl RunState {
    /// Every state, in the order the docs list them.
    pub const ALL: [Self; 6] = [
        Self::Idle,
        Self::Running,
        Self::Waiting,
        Self::Done,
        Self::Failed,
        Self::Stopped,
    ];

    /// Its word: "Waiting for input".
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Idle => "Idle",
            Self::Running => "Running",
            Self::Waiting => "Waiting for input",
            Self::Done => "Done",
            Self::Failed => "Failed",
            Self::Stopped => "Stopped",
        }
    }

    /// Whether the run's clock runs: running or waiting.
    #[must_use]
    pub const fn is_live(self) -> bool {
        matches!(self, Self::Running | Self::Waiting)
    }
}

/// A badge or plain text.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum RunStatusVariant {
    /// A pill on a fill.
    #[default]
    Badge,
    /// No fill, for a surface that has one.
    Plain,
}

/// What a run status shows.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct RunStatusProps {
    /// Where the run is.
    pub status: RunState,
    /// Replaces the status's word.
    pub label: Option<String>,
    /// When the run started on `gui::clock`; measured from when it started running here when `None`.
    pub started_at: Option<Duration>,
    /// How long it ran; measured when `None`.
    pub duration: Option<Duration>,
    /// Show the time. On by default.
    pub show_elapsed: bool,
    /// Badge or plain.
    pub variant: RunStatusVariant,
}

impl Default for RunStatusProps {
    fn default() -> Self {
        Self {
            status: RunState::Idle,
            label: None,
            started_at: None,
            duration: None,
            show_elapsed: true,
            variant: RunStatusVariant::Badge,
        }
    }
}

impl RunStatusProps {
    setters!(
        status: RunState,
        label: Option<String>,
        started_at: Option<Duration>,
        duration: Option<Duration>,
        show_elapsed: bool,
        variant: RunStatusVariant,
    );

    /// A run in `status`.
    #[must_use]
    pub fn new(status: RunState) -> Self {
        Self {
            status,
            ..Self::default()
        }
    }
}

/// A run status showing `props` (a value, or a closure that reads the run).
#[must_use]
pub fn run_status<M>(props: impl IntoValue<RunStatusProps, M>) -> ComponentElement {
    let props = props.into_value();
    once::component(move || {
        let c = use_chatcn();
        let data = Computed::new(move || crate::read(&props));
        let status = Computed::new(move || data.with(|p| p.status));
        let badge = Computed::new(move || data.with(|p| p.variant) == RunStatusVariant::Badge);
        let changed = Signal::new(false);
        let _seen = gui::watch(move || status.get(), move |_, _| changed.set(true));
        let timer = step_timer(move || {
            data.with(|p| {
                StepTimerProps::default()
                    .running(p.status.is_live())
                    .started_at(p.started_at)
                    .duration(p.duration)
                    .precise(false)
            })
        });
        div()
            .named("run-status")
            .display(Display::Flex)
            .align_items(Align::Center)
            .gap(6.0)
            .height(24.0)
            .padding_x(move || if badge.get() { 8.0 } else { 0.0 })
            .padding_left(move || if badge.get() { 6.0 } else { 0.0 })
            .radius(999.0)
            .background(move || badge.get().then(|| c.get().fill))
            .text_size(12.0)
            .nowrap(true)
            .child(
                div()
                    .named("run-status-glyph")
                    .aria_hidden(true)
                    .size(14.0)
                    .flex_shrink(0.0)
                    .position(Position::Relative)
                    .icon_size(14.0)
                    .text_color(move || tint(c, status.get()))
                    .child(dynamic_view(
                        move || status.get(),
                        move |s| glyph(*s, gui::untrack(|| changed.get())),
                    )),
            )
            .child(
                text_bound(move || data.with(|p| p.label.clone().unwrap_or_else(|| p.status.label().to_owned())))
                    .named("run-status-label")
                    .role(Role::Status)
                    .aria_live(Live::Polite)
                    .font_weight(500)
                    .text_color(move || {
                        if status.get() == RunState::Failed {
                            c.get().status.red.fg
                        } else {
                            c.get().fg
                        }
                    }),
            )
            .child(
                div()
                    .named("run-status-time")
                    .display(move || {
                        if data.with(|p| p.show_elapsed) && status.get() != RunState::Idle {
                            Display::Flex
                        } else {
                            Display::None
                        }
                    })
                    .child(timer),
            )
    })
}

fn tint(c: ChatcnHandle, s: RunState) -> gui::Color {
    let t = c.get();
    match s {
        RunState::Running => t.status.blue.fg,
        RunState::Waiting => t.status.amber.fg,
        RunState::Done => t.status.green.fg,
        RunState::Failed => t.status.red.fg,
        RunState::Idle | RunState::Stopped => t.fg_subtle,
    }
}

fn glyph(s: RunState, animate: bool) -> gui::Div {
    let (name, child): (&'static str, Element) = match s {
        RunState::Idle => ("run-status-idle", icon(Icon::CircleDashed).into_element()),
        RunState::Running => ("run-status-spinner", shadcn::spinner().size(12.0).into_element()),
        RunState::Waiting => ("run-status-waiting", icon(crate::icons::hand()).into_element()),
        RunState::Done => ("run-status-done", icon(Icon::Check).into_element()),
        RunState::Failed => ("run-status-failed", icon(Icon::CircleX).into_element()),
        RunState::Stopped => ("run-status-stopped", icon(glyphs::circle_stop()).into_element()),
    };
    glyph_layer(name, animate).child(child)
}
