//! Thinking indicator: the wait before the first token. Nothing for 300 ms, then a shimmering label that stays at
//! least 400 ms once shown, so a fast reply shows nothing and a slow one never flashes.
//!
//! Keep it mounted and drive `active`: it is a `status` region that stays in the tree, so the label is announced
//! when it appears; the timer's seconds are hidden from screen readers.

use std::time::Duration;

use gui::clock::{self, TimerId};
use gui::component::{once, show};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{ComponentElement, Live, Role, Signal, div, text_bound};
use shadcn::ShimmerExt;

use crate::hooks::elapsed::use_elapsed;
use crate::motion;
use crate::theme::use_chatcn;

/// What it shows once it appears.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum ThinkingVariant {
    /// The shimmering label.
    #[default]
    Label,
    /// The label and the seconds since the work started.
    Timer,
    /// The kit's square mark, blinking slowly.
    Motif,
}

/// What the thinking indicator shows and when.
#[derive(Clone)]
#[non_exhaustive]
pub struct ThinkingIndicatorProps {
    /// The model is working (a value or a closure); on by default.
    pub active: Value<bool>,
    /// Label, timer or mark.
    pub variant: ThinkingVariant,
    /// The word shown; name the current step where there is one ("Searching the codebase").
    pub label: Value<String>,
    /// When the work started, on `gui::clock` ([`gui::clock::current_time`]); when `active` turned on if `None`.
    pub started_at: Option<Duration>,
    /// How long `active` must hold before anything shows.
    pub delay: Duration,
    /// How long it stays once shown, even if `active` turns off sooner.
    pub min_duration: Duration,
}

impl Default for ThinkingIndicatorProps {
    fn default() -> Self {
        Self {
            active: Value::Fixed(true),
            variant: ThinkingVariant::Label,
            label: Value::Fixed("Thinking".to_owned()),
            started_at: None,
            delay: Duration::from_millis(300),
            min_duration: Duration::from_millis(400),
        }
    }
}

impl ThinkingIndicatorProps {
    setters!(
        variant: ThinkingVariant,
        started_at: Option<Duration>,
        delay: Duration,
        min_duration: Duration,
    );

    /// Set [`active`](Self::active): a value or a closure.
    #[must_use]
    pub fn active<M>(mut self, active: impl IntoValue<bool, M>) -> Self {
        self.active = active.into_value();
        self
    }

    /// Set [`label`](Self::label): a value or a closure.
    #[must_use]
    pub fn label<M>(mut self, label: impl IntoValue<String, M>) -> Self {
        self.label = label.into_value();
        self
    }
}

/// A thinking indicator: an instance that keeps whether it shows.
#[must_use]
pub fn thinking_indicator(props: ThinkingIndicatorProps) -> ComponentElement {
    once::component(move || {
        let c = use_chatcn();
        let ThinkingIndicatorProps {
            active,
            variant,
            label,
            started_at,
            delay,
            min_duration,
        } = props;
        let visible = Signal::labeled("thinking visible", false);
        let shown_at: Signal<Option<u64>> = Signal::new(None);
        let pending: Signal<Option<TimerId>> = Signal::new(None);
        let owner = gui::Scope::new();
        let replace = move |next: Option<TimerId>| {
            if let Some(t) = pending.get_untracked() {
                clock::cancel(t);
            }
            pending.set(next);
        };
        let reveal = move || {
            visible.set(true);
            shown_at.set(Some(clock::current_nanos()));
        };
        let turn = move |on: bool| {
            if on {
                if visible.get_untracked() {
                    replace(None);
                } else {
                    replace(Some(owner.run(|| clock::after(delay, reveal))));
                }
            } else if visible.get_untracked() {
                let since = shown_at
                    .get_untracked()
                    .map_or(0, |t| clock::current_nanos().saturating_sub(t));
                let left = Duration::from_nanos(
                    u64::try_from(min_duration.as_nanos())
                        .unwrap_or(u64::MAX)
                        .saturating_sub(since),
                );
                let hide = move || {
                    visible.set(false);
                    shown_at.set(None);
                };
                if left.is_zero() {
                    replace(None);
                    hide();
                } else {
                    replace(Some(owner.run(|| clock::after(left, hide))));
                }
            } else {
                replace(None);
            }
        };
        let is_active = move || crate::read(&active);
        if gui::untrack(&is_active) {
            turn(true);
        }
        let _watch = gui::watch(is_active.clone(), move |on, _| turn(*on));
        let elapsed = use_elapsed(is_active);
        let offset = started_at.map_or(0, |at| clock::current_time().saturating_sub(at).as_secs());
        let label_text = label.clone();
        let region_label = label;
        div()
            .named("thinking-indicator")
            .role(Role::Status)
            .aria_live(Live::Polite)
            .aria_label(move || (variant == ThinkingVariant::Motif).then(|| crate::read(&region_label)))
            .display(Display::Flex)
            .align_items(Align::Center)
            .gap(8.0)
            .min_height(20.0)
            .text_size(14.0)
            .text_color(move || c.get().fg_muted)
            .child(show(
                move || visible.get(),
                move || {
                    let label_text = label_text.clone();
                    let body = div()
                        .named("thinking-shown")
                        .display(Display::Flex)
                        .align_items(Align::Center)
                        .gap(6.0)
                        .animation(motion::fade_in(motion::FAST));
                    match variant {
                        ThinkingVariant::Motif => body.child(
                            div()
                                .named("thinking-motif")
                                .size(10.0)
                                .radius(move || c.get().radius.xs.min(2.0))
                                .background(move || c.get().fg)
                                .animation(motion::blink()),
                        ),
                        ThinkingVariant::Label | ThinkingVariant::Timer => body
                            .child(
                                text_bound(move || crate::read(&label_text))
                                    .shimmer(motion::shimmer())
                                    .named("thinking-label"),
                            )
                            .when(variant == ThinkingVariant::Timer, |d| {
                                d.child(
                                    div()
                                        .named("thinking-timer")
                                        .aria_hidden(true)
                                        .tabular_nums(true)
                                        .child(text_bound(move || {
                                            format!("{}s", elapsed.seconds().saturating_add(offset))
                                        })),
                                )
                            }),
                    }
                },
            ))
    })
}
