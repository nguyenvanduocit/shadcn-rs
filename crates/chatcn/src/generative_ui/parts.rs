//! What the Generative UI widgets share: number formatting (plain, compact, percent, currency), the chart palette,
//! the card surface, skeleton blocks, the delta chip, a polite announcer and the props source read at call time
//! (both from `agents::parts`).

use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use gui::clock::{self, TimerId};
use gui::prelude::*;
use gui::{Color, Div, Icon, div, icon, text_bound};

use crate::theme::ChatcnHandle;

/// One pending timer of a widget. The timer is made in a scope of the component that made the `Timer`, not in
/// whatever handler or view starts it: a timer is owned where it is made, and a view rebuilt by the change the
/// handler wrote would cancel it. The component going disposes the scope and with it the timer. The id lives
/// outside the reactive graph (issue 429).
#[derive(Clone)]
pub(crate) struct Timer {
    scope: gui::Scope,
    id: Rc<Cell<Option<TimerId>>>,
}

impl Timer {
    /// A timer owned by the current component.
    pub(crate) fn scoped() -> Self {
        Self {
            scope: gui::Scope::new(),
            id: Rc::default(),
        }
    }

    /// Run `f` after `after`, replacing what was pending; nothing once the component is gone.
    pub(crate) fn start(&self, after: Duration, f: impl Fn() + 'static) {
        self.stop();
        if !self.scope.is_alive() {
            return;
        }
        let id = self.scope.run(|| clock::after(after, f));
        self.id.set(Some(id));
    }

    /// Cancel what is pending.
    pub(crate) fn stop(&self) {
        if let Some(id) = self.id.take() {
            clock::cancel(id);
        }
    }
}

/// How a number is written.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum NumberFormat {
    /// Grouped, up to two decimals: `3,482`, `12.5`.
    #[default]
    Number,
    /// Short from a thousand up: `1.3M`, `12.9K`.
    Compact,
    /// A fraction as a percent: `0.184` is `18.4%`.
    Percent,
    /// Money in the currency given: `$1,840`, `$455.81`.
    Currency,
}

impl NumberFormat {
    /// The format a name gives (`"compact"`), for specs.
    #[must_use]
    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "number" => Some(Self::Number),
            "compact" => Some(Self::Compact),
            "percent" => Some(Self::Percent),
            "currency" => Some(Self::Currency),
            _ => None,
        }
    }
}

/// The symbol a currency code is written with, and whether it goes after the amount.
fn symbol(code: &str) -> (String, bool) {
    match code.to_ascii_uppercase().as_str() {
        "USD" | "" => ("$".to_owned(), false),
        "EUR" => ("\u{20ac}".to_owned(), false),
        "GBP" => ("\u{a3}".to_owned(), false),
        "JPY" | "CNY" => ("\u{a5}".to_owned(), false),
        "INR" => ("\u{20b9}".to_owned(), false),
        "CAD" => ("CA$".to_owned(), false),
        "AUD" => ("A$".to_owned(), false),
        other => (format!("\u{a0}{other}"), true),
    }
}

/// Decimals a currency's minor unit has, per ISO 4217: none for `JPY` or `KRW`, three for `KWD`, `BHD`, `JOD`,
/// `OMR` or `TND`, two for the rest. The one table display and parsing both read.
pub(crate) fn minor_digits(code: &str) -> usize {
    match code.to_ascii_uppercase().as_str() {
        "BIF" | "CLP" | "DJF" | "GNF" | "ISK" | "JPY" | "KMF" | "KRW" | "PYG" | "RWF" | "UGX" | "UYI" | "VND"
        | "VUV" | "XAF" | "XOF" | "XPF" => 0,
        "BHD" | "IQD" | "JOD" | "KWD" | "LYD" | "OMR" | "TND" => 3,
        _ => 2,
    }
}

