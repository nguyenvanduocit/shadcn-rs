//! Prompt diff: a word level diff of two prompts that keeps `{{variables}}` whole. Each run of changes reads as one
//! removal and one addition (a single short word caught between two changes joins them), variables added and
//! removed are listed by name above the text, and long unchanged stretches fold into a button that says how many
//! words it hides. Inline or side by side; Ignore spacing treats spaces and line breaks as equal.
//!
//! [`diff_prompts`] and [`diff_stats`] work on their own for other views.

use gui::component::{dynamic_view, each, once, show};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Computed, Div, Element, Role, Signal, div, text, text_bound};
use shadcn::{ButtonSize, ButtonVariant, button};

use super::scores_parts::sr_text;
use crate::data::parts::now;
use crate::playground::template_variables;
use crate::theme::{ChatcnHandle, use_chatcn};

/// What a stretch of a prompt diff is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum DiffKind {
    /// In both.
    Same,
    /// Only in the before prompt.
    Removed,
    /// Only in the after prompt.
    Added,
}

/// A stretch of a prompt diff.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct PromptDiffPart {
    /// What it is.
    pub kind: DiffKind,
    /// Its text. A `Same` stretch carries the after prompt's spacing.
    pub text: String,
}

/// Counts for a prompt diff.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct PromptDiffStats {
    /// Words added (variables count as one).
    pub added: usize,
    /// Words removed.
    pub removed: usize,
    /// Variable names only the after prompt uses.
    pub variables_added: Vec<String>,
    /// Variable names only the before prompt uses.
    pub variables_removed: Vec<String>,
}

/// The tokens compared: a whole `{{variable}}`, a run of word characters, a run of spaces, or one other character.
fn tokens(s: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut i = 0_usize;
    let class = |ch: char| {
        if ch.is_alphanumeric() || ch == '_' || ch == '\'' {
            0_u8
        } else if ch.is_whitespace() {
            1
        } else {
            2
        }
    };
    while let Some(rest) = s.get(i..) {
        let Some(first) = rest.chars().next() else { break };
        let len = if rest.starts_with("{{")
            && let Some(close) = rest.find("}}")
            && !rest
                .get(2..close)
                .is_some_and(|inner| inner.contains('{') || inner.contains('\n'))
        {
            close.saturating_add(2)
        } else {
            let k = class(first);
            if k == 2 {
                first.len_utf8()
            } else {
                rest.char_indices()
                    .find(|(_, c)| class(*c) != k)
                    .map_or(rest.len(), |(j, _)| j)
            }
        };
        if let Some(t) = s.get(i..i.saturating_add(len)) {
            out.push(t);
        }
        i = i.saturating_add(len.max(1));
    }
    out
}

fn is_space(t: &str) -> bool {
    t.chars().all(char::is_whitespace)
}

/// Edits past this many at one grain give up on that grain: the Myers trace grows with the square of the edits, so
/// this bounds it at about a million entries.
const MAX_EDITS: usize = 1_000;

/// How finely a diff could compare.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Grain {
    /// Word by word.
    Words,
    /// Too many changes for words: line by line.
    Lines,
}

/// The diff of `before` and `after`, grouped so each run of changes is one removal then one addition.
#[must_use]
pub fn diff_prompts(before: &str, after: &str, ignore_whitespace: bool) -> Vec<PromptDiffPart> {
    diff_with_grain(before, after, ignore_whitespace).0
}

