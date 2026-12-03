//! Token estimate (Pro): a live token and cost line under the composer that never jitters. It names the model, then
//! this message's tokens, the input cost of sending it with everything already in the window, and a context ring
//! (the planning category's `context_meter`, this message and the reply reserve as segments of their own).
//!
//! Each number sits in a slot as wide as its widest value, aligned to the end, so nothing beside it moves; between
//! values it glides for 160 ms on an ease out cubic (shown directly under reduced motion). Near the limit the start
//! of the row turns amber and says how much room is left; over it, red, by how much and what to do. Crossing into
//! near or over is said once in a polite live region; `on_status_change` hears every change of state, for example to
//! hold Send. The default estimate is about four characters a token; pass a tokenizer for exact counts.

use std::rc::Rc;
use std::time::Duration;

use gui::component::{dynamic_view, once};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Callback, Computed, Element, Icon, Signal, div, icon, text, text_bound};

use super::character_counter::{Estimate, estimate_tokens};
use super::files::call;
use super::picker_parts::announcer;
use crate::planning::{ContextMeterProps, ContextSegment, compact_tokens, context_meter, grouped_tokens};
use crate::theme::use_chatcn;

/// The glide between values, milliseconds.
const GLIDE_MS: u64 = 160;

/// The model the message goes to.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct TokenModel {
    /// Its name.
    pub name: String,
    /// Its context window, tokens.
    pub context_window: u64,
    /// US dollars per million input tokens; no price hides the cost.
    pub input_price: Option<f64>,
}

impl TokenModel {
    setters!(input_price: Option<f64>);

    /// Model `name` with a window of `context_window` tokens.
    #[must_use]
    pub fn new(name: impl Into<String>, context_window: u64) -> Self {
        Self {
            name: name.into(),
            context_window,
            input_price: None,
        }
    }
}

/// Where the message stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TokenStatus {
    /// Nothing typed or attached.
    Empty,
    /// Room to spare.
    Ok,
    /// Past `near_at` of the window.
    Near,
    /// Past the window.
    Over,
}

/// Every string, for translation.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct TokenEstimateLabels {
    /// After the count: tokens.
    pub tokens: String,
    /// After the room left near the limit.
    pub near: String,
    /// After "2 210 over the 128k limit.".
    pub over_hint: String,
    /// This message's segment in the ring.
    pub message: String,
    /// The reply reserve's segment in the ring.
    pub reserve: String,
}

impl Default for TokenEstimateLabels {
    fn default() -> Self {
        Self {
            tokens: "tokens".to_owned(),
            near: "left before older turns are summarized".to_owned(),
            over_hint: "Shorten the message or start a new chat.".to_owned(),
            message: "This message".to_owned(),
            reserve: "Reply reserve".to_owned(),
        }
    }
}

impl TokenEstimateLabels {
    setters!(tokens: String, near: String, over_hint: String, message: String, reserve: String);
}

/// What the estimate measures.
#[derive(Clone)]
#[non_exhaustive]
pub struct TokenEstimateProps {
    /// The draft (a value or a closure).
    pub text: Value<String>,
    /// The model.
    pub model: TokenModel,
    /// What is already in the window (a value or a closure).
    pub context: Value<Vec<ContextSegment>>,
    /// Tokens that go with this message, such as files (a value or a closure).
    pub attached: Value<u64>,
    /// Tokens kept free for the reply, counted against the limit.
    pub reserve: u64,
    /// The tokenizer; about four characters a token by default.
    pub estimate: Option<Estimate>,
    /// The fraction of the window that warns.
    pub near_at: f64,
    /// Hears every change of state.
    pub on_status_change: Option<Callback<TokenStatus>>,
    /// Every string.
    pub labels: TokenEstimateLabels,
}

impl Default for TokenEstimateProps {
    fn default() -> Self {
        Self {
            text: Value::Fixed(String::new()),
            model: TokenModel::new("Model", 128_000),
            context: Value::Fixed(Vec::new()),
            attached: Value::Fixed(0),
            reserve: 0,
            estimate: None,
            near_at: 0.85,
            on_status_change: None,
            labels: TokenEstimateLabels::default(),
        }
    }
}

impl TokenEstimateProps {
    setters!(model: TokenModel, reserve: u64, near_at: f64, labels: TokenEstimateLabels);

    /// Set [`text`](Self::text): a value or a closure.
    #[must_use]
    pub fn text<M>(mut self, text: impl IntoValue<String, M>) -> Self {
        self.text = text.into_value();
        self
    }

