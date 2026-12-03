//! Streaming text: plain text arriving token by token (a summary, a title, a transcript), with whitespace and
//! line breaks kept, the square caret while more may come, an optional cadence that turns bursts into a steady
//! flow, and one polite announcement of the finished text.
//!
//! Each line is a row of its own that keeps its node for its whole life: a token changes the last line's text
//! alone, so a long answer costs the same per token as a short one.

use std::time::Duration;

use gui::clock::{self, TimerId};
use gui::component::{once, show};
use gui::prelude::*;
use gui::value::Value;
use gui::{ComponentElement, Div, Live, Role, Scope, Signal, div, text_bound};

use crate::content::rows::Rows;
use crate::motion;
use crate::theme::{ChatcnHandle, use_chatcn};

/// The cadence buffer: tokens are released at `chars_per_second`, faster while the backlog would put the text
/// more than `max_lag` behind what arrived.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct Cadence {
    /// The steady pace, characters a second.
    pub chars_per_second: u32,
    /// How far behind the arrived text it may fall.
    pub max_lag: Duration,
}

impl Default for Cadence {
    fn default() -> Self {
        Self {
            chars_per_second: 90,
            max_lag: Duration::from_millis(240),
        }
    }
}

impl Cadence {
    setters!(chars_per_second: u32, max_lag: Duration);
}

/// What streaming text shows.
#[derive(Clone)]
#[non_exhaustive]
pub struct StreamingTextProps {
    /// The text so far.
    pub text: Value<String>,
    /// More may arrive.
    pub streaming: Value<bool>,
    /// Smooth the flow; off when `None` and under reduced motion.
    pub cadence: Value<Option<Cadence>>,
    /// The square caret while streaming; on by default.
    pub caret: Value<bool>,
    /// One polite announcement of the finished text; on by default.
    pub announce: Value<bool>,
    /// Shown before the first token ("Thinking").
    pub placeholder: Value<Option<String>>,
}

impl Default for StreamingTextProps {
    fn default() -> Self {
        Self {
            text: Value::Fixed(String::new()),
            streaming: Value::Fixed(false),
            cadence: Value::Fixed(None),
            caret: Value::Fixed(true),
            announce: Value::Fixed(true),
            placeholder: Value::Fixed(None),
        }
    }
}

impl StreamingTextProps {
    value_setters!(
        /// Set [`text`](Self::text): a value or a closure.
        text: String,
        /// Set [`streaming`](Self::streaming): a value or a closure.
        streaming: bool,
        /// Set [`cadence`](Self::cadence): a value or a closure.
        cadence: Option<Cadence>,
        /// Set [`caret`](Self::caret): a value or a closure.
        caret: bool,
        /// Set [`announce`](Self::announce): a value or a closure.
        announce: bool,
        /// Set [`placeholder`](Self::placeholder): a value or a closure.
        placeholder: Option<String>,
    );
}

/// Streaming text: an instance that keeps its pace and its caret's wait.
#[must_use]
pub fn streaming_text(props: StreamingTextProps) -> ComponentElement {
    once::component(move || {
        let c = use_chatcn();
        let StreamingTextProps {
            text,
            streaming,
            cadence,
            caret: caret_prop,
            announce,
            placeholder,
        } = props;
        let streaming_now = streaming;
        let is_streaming = move || crate::read(&streaming_now);
        let shown = use_cadence(
            {
                let text = text.clone();
                move || crate::read(&text)
            },
            is_streaming.clone(),
            move || crate::read(&cadence),
        );
        let lines = Rows::new(move || shown.with(|t| t.split('\n').map(str::to_owned).collect::<Vec<_>>()));
        let waiting = use_waiting(move || shown.with(String::len));
        let caret_on = {
            let is_streaming = is_streaming.clone();
            move || is_streaming() && crate::read(&caret_prop)
        };
        let empty = move || shown.with(String::is_empty);
        let finished = {
            let is_streaming = is_streaming;
            move || (!is_streaming() && crate::read(&announce)).then(|| crate::read(&text))
        };
        div()
            .named("streaming-text")
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .text_size(15.0)
            .line_height(LineHeight::Px(24.0))
            .text_color(move || c.get().fg)
            .child(show(
                {
                    let placeholder = placeholder.clone();
                    move || empty() && crate::read(&placeholder).is_some()
                },
                {
                    move || {
                        let placeholder = placeholder.clone();
                        text_bound(move || crate::read(&placeholder).unwrap_or_default())
                            .named("streaming-text-placeholder")
                            .text_color(move || c.get().fg_muted)
                    }
                },
            ))
            .child(lines.view(move |i, line| {
                let caret_on = caret_on.clone();
                line_row(line).child(show(
                    move || caret_on() && i.saturating_add(1) == lines.len(),
                    move || caret(c, waiting),
                ))
            }))
            .child(announcer("streaming-text-announce", finished))
    })
}