/// The diff and the grain it was taken at. Common ends are trimmed first, then the middle is compared by Myers'
/// O((N+M)·D) algorithm, so a long prompt with a few edits is cheap however long it is. Past [`MAX_EDITS`] word edits
/// it compares lines; past that many line edits the differing lines are one swap, which is what they are.
pub(crate) fn diff_with_grain(before: &str, after: &str, ignore_whitespace: bool) -> (Vec<PromptDiffPart>, Grain) {
    let same = |x: &str, y: &str| x == y || (ignore_whitespace && is_space(x) && is_space(y));
    let (a, b) = (tokens(before), tokens(after));
    if let Some(ops) = diff_ops(&a, &b, &same) {
        return (group(&ops), Grain::Words);
    }
    let (la, lb): (Vec<&str>, Vec<&str>) = (
        before.split_inclusive('\n').collect(),
        after.split_inclusive('\n').collect(),
    );
    let line_same = |x: &str, y: &str| x == y || (ignore_whitespace && x.split_whitespace().eq(y.split_whitespace()));
    let ops = diff_ops(&la, &lb, &line_same).unwrap_or_else(|| {
        let mut v: Vec<(DiffKind, &str)> = la.iter().map(|t| (DiffKind::Removed, *t)).collect();
        v.extend(lb.iter().map(|t| (DiffKind::Added, *t)));
        v
    });
    (group(&ops), Grain::Lines)
}

/// The edit script of `a` into `b`: common ends, then a shortest middle. `None` past [`MAX_EDITS`] edits.
fn diff_ops<'s>(a: &[&'s str], b: &[&'s str], same: &dyn Fn(&str, &str) -> bool) -> Option<Vec<(DiffKind, &'s str)>> {
    let head = a.iter().zip(b).take_while(|(x, y)| same(x, y)).count();
    let (ra, rb) = (a.get(head..).unwrap_or_default(), b.get(head..).unwrap_or_default());
    let tail = ra
        .iter()
        .rev()
        .zip(rb.iter().rev())
        .take_while(|(x, y)| same(x, y))
        .count();
    let ma = ra.get(..ra.len().saturating_sub(tail)).unwrap_or_default();
    let mb = rb.get(..rb.len().saturating_sub(tail)).unwrap_or_default();
    let middle = myers(ma, mb, same)?;
    let mut ops: Vec<(DiffKind, &'s str)> = b
        .get(..head)
        .unwrap_or_default()
        .iter()
        .map(|t| (DiffKind::Same, *t))
        .collect();
    ops.extend(middle);
    let after_tail = b.get(b.len().saturating_sub(tail)..).unwrap_or_default();
    ops.extend(after_tail.iter().map(|t| (DiffKind::Same, *t)));
    Some(ops)
}

/// Myers' greedy shortest edit script (1986, "An O(ND) Difference Algorithm"), keeping each round's furthest points
/// to walk back. `None` when more than [`MAX_EDITS`] edits are needed.
fn myers<'s>(a: &[&'s str], b: &[&'s str], same: &dyn Fn(&str, &str) -> bool) -> Option<Vec<(DiffKind, &'s str)>> {
    let (n, m) = (a.len(), b.len());
    let max = n.saturating_add(m).min(MAX_EDITS);
    // Diagonal k = x - y is stored at `k + max`; `v[kk]` is the furthest x reached on it.
    let width = max.saturating_mul(2).saturating_add(2);
    let mut v = vec![0_usize; width];
    // Round d's snapshot of `v` over the diagonals it can read, from index `lo`.
    let mut trace: Vec<(usize, Vec<usize>)> = Vec::new();
    let mut end = None;
    'rounds: for d in 0..=max {
        let lo = max.saturating_sub(d).saturating_sub(1);
        let hi = max.saturating_add(d).saturating_add(1).min(width.saturating_sub(1));
        trace.push((lo, v.get(lo..=hi).unwrap_or_default().to_vec()));
        let mut kk = max.saturating_sub(d);
        while kk <= max.saturating_add(d) {
            let at = |i: usize| v.get(i).copied().unwrap_or(0);
            let down = kk == max.saturating_sub(d)
                || (kk != max.saturating_add(d) && at(kk.saturating_sub(1)) < at(kk.saturating_add(1)));
            let mut x = if down {
                at(kk.saturating_add(1))
            } else {
                at(kk.saturating_sub(1)).saturating_add(1)
            };
            // y = x - k = x + max - kk; a point off the grid is skipped.
            if let Some(mut y) = x.saturating_add(max).checked_sub(kk) {
                while x < n && y < m && a.get(x).zip(b.get(y)).is_some_and(|(p, q)| same(p, q)) {
                    x = x.saturating_add(1);
                    y = y.saturating_add(1);
                }
                if let Some(slot) = v.get_mut(kk) {
                    *slot = x;
                }
                if x >= n && y >= m {
                    end = Some(d);
                    break 'rounds;
                }
            }
            kk = kk.saturating_add(2);
        }
    }
    let d_end = end?;
    // Walk back from (n, m), one round at a time.
    let mut out: Vec<(DiffKind, &'s str)> = Vec::new();
    let (mut x, mut y) = (n, m);
    for d in (0..=d_end).rev() {
        let (lo, snap) = trace.get(d)?;
        let at = |i: usize| i.checked_sub(*lo).and_then(|j| snap.get(j)).copied().unwrap_or(0);
        if d == 0 {
            while x > 0 && y > 0 {
                x = x.saturating_sub(1);
                y = y.saturating_sub(1);
                out.push((DiffKind::Same, b.get(y).copied().unwrap_or_default()));
            }
            break;
        }
        let kk = x.saturating_add(max).saturating_sub(y);
        let down = kk == max.saturating_sub(d)
            || (kk != max.saturating_add(d) && at(kk.saturating_sub(1)) < at(kk.saturating_add(1)));
        let prev_kk = if down {
            kk.saturating_add(1)
        } else {
            kk.saturating_sub(1)
        };
        let prev_x = at(prev_kk);
        let prev_y = prev_x.saturating_add(max).saturating_sub(prev_kk);
        // The snake back to where this round's edit ended.
        let (edit_x, edit_y) = if down {
            (prev_x, prev_y.saturating_add(1))
        } else {
            (prev_x.saturating_add(1), prev_y)
        };
        while x > edit_x && y > edit_y {
            x = x.saturating_sub(1);
            y = y.saturating_sub(1);
            out.push((DiffKind::Same, b.get(y).copied().unwrap_or_default()));
        }
        if down {
            y = y.saturating_sub(1);
            out.push((DiffKind::Added, b.get(y).copied().unwrap_or_default()));
        } else {
            x = x.saturating_sub(1);
            out.push((DiffKind::Removed, a.get(x).copied().unwrap_or_default()));
        }
    }
    out.reverse();
    Some(out)
}