/// `v` grouped by thousands with exactly `decimals` digits after the point (trailing zeros cut when `trim`).
#[must_use]
pub(crate) fn grouped(v: f64, decimals: usize, trim: bool) -> String {
    if !v.is_finite() {
        return "\u{2014}".to_owned();
    }
    let s = format!("{:.*}", decimals, v.abs());
    let (int, frac) = s.split_once('.').map_or((s.as_str(), ""), |(i, f)| (i, f));
    let mut out = String::new();
    if v < 0.0 && s.chars().any(|c| c.is_ascii_digit() && c != '0') {
        out.push('-');
    }
    for (i, ch) in int.chars().enumerate() {
        if i > 0 && int.len().saturating_sub(i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(ch);
    }
    let frac = if trim { frac.trim_end_matches('0') } else { frac };
    if !frac.is_empty() {
        out.push('.');
        out.push_str(frac);
    }
    out
}

/// `v` short: `1.3M`, `12.9K`, `240`, `-4.2K`.
#[must_use]
pub fn format_compact(v: f64) -> String {
    if !v.is_finite() {
        return "\u{2014}".to_owned();
    }
    let a = v.abs();
    let sign = if v < 0.0 { "-" } else { "" };
    let (n, suffix) = if a >= 1e12 {
        (a / 1e12, "T")
    } else if a >= 999_950_000.0 {
        (a / 1e9, "B")
    } else if a >= 999_950.0 {
        (a / 1e6, "M")
    } else if a >= 1_000.0 {
        (a / 1e3, "K")
    } else {
        return format!("{sign}{}", grouped(a, 1, true));
    };
    format!("{sign}{}{suffix}", grouped(n, 1, true))
}

/// A count short: `2.1K`, `12.9K`, `240` (review counts, guests).
#[must_use]
pub(crate) fn compact_count(n: u64) -> String {
    format_compact(f64::from(u32::try_from(n).unwrap_or(u32::MAX)))
}

/// `v` written in `format`, money in `currency` (an ISO code, `USD` when empty).
#[must_use]
pub fn format_number(v: f64, format: NumberFormat, currency: &str) -> String {
    match format {
        NumberFormat::Number => grouped(v, 2, true),
        NumberFormat::Compact => format_compact(v),
        NumberFormat::Percent => format!("{}%", grouped(v * 100.0, 1, true)),
        NumberFormat::Currency => format_money(v, currency),
    }
}

/// Money: `$1,840`, `$455.81`, `-€12.50`; whole amounts drop their cents.
#[must_use]
pub fn format_money(v: f64, currency: &str) -> String {
    let whole = (v.fract()).abs() < 1e-9;
    money_with(v, currency, if whole { 0 } else { minor_digits(currency) })
}

/// Money always with its minor digits: `$412.00`, `1.234 KWD`, `¥1,200`, for receipts and totals in tabular
/// figures.
#[must_use]
pub fn format_money_exact(v: f64, currency: &str) -> String {
    money_with(v, currency, minor_digits(currency))
}

/// Money in `currency` with exactly `digits` decimals, its symbol before or after as the currency writes it.
pub(crate) fn money_with(v: f64, currency: &str, digits: usize) -> String {
    let (sym, after) = symbol(currency);
    let n = grouped(v.abs(), digits, false);
    let sign = if v < 0.0 && n.chars().any(|c| c.is_ascii_digit() && c != '0') {
        "-"
    } else {
        ""
    };
    if after {
        format!("{sign}{n}{sym}")
    } else {
        format!("{sign}{sym}{n}")
    }
}

/// A signed fraction as a percent with its sign in front: `+18.4%`, `-31%`, `0%`.
#[must_use]
pub fn format_delta(v: f64) -> String {
    let p = grouped(v.abs() * 100.0, 1, true);
    if p == "0" {
        "0%".to_owned()
    } else if v > 0.0 {
        format!("+{p}%")
    } else {
        format!("-{p}%")
    }
}

/// Which way of a figure is good: up (revenue), down (latency), or neither (gray).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum GoodDirection {
    /// Up is good.
    #[default]
    Up,
    /// Down is good.
    Down,
    /// Neither: the change stays gray.
    Neutral,
}

impl GoodDirection {
    /// The direction a name gives (`"down"`), for specs.
    #[must_use]
    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "up" => Some(Self::Up),
            "down" => Some(Self::Down),
            "neutral" => Some(Self::Neutral),
            _ => None,
        }
    }
}

/// A widget in its own card, or plain (no border, fill or padding) to sit inside something else.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum CardVariant {
    /// In a card.
    #[default]
    Card,
    /// Bare.
    Plain,
}

/// Full width, or one compact row (a watchlist, an agenda).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum CardLayout {
    /// The whole card.
    #[default]
    Full,
    /// One row.
    Compact,
}

/// A card that is `plain()` or not: the hairline, fill and padding drop when plain.
pub(crate) fn card_of(
    c: ChatcnHandle,
    name: &'static str,
    plain: impl Fn() -> bool + Copy + 'static,
    padding: f32,
) -> Div {
    div()
        .named(name)
        .position(Position::Relative)
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .border(move || if plain() { 0.0 } else { 1.0 })
        .border_color(move || c.get().border)
        .radius(move || c.get().radius.xl)
        .background(move || (!plain()).then(|| c.get().card))
        .padding(move || if plain() { 0.0 } else { padding })
        .text_color(move || c.get().fg)
}

