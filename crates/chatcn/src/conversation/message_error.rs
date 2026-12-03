//! Message error: a failed reply with the fix beside it. Connection lost (Retry), rate limit with a live countdown
//! (Retry once it ends, Switch model), a chat too long (Start new chat, Switch model), a withheld reply (Edit
//! message) and a generic failure (Retry, Switch model, the details behind a disclosure).
//!
//! Each kind shows only the actions that fix it, and of those only the ones given a handler. The block is an
//! `alert`, read as it appears; red is on the icon alone and the headline says what happened. The countdown ticks
//! once a second with tabular figures, and the inactive Retry says how long is left. Calm: only the details
//! chevron moves.

use std::time::Duration;

use gui::clock::{self, TimerId};
use gui::component::{once, show};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Callback, ComponentElement, Icon, Role, Scope, Signal, div, icon, text, text_bound};
use shadcn::{ButtonSize, ButtonVariant, button};

use crate::conversation::glyphs;
use crate::conversation::parts::call;
use crate::motion;
use crate::theme::use_chatcn;

/// What failed.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum MessageErrorKind {
    /// The connection dropped.
    Network,
    /// Too many requests; sending is allowed again at `retry_at`.
    RateLimit,
    /// The conversation no longer fits the context window.
    Context,
    /// The content filter withheld the reply.
    Filtered,
    /// Anything else.
    #[default]
    Generic,
}

impl MessageErrorKind {
    /// Its headline and explanation.
    #[must_use]
    pub const fn copy(self) -> (&'static str, &'static str) {
        match self {
            Self::Network => (
                "Connection lost",
                "The reply stopped before it finished. Check your connection, then retry.",
            ),
            Self::RateLimit => ("Rate limit reached", "You have sent a lot of messages in a short time."),
            Self::Context => (
                "This chat is too long",
                "The conversation no longer fits in the model’s context window. Start a new chat with a summary, or switch to a model with a larger window.",
            ),
            Self::Filtered => (
                "Reply withheld",
                "The content filter stopped this reply. Rephrase the request, or remove the part that may have triggered it.",
            ),
            Self::Generic => (
                "The reply failed",
                "The model returned an error. Retry, or switch models if it keeps happening.",
            ),
        }
    }

    fn icon(self) -> Icon {
        match self {
            Self::Network => glyphs::wifi(),
            Self::RateLimit => glyphs::hourglass(),
            Self::Context => Icon::Braces,
            Self::Filtered => Icon::ShieldAlert,
            Self::Generic => Icon::CircleAlert,
        }
    }
}

/// What a message error says and offers.
#[derive(Clone, Default)]
#[non_exhaustive]
pub struct MessageErrorProps {
    /// What failed.
    pub kind: MessageErrorKind,
    /// The headline, instead of the kind's.
    pub title: Option<String>,
    /// The explanation, instead of the kind's.
    pub description: Option<String>,
    /// A status code or request id, behind a disclosure.
    pub details: Option<String>,
    /// When sending is allowed again, on `gui::clock` ([`gui::clock::current_time`]); a value or a closure.
    pub retry_at: Option<Value<Duration>>,
    /// Retry.
    pub on_retry: Option<Callback<()>>,
    /// Switch model.
    pub on_switch_model: Option<Callback<()>>,
    /// Start new chat.
    pub on_new_chat: Option<Callback<()>>,
    /// Edit message.
    pub on_edit: Option<Callback<()>>,
}

impl MessageErrorProps {
    setters!(kind: MessageErrorKind, title: Option<String>, description: Option<String>, details: Option<String>);

    /// An error of `kind`.
    #[must_use]
    pub fn new(kind: MessageErrorKind) -> Self {
        Self {
            kind,
            ..Self::default()
        }
    }

    /// Set [`retry_at`](Self::retry_at): a value or a closure.
    #[must_use]
    pub fn retry_at<M>(mut self, at: impl IntoValue<Duration, M>) -> Self {
        self.retry_at = Some(at.into_value());
        self
    }

    /// Set [`on_retry`](Self::on_retry).
    #[must_use]
    pub fn on_retry(mut self, f: impl Fn() + 'static) -> Self {
        self.on_retry = Some(Callback::new(move |()| f()));
        self
    }