/// Each run of changes becomes one removal and one addition. A same stretch between two changes that is spaces, or
/// one word of at most three letters with its spaces, joins the run so a reworded sentence reads as one swap.
fn group(ops: &[(DiffKind, &str)]) -> Vec<PromptDiffPart> {
    // Split into same stretches and change runs first.
    let mut runs: Vec<(bool, Vec<(DiffKind, &str)>)> = Vec::new();
    for op in ops {
        let changed = op.0 != DiffKind::Same;
        match runs.last_mut() {
            Some((c, v)) if *c == changed => v.push(*op),
            _ => runs.push((changed, vec![*op])),
        }
    }
    let absorbable = |v: &[(DiffKind, &str)]| {
        let words: Vec<&str> = v.iter().map(|o| o.1).filter(|t| !is_space(t)).collect();
        words.is_empty() || (words.len() == 1 && words.iter().all(|w| w.chars().count() <= 3))
    };
    let mut merged: Vec<(bool, Vec<(DiffKind, &str)>)> = Vec::new();
    let mut k = 0;
    while let Some((changed, v)) = runs.get(k) {
        let between = !*changed
            && k > 0
            && runs.get(k.saturating_add(1)).is_some_and(|r| r.0)
            && merged.last().is_some_and(|m| m.0)
            && absorbable(v);
        if between {
            if let Some(last) = merged.last_mut() {
                for (_, t) in v {
                    last.1.push((DiffKind::Removed, t));
                    last.1.push((DiffKind::Added, t));
                }
                if let Some(next) = runs.get(k.saturating_add(1)) {
                    last.1.extend(next.1.iter().copied());
                }
            }
            k = k.saturating_add(2);
            continue;
        }
        match merged.last_mut() {
            Some(last) if last.0 && *changed => last.1.extend(v.iter().copied()),
            _ => merged.push((*changed, v.clone())),
        }
        k = k.saturating_add(1);
    }
    let mut out = Vec::new();
    for (changed, v) in merged {
        if changed {
            for kind in [DiffKind::Removed, DiffKind::Added] {
                let s: String = v.iter().filter(|o| o.0 == kind).map(|o| o.1).collect();
                if !s.is_empty() {
                    out.push(PromptDiffPart { kind, text: s });
                }
            }
        } else {
            out.push(PromptDiffPart {
                kind: DiffKind::Same,
                text: v.iter().map(|o| o.1).collect(),
            });
        }
    }
    out
}

