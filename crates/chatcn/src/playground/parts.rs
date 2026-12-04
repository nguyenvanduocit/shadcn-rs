//! Pieces several Playground elements share: figures as a playground prints them (grouped digits, times, speeds,
//! money, percentages), and the letter mark (A, B, C…) that names a response or a provider.

use gui::prelude::*;
use gui::{Div, div, text_bound};

use crate::theme::ChatcnHandle;

/// The narrow no-break space digits group with (`4 812`).
pub const GROUP: char = '\u{202f}';

/// `n` with its thousands grouped by a narrow space: `4 812`, `128 000`.
#[must_use]
pub fn group_digits(n: u64) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, ch) in digits.chars().enumerate() {
        if i > 0 && digits.len().saturating_sub(i).is_multiple_of(3) {
            out.push(GROUP);
        }
        out.push(ch);
    }
    out
}

/// A finite non-negative number rounded to whole units, for printing.
fn whole(v: f64) -> u64 {
    if v.is_finite() && v > 0.0 {
        // A count shown to a reader: the float has already been rounded, and the cast saturates.
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            clippy::as_conversions,
            reason = "rounded, saturating"
        )]
        let n = v.round() as u64;
        n
    } else {
        0
    }
}

/// A fraction or a figure as a drawn length.
#[expect(
    clippy::cast_possible_truncation,
    clippy::as_conversions,
    reason = "a fraction or a figure narrowed to a drawn length"
)]
pub(crate) fn narrow(x: f64) -> f32 {
    x as f32
}

/// A count as a printed figure.
pub(crate) fn count(n: usize) -> u64 {
    u64::try_from(n).unwrap_or(u64::MAX)
}

/// A time in milliseconds as a short figure and its unit: `(412, ms)`, `(1.38, s)`, `(2 m 04, s)` reads as
/// `2:04` with unit `min`.
#[must_use]
pub fn time_parts(ms: f64) -> (String, &'static str) {
    if !ms.is_finite() || ms < 0.0 {
        return ("0".to_owned(), "ms");
    }
    if ms < 1_000.0 {
        return (group_digits(whole(ms)), "ms");
    }
    let s = ms / 1_000.0;
    if s < 10.0 {
        (format!("{s:.2}"), "s")
    } else if s < 60.0 {
        (format!("{s:.1}"), "s")
    } else {
        let total = whole(s);
        (format!("{}:{:02}", total / 60, total % 60), "min")
    }
}

/// A time in milliseconds as one string: `412 ms`, `2.52 s`.
#[must_use]
pub fn format_time(ms: f64) -> String {
    let (v, unit) = time_parts(ms);
    format!("{v}\u{a0}{unit}")
}

/// A speed in tokens per second, whole: `86`.
#[must_use]
pub fn format_speed(tps: f64) -> String {
    group_digits(whole(tps))
}

/// The symbol of a currency code and whether it follows the figure.
fn symbol(currency: &str) -> (String, bool) {
    match currency.to_ascii_uppercase().as_str() {
        "USD" => ("$".to_owned(), false),
        "EUR" => ("€".to_owned(), false),
        "GBP" => ("£".to_owned(), false),
        "JPY" => ("¥".to_owned(), false),
        other => (format!("\u{a0}{other}"), true),
    }
}

/// A cost as a playground prints it: two decimals from a unit up, two significant digits below one (`$0.017`,
/// `$0.50`, `$0.00042`), `$0` for nothing. `currency` is an ISO code (USD by default).
#[must_use]
pub fn format_cost(v: f64, currency: &str) -> String {
    let (sym, after) = symbol(currency);
    let a = if v.is_finite() { v.abs() } else { 0.0 };
    let n = if a == 0.0 {
        "0".to_owned()
    } else if a >= 1.0 {
        let s = format!("{a:.2}");
        match s.split_once('.') {
            Some((w, f)) => format!("{}.{f}", group_digits(w.parse().unwrap_or(0))),
            None => s,
        }
    } else {
        // Below a unit: two significant digits, and never fewer than two places.
        let mut places = 2_usize;
        let mut x = a * 100.0;
        while x < 10.0 && places < 12 {
            x *= 10.0;
            places = places.saturating_add(1);
        }
        format!("{a:.places$}")
    };
    let sign = if v < 0.0 && a > 0.0 { "-" } else { "" };
    if after {
        format!("{sign}{n}{sym}")
    } else {
        format!("{sign}{sym}{n}")
    }
}

/// A share from 0 to 1 as a whole percent: `60%`.
#[must_use]
pub fn format_percent(v: f64) -> String {
    format!("{}%", whole((v.clamp(0.0, 1.0)) * 100.0))
}

/// A letter mark for the `k`-th of several: A, B, C, D, …
#[must_use]
pub(crate) fn letter(k: usize) -> String {
    let n = u32::try_from(k % 26).unwrap_or(0);
    char::from_u32(u32::from('A').saturating_add(n)).map_or_else(String::new, String::from)
}

/// A small square mark holding `words`, inked when `on` (a winner, a rank).
pub(crate) fn mark(c: ChatcnHandle, words: impl Fn() -> String + 'static, on: impl Fn() -> bool + 'static) -> Div {
    let on = std::rc::Rc::new(on);
    let (on2, on3) = (on.clone(), on.clone());
    div()
        .size(20.0)
        .flex_shrink(0.0)
        .display(Display::Flex)
        .align_items(Align::Center)
        .justify_content(Justify::Center)
        .radius(move || c.get().radius.xs)
        .text_size(11.0)
        .font_weight(600)
        .tabular_nums(true)
        .border(1.0)
        .border_color(move || if on() { c.get().fg } else { c.get().border })
        .background(move || on2().then(|| c.get().fg))
        .text_color(move || if on3() { c.get().bg } else { c.get().fg_muted })
        .child(text_bound(words))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn figures_read_as_a_playground_prints_them() {
        assert_eq!(group_digits(4_812), "4\u{202f}812");
        assert_eq!(group_digits(128_000), "128\u{202f}000");
        assert_eq!(group_digits(999), "999");
        assert_eq!(format_time(412.0), "412\u{a0}ms");
        assert_eq!(format_time(2_520.0), "2.52\u{a0}s");
        assert_eq!(format_time(64_000.0), "1:04\u{a0}min");
        assert_eq!(format_cost(0.0172, "USD"), "$0.017");
        assert_eq!(format_cost(0.00042, "USD"), "$0.00042");
        assert_eq!(format_cost(0.045, "USD"), "$0.045");
        assert_eq!(format_cost(0.5, "USD"), "$0.50");
        assert_eq!(format_cost(1_240.5, "usd"), "$1\u{202f}240.50");
        assert_eq!(format_cost(0.0, "USD"), "$0");
        assert_eq!(format_cost(-0.5, "EUR"), "-€0.50");
        assert_eq!(format_cost(2.0, "CHF"), "2.00\u{a0}CHF");
        assert_eq!(format_percent(0.6), "60%");
        assert_eq!(format_speed(86.4), "86");
    }
}