    /// Set [`on_switch_model`](Self::on_switch_model).
    #[must_use]
    pub fn on_switch_model(mut self, f: impl Fn() + 'static) -> Self {
        self.on_switch_model = Some(Callback::new(move |()| f()));
        self
    }

    /// Set [`on_new_chat`](Self::on_new_chat).
    #[must_use]
    pub fn on_new_chat(mut self, f: impl Fn() + 'static) -> Self {
        self.on_new_chat = Some(Callback::new(move |()| f()));
        self
    }

    /// Set [`on_edit`](Self::on_edit).
    #[must_use]
    pub fn on_edit(mut self, f: impl Fn() + 'static) -> Self {
        self.on_edit = Some(Callback::new(move |()| f()));
        self
    }
}

/// Seconds left until `at`, rounded up.
fn seconds_left(at: Duration) -> u64 {
    let left = at.saturating_sub(clock::current_time());
    let whole = left.as_secs();
    if left.subsec_nanos() > 0 {
        whole.saturating_add(1)
    } else {
        whole
    }
}

/// Whole seconds left until a time on `gui::clock`, ticking on each second boundary while any are left. `Copy`.
#[derive(Clone, Copy)]
struct Countdown {
    at: Signal<Duration>,
    left: Signal<u64>,
    timer: Signal<Option<TimerId>>,
    scope: Scope,
}

impl Countdown {
    fn new() -> Self {
        let scope = Scope::new();
        scope.run(|| Self {
            at: Signal::new(Duration::ZERO),
            left: Signal::labeled("message error seconds left", 0),
            timer: Signal::new(None),
            scope,
        })
    }

    /// Count down to `at`.
    fn to(self, at: Duration) {
        self.at.set(at);
        self.tick();
    }

    fn tick(self) {
        if !self.scope.is_alive() {
            return;
        }
        if let Some(t) = self.timer.get_untracked() {
            clock::cancel(t);
        }
        let at = self.at.get_untracked();
        let n = seconds_left(at);
        self.left.set(n);
        if n == 0 {
            self.timer.set(None);
            return;
        }
        // The next whole second: when one fewer is left.
        let next = at.saturating_sub(Duration::from_secs(n.saturating_sub(1)));
        let wait = next.saturating_sub(clock::current_time());
        let t = self.scope.run(|| clock::after(wait, move || self.tick()));
        self.timer.set(Some(t));
    }
}