    /// Set [`context`](Self::context): a value or a closure.
    #[must_use]
    pub fn context<M>(mut self, context: impl IntoValue<Vec<ContextSegment>, M>) -> Self {
        self.context = context.into_value();
        self
    }

    /// Set [`attached`](Self::attached): a value or a closure.
    #[must_use]
    pub fn attached<M>(mut self, attached: impl IntoValue<u64, M>) -> Self {
        self.attached = attached.into_value();
        self
    }

    /// Set [`estimate`](Self::estimate).
    #[must_use]
    pub fn estimate(mut self, f: impl Fn(&str) -> usize + 'static) -> Self {
        self.estimate = Some(Rc::new(f));
        self
    }

    /// Set [`on_status_change`](Self::on_status_change).
    #[must_use]
    pub fn on_status_change(mut self, f: impl Fn(TokenStatus) + 'static) -> Self {
        self.on_status_change = Some(Callback::new(f));
        self
    }
}

/// Exact for counts a window holds.
fn float(n: u64) -> f64 {
    f64::from(u32::try_from(n).unwrap_or(u32::MAX))
}

/// A count that glides to `target` over [`GLIDE_MS`] on gui's clock, ease out cubic (at once under reduced motion).
fn glide(target: impl Fn() -> u64 + 'static) -> Signal<u64> {
    let shown = Signal::new(gui::untrack(&target));
    let run = Signal::new(0_u64);
    gui::watch(target, move |to, _| {
        let (from, to) = (shown.get_untracked(), *to);
        let generation = run.get_untracked().wrapping_add(1);
        run.set(generation);
        if crate::motion::reduced() || from == to {
            shown.set(to);
            return;
        }
        tick(shown, run, generation, from, to, gui::clock::current_time());
    });
    shown
}

/// One step of a glide; schedules the next until it lands or a newer glide starts.
fn tick(shown: Signal<u64>, run: Signal<u64>, generation: u64, from: u64, to: u64, start: Duration) {
    if !run.is_alive() || run.get_untracked() != generation {
        return;
    }
    let elapsed = u64::try_from(gui::clock::current_time().saturating_sub(start).as_millis()).unwrap_or(u64::MAX);
    // Thousandths of the way, eased out cubic: 1 - (1 - t)^3.
    let t = (elapsed.saturating_mul(1000) / GLIDE_MS).min(1000);
    let r = 1000_u64.saturating_sub(t);
    let eased = 1000_u64.saturating_sub(r.saturating_mul(r).saturating_mul(r) / 1_000_000);
    let (from, to) = (i128::from(from), i128::from(to));
    let now = from.saturating_add((to.saturating_sub(from)).saturating_mul(i128::from(eased)) / 1000);
    shown.set(u64::try_from(now.max(0)).unwrap_or(u64::MAX));
    if t < 1000 {
        let _ = gui::clock::after(Duration::from_millis(16), move || {
            tick(
                shown,
                run,
                generation,
                u64::try_from(from).unwrap_or(0),
                u64::try_from(to).unwrap_or(0),
                start,
            );
        });
    }
}