/// Word counts and variable changes for a diff of `before` and `after`.
#[must_use]
pub fn diff_stats(before: &str, after: &str, parts: &[PromptDiffPart]) -> PromptDiffStats {
    let words = |kind| {
        parts
            .iter()
            .filter(|p| p.kind == kind)
            .map(|p| {
                tokens(&p.text)
                    .iter()
                    .filter(|t| t.chars().any(char::is_alphanumeric))
                    .count()
            })
            .sum()
    };
    let names = |s: &str| template_variables(s).into_iter().map(|v| v.name).collect::<Vec<_>>();
    let (old, new) = (names(before), names(after));
    PromptDiffStats {
        added: words(DiffKind::Added),
        removed: words(DiffKind::Removed),
        variables_added: new.iter().filter(|n| !old.contains(n)).cloned().collect(),
        variables_removed: old.iter().filter(|n| !new.contains(n)).cloned().collect(),
    }
}

/// How the two prompts are laid out.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum PromptDiffView {
    /// One text with removals then additions in place.
    #[default]
    Inline,
    /// Before and after side by side.
    Split,
}

/// A prompt diff's props.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct PromptDiffProps {
    /// The older prompt.
    pub before: String,
    /// The newer prompt.
    pub after: String,
    /// Default "Before".
    pub before_label: String,
    /// Default "After".
    pub after_label: String,
    /// Controlled layout; `None` lets the element keep it.
    pub view: Option<PromptDiffView>,
    /// The first layout when the element keeps it.
    pub default_view: PromptDiffView,
    /// Controlled Ignore spacing.
    pub ignore_whitespace: Option<bool>,
    /// The first Ignore spacing when the element keeps it.
    pub default_ignore_whitespace: bool,
    /// Fold long unchanged stretches. Default true.
    pub collapse_unchanged: bool,
    /// Default 420.
    pub max_height: f32,
    /// Hide the stats and controls.
    pub hide_header: bool,
}

impl Default for PromptDiffProps {
    fn default() -> Self {
        Self {
            before: String::new(),
            after: String::new(),
            before_label: "Before".into(),
            after_label: "After".into(),
            view: None,
            default_view: PromptDiffView::Inline,
            ignore_whitespace: None,
            default_ignore_whitespace: false,
            collapse_unchanged: true,
            max_height: 420.0,
            hide_header: false,
        }
    }
}

impl PromptDiffProps {
    /// `before` against `after`.
    #[must_use]
    pub fn new(before: impl Into<String>, after: impl Into<String>) -> Self {
        Self {
            before: before.into(),
            after: after.into(),
            ..Self::default()
        }
    }
    setters!(
        before_label: String,
        after_label: String,
        view: Option<PromptDiffView>,
        default_view: PromptDiffView,
        ignore_whitespace: Option<bool>,
        default_ignore_whitespace: bool,
        collapse_unchanged: bool,
        max_height: f32,
        hide_header: bool,
    );
}

/// Unchanged stretches with more words than this fold, keeping this many words at each end.
const FOLD_PAST: usize = 40;
const FOLD_KEEP: usize = 8;

/// One piece as drawn: a word with its trailing spaces, a line break, or a fold.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Piece {
    Word(DiffKind, String, bool),
    Break,
    Fold(usize, usize),
}