/// A message error: an instance that keeps the countdown and the details' disclosure.
#[must_use]
pub fn message_error(props: MessageErrorProps) -> ComponentElement {
    once::component(move || {
        let c = use_chatcn();
        let MessageErrorProps {
            kind,
            title,
            description,
            details,
            retry_at,
            on_retry,
            on_switch_model,
            on_new_chat,
            on_edit,
        } = props;
        let (head, body) = kind.copy();
        let head = title.unwrap_or_else(|| head.to_owned());
        let body = description.unwrap_or_else(|| body.to_owned());
        // The countdown: the seconds left, ticking once a second while there are any.
        let countdown = Countdown::new();
        if let Some(at) = retry_at {
            let first = at.clone();
            countdown.to(gui::untrack(|| crate::read(&first)));
            let _watch = gui::watch(move || crate::read(&at), move |at, _| countdown.to(*at));
        }
        let left = countdown.left;
        let waiting = move || left.get() > 0;
        let open = Signal::new(false);
        let rate = kind == MessageErrorKind::RateLimit;
        let offers_retry = matches!(
            kind,
            MessageErrorKind::Network | MessageErrorKind::RateLimit | MessageErrorKind::Generic
        ) && on_retry.is_some();
        let offers_switch = matches!(
            kind,
            MessageErrorKind::RateLimit | MessageErrorKind::Context | MessageErrorKind::Generic
        ) && on_switch_model.is_some();
        let offers_new = kind == MessageErrorKind::Context && on_new_chat.is_some();
        let offers_edit = kind == MessageErrorKind::Filtered && on_edit.is_some();
        let has_details = details.is_some();
        let details_text = details.unwrap_or_default();
        let retry_label = move || {
            if rate && waiting() {
                format!("Retry in {} s", left.get())
            } else {
                "Retry".to_owned()
            }
        };
        let retry_waiting = waiting;
        div()
            .named("message-error")
            .role(Role::Alert)
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .gap(12.0)
            .width(pct(100.0))
            .max_width(560.0)
            .padding(16.0)
            .radius(move || c.get().radius.lg)
            .border(1.0)
            .border_color(move || c.get().border)
            .child(
                div()
                    .display(Display::Flex)
                    .gap(12.0)
                    .child(
                        div()
                            .named("message-error-icon")
                            .margin_top(2.0)
                            .size(16.0)
                            .flex_shrink(0.0)
                            .icon_size(16.0)
                            .text_color(move || c.get().status.red.fg)
                            .child(icon(kind.icon())),
                    )
                    .child(
                        div()
                            .display(Display::Flex)
                            .flex_direction(FlexDirection::Column)
                            .gap(2.0)
                            .min_width(0.0)
                            .flex_grow(1.0)
                            .text_size(14.0)
                            .line_height(LineHeight::Px(20.0))
                            .child(
                                text(head)
                                    .named("message-error-title")
                                    .font_weight(500)
                                    .text_color(move || c.get().fg),
                            )
                            .child(
                                text_bound(move || {
                                    if rate && waiting() {
                                        format!("{body} You can send again in {} s.", left.get())
                                    } else {
                                        body.clone()
                                    }
                                })
                                .named("message-error-description")
                                .tabular_nums(true)
                                .text_color(move || c.get().fg_muted),
                            ),
                    ),
            )
            .child(
                div()
                    .display(Display::Flex)
                    .flex_wrap(true)
                    .align_items(Align::Center)
                    .gap(6.0)
                    .padding_left(28.0)
                    .when(offers_retry, |d| {
                        let on_retry = on_retry.clone();
                        d.child(
                            button(ButtonVariant::Outline, ButtonSize::Sm)
                                .named("message-error-retry")
                                .icon_start(icon(Icon::RotateCcw))
                                .child(text_bound(retry_label).tabular_nums(true))
                                .into_div()
                                .unavailable(retry_waiting)
                                .opacity(move || if retry_waiting() { 0.5 } else { 1.0 })
                                .on_click(move |_| call(on_retry.as_ref(), ())),
                        )
                    })
                    .when(offers_new, |d| {
                        let f = on_new_chat.clone();
                        d.child(
                            button(ButtonVariant::Outline, ButtonSize::Sm)
                                .named("message-error-new-chat")
                                .icon_start(icon(Icon::Plus))
                                .child("Start new chat")
                                .on_click(move |_| call(f.as_ref(), ())),
                        )
                    })
                    .when(offers_edit, |d| {
                        let f = on_edit.clone();
                        d.child(
                            button(ButtonVariant::Outline, ButtonSize::Sm)
                                .named("message-error-edit")
                                .icon_start(icon(Icon::Pencil))
                                .child("Edit message")
                                .on_click(move |_| call(f.as_ref(), ())),
                        )
                    })
                    .when(offers_switch, |d| {
                        let f = on_switch_model.clone();
                        d.child(
                            button(ButtonVariant::Ghost, ButtonSize::Sm)
                                .named("message-error-switch")
                                .child("Switch model")
                                .on_click(move |_| call(f.as_ref(), ())),
                        )
                    })
                    .when(has_details, |d| {
                        d.child(
                            button(ButtonVariant::Ghost, ButtonSize::Sm)
                                .named("message-error-details-toggle")
                                .aria_expanded(move || Some(open.get()))
                                .text_color(move || c.get().fg_subtle)
                                .child("Details")
                                .icon_end(
                                    icon(Icon::ChevronDown)
                                        .rotate(move || if open.get() { 180.0 } else { 0.0 })
                                        .transition(Properties::TRANSFORM)
                                        .duration_ms(motion::DISCLOSE * 1000.0),
                                )
                                .on_click(move |_| open.update(|o| *o = !*o)),
                        )
                    }),
            )
            .child(show(
                move || open.get(),
                move || {
                    div()
                        .named("message-error-details")
                        .margin_left(28.0)
                        .padding(10.0)
                        .radius(move || c.get().radius.md)
                        .background(move || c.get().inset)
                        .font_family(move || c.mono())
                        .text_size(12.0)
                        .text_color(move || c.get().fg_muted)
                        .child(text(details_text.clone()))
                },
            ))
    })
}