/// The six chart colours, light then dark (`--chatcn-chart-1..6`: blue, amber, teal, magenta, orange, violet).
const CHART: [[u32; 6]; 2] = [
    [0x1a73d5, 0xd98b09, 0x009675, 0xc13b9f, 0xde602f, 0x7756c0],
    [0x51a2f8, 0xf3af49, 0x4bc39f, 0xed74bd, 0xf78955, 0xb28fef],
];

/// Series `i`'s colour in the scheme `c` is in (the sixth repeats from the first).
#[must_use]
pub fn chart_color(c: ChatcnHandle, i: usize) -> Color {
    let row = usize::from(c.get().dark);
    let hex = CHART.get(row).and_then(|r| r.get(i % 6)).copied().unwrap_or(0x51a2f8);
    Color::hex(hex)
}

/// A still skeleton block `w`×`h` (a width of `None` fills the row), hidden from readers.
pub(crate) fn block(c: ChatcnHandle, w: Option<f32>, h: f32) -> Div {
    let d = div()
        .named("genui-skeleton")
        .aria_hidden(true)
        .height(h)
        .flex_shrink(0.0)
        .radius(move || c.get().radius.sm)
        .background(move || c.get().fill_hover);
    match w {
        Some(w) => d.width(w),
        None => d.width(pct(100.0)),
    }
}

/// The tone a change takes: green when it goes the good way, red when not, gray for none or neutral.
pub(crate) fn delta_tone(c: ChatcnHandle, delta: f64, good: GoodDirection) -> (Color, Color) {
    let t = c.get();
    let neutral = (t.fg_muted, t.fill);
    if delta == 0.0 || !delta.is_finite() {
        return neutral;
    }
    let good_way = match good {
        GoodDirection::Up => delta > 0.0,
        GoodDirection::Down => delta < 0.0,
        GoodDirection::Neutral => return neutral,
    };
    let tone = if good_way { t.status.green } else { t.status.red };
    (tone.fg, tone.bg)
}

/// A delta chip: an arrow, the signed change, and a hidden Up or Down so its meaning never rests on colour.
/// `delta()` gives the signed value, the words shown and which way is good.
pub(crate) fn delta_chip(
    c: ChatcnHandle,
    name: &'static str,
    delta: impl Fn() -> (f64, String, GoodDirection) + Clone + 'static,
) -> Div {
    let d1 = delta.clone();
    let d2 = delta.clone();
    let d3 = delta.clone();
    div()
        .named(name)
        .aria_label(move || {
            let (v, words, _) = d1();
            let way = if v > 0.0 {
                "Up"
            } else if v < 0.0 {
                "Down"
            } else {
                "No change"
            };
            Some(format!("{way} {}", words.trim_start_matches(['+', '-'])))
        })
        .display(Display::Flex)
        .align_items(Align::Center)
        .gap(3.0)
        .padding_x(6.0)
        .height(20.0)
        .flex_shrink(0.0)
        .radius(999.0)
        .text_size(12.0)
        .font_weight(500)
        .tabular_nums(true)
        .background(move || {
            let (v, _, g) = d2();
            delta_tone(c, v, g).1
        })
        .text_color(move || {
            let (v, _, g) = d3();
            delta_tone(c, v, g).0
        })
        .child(gui::component::dynamic_view(
            {
                let d = delta.clone();
                move || d().0.partial_cmp(&0.0).unwrap_or(std::cmp::Ordering::Equal)
            },
            |o: &std::cmp::Ordering| {
                let glyph = match o {
                    std::cmp::Ordering::Greater => crate::generative_ui::glyphs::arrow_up_right(),
                    std::cmp::Ordering::Less => crate::generative_ui::glyphs::arrow_down_right(),
                    std::cmp::Ordering::Equal => Icon::Minus,
                };
                icon(glyph).size(11.0).aria_hidden(true)
            },
        ))
        .child(text_bound(move || delta().1).aria_hidden(true))
}

/// A small heading in a card.
pub(crate) fn title_text(c: ChatcnHandle, name: &'static str, words: impl Fn() -> String + 'static) -> gui::Text {
    text_bound(words)
        .named(name)
        .text_size(14.0)
        .font_weight(500)
        .text_color(move || c.get().fg)
}