/// The pieces of `parts` on one side (`None` for inline), with folds for long unchanged stretches unless `open`
/// holds their index.
fn pieces(parts: &[PromptDiffPart], side: Option<DiffKind>, collapse: bool, open: &[usize]) -> Vec<Piece> {
    let mut out = Vec::new();
    let mut prev: Option<DiffKind> = None;
    for (n, p) in parts.iter().enumerate() {
        if side.is_some_and(|s| p.kind != DiffKind::Same && p.kind != s) {
            continue;
        }
        let mut words: Vec<Piece> = Vec::new();
        let mut first = prev != Some(p.kind);
        for t in tokens(&p.text) {
            if is_space(t) {
                let breaks = t.chars().filter(|c| *c == '\n').count();
                if breaks > 0 {
                    words.extend((0..breaks).map(|_| Piece::Break));
                } else if let Some(Piece::Word(_, w, _)) = words.last_mut() {
                    w.push(' ');
                } else {
                    words.push(Piece::Word(p.kind, " ".into(), first));
                    first = false;
                }
            } else {
                words.push(Piece::Word(p.kind, t.to_owned(), first));
                first = false;
            }
        }
        prev = Some(p.kind);
        let count = words.iter().filter(|w| matches!(w, Piece::Word(..))).count();
        if p.kind == DiffKind::Same && collapse && count > FOLD_PAST && !open.contains(&n) {
            let mut seen = 0_usize;
            let mut head = Vec::new();
            let mut tail = Vec::new();
            for w in words {
                let is_word = matches!(w, Piece::Word(..));
                if is_word {
                    seen = seen.saturating_add(1);
                }
                if seen <= FOLD_KEEP {
                    head.push(w);
                } else if seen > count.saturating_sub(FOLD_KEEP) {
                    tail.push(w);
                }
            }
            out.extend(head);
            out.push(Piece::Fold(n, count.saturating_sub(FOLD_KEEP.saturating_mul(2))));
            out.extend(tail);
        } else {
            out.extend(words);
        }
    }
    out
}