/// A token and cost line for the draft.
#[must_use]
pub fn token_estimate(props: TokenEstimateProps) -> Element {
    once::component(move || {
        let c = use_chatcn();
        let TokenEstimateProps {
            text: draft,
            model,
            context,
            attached,
            reserve,
            estimate,
            near_at,
            on_status_change,
            labels,
        } = props;
        let window = model.context_window;
        let message = Computed::new(move || {
            let t = crate::read(&draft);
            let n = match &estimate {
                Some(f) => f(&t),
                None => estimate_tokens(&t),
            };
            u64::try_from(n).unwrap_or(u64::MAX)
        });
        let attached = Computed::new(move || crate::read(&attached));
        let context = Computed::new(move || crate::read(&context));
        let before = Computed::new(move || context.with(|v| v.iter().map(|s| s.tokens).sum::<u64>()));
        let sending = Computed::new(move || message.get().saturating_add(attached.get()));
        let used = Computed::new(move || before.get().saturating_add(sending.get()).saturating_add(reserve));
        let status = Computed::new(move || {
            let u = used.get();
            if sending.get() == 0 {
                TokenStatus::Empty
            } else if u > window {
                TokenStatus::Over
            } else if float(u) >= float(window) * near_at {
                TokenStatus::Near
            } else {
                TokenStatus::Ok
            }
        });
        let hint = labels.over_hint.clone();
        let near_words = labels.near.clone();
        let warning = move || {
            let u = used.get();
            match status.get() {
                TokenStatus::Near => format!("{} {near_words}", compact_tokens(window.saturating_sub(u))),
                TokenStatus::Over => format!(
                    "{} over the {} limit. {hint}",
                    grouped_tokens(u.saturating_sub(window)),
                    compact_tokens(window)
                ),
                TokenStatus::Empty | TokenStatus::Ok => String::new(),
            }
        };
        let said = Signal::new(String::new());
        {
            let warning = warning.clone();
            let on_change = on_status_change.clone();
            call(on_change.as_ref(), gui::untrack(|| status.get()));
            gui::watch(
                move || status.get(),
                move |s, _| {
                    call(on_status_change.as_ref(), *s);
                    said.set(match s {
                        TokenStatus::Near | TokenStatus::Over => gui::untrack(&warning),
                        TokenStatus::Empty | TokenStatus::Ok => String::new(),
                    });
                },
            );
        }
        let count = glide(move || sending.get());
        let price = model.input_price;
        let total_cost = move || float(before.get().saturating_add(count.get())) * price.unwrap_or(0.0) / 1_000_000.0;
        // Each slot fits its widest value: the window's digits, grouped.
        let count_slot = 7.5 * f32::from(u16::try_from(grouped_tokens(window).chars().count()).unwrap_or(12));
        let tokens_word = labels.tokens.clone();
        let (seg_message, seg_reserve) = (labels.message.clone(), labels.reserve);
        let name = model.name.clone();
        let meter = context_meter(move || {
            let mut parts = context.get();
            parts.push(ContextSegment::new(seg_message.clone(), sending.get()));
            if reserve > 0 {
                parts.push(ContextSegment::new(seg_reserve.clone(), reserve));
            }
            ContextMeterProps::new(window, parts)
                .used(Some(used.get().min(window)))
                .warn_at(0.85)
                .show_label(false)
                .model(Some(model.name.clone()))
        });
        let lead = div()
            .named("token-estimate-lead")
            .display(Display::Flex)
            .align_items(Align::Center)
            .gap(6.0)
            .min_width(0.0)
            .flex_shrink(1.0)
            .icon_size(14.0)
            .child(dynamic_view(
                move || status.get(),
                move |s| {
                    let warning = warning.clone();
                    match s {
                        TokenStatus::Near | TokenStatus::Over => {
                            let over = *s == TokenStatus::Over;
                            div()
                                .named("token-estimate-warning")
                                .display(Display::Flex)
                                .align_items(Align::Center)
                                .gap(6.0)
                                .min_width(0.0)
                                .text_color(move || {
                                    let t = c.get();
                                    if over { t.status.red.fg } else { t.status.amber.fg }
                                })
                                .child(
                                    icon(if over { Icon::CircleAlert } else { Icon::TriangleAlert }).aria_hidden(true),
                                )
                                .child(text_bound(warning).truncate(true))
                                .into_element()
                        }
                        TokenStatus::Empty | TokenStatus::Ok => text(name.clone())
                            .named("token-estimate-model")
                            .truncate(true)
                            .into_element(),
                    }
                },
            ));
        let figures = div()
            .display(Display::Flex)
            .align_items(Align::Center)
            .gap(6.0)
            .flex_shrink(0.0)
            .child(
                div()
                    .named("token-estimate-count")
                    .display(Display::Flex)
                    .gap(4.0)
                    .child(
                        text_bound(move || grouped_tokens(count.get()))
                            .named("token-estimate-count-value")
                            .tabular_nums(true)
                            .min_width(count_slot)
                            .text_align(TextAlign::End),
                    )
                    .child(text(tokens_word)),
            )
            .when(price.is_some(), |d| {
                let p = price.unwrap_or(0.0);
                d.child(text("\u{b7}").aria_hidden(true).text_color(move || c.get().fg_faint))
                    .child(
                        text_bound(move || format!("${:.4}", total_cost()))
                            .named("token-estimate-cost")
                            .tabular_nums(true)
                            .min_width(56.0)
                            .text_align(TextAlign::End)
                            .aria_description(format!("Input cost to send, at ${p} per million tokens")),
                    )
            })
            .child(meter);
        div()
            .named("token-estimate")
            .position(Position::Relative)
            .display(Display::Flex)
            .align_items(Align::Center)
            .justify_content(Justify::Between)
            .gap(12.0)
            .min_width(0.0)
            .text_size(12.0)
            .text_color(move || c.get().fg_subtle)
            .child(lead)
            .child(figures)
            .child(announcer("token-estimate-said", move || said.get()))
    })
    .into_element()
}