/// One line: its text, then whatever follows it on the same line (the caret).
pub(crate) fn line_row(line: Signal<String>) -> Div {
    div()
        .named("streaming-text-line")
        .display(Display::Flex)
        .flex_wrap(true)
        .align_items(Align::End)
        .min_height(24.0)
        .child(
            text_bound(move || line.with(|l| if l.is_empty() { " ".to_owned() } else { l.clone() }))
                .min_width(0.0)
                .flex_shrink(1.0),
        )
}

/// The square caret: solid while tokens flow, blinking once `waiting` (600 ms without one), still under reduced
/// motion. Decorative: hidden from the reader.
pub(crate) fn caret(c: ChatcnHandle, waiting: Signal<bool>) -> Div {
    div()
        .named("caret")
        .aria_hidden(true)
        .size(8.0)
        .margin_left(3.0)
        .margin_bottom(7.0)
        .flex_shrink(0.0)
        .radius(1.0)
        .child(show(
            move || waiting.get() && !motion::reduced(),
            move || {
                div()
                    .named("caret-blink")
                    .size(8.0)
                    .radius(1.0)
                    .background(move || c.get().fg)
                    .animation(motion::blink())
            },
        ))
        .background(move || (!(waiting.get() && !motion::reduced())).then(|| c.get().fg))
}

/// A polite live region, out of sight, saying `words` once they are given (a finished answer).
pub(crate) fn announcer(name: &'static str, words: impl Fn() -> Option<String> + 'static) -> Div {
    div()
        .named(name)
        .role(Role::Status)
        .aria_live(Live::Polite)
        .aria_label(words)
        .position(Position::Absolute)
        .size(1.0)
        .overflow(Overflow::Hidden)
        .opacity(0.0)
}

/// How long the caret waits for a token before it blinks.
pub const CARET_WAIT: Duration = Duration::from_millis(600);

/// Whether `size` has not changed for [`CARET_WAIT`] (tracked); made in setup, its timer owned by the instance.
pub(crate) fn use_waiting(size: impl Fn() -> usize + 'static) -> Signal<bool> {
    let scope = Scope::new();
    let waiting = scope.run(|| Signal::new(false));
    let pending: Signal<Option<TimerId>> = scope.run(|| Signal::new(None));
    let restart = move || {
        if !scope.is_alive() {
            return;
        }
        if let Some(t) = pending.get_untracked() {
            clock::cancel(t);
        }
        waiting.set(false);
        pending.set(Some(scope.run(|| clock::after(CARET_WAIT, move || waiting.set(true)))));
    };
    restart();
    let _watch = gui::watch(size, move |_, _| restart());
    waiting
}

/// The pace a cadence ticks at.
const TICK: Duration = Duration::from_millis(50);

#[derive(Clone, Copy)]
struct Pace {
    latest: Signal<String>,
    revealed: Signal<usize>,
    cadence: Signal<Option<Cadence>>,
    streaming: Signal<bool>,
    pending: Signal<Option<TimerId>>,
    /// The length the text reached and when, not yet shown: at most one per token not yet revealed.
    arrivals: Signal<Vec<(usize, u64)>>,
    scope: Scope,
}

/// The byte length of the longest common prefix of `a` and `b`, on a char boundary.
fn common_prefix(a: &str, b: &str) -> usize {
    a.char_indices()
        .zip(b.chars())
        .find(|((_, x), y)| x != y)
        .map_or_else(|| a.len().min(b.len()), |((i, _), _)| i)
}