/// A prompt diff.
#[must_use]
pub fn prompt_diff<M>(props: impl IntoValue<PromptDiffProps, M>) -> Element {
    let source: Value<PromptDiffProps> = props.into_value();
    once::component(move || {
        let c = use_chatcn();
        let data = Computed::new({
            let source = source.clone();
            move || crate::read(&source)
        });
        let local_view = Signal::new(gui::untracked(|| data.with(|p| p.default_view)));
        let local_ws = Signal::new(gui::untracked(|| data.with(|p| p.default_ignore_whitespace)));
        let view = Computed::new(move || data.with(|p| p.view).unwrap_or_else(|| local_view.get()));
        let ws = Computed::new(move || data.with(|p| p.ignore_whitespace).unwrap_or_else(|| local_ws.get()));
        let diffed = Computed::new(move || {
            let ignore = ws.get();
            data.with(|p| diff_with_grain(&p.before, &p.after, ignore))
        });
        let parts = Computed::new(move || diffed.with(|d| d.0.clone()));
        let by_line = Computed::new(move || diffed.with(|d| d.1 == Grain::Lines));
        let stats = Computed::new(move || parts.with(|ps| data.with(|p| diff_stats(&p.before, &p.after, ps))));
        let open: Signal<Vec<usize>> = Signal::new(Vec::new());
        let _ = gui::watch(move || parts.get(), move |_, _| open.set(Vec::new()));
        let s1 = source.clone();
        let set_view = move |v| {
            if now(&s1).view.is_none() {
                local_view.set(v);
            }
        };
        let s2 = source;
        let toggle_ws = move || {
            if now(&s2).ignore_whitespace.is_none() {
                local_ws.set(!local_ws.get_untracked());
            }
        };
        let nothing = Computed::new(move || data.with(|p| p.before.trim().is_empty() && p.after.trim().is_empty()));
        let unchanged = Computed::new(move || parts.with(|ps| ps.iter().all(|p| p.kind == DiffKind::Same)));
        div()
            .named("prompt-diff")
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .radius(move || c.get().radius.lg)
            .border(1.0)
            .border_color(move || c.get().border)
            .background(move || c.get().card)
            .child(show(
                move || !data.with(|p| p.hide_header),
                move || header(c, data, view, ws, stats, set_view.clone(), toggle_ws.clone()),
            ))
            .child(
                show(
                    move || nothing.get(),
                    move || {
                        text("Nothing to compare.")
                            .named("prompt-diff-empty")
                            .padding(16.0)
                            .text_size(13.0)
                            .text_color(move || c.get().fg_muted)
                    },
                )
                .or_else(move || {
                    div()
                        .display(Display::Flex)
                        .flex_direction(FlexDirection::Column)
                        .child(show(
                            move || unchanged.get(),
                            move || {
                                text_bound(move || {
                                    if ws.get() && data.with(|p| p.before != p.after) {
                                        "Only spacing changed.".to_owned()
                                    } else {
                                        "No changes.".to_owned()
                                    }
                                })
                                .named("prompt-diff-unchanged")
                                .role(Role::Status)
                                .padding_x(16.0)
                                .padding_top(12.0)
                                .text_size(12.5)
                                .text_color(move || c.get().fg_muted)
                            },
                        ))
                        .child(show(
                            move || by_line.get(),
                            move || {
                                text("Too many changes to compare word by word; compared line by line.")
                                    .named("prompt-diff-coarse")
                                    .role(Role::Status)
                                    .padding_x(16.0)
                                    .padding_top(12.0)
                                    .text_size(12.5)
                                    .text_color(move || c.get().fg_muted)
                            },
                        ))
                        .child(dynamic_view(
                            move || view.get(),
                            move |v| {
                                let split = *v == PromptDiffView::Split;
                                let body = if split {
                                    div()
                                        .display(Display::Flex)
                                        .gap(1.0)
                                        .background(move || c.get().border)
                                        .child(column(c, data, parts, open, Some(DiffKind::Removed)))
                                        .child(column(c, data, parts, open, Some(DiffKind::Added)))
                                } else {
                                    column(c, data, parts, open, None)
                                };
                                div()
                                    .named("prompt-diff-body")
                                    .max_height(move || data.with(|p| p.max_height))
                                    .overflow_y(Overflow::Scroll)
                                    .child(body)
                                    .into_element()
                            },
                        ))
                }),
            )
            .into_element()
    })
    .into_element()
}

