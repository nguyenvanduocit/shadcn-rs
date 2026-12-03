//! Character counter: the composer's character or token budget, with a soft limit (90% of the hard one by default)
//! where it turns amber and the hard limit past which it turns red and says by how much. As text ("1,204 / 4,000")
//! or as a ring that shows its number only near the limit. Counted by grapheme, so an emoji or an accented letter
//! counts once; in token mode about four characters make a token, or the caller's tokenizer decides.
//!
//! A reader hears it only when it crosses a threshold ("28 characters left", then "17 characters over the limit,
//! shorten the message to send it"), never per keystroke. Numbers are tabular so the width never jitters. Colour
//! changes over 150 ms; the ring fills linearly (snapped under reduced motion).

use std::rc::Rc;

use gui::component::{dynamic_view, once};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Computed, Element, Signal, div, text_bound};

use super::picker_parts::announcer;
use super::pie::pie;
use crate::motion;
use crate::theme::{ChatcnTokens, use_chatcn};

/// What is counted.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum CounterMode {
    /// Characters, by grapheme.
    #[default]
    Characters,
    /// Tokens, estimated.
    Tokens,
}

/// How it shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum CounterVariant {
    /// "1,204 / 4,000".
    #[default]
    Text,
    /// A ring, with the number only near the limit.
    Ring,
}

/// Where a count stands against its limits.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CounterState {
    /// Under the soft limit.
    Ok,
    /// At or past the soft limit, within the hard one.
    Near,
    /// Past the hard limit.
    Over,
}

/// Where `count` stands against `limit`, warning from `soft` (90% of `limit` when `None`).
#[must_use]
pub fn counter_state(count: usize, limit: usize, soft: Option<usize>) -> CounterState {
    let soft = soft.unwrap_or_else(|| limit.saturating_mul(9) / 10);
    if count > limit {
        CounterState::Over
    } else if count >= soft {
        CounterState::Near
    } else {
        CounterState::Ok
    }
}

/// About four characters a token: a fast estimate.
#[must_use]
pub fn estimate_tokens(text: &str) -> usize {
    text.chars().count().div_ceil(4)
}

/// The characters of `text` as a reader sees them (graphemes).
#[must_use]
pub fn grapheme_count(text: &str) -> usize {
    ::primitives::pin_input::graphemes(text, ::primitives::pin_input::PinKind::Text).len()
}

/// `n` with thousands separated: 4,000.
#[must_use]
pub(crate) fn thousands(n: usize) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, ch) in digits.chars().enumerate() {
        if i > 0 && digits.len().saturating_sub(i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(ch);
    }
    out
}

/// A tokenizer: text to tokens.
pub type Estimate = Rc<dyn Fn(&str) -> usize>;

/// What the counter counts and shows.
#[derive(Clone)]
#[non_exhaustive]
pub struct CharacterCounterProps {
    /// The text counted (a value or a closure).
    pub value: Value<String>,
    /// The caller's own count, which wins over `value` (a value or a closure).
    pub count: Value<Option<usize>>,
    /// The hard limit.
    pub limit: usize,
    /// Where the warning starts; 90% of `limit` when `None`.
    pub soft_limit: Option<usize>,
    /// Characters or tokens.
    pub mode: CounterMode,
    /// The caller's tokenizer for token mode.
    pub estimate: Option<Estimate>,
    /// Text or ring.
    pub variant: CounterVariant,
    /// Hidden while the count is under this.
    pub hide_below: usize,
}

impl Default for CharacterCounterProps {
    fn default() -> Self {
        Self {
            value: Value::Fixed(String::new()),
            count: Value::Fixed(None),
            limit: 4000,
            soft_limit: None,
            mode: CounterMode::default(),
            estimate: None,
            variant: CounterVariant::default(),
            hide_below: 0,
        }
    }
}

impl CharacterCounterProps {
    setters!(
        limit: usize,
        soft_limit: Option<usize>,
        mode: CounterMode,
        variant: CounterVariant,
        hide_below: usize,
    );

    /// Set [`value`](Self::value): a value or a closure.
    #[must_use]
    pub fn value<M>(mut self, value: impl IntoValue<String, M>) -> Self {
        self.value = value.into_value();
        self
    }

