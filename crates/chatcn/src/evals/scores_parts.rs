//! What the Scores and runs elements share: how a score and its change read, which way a change went, the change
//! chip (arrow, signed figure, a hidden word), and text only a screen reader hears.

use gui::component::dynamic_view;
use gui::prelude::*;
use gui::{Color, Div, Icon, div, icon, text_bound};

use crate::data::group_number;
use crate::theme::{ChatcnHandle, ChatcnTokens};

/// What a score is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum ScoreKind {
    /// A fraction read as a percent; its change reads in points.
    #[default]
    Share,
    /// A plain number (a latency, a cost, a rating).
    Number,
}

/// Which way a change went, judged by whether higher is better.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ScoreDirection {
    /// Moved the good way.
    Better,
    /// Moved the bad way.
    Worse,
    /// No change at the shown precision.
    Same,
}

impl ScoreDirection {
    /// The word a screen reader hears.
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::Better => "better",
            Self::Worse => "worse",
            Self::Same => "unchanged",
        }
    }
}

/// How a score and its change read: the kind, which way is good, fixed decimals, and what goes around a number.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub struct ScoreFormat {
    /// What the score is.
    pub kind: ScoreKind,
    /// Higher is better (false for latency, cost, error rates).
    pub higher_is_better: bool,
    /// Fixed decimals for a number score; the change follows.
    pub digits: Option<u8>,
    /// After a number score (`" s"`).
    pub unit: String,
    /// Before a number score (`"$"`).
    pub prefix: String,
}

impl Default for ScoreFormat {
    fn default() -> Self {
        Self {
            kind: ScoreKind::Share,
            higher_is_better: true,
            digits: None,
            unit: String::new(),
            prefix: String::new(),
        }
    }
}

/// Up to `max` decimals with trailing zeros dropped, grouped.
fn trimmed(v: f64, max: usize) -> String {
    let s = group_number(v, max);
    if s.contains('.') {
        s.trim_end_matches('0').trim_end_matches('.').to_owned()
    } else {
        s
    }
}

impl ScoreFormat {
    setters!(
        kind: ScoreKind,
        higher_is_better: bool,
        digits: Option<u8>,
        unit: String,
        prefix: String
    );

    /// A share score.
    #[must_use]
    pub fn share() -> Self {
        Self::default()
    }

    /// A number score.
    #[must_use]
    pub fn number() -> Self {
        Self {
            kind: ScoreKind::Number,
            ..Self::default()
        }
    }

    /// The magnitude as shown, without sign or unit.
    fn figure(&self, v: f64) -> String {
        match self.kind {
            ScoreKind::Share => trimmed(v * 100.0, 1),
            ScoreKind::Number => match self.digits {
                Some(d) => group_number(v, usize::from(d)),
                None => trimmed(v, 2),
            },
        }
    }

    /// `v` as it reads: `86%`, `$4.12`, `1.4 s`; a missing number reads `–`.
    #[must_use]
    pub fn score(&self, v: f64) -> String {
        if !v.is_finite() {
            return "–".to_owned();
        }
        match self.kind {
            ScoreKind::Share => format!("{}%", self.figure(v)),
            ScoreKind::Number => {
                let sign = if v < 0.0 { "-" } else { "" };
                format!("{sign}{}{}{}", self.prefix, self.figure(v.abs()), self.unit)
            }
        }
    }

    /// Whether the change from `baseline` to `value` shows as zero.
    fn shows_zero(&self, value: f64, baseline: f64) -> bool {
        !self
            .figure((value - baseline).abs())
            .chars()
            .any(|c| c.is_ascii_digit() && c != '0')
    }

    /// The change from `baseline` to `value`: `+5 pts`, `-0.4 s`, `±0 pts`.
    #[must_use]
    pub fn change(&self, value: f64, baseline: f64) -> String {
        if !value.is_finite() || !baseline.is_finite() {
            return "–".to_owned();
        }
        let d = value - baseline;
        // A number's change reads in its own currency or unit: `+$0.002`, `-0.4 s`; a share's in points.
        let (prefix, unit) = match self.kind {
            ScoreKind::Share => ("", " pts"),
            ScoreKind::Number => (self.prefix.as_str(), self.unit.as_str()),
        };
        if self.shows_zero(value, baseline) {
            let zero = match (self.kind, self.digits) {
                (ScoreKind::Number, Some(n)) => group_number(0.0, usize::from(n)),
                _ => "0".to_owned(),
            };
            return format!("±{prefix}{zero}{unit}");
        }
        let sign = if d < 0.0 { "-" } else { "+" };
        format!("{sign}{prefix}{}{unit}", self.figure(d.abs()))
    }

    /// Which way the change from `baseline` to `value` went.
    #[must_use]
    pub fn direction(&self, value: f64, baseline: f64) -> ScoreDirection {
        if !value.is_finite() || !baseline.is_finite() || self.shows_zero(value, baseline) {
            return ScoreDirection::Same;
        }
        if (value > baseline) == self.higher_is_better {
            ScoreDirection::Better
        } else {
            ScoreDirection::Worse
        }
    }
}

/// The colour of a change that went `dir`; `hue` false keeps it gray.
#[must_use]
pub(crate) fn direction_color(t: &ChatcnTokens, dir: ScoreDirection, hue: bool) -> Color {
    match (dir, hue) {
        (ScoreDirection::Better, true) => t.status.green.fg,
        (ScoreDirection::Worse, true) => t.status.red.fg,
        _ => t.fg_muted,
    }
}

