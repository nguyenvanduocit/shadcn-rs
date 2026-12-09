//! Keep running and completed jobs in a controllable toast stack.

use gui::component::once;
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Computed, Element};

use super::line_draw_reveal::unit;
use super::scanline_loader::rhythm;
use crate::observability::parts::{col, row};
use crate::theme::use_chatcn;
use gui::component::{each, show};
use gui::{Callback, DragPhase, Interaction, Live, Role, Signal, clock, div, text_bound};
use shadcn::{ButtonSize, ButtonVariant, button};
use std::time::Duration;

/// Status of a job in the stack.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ProgressToastStatus {
    /// Waiting to start.
    #[default]
    Queued,
    /// Running.
    Running,
    /// Finished successfully.
    Done,
    /// Finished with a failure that can be acted on.
    Failed,
    /// Stopped by the user or host.
    Canceled,
}
impl ProgressToastStatus {
    fn terminal(self) -> bool {
        matches!(self, Self::Done | Self::Failed | Self::Canceled)
    }
    fn title(self) -> &'static str {
        match self {
            Self::Queued => "Queued",
            Self::Running => "Running",
            Self::Done => "Done",
            Self::Failed => "Failed",
            Self::Canceled => "Canceled",
        }
    }
}
/// A job toast, identified by the same id as its producer.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ProgressToastItem {
    /// Stable job id.
    pub id: String,
    /// Display title.
    pub title: String,
    /// Details or failure reason.
    pub detail: String,
    /// Status.
    pub status: ProgressToastStatus,
    /// Reported fraction or an unknown length.
    pub progress: Option<f32>,
}
/// Host corner for the stack.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ProgressToastPosition {
    /// Bottom right.
    #[default]
    BottomRight,
    /// Bottom left.
    BottomLeft,
    /// Top right.
    TopRight,
    /// Top left.
    TopLeft,
}
/// How the stack is positioned relative to its parent.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ProgressToastStrategy {
    /// Host positions this overlay in a window-level container.
    #[default]
    Fixed,
    /// Anchor it to the nearest positioned parent.
    Absolute,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct DismissClock {
    remaining: Duration,
    started: Option<Duration>,
    timer: Option<clock::TimerId>,
    armed_for: ProgressToastStatus,
}

/// Inputs to [progress_toast_stack].
#[derive(Clone, PartialEq)]
#[non_exhaustive]
pub struct ProgressToastStackProps {
    /// items.
    pub items: Vec<ProgressToastItem>,
    /// on dismiss.
    pub on_dismiss: Option<Callback<String>>,
    /// on cancel.
    pub on_cancel: Option<Callback<String>>,
    /// on retry.
    pub on_retry: Option<Callback<String>>,
    /// position.
    pub position: ProgressToastPosition,
    /// strategy.
    pub strategy: ProgressToastStrategy,
    /// visible.
    pub visible: usize,
    /// finished duration ms.
    pub finished_duration_ms: u32,
    /// expand.
    pub expand: bool,
}

impl Default for ProgressToastStackProps {
    fn default() -> Self {
        Self {
            items: Default::default(),
            on_dismiss: Default::default(),
            on_cancel: Default::default(),
            on_retry: Default::default(),
            position: Default::default(),
            strategy: Default::default(),
            visible: 3,
            finished_duration_ms: 6_000,
            expand: Default::default(),
        }
    }
}

impl ProgressToastStackProps {
    /// Set items.
    #[must_use]
    pub fn items(mut self, value: Vec<ProgressToastItem>) -> Self {
        self.items = value;
        self
    }

    /// Set the on dismiss callback.
    #[must_use]
    pub fn on_dismiss(mut self, callback: impl Fn(String) + 'static) -> Self {
        self.on_dismiss = Some(Callback::new(callback));
        self
    }

    /// Set the on cancel callback.
    #[must_use]
    pub fn on_cancel(mut self, callback: impl Fn(String) + 'static) -> Self {
        self.on_cancel = Some(Callback::new(callback));
        self
    }

    /// Set the on retry callback.
    #[must_use]
    pub fn on_retry(mut self, callback: impl Fn(String) + 'static) -> Self {
        self.on_retry = Some(Callback::new(callback));
        self
    }

    /// Set position.
    #[must_use]
    pub fn position(mut self, value: ProgressToastPosition) -> Self {
        self.position = value;
        self
    }