    /// Set [`count`](Self::count): a value or a closure.
    #[must_use]
    pub fn count<M>(mut self, count: impl IntoValue<Option<usize>, M>) -> Self {
        self.count = count.into_value();
        self
    }

    /// Set [`estimate`](Self::estimate).
    #[must_use]
    pub fn estimate(mut self, f: impl Fn(&str) -> usize + 'static) -> Self {
        self.estimate = Some(Rc::new(f));
        self
    }
}

/// The colour of `state`.
fn tone(t: &ChatcnTokens, state: CounterState) -> gui::Color {
    match state {
        CounterState::Ok => t.fg_subtle,
        CounterState::Near => t.status.amber.fg,
        CounterState::Over => t.status.red.fg,
    }
}

/// A character or token counter.
#[must_use]
pub fn character_counter(props: CharacterCounterProps) -> Element {
    once::component(move || {
        let c = use_chatcn();
        let CharacterCounterProps {
            value,
            count,
            limit,
            soft_limit,
            mode,
            estimate,
            variant,
            hide_below,
        } = props;
        let n = Computed::new(move || {
            crate::read(&count).unwrap_or_else(|| {
                let text = crate::read(&value);
                match (mode, &estimate) {
                    (CounterMode::Characters, _) => grapheme_count(&text),
                    (CounterMode::Tokens, Some(f)) => f(&text),
                    (CounterMode::Tokens, None) => estimate_tokens(&text),
                }
            })
        });
        let state = Computed::new(move || counter_state(n.get(), limit, soft_limit));
        let unit = match mode {
            CounterMode::Characters => "characters",
            CounterMode::Tokens => "tokens",
        };
        // Said once per crossing.
        let said = Signal::new(String::new());
        gui::watch(
            move || state.get(),
            move |s, _| {
                let n = gui::untrack(|| n.get());
                said.set(match s {
                    CounterState::Ok => String::new(),
                    CounterState::Near => format!("{} {unit} left", thousands(limit.saturating_sub(n))),
                    CounterState::Over => format!(
                        "{} {unit} over the limit, shorten the message to send it",
                        thousands(n.saturating_sub(limit))
                    ),
                });
            },
        );
        let hidden = move || n.get() < hide_below;
        let colour = move || tone(&c.get(), state.get());
        let words = move || match state.get() {
            CounterState::Over => format!("{} over", thousands(n.get().saturating_sub(limit))),
            _ => format!("{} / {}", thousands(n.get()), thousands(limit)),
        };
        let shown = match variant {
            CounterVariant::Text => text_bound(words)
                .named("character-counter-text")
                .text_size(12.0)
                .tabular_nums(true)
                .text_color(colour)
                .transition(Properties::COLORS)
                .duration_ms(motion::FAST * 1000.0)
                .into_element(),
            CounterVariant::Ring => {
                let fraction = move || {
                    let total = f32::from(u16::try_from(limit.max(1)).unwrap_or(u16::MAX));
                    let used = f32::from(u16::try_from(n.get()).unwrap_or(u16::MAX));
                    (used / total).clamp(0.0, 1.0)
                };
                div()
                    .display(Display::Flex)
                    .align_items(Align::Center)
                    .gap(6.0)
                    .child(dynamic_view(
                        move || state.get() != CounterState::Ok,
                        move |near| {
                            if !*near {
                                return Element::Empty;
                            }
                            text_bound(move || match state.get() {
                                CounterState::Over => format!("-{}", thousands(n.get().saturating_sub(limit))),
                                _ => thousands(limit.saturating_sub(n.get())),
                            })
                            .named("character-counter-text")
                            .text_size(12.0)
                            .tabular_nums(true)
                            .text_color(colour)
                            .animation(motion::fade_in(motion::FAST))
                            .into_element()
                        },
                    ))
                    .child(pie(c, 16.0, fraction, colour).named("character-counter-ring"))
                    .into_element()
            }
        };
        div()
            .named("character-counter")
            .aria_hidden(false)
            .display(move || if hidden() { Display::None } else { Display::Flex })
            .align_items(Align::Center)
            .flex_shrink(0.0)
            .child(shown)
            .child(announcer("character-counter-said", move || said.get()))
    })
    .into_element()
}