/// The text `text` gives, paced by `cadence` (tracked): all of it when the cadence is off or motion is reduced,
/// else a prefix ending at a word's end that catches up at the cadence's pace.
pub(crate) fn use_cadence(
    text: impl Fn() -> String + 'static,
    streaming: impl Fn() -> bool + 'static,
    cadence: impl Fn() -> Option<Cadence> + 'static,
) -> gui::Computed<String> {
    let scope = Scope::new();
    let first = gui::untrack(&text);
    // Text present at mount arrived at mount: the lag bound holds for it as for every later token.
    let arrived = if first.is_empty() {
        Vec::new()
    } else {
        vec![(first.len(), clock::current_nanos())]
    };
    let p = scope.run(|| Pace {
        latest: Signal::new(first),
        revealed: Signal::new(0),
        cadence: Signal::new(None),
        streaming: Signal::new(gui::untrack(&streaming)),
        pending: Signal::new(None),
        arrivals: Signal::new(arrived),
        scope,
    });
    let on = move |c: Option<Cadence>| c.filter(|_| !motion::reduced());
    p.cadence.set(gui::untrack(|| on(cadence())));
    let _cadence = gui::watch(
        move || on(cadence()),
        move |c, _| {
            p.cadence.set(*c);
            schedule(p);
        },
    );
    let _streaming = gui::watch(streaming, move |s, _| {
        p.streaming.set(*s);
        schedule(p);
    });
    let _text = gui::watch(text, move |t, _| {
        // A text that no longer extends what was shown (a regenerated answer) shows from where they agree.
        let kept = p.latest.with_untracked(|old| {
            let shown = old
                .get(..floor_char(old, p.revealed.get_untracked()))
                .unwrap_or_default();
            if t.starts_with(shown) {
                shown.len()
            } else {
                common_prefix(shown, t)
            }
        });
        p.revealed.set(kept);
        p.latest.set(t.clone());
        if t.len() > kept {
            p.arrivals.update(|a| {
                a.retain(|(len, _)| *len <= t.len());
                a.push((t.len(), clock::current_nanos()));
            });
        }
        schedule(p);
    });
    if p.cadence.get_untracked().is_none() {
        p.revealed.set(p.latest.with_untracked(String::len));
    }
    schedule(p);
    gui::Computed::new(move || {
        p.latest.with(|t| {
            if p.cadence.get().is_none() {
                return t.clone();
            }
            let end = floor_char(t, p.revealed.get());
            t.get(..end).unwrap_or_default().to_owned()
        })
    })
}

fn schedule(p: Pace) {
    if !p.scope.is_alive() || p.pending.get_untracked().is_some() {
        return;
    }
    let len = p.latest.with_untracked(String::len);
    if p.cadence.get_untracked().is_none() {
        p.revealed.set(len);
        return;
    }
    if p.revealed.get_untracked() >= len {
        p.revealed.set(len);
        return;
    }
    let timer = p.scope.run(|| {
        clock::after(TICK, move || {
            p.pending.set(None);
            step(p);
            schedule(p);
        })
    });
    p.pending.set(Some(timer));
}

/// One tick: reveal at the cadence's pace, faster with the backlog (and the backlog within `max_lag` once the
/// stream has ended), ending at a word's end.
fn step(p: Pace) {
    let Some(cadence) = p.cadence.get_untracked() else {
        return;
    };
    let revealed = p.revealed.get_untracked();
    // Once the stream has ended the rest drains within a short lag, so the answer does not trail its end.
    let lag = if p.streaming.get_untracked() {
        cadence.max_lag
    } else {
        cadence.max_lag.min(DRAIN)
    };
    let now = clock::current_nanos();
    let lag = u64::try_from(lag.saturating_sub(TICK).as_nanos()).unwrap_or(u64::MAX);
    // What arrived `lag` ago (less a tick) must show by now.
    let due = p.arrivals.with_untracked(|a| {
        a.iter()
            .filter(|(_, at)| at.saturating_add(lag) <= now)
            .map(|(len, _)| *len)
            .max()
            .unwrap_or(0)
    });
    let next = p.latest.with_untracked(|t| {
        let start = floor_char(t, revealed);
        let steady = u128::from(cadence.chars_per_second).saturating_mul(TICK.as_millis()) / 1000;
        let chars = usize::try_from(steady).unwrap_or(usize::MAX).max(1);
        let rest = t.get(start..).unwrap_or_default();
        let to = rest
            .char_indices()
            .nth(chars)
            .map_or(t.len(), |(i, _)| start.saturating_add(i));
        word_end(t, to.max(due))
    });
    p.revealed.set(next);
    p.arrivals.update(|a| a.retain(|(len, _)| *len > next));
}

/// How fast the rest drains once the stream has ended.
const DRAIN: Duration = Duration::from_millis(150);

/// The largest char boundary of `t` at or below `i`.
pub(crate) fn floor_char(t: &str, i: usize) -> usize {
    let mut i = i.min(t.len());
    while i > 0 && !t.is_char_boundary(i) {
        i = i.saturating_sub(1);
    }
    i
}

/// The end of the word `i` falls in: the next whitespace at or after it, or the text's end.
fn word_end(t: &str, i: usize) -> usize {
    let i = floor_char(t, i);
    t.get(i..)
        .and_then(|rest| rest.find(char::is_whitespace))
        .map_or(t.len(), |j| i.saturating_add(j))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_reveal_ends_at_a_words_end() {
        assert_eq!(word_end("hello brave world", 2), 5);
        assert_eq!(word_end("hello brave world", 5), 5);
        assert_eq!(word_end("hello brave world", 13), 17);
        assert_eq!(floor_char("héllo", 2), 1);
    }
}