fn header(
    c: ChatcnHandle,
    data: Computed<PromptDiffProps>,
    view: Computed<PromptDiffView>,
    ws: Computed<bool>,
    stats: Computed<PromptDiffStats>,
    set_view: impl Fn(PromptDiffView) + Clone + 'static,
    toggle_ws: impl Fn() + 'static,
) -> Div {
    let chip = move |name: &'static str, kind: DiffKind| {
        move |v: &String| {
            let v = v.clone();
            let tone = move || {
                if kind == DiffKind::Added {
                    c.get().status.green
                } else {
                    c.get().status.red
                }
            };
            div()
                .named(name)
                .padding_x(6.0)
                .height(20.0)
                .display(Display::Flex)
                .align_items(Align::Center)
                .radius(move || c.get().radius.sm)
                .border(1.0)
                .border_color(move || tone().border)
                .background(move || tone().bg)
                .child(
                    text(format!(
                        "{} {{{{{v}}}}}",
                        if kind == DiffKind::Added { "Added" } else { "Removed" }
                    ))
                    .text_size(11.5)
                    .font_family(move || c.mono())
                    .text_color(move || tone().fg),
                )
        }
    };
    let view_button = move |label: &'static str, v: PromptDiffView| {
        let set = set_view.clone();
        button(ButtonVariant::Ghost, ButtonSize::Sm)
            .named(if v == PromptDiffView::Split {
                "prompt-diff-split"
            } else {
                "prompt-diff-inline"
            })
            .child(text(label))
            .on_click(move |_| set(v))
            .into_div()
            .aria_pressed(move || Some(view.get() == v))
            .background(move || {
                if view.get() == v {
                    c.get().fill_active
                } else {
                    gui::Color::TRANSPARENT
                }
            })
    };
    div()
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(8.0)
        .padding_x(14.0)
        .padding_y(10.0)
        .border_bottom(1.0)
        .border_color(move || c.get().border)
        .child(
            div()
                .display(Display::Flex)
                .align_items(Align::Center)
                .gap(10.0)
                .child(
                    text_bound(move || data.with(|p| format!("{} → {}", p.before_label, p.after_label)))
                        .named("prompt-diff-labels")
                        .text_size(13.0)
                        .font_weight(500)
                        .text_color(move || c.get().fg),
                )
                .child(
                    text_bound(move || stats.with(|s| format!("+{} −{} words", s.added, s.removed)))
                        .named("prompt-diff-stats")
                        .aria_label(move || {
                            stats.with(|s| Some(format!("{} words added, {} removed", s.added, s.removed)))
                        })
                        .text_size(12.0)
                        .tabular_nums(true)
                        .text_color(move || c.get().fg_muted),
                )
                .child(div().flex_grow(1.0))
                .child(
                    div()
                        .role(Role::Group)
                        .aria_label("Layout")
                        .display(Display::Flex)
                        .gap(2.0)
                        .child(view_button("Inline", PromptDiffView::Inline))
                        .child(view_button("Split", PromptDiffView::Split)),
                )
                .child(
                    button(ButtonVariant::Outline, ButtonSize::Sm)
                        .named("prompt-diff-whitespace")
                        .child(text("Ignore spacing"))
                        .on_click(move |_| toggle_ws())
                        .into_div()
                        .aria_pressed(move || Some(ws.get())),
                ),
        )
        .child(show(
            move || stats.with(|s| !s.variables_added.is_empty() || !s.variables_removed.is_empty()),
            move || {
                div()
                    .named("prompt-diff-variables")
                    .role(Role::List)
                    .aria_label("Variables changed")
                    .display(Display::Flex)
                    .flex_wrap(true)
                    .gap(6.0)
                    .child(each(
                        move || stats.with(|s| s.variables_added.clone()),
                        Clone::clone,
                        move |row| chip("prompt-diff-variable-added", DiffKind::Added)(&row.key()).role(Role::ListItem),
                    ))
                    .child(each(
                        move || stats.with(|s| s.variables_removed.clone()),
                        Clone::clone,
                        move |row| {
                            chip("prompt-diff-variable-removed", DiffKind::Removed)(&row.key()).role(Role::ListItem)
                        },
                    ))
            },
        ))
}

fn column(
    c: ChatcnHandle,
    data: Computed<PromptDiffProps>,
    parts: Computed<Vec<PromptDiffPart>>,
    open: Signal<Vec<usize>>,
    side: Option<DiffKind>,
) -> Div {
    let list = Computed::new(move || {
        let collapse = data.with(|p| p.collapse_unchanged);
        open.with(|o| parts.with(|ps| pieces(ps, side, collapse, o)))
    });
    div()
        .flex_grow(1.0)
        .flex_basis(0.0)
        .min_width(0.0)
        .padding(14.0)
        .background(move || c.get().card)
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(6.0)
        .child(show(
            move || side.is_some(),
            move || {
                text_bound(move || {
                    data.with(|p| {
                        if side == Some(DiffKind::Removed) {
                            p.before_label.clone()
                        } else {
                            p.after_label.clone()
                        }
                    })
                })
                .text_size(11.5)
                .text_color(move || c.get().fg_subtle)
            },
        ))
        .child(
            div()
                .named(match side {
                    None => "prompt-diff-text",
                    Some(DiffKind::Removed) => "prompt-diff-before",
                    Some(_) => "prompt-diff-after",
                })
                .display(Display::Flex)
                .flex_wrap(true)
                .align_items(Align::Baseline)
                .line_height(1.7)
                .child(each(
                    move || list.with(|l| (0..l.len()).collect::<Vec<_>>()),
                    |i| *i,
                    move |row| {
                        let i = row.key();
                        let piece = Computed::new(move || list.with(|l| l.get(i).cloned()).unwrap_or(Piece::Break));
                        dynamic_view(move || piece.get(), move |p| piece_view(c, open, p.clone()))
                    },
                )),
        )
}