/// Text a screen reader hears and the eye does not see.
#[must_use]
pub(crate) fn sr_text(read: impl Fn() -> String + 'static) -> Div {
    div()
        .position(Position::Absolute)
        .size(1.0)
        .overflow(Overflow::Hidden)
        .opacity(0.0)
        .pass_through()
        .child(text_bound(read))
}

/// A change as a chip shows it: the signed figure, which way it went, and whether the number rose (`None` when it
/// shows as zero).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) struct Change {
    pub(crate) text: String,
    pub(crate) dir: ScoreDirection,
    pub(crate) rose: Option<bool>,
}

impl Change {
    /// The change from `baseline` to `value` as `f` reads it.
    #[must_use]
    pub(crate) fn of(f: &ScoreFormat, value: f64, baseline: f64) -> Self {
        let dir = f.direction(value, baseline);
        Self {
            text: f.change(value, baseline),
            dir,
            rose: (dir != ScoreDirection::Same).then_some(value > baseline),
        }
    }
}

/// A change chip: an arrow (up or down by the number, a dash when unchanged), the signed figure, and the hidden
/// word. `read` gives the change, or `None` for an empty chip; `hue` false keeps it gray.
#[must_use]
pub(crate) fn change_chip(
    c: ChatcnHandle,
    read: impl Fn() -> Option<Change> + Clone + 'static,
    hue: impl Fn() -> bool + 'static,
) -> Div {
    let (r1, r2, r3, r4) = (read.clone(), read.clone(), read.clone(), read);
    div()
        .display(Display::Flex)
        .align_items(Align::Center)
        .gap(2.0)
        .flex_shrink(0.0)
        .nowrap(true)
        .text_size(12.0)
        .tabular_nums(true)
        .icon_size(12.0)
        .text_color(move || {
            let dir = r1().map_or(ScoreDirection::Same, |ch| ch.dir);
            direction_color(&c.get(), dir, hue())
        })
        .child(dynamic_view(
            move || r2().map(|ch| ch.rose),
            |rose| match *rose {
                Some(Some(up)) => icon(rise_glyph(up)).aria_hidden(true).into_element(),
                Some(None) => icon(Icon::Minus).aria_hidden(true).into_element(),
                None => div().into_element(),
            },
        ))
        .child(text_bound(move || r3().map(|ch| ch.text).unwrap_or_default()))
        .child(sr_text(move || {
            r4().map(|ch| format!(", {}", ch.dir.word())).unwrap_or_default()
        }))
}

/// Keys for a list whose items are named by `ids`: the id, and which repeat of it this is, so a repeated id never
/// collides and a row keeps its key when others move.
#[must_use]
pub(crate) fn keys<'a>(ids: impl Iterator<Item = &'a str>) -> Vec<(String, u32)> {
    // An ordered map keeps this n·log n for a dataset of many rows, where a scan per id would be quadratic.
    let mut seen: std::collections::BTreeMap<&str, u32> = std::collections::BTreeMap::new();
    ids.map(|id| {
        let n = seen.entry(id).and_modify(|n| *n = n.saturating_add(1)).or_insert(0);
        (id.to_owned(), *n)
    })
    .collect()
}

/// The item of `items` with key `key` (see [`keys`]), where `id` names an item.
#[must_use]
pub(crate) fn by_key<'a, T>(items: &'a [T], key: &(String, u32), id: impl Fn(&T) -> &str) -> Option<&'a T> {
    items
        .iter()
        .filter(|t| id(t) == key.0)
        .nth(usize::try_from(key.1).unwrap_or(usize::MAX))
}

/// One answer per press or per state. A decision (Allow, Ignore) uses [`OnePress::take`]: its first press goes through
/// and later ones wait until the state it decides changes, so one pause gets one answer. An action the app answers
/// (Run, Retry, Compact) uses [`OnePress::run`], held only while the app's callback runs.
#[derive(Clone, Copy)]
pub(crate) struct OnePress {
    pressed: gui::Signal<bool>,
}

impl OnePress {
    /// A guard lifted each time `state` changes.
    pub(crate) fn new<K: PartialEq + 'static>(state: impl Fn() -> K + 'static) -> Self {
        let pressed = gui::Signal::new(false);
        let _ = gui::watch(state, move |_, _| {
            if pressed.get_untracked() {
                pressed.set(false);
            }
        });
        Self { pressed }
    }

    /// Whether this press goes through; it holds the guard until the state changes.
    pub(crate) fn take(self) -> bool {
        if self.pressed.get_untracked() {
            false
        } else {
            self.pressed.set(true);
            true
        }
    }

    /// An action the app answers (Run, Retry, Compact): the guard holds while `f` (the app's callback) runs, so a
    /// press re-entered from it is dropped, and lifts once it returns. The app's answer may leave the state as it was
    /// (the same error again); the next press must still reach it, so this never waits on a change of value.
    pub(crate) fn run(self, f: impl FnOnce()) {
        if self.take() {
            f();
            self.pressed.set(false);
        }
    }

    /// Whether an answer is waiting on the state to change (read reactively).
    pub(crate) fn held(self) -> bool {
        self.pressed.get()
    }
}

/// The arrow of a change: up and right when the number rose, down and right when it fell.
#[must_use]
pub(crate) fn rise_glyph(rose: bool) -> Icon {
    if rose {
        Icon::ArrowUpRight
    } else {
        crate::generative_ui::glyphs::arrow_down_right()
    }
}