/// A quiet line under a heading.
pub(crate) fn quiet_text(c: ChatcnHandle, name: &'static str, words: impl Fn() -> String + 'static) -> gui::Text {
    text_bound(words)
        .named(name)
        .text_size(13.0)
        .text_color(move || c.get().fg_muted)
}

/// Where an action sent to the app stands.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub(crate) enum Pending {
    /// Not sent.
    #[default]
    Idle,
    /// Sent as attempt `n`; waiting for the answer.
    Busy(u64),
    /// Done, with a reference when the app gave one.
    Done(Option<String>),
    /// Failed: what to do.
    Failed(String),
}

/// The answer to one action sent to the app (a submit, a confirm, a reply): [`Self::done`] or [`Self::failed`],
/// once, now or later. An answer to an older attempt, or after the widget is gone, is dropped.
#[derive(Clone, Copy, Debug)]
pub struct ActionReply {
    state: gui::Signal<Pending>,
    attempt: u64,
}

impl ActionReply {
    /// Start attempt after the last on `state`, and the reply that answers it.
    pub(crate) fn start(state: gui::Signal<Pending>, attempts: gui::Signal<u64>) -> Self {
        let attempt = attempts.get_untracked().saturating_add(1);
        attempts.set(attempt);
        state.set(Pending::Busy(attempt));
        Self { state, attempt }
    }

    fn answer(self, to: Pending) {
        if self.state.is_alive() && self.state.get_untracked() == Pending::Busy(self.attempt) {
            self.state.set(to);
        }
    }

    /// It went through; `reference` is what the receipt shows (a booking or order number).
    pub fn done(self, reference: Option<String>) {
        self.answer(Pending::Done(reference));
    }

    /// It failed; `message` says what happened and what to do.
    pub fn failed(self, message: impl Into<String>) {
        self.answer(Pending::Failed(message.into()));
    }

    /// Whether this attempt still waits for its answer.
    #[must_use]
    pub fn is_pending(self) -> bool {
        self.state.is_alive() && self.state.get_untracked() == Pending::Busy(self.attempt)
    }
}

/// The one rule for a widget whose status the caller may control: a request it sent and that is not answered
/// guards it (no second submit, confirm or payment), whatever the controlled status says, until that status
/// changes; then the request is let go (a late answer to it is dropped) and the new status rules.
pub(crate) fn release_on_change<T: PartialEq + Clone + 'static>(
    status: impl Fn() -> T + 'static,
    pending: gui::Signal<Pending>,
) {
    gui::watch(status, move |_: &T, _| {
        if matches!(pending.get_untracked(), Pending::Busy(_)) {
            pending.set(Pending::Idle);
        }
    });
}

/// A count as a coordinate (exact up to 65,535; larger counts are past any drawn size).
pub(crate) fn fcount(n: usize) -> f32 {
    f32::from(u16::try_from(n).unwrap_or(u16::MAX))
}

/// A value as a coordinate.
#[expect(
    clippy::cast_possible_truncation,
    clippy::as_conversions,
    reason = "a data value narrowed to a drawn coordinate"
)]
pub(crate) fn narrow(x: f64) -> f32 {
    x as f32
}

/// A whole number of `v` (rounded, clamped to `i64`), for counts written from data.
#[expect(
    clippy::cast_possible_truncation,
    clippy::as_conversions,
    reason = "a rounded, finite value as a whole number; `as` saturates"
)]
pub(crate) fn whole(v: f64) -> i64 {
    if v.is_finite() { v.round() as i64 } else { 0 }
}

/// How a line bends between its points.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum Curve {
    /// A monotone curve: it bends without overshooting a value.
    #[default]
    Smooth,
    /// Straight segments.
    Linear,
}