    /// Set strategy.
    #[must_use]
    pub fn strategy(mut self, value: ProgressToastStrategy) -> Self {
        self.strategy = value;
        self
    }

    /// Set visible.
    #[must_use]
    pub fn visible(mut self, value: usize) -> Self {
        self.visible = value;
        self
    }

    /// Set finished duration ms.
    #[must_use]
    pub fn finished_duration_ms(mut self, value: u32) -> Self {
        self.finished_duration_ms = value;
        self
    }

    /// Set expand.
    #[must_use]
    pub fn expand(mut self, value: bool) -> Self {
        self.expand = value;
        self
    }
}

/// Keep running and completed jobs in a controllable toast stack.
pub fn progress_toast_stack<M>(props: impl IntoValue<ProgressToastStackProps, M>) -> Element {
    let props: Value<ProgressToastStackProps> = props.into_value();
    once::component(move || {
        let props = props.clone();
        let source = crate::agents::parts::Latest::new(props.clone());
        let data = Computed::new(move || crate::read(&props));
        let c = use_chatcn();
        let interaction = Interaction::new();
        let spread = move || data.with(|p| p.expand) || interaction.hovered() || interaction.focus_within();
        let announcements = Signal::new(String::new());
        let clocks = Signal::new(std::collections::BTreeMap::<String, DismissClock>::new());
        let finished = Signal::new(std::collections::BTreeMap::<String, ProgressToastStatus>::new());
        let dismiss_once = Signal::new(std::collections::BTreeSet::<String>::new());
        let sync = move || {
            source.now(|p| {
                let now = clock::current_time();
                let expanded = gui::untrack(spread);
                let current = clocks.get_untracked();
                let mut next = std::collections::BTreeMap::new();
                let mut changes = Vec::new();
                let mut terminal = finished.get_untracked();
                terminal.retain(|id, _| p.items.iter().any(|item| item.id == *id && item.status.terminal()));
                for (id, old) in &current {
                    if !p.items.iter().any(|i| &i.id == id && i.status.terminal())
                        && let Some(timer) = old.timer
                    {
                        clock::cancel(timer);
                    }
                }
                for item in p.items.iter().filter(|i| i.status.terminal()) {
                    if terminal.insert(item.id.clone(), item.status) != Some(item.status) {
                        changes.push(format!("{}: {}", item.title, item.status.title()));
                    }
                    let mut entry = current
                        .get(&item.id)
                        .copied()
                        .filter(|e| e.armed_for == item.status)
                        .unwrap_or(DismissClock {
                            remaining: Duration::from_millis(u64::from(p.finished_duration_ms)),
                            started: None,
                            timer: None,
                            armed_for: item.status,
                        });
                    if let Some(old) = current.get(&item.id).filter(|e| e.armed_for != item.status)
                        && let Some(timer) = old.timer
                    {
                        clock::cancel(timer);
                    }
                    if expanded && let Some(timer) = entry.timer.take() {
                        clock::cancel(timer);
                        if let Some(start) = entry.started.take() {
                            entry.remaining = entry.remaining.saturating_sub(now.saturating_sub(start));
                        }
                    }
                    if !expanded && entry.timer.is_none() && p.on_dismiss.is_some() && !entry.remaining.is_zero() {
                        let id = item.id.clone();
                        let status = item.status;
                        let timer = clock::after(entry.remaining, {
                            let id = id.clone();
                            move || {
                                source.now(|p| {
                                    clocks.update(|clocks| {
                                        if let Some(e) = clocks.get_mut(&id) {
                                            e.timer = None;
                                            e.started = None;
                                            e.remaining = Duration::ZERO;
                                        }
                                    });
                                    if p.items.iter().any(|i| i.id == id && i.status == status)
                                        && let Some(dismiss) = &p.on_dismiss
                                        && !dismiss_once.with_untracked(|seen| seen.contains(&id))
                                    {
                                        dismiss_once.update(|seen| {
                                            seen.insert(id.clone());
                                        });
                                        dismiss.call(id.clone());
                                    }
                                })
                            }
                        });
                        entry.started = Some(now);
                        entry.timer = Some(timer);
                    }
                    next.insert(item.id.clone(), entry);
                }
                clocks.set(next);
                finished.set(terminal);
                if !changes.is_empty() {
                    announcements.set(changes.join(". "));
                }
            })
        };
        gui::component::on_mounted(sync);
        gui::watch(
            move || {
                data.with(|p| {
                    (
                        p.items.iter().map(|i| (i.id.clone(), i.status)).collect::<Vec<_>>(),
                        p.finished_duration_ms,
                        p.on_dismiss.is_some(),
                        spread(),
                    )
                })
            },
            move |_, _| sync(),
        );
        let items = Computed::new(move || {
            data.with(|p| {
                let take = if spread() { p.items.len() } else { p.visible };
                p.items
                    .iter()
                    .rev()
                    .take(take)
                    .map(|i| i.id.clone())
                    .collect::<Vec<_>>()
            })
        });
        gui::watch(
            move || data.with(|p| p.items.iter().map(|i| i.id.clone()).collect::<Vec<_>>()),
            move |ids, _| {
                dismiss_once.update(|seen| seen.retain(|id| ids.contains(id)));
            },
        );
        let dismiss = move |id: String| {
            source.now(|p| {
                if !dismiss_once.with_untracked(|seen| seen.contains(&id))
                    && p.items.iter().any(|item| item.id == id)
                    && let Some(dismiss) = &p.on_dismiss
                {
                    dismiss_once.update(|seen| {
                        seen.insert(id.clone());
                    });
                    dismiss.call(id);
                }
            })
        };
        col(8.0)
            .named("progress-toast-stack")
            .interaction(interaction)
            .width(320.0)
            .left(move || {
                data.with(|p| {
                    if p.strategy == ProgressToastStrategy::Absolute
                        && matches!(
                            p.position,
                            ProgressToastPosition::TopLeft | ProgressToastPosition::BottomLeft
                        )
                    {
                        px(0.0)
                    } else {
                        Length::Auto
                    }
                })
            })
            .right(move || {
                data.with(|p| {
                    if p.strategy == ProgressToastStrategy::Absolute
                        && matches!(
                            p.position,
                            ProgressToastPosition::TopRight | ProgressToastPosition::BottomRight
                        )
                    {
                        px(0.0)
                    } else {
                        Length::Auto
                    }
                })
            })
            .top(move || {
                data.with(|p| {
                    if p.strategy == ProgressToastStrategy::Absolute
                        && matches!(
                            p.position,
                            ProgressToastPosition::TopLeft | ProgressToastPosition::TopRight
                        )
                    {
                        px(0.0)
                    } else {
                        Length::Auto
                    }
                })
            })
            .bottom(move || {
                data.with(|p| {
                    if p.strategy == ProgressToastStrategy::Absolute
                        && matches!(
                            p.position,
                            ProgressToastPosition::BottomLeft | ProgressToastPosition::BottomRight
                        )
                    {
                        px(0.0)
                    } else {
                        Length::Auto
                    }
                })
            })
            .position(move || {
                data.with(|p| {
                    if p.strategy == ProgressToastStrategy::Absolute {
                        Position::Absolute
                    } else {
                        Position::Relative
                    }
                })
            })
            .child(each(
                move || items.get(),
                String::clone,
                move |item| {
                    let current = Computed::new(move || {
                        data.with(|p| p.items.iter().find(|i| i.id == item.key()).cloned().unwrap_or_default())
                    });
                    let start = Signal::new(None::<(f32, Duration)>);
                    let offset = Signal::new(0.0_f32);
                    let unknown =
                        move || current.with(|i| i.status == ProgressToastStatus::Running && i.progress.is_none());
                    let live = Signal::new(false);
                    gui::component::on_mounted(move || live.set(true));
                    let anim = rhythm(live, move || !unknown(), || false, || 1.0, 32);
                    let act = move |retry: bool| {
                        source.now(|p| {
                            let id = item.key();
                            if let Some(i) = p.items.iter().find(|i| i.id == id) {
                                let call = if retry && i.status == ProgressToastStatus::Failed {
                                    &p.on_retry
                                } else if !retry && !i.status.terminal() {
                                    &p.on_cancel
                                } else {
                                    return;
                                };
                                if let Some(call) = call {
                                    call.call(id);
                                }
                            }
                        })
                    };
                    col(6.0)
                        .named("progress-toast-stack-item")
                        .padding(10.0)
                        .width(320.0)
                        .border(1.0)
                        .border_color(move || c.get().border)
                        .radius(move || c.get().radius.lg)
                        .background(move || c.get().card)
                        .translate_x(move || Calc::px(offset.get()))
                        .scale(move || {
                            if spread() || crate::motion::reduced() {
                                1.0
                            } else {
                                1.0 - super::line_draw_reveal::count_length(item.index().min(8)) * 0.05
                            }
                        })
                        .animation(crate::motion::enter(0.4))
                        .exit_animation(crate::motion::exit(0.2))
                        .on_drag(move |event| match event.phase {
                            DragPhase::Start => start.set(Some((event.x, clock::current_time()))),
                            DragPhase::Move => {
                                if let Some((x, _)) = start.get_untracked() {
                                    let dx = event.x - x;
                                    if dx.abs() > primitives::carousel::CLICK_SLOP {
                                        gui::interact::claim_press();
                                        offset.set(dx);
                                    }
                                }
                            }
                            DragPhase::End => {
                                let dx = offset.get_untracked();
                                if dx.abs() >= 45.0
                                    || dx.abs() >= 22.0
                                        && start.get_untracked().is_some_and(|(_, at)| {
                                            clock::current_time().saturating_sub(at) < Duration::from_millis(150)
                                        })
                                {
                                    dismiss(item.key());
                                }
                                start.set(None);
                                offset.set(0.0);
                            }
                            DragPhase::Cancel => {
                                start.set(None);
                                offset.set(0.0);
                            }
                        })
                        .child(
                            row(8.0)
                                .child(text_bound(move || current.with(|i| i.title.clone())).font_weight(600))
                                .child(
                                    text_bound(move || current.with(|i| i.status.title().to_owned()))
                                        .text_color(move || c.get().fg_muted),
                                ),
                        )
                        .child(text_bound(move || current.with(|i| i.detail.clone())))
                        .child(show(
                            move || current.with(|i| !i.status.terminal()),
                            move || {
                                div()
                                    .role(Role::ProgressIndicator)
                                    .aria_label(move || Some(current.with(|i| i.title.clone())))
                                    .aria_value_range(move || {
                                        gui::ValueRange::default()
                                            .min(0.0)
                                            .max(100.0)
                                            .now(current.with(|i| i.progress.map(|v| f64::from(unit(v)) * 100.0)))
                                    })
                                    .height(4.0)
                                    .background(move || c.get().border)
                                    .position(Position::Relative)
                                    .overflow(Overflow::Hidden)
                                    .child(
                                        div()
                                            .position(Position::Absolute)
                                            .height(4.0)
                                            .left(move || {
                                                pct(if unknown() && !crate::motion::reduced() {
                                                    (anim() * 0.7).fract() * 130.0 - 30.0
                                                } else {
                                                    0.0
                                                })
                                            })
                                            .width(move || {
                                                pct(current.with(|i| i.progress.map_or(28.0, |v| unit(v) * 100.0)))
                                            })
                                            .background(move || c.get().accent),
                                    )
                            },
                        ))
                        .child(
                            row(6.0)
                                .child(show(
                                    move || {
                                        current.with(|i| i.status == ProgressToastStatus::Failed)
                                            && data.with(|p| p.on_retry.is_some())
                                    },
                                    move || {
                                        button(ButtonVariant::Outline, ButtonSize::Sm)
                                            .named("progress-toast-stack-retry")
                                            .child("Retry")
                                            .on_click(move |_| act(true))
                                    },
                                ))
                                .child(show(
                                    move || {
                                        current.with(|i| !i.status.terminal()) && data.with(|p| p.on_cancel.is_some())
                                    },
                                    move || {
                                        button(ButtonVariant::Outline, ButtonSize::Sm)
                                            .named("progress-toast-stack-cancel")
                                            .child("Cancel")
                                            .on_click(move |_| act(false))
                                    },
                                ))
                                .child(show(
                                    move || {
                                        current.with(|i| i.status.terminal()) && data.with(|p| p.on_dismiss.is_some())
                                    },
                                    move || {
                                        button(ButtonVariant::Outline, ButtonSize::Sm)
                                            .named("progress-toast-stack-dismiss")
                                            .child("Dismiss")
                                            .on_click(move |_| dismiss(item.key()))
                                    },
                                )),
                        )
                },
            ))
            .child(
                div()
                    .aria_live(Live::Polite)
                    .child(text_bound(move || announcements.get())),
            )
    })
    .into_element()
}