fn piece_view(c: ChatcnHandle, open: Signal<Vec<usize>>, piece: Piece) -> Div {
    match piece {
        Piece::Break => div().width(pct(100.0)).height(0.0),
        Piece::Fold(n, hidden) => div().child(
            button(ButtonVariant::Ghost, ButtonSize::Sm)
                .named("prompt-diff-fold")
                .child(text(format!("… {hidden} unchanged words")))
                .on_click(move |_| open.update(|o| o.push(n))),
        ),
        Piece::Word(kind, w, first) => {
            let tone = move || match kind {
                DiffKind::Added => Some(c.get().status.green),
                DiffKind::Removed => Some(c.get().status.red),
                DiffKind::Same => None,
            };
            let mark = match (kind, first) {
                (DiffKind::Added, true) => Some("Added: "),
                (DiffKind::Removed, true) => Some("Removed: "),
                _ => None,
            };
            let mut d = div().position(Position::Relative).display(Display::Flex);
            if let Some(m) = mark {
                d = d.child(sr_text(move || m.to_owned()));
            }
            d.child(
                text(w)
                    .named(match kind {
                        DiffKind::Added => "prompt-diff-added",
                        DiffKind::Removed => "prompt-diff-removed",
                        DiffKind::Same => "prompt-diff-same",
                    })
                    .text_size(13.0)
                    .line_through(kind == DiffKind::Removed)
                    .background(move || tone().map_or(gui::Color::TRANSPARENT, |t| t.bg))
                    .text_color(move || tone().map_or(c.get().fg, |t| t.fg)),
            )
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kinds(p: &[PromptDiffPart]) -> Vec<(DiffKind, &str)> {
        p.iter().map(|x| (x.kind, x.text.as_str())).collect()
    }

    #[test]
    fn variables_stay_whole_and_a_reworded_run_is_one_swap() {
        assert_eq!(tokens("Hi {{name}}, ok"), vec!["Hi", " ", "{{name}}", ",", " ", "ok"]);
        let d = diff_prompts("Greet {{name}} now.", "Greet {{customer}} now.", false);
        assert_eq!(
            kinds(&d),
            vec![
                (DiffKind::Same, "Greet "),
                (DiffKind::Removed, "{{name}}"),
                (DiffKind::Added, "{{customer}}"),
                (DiffKind::Same, " now.")
            ]
        );
        let d = diff_prompts(
            "Refunds take five days to clear.",
            "Refunds take up to ten days.",
            false,
        );
        let removed: Vec<&str> = d
            .iter()
            .filter(|p| p.kind == DiffKind::Removed)
            .map(|p| p.text.as_str())
            .collect();
        assert_eq!(removed.len(), 1, "{d:?}");
        let s = diff_stats(
            "Hi {{a}} {{b}}",
            "Hi {{b}} {{c}}",
            &diff_prompts("Hi {{a}} {{b}}", "Hi {{b}} {{c}}", false),
        );
        assert_eq!(s.variables_added, vec!["c".to_owned()]);
        assert_eq!(s.variables_removed, vec!["a".to_owned()]);
    }

    #[test]
    fn ignore_spacing_treats_breaks_and_spaces_as_equal() {
        let d = diff_prompts("one two", "one\n\ntwo", true);
        assert!(d.iter().all(|p| p.kind == DiffKind::Same), "{d:?}");
        assert!(
            diff_prompts("one two", "one\ntwo", false)
                .iter()
                .any(|p| p.kind != DiffKind::Same)
        );
    }
}