/// A path through `pts` (x ascending): straight segments, or a monotone cubic (Fritsch–Carlson) that never
/// overshoots a value. `start` begins it with a move; otherwise it continues `path` with a line to the first point.
pub(crate) fn trace(path: gui::PathBuilder, pts: &[(f32, f32)], curve: Curve, start: bool) -> gui::PathBuilder {
    let Some(&(x0, y0)) = pts.first() else {
        return path;
    };
    let mut path = if start {
        path.move_to(x0, y0)
    } else {
        path.line_to(x0, y0)
    };
    if curve == Curve::Linear || pts.len() < 3 {
        for &(x, y) in pts.iter().skip(1) {
            path = path.line_to(x, y);
        }
        return path;
    }
    // Secant slopes, then tangents limited so each piece stays monotone.
    let d: Vec<f32> = pts
        .windows(2)
        .map(|w| match w {
            [(xa, ya), (xb, yb)] if (xb - xa).abs() > f32::EPSILON => (yb - ya) / (xb - xa),
            _ => 0.0,
        })
        .collect();
    let n = pts.len();
    let mut m: Vec<f32> = (0..n)
        .map(|k| {
            let before = k.checked_sub(1).and_then(|i| d.get(i)).copied();
            let after = d.get(k).copied();
            match (before, after) {
                (Some(a), Some(b)) if a * b > 0.0 => (a + b) / 2.0,
                (Some(_), Some(_)) => 0.0,
                (None, Some(b)) => b,
                (Some(a), None) => a,
                (None, None) => 0.0,
            }
        })
        .collect();
    for (k, &dk) in d.iter().enumerate() {
        if dk == 0.0 {
            if let Some(v) = m.get_mut(k) {
                *v = 0.0;
            }
            if let Some(v) = m.get_mut(k.saturating_add(1)) {
                *v = 0.0;
            }
            continue;
        }
        let a = m.get(k).copied().unwrap_or(0.0) / dk;
        let b = m.get(k.saturating_add(1)).copied().unwrap_or(0.0) / dk;
        let s = a * a + b * b;
        if s > 9.0 {
            let t = 3.0 / s.sqrt();
            if let Some(v) = m.get_mut(k) {
                *v = t * a * dk;
            }
            if let Some(v) = m.get_mut(k.saturating_add(1)) {
                *v = t * b * dk;
            }
        }
    }
    for (k, w) in pts.windows(2).enumerate() {
        if let [(xa, ya), (xb, yb)] = w {
            let h = xb - xa;
            let ma = m.get(k).copied().unwrap_or(0.0);
            let mb = m.get(k.saturating_add(1)).copied().unwrap_or(0.0);
            path = path.cubic_to(
                xa + h / 3.0,
                ya + ma * h / 3.0,
                xb - h / 3.0,
                yb - mb * h / 3.0,
                *xb,
                *yb,
            );
        }
    }
    path
}

/// A box `w`×`h` at (`x`, `y`) with corners of `r` (cut down where they overlap).
pub(crate) fn rbox(x: f32, y: f32, w: f32, h: f32, r: f32) -> gui::PathBuilder {
    gui::Path::rounded_rect(
        gui::Bounds {
            x,
            y,
            width: w.max(0.0),
            height: h.max(0.0),
        },
        gui::Corners::all(r.max(0.0)),
    )
}

/// A vertical gradient fill from `color` at `top` (at `alpha`) to nothing at `bottom`.
pub(crate) fn fade_fill(color: Color, alpha: f32, top: f32, bottom: f32) -> gui::PathStyle {
    gui::PathStyle::fill(gui::scene::Gradient::Linear {
        start: (0.0, top),
        end: (0.0, bottom),
        stops: std::sync::Arc::from(vec![(0.0, color.opacity(alpha)), (1.0, color.opacity(0.0))]),
    })
}

/// A float whose equality is total, for items an `each` keys (NaN equals NaN).
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct F(pub(crate) f64);

impl PartialEq for F {
    fn eq(&self, other: &Self) -> bool {
        self.0.to_bits() == other.0.to_bits()
    }
}

impl Eq for F {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_read_as_the_pages_write_them() {
        assert_eq!(format_compact(1_300_000.0), "1.3M");
        assert_eq!(format_compact(12_900.0), "12.9K");
        assert_eq!(format_compact(240.0), "240");
        assert_eq!(format_compact(-4_200.0), "-4.2K");
        assert_eq!(format_number(3482.0, NumberFormat::Number, ""), "3,482");
        assert_eq!(format_number(0.184, NumberFormat::Percent, ""), "18.4%");
        assert_eq!(format_money(1840.0, "USD"), "$1,840");
        assert_eq!(format_money(455.81, "USD"), "$455.81");
        assert_eq!(format_money(-12.5, "EUR"), "-\u{20ac}12.50");
        assert_eq!(format_money_exact(412.0, "USD"), "$412.00");
        assert_eq!(format_delta(0.184), "+18.4%");
        assert_eq!(format_delta(-0.31), "-31%");
        assert_eq!(format_delta(0.0), "0%");
        assert_eq!(grouped(f64::NAN, 2, true), "\u{2014}");
    }
}
