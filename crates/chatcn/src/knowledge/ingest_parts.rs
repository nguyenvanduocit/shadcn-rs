//! Chrome the ingestion and corpus elements share: rows, quiet words, a status word with its glyph, a progress bar
//! that moves by a transform, and the relative times and sizes they print.

use std::time::Duration;

use gui::prelude::*;
use gui::{Calc, Color, Div, Icon, Role, ValueRange, div, icon, text_bound};

use crate::motion;
use crate::theme::{ChatcnHandle, ChatcnTokens};

/// A tone a status takes; every tone is also said in words and a glyph.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub(crate) enum Tone {
    /// No judgement: the ink.
    #[default]
    Plain,
    /// Quiet: muted ink.
    Muted,
    /// Done: green.
    Good,
    /// Waiting or stale: amber.
    Warn,
    /// Failed: red.
    Bad,
    /// Running: blue.
    Busy,
}

/// The colour of `tone`.
pub(crate) fn tone_color(t: &ChatcnTokens, tone: Tone) -> Color {
    match tone {
        Tone::Plain => t.fg,
        Tone::Muted => t.fg_muted,
        Tone::Good => t.status.green.fg,
        Tone::Warn => t.status.amber.fg,
        Tone::Bad => t.status.red.fg,
        Tone::Busy => t.status.blue.fg,
    }
}

/// A row of children with `gap`, centred across.
pub(crate) fn row(gap: f32) -> Div {
    div()
        .display(Display::Flex)
        .align_items(Align::Center)
        .gap(gap)
        .min_width(0.0)
}

/// A column of children with `gap`.
pub(crate) fn col(gap: f32) -> Div {
    div()
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(gap)
        .min_width(0.0)
}

/// Quiet 12 px words.
pub(crate) fn quiet(c: ChatcnHandle, words: impl Fn() -> String + 'static) -> gui::Text {
    text_bound(words).text_size(12.0).text_color(move || c.get().fg_muted)
}

/// The card every element sits in: a surface with a hairline and the large radius.
pub(crate) fn panel(c: ChatcnHandle, name: &'static str) -> Div {
    div()
        .named(name)
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .min_width(0.0)
        .radius(move || c.get().radius.lg)
        .border(1.0)
        .border_color(move || c.get().border)
        .background(move || c.get().surface)
        .text_color(move || c.get().fg)
        .text_size(13.0)
        .overflow(Overflow::Hidden)
}

/// A glyph `size` px square, hidden from the reader.
pub(crate) fn glyph(g: Icon, size: f32) -> Div {
    div()
        .aria_hidden(true)
        .flex_shrink(0.0)
        .display(Display::Flex)
        .align_items(Align::Center)
        .justify_content(Justify::Center)
        .size(size)
        .icon_size(size)
        .child(icon(g))
}

/// A status as a word after its glyph, both in `tone`, 12 px. The glyph is a `dynamic_view` keyed on the glyph
/// alone, so a word that changes is a binding and only a new glyph swaps (with a short fade).
pub(crate) fn status_word(
    c: ChatcnHandle,
    name: &'static str,
    look: impl Fn() -> (Icon, Tone) + Copy + 'static,
    words: impl Fn() -> String + 'static,
) -> Div {
    row(6.0)
        .named(name)
        .flex_shrink(0.0)
        .text_size(12.0)
        .font_weight(500)
        .text_color(move || tone_color(&c.get(), look().1))
        .child(gui::component::dynamic_view(
            move || look().0,
            move |g: &Icon| {
                let mark = glyph(*g, 14.0);
                if motion::reduced() {
                    mark
                } else {
                    mark.animation(motion::fade_in(motion::FAST))
                }
            },
        ))
        .child(text_bound(words))
}

/// A thin progress bar named `name`, a progressbar named by `label`, whose fill moves by a transform over
/// `ms` (linear), never by width. `value` gives `(done, total)`; the reader hears both.
pub(crate) fn bar(
    c: ChatcnHandle,
    name: &'static str,
    label: impl Fn() -> String + 'static,
    value: impl Fn() -> (f64, f64) + Copy + 'static,
    ms: f32,
    tone: impl Fn() -> Tone + 'static,
) -> Div {
    let fraction = move || {
        let (done, total) = value();
        if total > 0.0 && done.is_finite() {
            narrow((done / total).clamp(0.0, 1.0))
        } else {
            0.0
        }
    };
    let fill = div()
        .named("ingest-bar-fill")
        .width(pct(100.0))
        .height(pct(100.0))
        .radius(999.0)
        .background(move || match tone() {
            Tone::Plain | Tone::Busy => c.get().accent,
            other => tone_color(&c.get(), other),
        })
        .translate_x(move || Calc::fraction(fraction() - 1.0));
    let fill = if motion::reduced() {
        fill
    } else {
        fill.transition(Properties::TRANSFORM)
            .duration_ms(ms)
            .ease(Easing::Linear)
    };
    div()
        .named(name)
        .role(Role::ProgressIndicator)
        .aria_label(move || Some(label()))
        .aria_value_range(move || {
            let (done, total) = value();
            ValueRange::default()
                .min(0.0)
                .max(total.max(0.0))
                .now(Some(done.clamp(0.0, total.max(0.0))))
        })
        .height(4.0)
        .width(pct(100.0))
        .radius(999.0)
        .overflow(Overflow::Hidden)
        .background(move || c.get().fill)
        .child(fill)
}

pub(crate) use crate::data::parts::px32 as narrow;

/// `n` as an `f64`, exact up to 2^53.
pub(crate) fn wide(n: u64) -> f64 {
    let lo = u32::try_from(n & 0xFFFF_FFFF).unwrap_or(0);
    let hi = u32::try_from(n >> 32).unwrap_or(0);
    f64::from(hi) * 4_294_967_296.0 + f64::from(lo)
}

/// `n` as an `f64`.
pub(crate) fn widen(n: usize) -> f64 {
    wide(u64::try_from(n).unwrap_or(u64::MAX))
}

/// A finite figure rounded to a whole count (0 for what is not finite or below 0, saturating).
#[expect(
    clippy::as_conversions,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "rounded, finite and non-negative; the cast saturates"
)]
pub(crate) fn whole(x: f64) -> u64 {
    if x.is_finite() && x > 0.0 { x.round() as u64 } else { 0 }
}

/// A whole share, `part` of `whole`, in percent (0 to 100).
pub(crate) fn percent(part: f64, of: f64) -> u64 {
    if of <= 0.0 || !part.is_finite() {
        return 0;
    }
    whole((part / of * 100.0).clamp(0.0, 100.0))
}

/// How long before `now` `at` was, in the agents' words ("12 min ago", "3 d ago").
pub(crate) fn ago(now: Duration, at: Duration) -> String {
    crate::agents::format_ago(now.saturating_sub(at))
}

/// A count with grouped thousands (`12,840`).
pub(crate) fn count(n: u64) -> String {
    crate::agents::format_count(n)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shares_and_counts_print_as_the_elements_show_them() {
        assert_eq!(percent(1_872.0, 3_204.0), 58);
        assert_eq!(percent(5.0, 0.0), 0);
        assert_eq!(percent(9.0, 4.0), 100);
        assert_eq!(count(12_840), "12,840");
        assert_eq!(
            ago(Duration::from_secs(3_600), Duration::from_secs(2_880)),
            "12 min ago"
        );
        assert!((wide(u64::from(u32::MAX) + 5) - 4_294_967_300.0).abs() < 1.0);
    }
}
