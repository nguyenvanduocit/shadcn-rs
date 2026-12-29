//! Editable text: the value, the caret and the selection, and the edits a
//! keyboard makes. Pure; [`TextField`] is the reactive state a text input
//! element binds to.

use std::collections::VecDeque;
use std::ops::Range;
use std::panic::Location;
use std::sync::Arc;

use crate::focus::FocusHandle;
use crate::reactive::Signal;
use crate::text::handle::End;
use crate::text::unit::{Grain, Place, Unit, nearest_word};
use history::{History, Kind};

mod chips;
mod history;
pub use chips::{ChipMap, InputChip};

/// What a password field shows for each character of its value.
const BULLET: char = '\u{2022}';

mod text_range {
    use super::{Location, Range};

    /// A range of UTF-8 bytes tied to the text revision it was computed against.
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
    pub struct TextRange {
        /// First byte of the range.
        pub start: usize,
        /// Byte immediately after the range.
        pub end: usize,
        /// Field value revision, or `None` to address the current text.
        pub revision: Option<u64>,
    }

    impl TextRange {
        /// Address bytes in the current text.
        #[must_use]
        pub fn new(r: Range<usize>) -> Self {
            Self {
                start: r.start,
                end: r.end,
                revision: None,
            }
        }

        /// Address bytes in the field value at `revision`.
        #[must_use]
        pub fn at(revision: u64, r: Range<usize>) -> Self {
            Self {
                start: r.start,
                end: r.end,
                revision: Some(revision),
            }
        }

        /// Convert Unicode scalar indices in `text` to byte offsets.
        #[must_use]
        pub fn from_chars(text: &str, r: Range<usize>) -> Self {
            Self::from_units(text, r, |_| 1)
        }

        /// Convert UTF-16 code unit offsets in `text` to byte offsets.
        /// An offset inside a surrogate pair remains inside the equivalent scalar.
        #[must_use]
        pub fn from_utf16(text: &str, r: Range<usize>) -> Self {
            Self::from_units(text, r, char::len_utf16)
        }

        fn from_units(text: &str, r: Range<usize>, units: impl Fn(char) -> usize) -> Self {
            let byte = |offset: usize| {
                let mut from = 0_usize;
                for (at, c) in text.char_indices() {
                    let to = from.saturating_add(units(c));
                    if offset < to {
                        return at.saturating_add(offset.saturating_sub(from));
                    }
                    from = to;
                }
                if offset == from { text.len() } else { usize::MAX }
            };
            let (start, end) = (byte(r.start), byte(r.end));
            if r.start > r.end && start == end {
                return Self::new(usize::MAX..usize::MAX);
            }
            Self::new(start..end)
        }

        pub(crate) fn validate(self, len: usize, site: &'static Location<'static>) -> Option<Range<usize>> {
            if self.end < self.start || self.end > len {
                crate::field::text_range_fault("text-range-out-of-bounds", site);
                return None;
            }
            Some(self.start..self.end)
        }
    }
}

pub use text_range::TextRange;

const RANGE_HISTORY: usize = 256;

/// One value edit, expressed in bytes of the value it replaced.
#[derive(Clone, Copy, Debug)]
struct Change {
    revision: u64,
    len: usize,
    at: usize,
    removed: usize,
    inserted: usize,
}

/// The value state of the frame that displays an input. In particular,
/// resolving an annotation may write the live field while this is held.
#[derive(Clone)]
pub(crate) struct RangeValue {
    rev: u64,
    len: usize,
    history: Option<Arc<VecDeque<Change>>>,
    // Kept only for masked fields that need a value-to-mask offset mapping.
    masked: Option<Arc<MaskedRanges>>,
}

/// A password field's frame retains offsets, without retaining its value.
struct MaskedRanges {
    chars: Vec<usize>,
    graphemes: Vec<usize>,
}

impl MaskedRanges {
    fn new(value: &str) -> Self {
        let mut analysis = parley_engine::Analysis::new();
        parley_engine::Analyzer::new().analyze(
            value,
            &parley_engine::AnalysisOptions::default(),
            &mut analysis,
            &parley_engine::AnalysisDataSources::new(None),
        );
        let (mut chars, mut graphemes) = (Vec::new(), Vec::new());
        for ((at, _), info) in value.char_indices().zip(analysis.char_info()) {
            chars.push(at);
            if info.is_grapheme_start() {
                graphemes.push(at);
            }
        }
        graphemes.push(value.len());
        Self { chars, graphemes }
    }

    fn shown(&self, range: Range<usize>) -> Range<usize> {
        let start = self.graphemes.partition_point(|&at| at <= range.start);
        let start = self.graphemes.get(start.saturating_sub(1)).copied().unwrap_or(0);
        let end = if range.is_empty() {
            start
        } else {
            let i = self.graphemes.partition_point(|&at| at < range.end);
            self.graphemes.get(i).copied().unwrap_or(range.end)
        };
        let bullets = |at| {
            self.chars
                .partition_point(|&byte| byte < at)
                .saturating_mul(BULLET.len_utf8())
        };
        bullets(start)..bullets(end)
    }
}

impl RangeValue {
    pub(crate) fn revision(&self) -> u64 {
        self.rev
    }

    pub(crate) fn map(&self, range: TextRange, site: &'static Location<'static>) -> Option<TextRange> {
        map_range(self.rev, self.len, self.history.as_deref(), range, site)
    }

    pub(crate) fn shown_range(&self, range: TextRange, shown: &Shown) -> Option<Range<usize>> {
        if range.revision != Some(self.rev) || shown.source.rev != self.rev {
            return None;
        }
        shown_range(range.start..range.end, shown, self.len, self.masked.as_deref())
    }
}

fn map_range(
    rev: u64,
    len: usize,
    history: Option<&VecDeque<Change>>,
    mut range: TextRange,
    site: &'static Location<'static>,
) -> Option<TextRange> {
    if let Some(revision) = range.revision
        && revision != rev
    {
        let history = history?;
        let first = history.iter().rposition(|c| c.revision == revision)?;
        if range.end < range.start || range.end > history.get(first)?.len {
            return None;
        }
        for c in history.iter().skip(first) {
            if c.at.saturating_add(c.removed) < range.start {
                range.start = range.start.saturating_sub(c.removed).saturating_add(c.inserted);
                range.end = range.end.saturating_sub(c.removed).saturating_add(c.inserted);
            } else if c.at <= range.end {
                return None;
            }
        }
    }
    range.validate(len, site)?;
    range.revision = Some(rev);
    Some(range)
}

/// Text with a caret and a selection anchor, both byte offsets on char boundaries.
///
/// Its text carries a content revision, new with each change to it (and
/// each text made): two edits of one revision hold the same text, so
/// what compares them, or reuses what was shown of one, compares no bytes.
#[derive(Debug, Default)]
pub struct TextEdit {
    chips: Option<fn(&str) -> Vec<InputChip>>,
    text: String,
    /// Its text's content revision ([`revision`]); 0 is the empty text's.
    rev: u64,
    /// Immutable across adopted snapshots until either value is edited.
    changes: Option<Arc<VecDeque<Change>>>,
    /// Where typing goes.
    pub caret: usize,
    /// The other end of the selection; equal to `caret` when nothing is selected.
    pub anchor: usize,
    /// What an input method is composing at the caret, not yet part of `text`.
    preedit: Option<Preedit>,
    /// The revision of the composition's text: new with each text the
    /// input method composes, kept as only its caret moves.
    composition: u64,
    /// What its edits replaced, to undo: none until the first one.
    history: Option<Arc<History>>,
    /// What its selection was begun with, and its text's revision then
    /// ([`Self::grain`]).
    begun: Option<(Grain, u64)>,
    /// The selection a finger made, its two ends and its text's revision: any
    /// other selection has no handles ([`Self::has_handles`]).
    held: Option<(usize, usize, u64)>,
}

impl Clone for TextEdit {
    fn clone(&self) -> Self {
        Self {
            chips: self.chips,
            text: copied(&self.text),
            rev: self.rev,
            changes: self.changes.clone(),
            caret: self.caret,
            anchor: self.anchor,
            preedit: self.preedit.clone(),
            composition: self.composition,
            history: self.history.clone(),
            begun: self.begun,
            held: self.held,
        }
    }
}

impl PartialEq for TextEdit {
    /// By revision: the same revision is the same text, unread.
    fn eq(&self, other: &Self) -> bool {
        self.rev == other.rev
            && self.caret == other.caret
            && self.anchor == other.anchor
            && self.composition == other.composition
            && self.preedit == other.preedit
            && self.has_handles() == other.has_handles()
    }
}

impl Eq for TextEdit {}

/// A new content revision, never one given before.
fn revision() -> u64 {
    /// The revisions given, numbered.
    static NEXT: crate::engine::IdKind = crate::engine::IdKind::new("text revision");
    crate::engine::unique_id(&NEXT)
}

/// A copy of a field's text: every copy the edit path makes goes through
/// here, counted ([`text_copies`]).
pub(crate) fn copied<T: for<'a> From<&'a str>>(text: &str) -> T {
    TEXT_COPIES.with(|n| n.set(n.get().saturating_add(1)));
    T::from(text)
}

/// What a text field shows: its value with any composition in it (or a
/// password's bullets), and the caret and the selection's anchor there.
/// Its text is shared by the frame, its leaf and what reads it, and made
/// again only when what it is made from changes ([`TextEdit::composed`]):
/// a caret moved or a field scrolled copies and compares none of it.
#[derive(Clone, Debug, Eq, Default)]
pub struct Shown {
    map: Option<ChipMap>,
    /// Displayed text including the current composition or password masking.
    pub text: std::sync::Arc<str>,
    /// Byte offset of the caret in the displayed text.
    pub caret: usize,
    /// Byte offset of the selection's fixed endpoint in the displayed text.
    pub anchor: usize,
    /// What its text was made from.
    source: Source,
}

impl Shown {
    pub(crate) fn same_source(&self, other: &Self) -> bool {
        self.source == other.source
    }

    /// How an offset in this text falls in the value it shows
    /// ([`Offsets`]), `preedit` the range a composition takes in it.
    #[must_use]
    pub(crate) fn offsets(&self, preedit: Option<(usize, usize)>) -> Offsets {
        if let Some(map) = &self.map {
            return Offsets::Chips(map.clone());
        }
        if self.source.masked {
            return Offsets::Masked;
        }
        match (self.source.composing(), preedit) {
            (Some((_, start, end)), Some((a, b))) => Offsets::Composed {
                start,
                shown: b.saturating_sub(a),
                replaced: end.saturating_sub(start),
            },
            _ => Offsets::Plain,
        }
    }
}

fn shown_range(
    mut range: Range<usize>,
    shown: &Shown,
    value_len: usize,
    masked: Option<&MaskedRanges>,
) -> Option<Range<usize>> {
    if let Some(map) = &shown.map {
        if shown
            .source
            .composing()
            .is_some_and(|(_, a, b)| a <= range.end && range.start <= b)
        {
            return None;
        }
        return Some(map.display(range.start)..map.display(range.end));
    }
    if let Some(masked) = masked {
        return Some(masked.shown(range));
    }
    if let Some((_, a, b)) = shown.source.composing() {
        if a <= range.end && range.start <= b {
            return None;
        }
        if b < range.start {
            let removed = b.saturating_sub(a);
            let inserted = shown.text.len().checked_sub(value_len.checked_sub(removed)?)?;
            range.start = range.start.checked_sub(removed)?.checked_add(inserted)?;
            range.end = range.end.checked_sub(removed)?.checked_add(inserted)?;
        }
    }
    Some(range)
}

/// How an offset in what a field showed falls in its value: the one map
/// from shown text to value, a pure function of what was shown, so an
/// event routed in a frame lands where that frame showed it, whatever the
/// field shows now (revealed, masked, its composition ended since).
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub enum Offsets {
    /// Atomic labels with optional composition.
    Chips(ChipMap),
    /// The value as it is.
    #[default]
    Plain,
    /// Each character of the value shown as one bullet: the `n`th bullet
    /// is the value's `n`th character.
    Masked,
    /// A composition `shown` bytes long at `start`, standing in for the
    /// `replaced` bytes of the value's selection there: inside it is where
    /// it starts, past it is past the selection.
    Composed {
        /// Byte position where the composition begins in the committed value.
        start: usize,
        /// Length in bytes of the displayed composition.
        shown: usize,
        /// Number of committed bytes replaced by the composition.
        replaced: usize,
    },
}

impl Offsets {
    /// Where `at` in the shown text falls in `value`.
    #[must_use]
    pub fn value_offset(&self, value: &str, at: usize) -> usize {
        match *self {
            Self::Chips(ref map) => map.value(at, None),
            Self::Plain => at,
            Self::Masked => {
                let nth = at.checked_div(BULLET.len_utf8()).unwrap_or(0);
                value.char_indices().nth(nth).map_or(value.len(), |(i, _)| i)
            }
            Self::Composed { start, shown, replaced } => {
                if at <= start {
                    at
                } else if at < start.saturating_add(shown) {
                    start
                } else {
                    at.saturating_sub(shown).saturating_add(replaced)
                }
            }
        }
    }
}

/// What a shown text is made from: the value's revision, the composition
/// in it (its revision, and where it is), and whether it is masked.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
struct Source {
    rev: u64,
    /// The composition's revision and the selection it stands in for.
    composition: (u64, usize, usize),
    active: bool,
    masked: bool,
}

/// What a [`Shown`] is, told by revisions, not by its text: the same mark
/// is the same text, caret and selection, and keeps no text alive.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct ShownMark {
    source: Source,
    caret: usize,
    anchor: usize,
}

impl Shown {
    pub(crate) fn mark(&self) -> ShownMark {
        ShownMark {
            source: self.source,
            caret: self.caret,
            anchor: self.anchor,
        }
    }

    /// The selected byte range, ordered.
    #[must_use]
    pub fn selection(&self) -> (usize, usize) {
        (self.caret.min(self.anchor), self.caret.max(self.anchor))
    }

    /// Whether the selection spans any text.
    #[must_use]
    pub fn has_selection(&self) -> bool {
        self.caret != self.anchor
    }
}

impl Source {
    fn composing(self) -> Option<(u64, usize, usize)> {
        self.active.then_some(self.composition)
    }
}
impl PartialEq for Shown {
    fn eq(&self, other: &Self) -> bool {
        self.caret == other.caret
            && self.anchor == other.anchor
            && self.map == other.map
            && same_text(&self.text, &other.text)
    }
}

/// Whether two shown texts are the same: shared, at once; else by their
/// bytes, counted in tests ([`TEXT_COMPARES`]).
pub(crate) fn same_text(a: &std::sync::Arc<str>, b: &std::sync::Arc<str>) -> bool {
    if std::sync::Arc::ptr_eq(a, b) {
        return true;
    }
    #[cfg(test)]
    TEXT_COMPARES.with(|n| n.set(n.get().saturating_add(1)));
    **a == **b
}

/// The text `last` showed, when it was made from `source`: what decides
/// it reads none of the text.
fn reuse(last: Option<&Shown>, source: Source) -> Option<std::sync::Arc<str>> {
    last.filter(|l| l.source == source)
        .map(|l| std::sync::Arc::clone(&l.text))
}

/// Text an input method is composing (macOS's marked text, a Telex syllable,
/// kana before conversion): shown at the caret, underlined, and part of the
/// value only once the input method commits it, as a browser's composition.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct Preedit {
    /// Uncommitted text currently supplied by the input method.
    pub text: String,
    /// The input method's caret in `text`, a byte range; `None` hides it.
    pub cursor: Option<(usize, usize)>,
}

impl Preedit {
    gui_api!(
        /// Set [`text`](Self::text).
        text: String => [],
        /// Set [`cursor`](Self::cursor).
        cursor: Option<(usize, usize)> => [const],
    );
}

impl TextEdit {
    /// Start editing the supplied value with a collapsed selection at its end.
    #[must_use]
    pub fn new(text: impl Into<String>) -> Self {
        let text = text.into();
        let end = text.len();
        Self {
            text,
            chips: None,
            rev: revision(),
            changes: None,
            caret: end,
            anchor: end,
            preedit: None,
            composition: 0,
            history: None,
            begun: None,
            held: None,
        }
    }

    /// Its text.
    #[must_use]
    pub fn text(&self) -> &str {
        &self.text
    }

    /// Its text's content revision: new with each change to it.
    #[must_use]
    pub fn revision(&self) -> u64 {
        self.rev
    }

    /// What an input method is composing at the caret, not yet part of
    /// its text.
    #[must_use]
    pub fn preedit(&self) -> Option<&Preedit> {
        self.preedit.as_ref()
    }

    /// Replace its text, keeping the caret and the selection where they
    /// still fall (on a char boundary at or before); a composition ends.
    /// The same text keeps its revision: nothing reading the value changes.
    /// Another one leaves nothing to undo: the edits made were on this one.
    pub fn set_text(&mut self, text: impl Into<String>) {
        let text = text.into();
        if text != self.text {
            self.text = text;
            self.rev = revision();
            self.changes = None;
            self.history = None;
        }
        self.preedit = None;
        let (caret, anchor) = (self.boundary(self.caret), self.boundary(self.anchor));
        (self.caret, self.anchor) = (caret, anchor);
    }

    /// `at`, clamped to its text and moved back to a char boundary.
    fn boundary(&self, at: usize) -> usize {
        let mut at = at.min(self.text.len());
        while !self.text.is_char_boundary(at) {
            at = at.saturating_sub(1);
        }
        at
    }

    /// Record one replacement under the old revision, then give the new value a revision.
    fn changed(&mut self, at: usize, removed: usize, inserted: usize) {
        let history = Arc::make_mut(self.changes.get_or_insert_with(|| Arc::new(VecDeque::new())));
        if history.len() == RANGE_HISTORY {
            history.pop_front();
        }
        history.push_back(Change {
            revision: self.rev,
            len: self.text.len().saturating_sub(inserted).saturating_add(removed),
            at,
            removed,
            inserted,
        });
        self.rev = revision();
    }

    /// Map a byte range through edits made since its revision. Edits touching
    /// the range, or replacing the whole value, make an older answer stale.
    #[track_caller]
    #[cfg(test)]
    fn map_range(&self, range: TextRange) -> Option<TextRange> {
        self.map_range_at(range, Location::caller())
    }

    fn map_range_at(&self, range: TextRange, site: &'static Location<'static>) -> Option<TextRange> {
        map_range(self.rev, self.text.len(), self.changes.as_deref(), range, site)
    }

    pub(crate) fn range_value(&self, shown: &Shown, previous: Option<&RangeValue>) -> RangeValue {
        if let Some(previous) = previous.filter(|p| p.rev == self.rev && p.masked.is_some() == shown.source.masked) {
            return previous.clone();
        }
        RangeValue {
            rev: self.rev,
            len: self.text.len(),
            history: self.changes.clone(),
            masked: shown.source.masked.then(|| Arc::new(MaskedRanges::new(&self.text))),
        }
    }

    /// The selected byte range, ordered.
    #[must_use]
    pub fn selection(&self) -> (usize, usize) {
        (self.caret.min(self.anchor), self.caret.max(self.anchor))
    }

    /// Whether the selection spans any text.
    #[must_use]
    pub fn has_selection(&self) -> bool {
        self.caret != self.anchor
    }

    /// Borrow the selected range in reading order.
    #[must_use]
    pub fn selected_text(&self) -> &str {
        let (a, b) = self.selection();
        self.text.get(a..b).unwrap_or("")
    }

    /// Replace the selection with `s` and put the caret after it, as typing
    /// it does: edits typed soon after each other undo as one.
    pub fn insert(&mut self, s: &str) {
        self.put(s, (self.anchor, self.caret), Kind::Typed);
    }

    /// Delete the selection, or from the caret to `at` (where Backspace or
    /// Delete reaches, by the text's graphemes or words).
    pub fn delete_to(&mut self, at: usize) {
        let before = (self.anchor, self.caret);
        if !self.has_selection() {
            self.place(at, true);
        }
        self.put("", before, Kind::Typed);
    }

    /// Replace `range` with `with` and select from `anchor` to `caret`, all
    /// of it undone at once: a paste, or an edit its app makes (a line
    /// indented). Offsets are clamped to the text, on char boundaries.
    pub fn replace(&mut self, range: Range<usize>, with: &str, anchor: usize, caret: usize) {
        let before = (self.anchor, self.caret);
        self.preedit = None;
        self.place(range.start, false);
        self.place(range.end, true);
        self.put(with, before, Kind::Whole);
        self.place(anchor, false);
        self.place(caret, true);
        if let Some(history) = &mut self.history {
            Arc::make_mut(history).ended_at((self.anchor, self.caret));
        }
    }

    /// Replace the selection with `s`, undone at once.
    pub(crate) fn paste(&mut self, s: &str) {
        self.put(s, (self.anchor, self.caret), Kind::Whole);
    }

    /// Replace the selection with `s`, the caret after it, and record it as
    /// made from the selection `before`.
    fn put(&mut self, s: &str, before: history::Ends, kind: Kind) {
        let (a, b) = self.selection();
        let (a, b) = (self.boundary(a), self.boundary(b));
        let end = a.saturating_add(s.len());
        if a != b || !s.is_empty() {
            let step = history::Step {
                at: a,
                removed: self.text.get(a..b).unwrap_or_default().to_owned(),
                inserted: s.to_owned(),
                before,
                after: (end, end),
            };
            Arc::make_mut(self.history.get_or_insert_default()).record(step, kind, crate::clock::current_time());
            self.swap(a, b.saturating_sub(a), s);
        }
        (self.anchor, self.caret) = (end, end);
    }

    /// `with` in place of the `removed` bytes at `at`.
    fn swap(&mut self, at: usize, removed: usize, with: &str) {
        let end = at.saturating_add(removed);
        if self.text.get(at..end).is_some() {
            self.text.replace_range(at..end, with);
            self.changed(at, removed, with.len());
        }
    }

    /// Take the last step back, with the selection it was made from. `false`:
    /// there is none, or an input method is composing.
    pub fn undo(&mut self) -> bool {
        if self.preedit.is_some() {
            return false;
        }
        let Some(step) = self.history.as_mut().and_then(|h| Arc::make_mut(h).undo()) else {
            return false;
        };
        self.swap(step.at, step.inserted.len(), &step.removed);
        (self.anchor, self.caret) = step.before;
        true
    }

    /// Do the step undone last again. `false`: there is none, or an input
    /// method is composing.
    pub fn redo(&mut self) -> bool {
        if self.preedit.is_some() {
            return false;
        }
        let Some(step) = self.history.as_mut().and_then(|h| Arc::make_mut(h).redo()) else {
            return false;
        };
        self.swap(step.at, step.removed.len(), &step.inserted);
        (self.anchor, self.caret) = step.after;
        true
    }

    /// Whether [`Self::undo`] has a step to take back.
    #[must_use]
    pub fn can_undo(&self) -> bool {
        self.history.as_ref().is_some_and(|h| h.can_undo())
    }

    /// Whether [`Self::redo`] has a step to do again.
    #[must_use]
    pub fn can_redo(&self) -> bool {
        self.history.as_ref().is_some_and(|h| h.can_redo())
    }

    /// Forget the steps: nothing to undo from here.
    pub fn clear_history(&mut self) {
        self.history = None;
    }

    fn move_to(&mut self, at: usize, extend: bool) {
        self.caret = at;
        if !extend {
            self.anchor = at;
        }
    }

    /// Extend the selection to cover the whole value.
    pub fn select_all(&mut self) {
        self.anchor = 0;
        self.caret = self.text.len();
    }

    /// The edit as a password field shows it: a bullet per character (Chrome's
    /// `-webkit-text-security: disc`, U+2022), the caret and the selection on
    /// the same characters. Per character, as the caret moves; Chrome masks
    /// per grapheme, which differs only for a character built of several.
    /// Its text shared with `last` (what was shown before) when the same.
    #[must_use]
    pub fn masked(&self, last: Option<&Shown>) -> Shown {
        let bullets = |end: usize| {
            self.text
                .get(..end)
                .map_or(0, |s| s.chars().count())
                .saturating_mul(BULLET.len_utf8())
        };
        let source = Source {
            rev: self.rev,
            composition: (0, 0, 0),
            active: false,
            masked: true,
        };
        let text = reuse(last, source).unwrap_or_else(|| BULLET.to_string().repeat(self.text.chars().count()).into());
        Shown {
            text,
            caret: bullets(self.caret),
            anchor: bullets(self.anchor),
            source,
            map: None,
        }
    }

    /// Where an offset `at` in [`Self::masked`] falls in this text.
    #[must_use]
    pub fn unmasked(&self, at: usize) -> usize {
        Offsets::Masked.value_offset(&self.text, at)
    }

    /// Show `preedit` in place of the selection; an empty one ends the
    /// composition with nothing typed. The value and the selection are
    /// untouched until it commits: cancelled, they are as they were.
    pub fn compose(&mut self, preedit: Preedit) {
        if preedit.text.is_empty() {
            self.preedit = None;
            return;
        }
        match &mut self.preedit {
            // Only its caret moved: the composition's text stays.
            Some(p) if p.text == preedit.text => p.cursor = preedit.cursor,
            _ => {
                self.preedit = Some(preedit);
                self.composition = revision();
            }
        }
    }

    /// End the composition with nothing typed (what the input is changed
    /// under it: made read-only, its selection set by a screen reader).
    pub fn end_composition(&mut self) {
        self.preedit = None;
    }

    /// End the composition with what it shows typed, as the platform's own
    /// fields do when the user clicks or goes elsewhere. Whether there was
    /// one.
    pub(crate) fn finish_composition(&mut self) -> bool {
        let Some(p) = self.preedit.take() else { return false };
        self.paste(&p.text);
        true
    }

    /// End the composition with `s`, undone at once; with none, `s` is typed
    /// as a key types it (a phone's keyboard commits each letter).
    pub fn commit(&mut self, s: &str) {
        if self.preedit.take().is_some() {
            self.paste(s);
        } else {
            self.insert(s);
        }
    }

    /// The edit as it shows while composing: the preedit in place of the
    /// selection, the caret where the input method puts it, and the byte
    /// range the preedit takes there. Its text `last`'s (what was shown
    /// before) when made from the same revisions: told without reading the
    /// text or building any, so a caret moved, by a key or the input
    /// method, copies and compares nothing.
    #[must_use]
    pub fn composed(&self, last: Option<&Shown>) -> (Shown, Option<(usize, usize)>) {
        let (a, b) = self.selection();
        let source = Source {
            rev: self.rev,
            composition: self.preedit.as_ref().map_or((0, 0, 0), |_| (self.composition, a, b)),
            active: self.preedit.is_some(),
            masked: false,
        };
        let text = reuse(last, source);
        let Some(p) = &self.preedit else {
            let shown = Shown {
                text: text.unwrap_or_else(|| copied(&self.text)),
                caret: self.caret,
                anchor: self.anchor,
                source,
                map: None,
            };
            return (shown, None);
        };
        let (start, end) = (a, a.saturating_add(p.text.len()));
        let text = text.unwrap_or_else(|| {
            let mut text: String = copied(&self.text);
            text.replace_range(a..b, &p.text);
            text.into()
        });
        let caret = p
            .cursor
            .map_or(end, |(_, to)| start.saturating_add(to.min(p.text.len())));
        let shown = Shown {
            text,
            caret,
            anchor: caret,
            source,
            map: None,
        };
        (shown, Some((start, end)))
    }

    pub(crate) fn displayed_offset(&self, at: usize, from: Option<usize>) -> usize {
        if self.chips.is_some()
            && let Some(map) = self.displayed(None).0.map
        {
            return map.value(at, from);
        }
        self.uncomposed(at)
    }

    /// Where an offset `at` in [`Self::composed`] falls in this text: inside
    /// the preedit is where it starts, past it is past the selection it
    /// stands in for.
    #[must_use]
    pub fn uncomposed(&self, at: usize) -> usize {
        let Some(p) = &self.preedit else { return at };
        let (a, b) = self.selection();
        Offsets::Composed {
            start: a,
            shown: p.text.len(),
            replaced: b.saturating_sub(a),
        }
        .value_offset(&self.text, at)
    }

    /// Put the caret at `at` (clamped to a char boundary), as a click does.
    pub fn place(&mut self, at: usize, extend: bool) {
        self.move_to(self.boundary(at), extend);
    }

    /// Select `range` by `unit`: what a press selected, which it and a Shift
    /// press after it go on from ([`Self::reach`]).
    pub(crate) fn begin(&mut self, unit: Unit, range: Range<usize>) {
        self.place(range.start, false);
        self.place(range.end, true);
        self.expand_chips();
        self.begun = Some((Grain::new(unit, self.anchor..self.caret), self.rev));
        self.held = None;
    }

    /// What its selection was begun with, while its fixed end is still an end
    /// of that; else its fixed end alone.
    fn grain(&self) -> Grain {
        self.begun
            .filter(|(g, rev)| *rev == self.rev && [g.from, g.to].contains(&self.anchor))
            .map_or(Grain::new(Unit::Character, self.anchor..self.anchor), |(grain, _)| {
                grain
            })
    }

    /// Extend the selection to `at` by the unit it was begun with.
    pub(crate) fn reach(&mut self, at: Place) {
        let grain = self.grain();
        (self.anchor, self.caret) = grain.reach(&grain.unit.around(&self.text, at));
        self.expand_chips();
    }

    /// Give the ends of what is selected handles: a finger selected it.
    pub(crate) fn give_handles(&mut self) {
        self.held = Some((self.anchor, self.caret, self.rev));
    }

    /// Whether what is selected has handles at its ends.
    pub(crate) fn has_handles(&self) -> bool {
        self.has_selection() && self.preedit.is_none() && self.held == Some((self.anchor, self.caret, self.rev))
    }

    /// Hold the selection by its `end`, which moves by the character from
    /// here on ([`Self::reach_held`]); the other stays.
    pub(crate) fn hold_end(&mut self, end: End) {
        let (from, to) = self.selection();
        (self.anchor, self.caret) = match end {
            End::First => (to, from),
            End::Last => (from, to),
        };
        self.begun = Some((Grain::new(Unit::Character, self.anchor..self.anchor), self.rev));
        self.give_handles();
    }

    /// Bring what a finger `holds` to `at`. An end it holds leaves something
    /// selected: at the other end it stays where it is. Whether what is
    /// selected is another now.
    pub(crate) fn reach_held(&mut self, at: Place, holds: Holds) -> bool {
        if holds == Holds::Caret {
            self.begin(Unit::Character, at.caret..at.caret);
            return false;
        }
        let was = (self.anchor, self.caret);
        self.reach(at);
        if holds == Holds::End && !self.has_selection() {
            (self.anchor, self.caret) = was;
        }
        self.give_handles();
        (self.anchor, self.caret) != was
    }

    /// Select the word nearest the caret, for a finger; whether there is one.
    pub(crate) fn select_word(&mut self) -> bool {
        let Some(word) = nearest_word(&self.text, self.caret) else {
            return false;
        };
        self.begin(Unit::Word, word);
        self.give_handles();
        true
    }

    /// Extend the selection to `at` as a Shift press there does. On macOS and
    /// iOS a selection has two ends and no direction: the one farther from
    /// the press stays.
    pub(crate) fn reach_pressed(&mut self, at: Place) {
        let (from, to) = self.selection();
        if APPLE && self.has_selection() {
            let far = if at.caret.abs_diff(from) <= at.caret.abs_diff(to) {
                to
            } else {
                from
            };
            let grain = self.grain();
            if far != self.anchor && ![grain.from, grain.to].contains(&far) {
                self.begun = Some((Grain::new(grain.unit, far..far), self.rev));
            }
            self.anchor = far;
        }
        self.reach(at);
    }

    /// Whether a key that extends the selection back (`true`) or on moves its
    /// fixed end: one that is just what a press selected by the word or the
    /// paragraph has no direction yet on macOS, and grows the way of the key.
    pub(crate) fn turns(&self, back: bool) -> bool {
        let grain = self.grain();
        APPLE
            && grain.unit != Unit::Character
            && self.selection() == (grain.from, grain.to)
            && back != (self.caret < self.anchor)
    }

    /// The bounds of the caret's paragraph, between two line breaks.
    pub(crate) fn paragraph(&self) -> (usize, usize) {
        let (before, after) = self.text.split_at_checked(self.caret).unwrap_or((&self.text, ""));
        (
            before.rfind('\n').map_or(0, |i| i.saturating_add(1)),
            after
                .find('\n')
                .map_or(self.text.len(), |i| self.caret.saturating_add(i)),
        )
    }

    /// Move the fixed end of the selection from here on.
    pub(crate) fn flip(&mut self) {
        std::mem::swap(&mut self.anchor, &mut self.caret);
    }
}

/// What a finger held on a text input moves.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Holds {
    /// The end of what it selected as it was held, by the unit it began with.
    Selection,
    /// An end of what was selected before, by its handle.
    End,
    /// The caret: nothing is selected.
    Caret,
}

/// Whether a selection is made as macOS and iOS have it.
pub(crate) const APPLE: bool = cfg!(any(target_os = "macos", target_os = "ios"));

/// The state behind one text input: its edit, its focus, and how it
/// scrolls (`FieldView`), as Compose's `TextFieldState` holds its
/// scroll: living as long as the handle (its signals' scope). One field
/// shows it at a time (its focus, its input method and its caret are one
/// node's): two views of one text are two `TextField`s bound to the same
/// model, each with its own caret, selection and scroll.
///
/// What reads its value alone (a model bound to it, a filter, a form)
/// reads it through [`TextField::with_value`] or [`TextField::text`]: they
/// follow the value's revision, so a caret moved, a selection made or a
/// composition shown wakes none of them. [`TextField::edit`] carries the
/// caret and the selection too; reading it is reading all of them.
#[derive(Clone, Copy, PartialEq)]
pub struct TextField {
    /// Reactive editing state shared by the view and its controller.
    pub edit: Signal<TextEdit>,
    /// Handle used to focus this field.
    pub focus: FocusHandle,
    pub(crate) view: Signal<FieldView>,
    /// The value's revision ([`TextEdit::revision`]): what reads the value
    /// alone follows this, not the edit.
    value: crate::reactive::Computed<u64>,
}

impl TextField {
    /// Create a field and focus handle for the supplied starting text.
    #[must_use]
    pub fn new(text: impl Into<String>) -> Self {
        let edit = Signal::new(TextEdit::new(text));
        Self {
            edit,
            focus: FocusHandle::new(),
            view: Signal::new(FieldView::default()),
            value: crate::reactive::Computed::new(move || edit.with(TextEdit::revision)),
        }
    }

    /// Whether its scope still holds it: one disposed is read no more.
    #[must_use]
    pub fn is_alive(&self) -> bool {
        self.edit.is_alive() && self.view.is_alive() && self.value.is_alive()
    }

    /// Its value's revision (reactive: only as the value changes).
    #[must_use]
    pub fn revision(&self) -> u64 {
        self.value.get()
    }

    pub(crate) fn map_range(&self, range: TextRange, site: &'static Location<'static>) -> Option<TextRange> {
        if !self.is_alive() {
            return None;
        }
        self.value.with(|_| ());
        self.edit.with_untracked(|edit| edit.map_range_at(range, site))
    }

    /// Read its value (reactive: only as the value changes, not its caret,
    /// its selection or a composition), copying none of it.
    pub fn with_value<R>(&self, f: impl FnOnce(&str) -> R) -> R {
        self.value.with(|_| ());
        self.edit.with_untracked(|e| f(&e.text))
    }

    /// The current value, a copy (reactive: only as the value changes).
    #[must_use]
    pub fn text(&self) -> String {
        self.with_value(copied)
    }

    /// Replace the value and put the caret at its end; focused, the
    /// caret is brought into view, as an edit by hand brings it. The value
    /// it has already keeps its revision (what reads the value is not
    /// told); with the caret at its end and nothing composed, it is no
    /// change at all.
    pub fn set_text(&self, text: impl Into<String>) {
        let text = text.into();
        let end = text.len();
        let (same, still) = self.edit.with_untracked(|e| {
            let same = e.text == text;
            (same, same && e.caret == end && e.anchor == end && e.preedit.is_none())
        });
        if still {
            return;
        }
        if same {
            self.edit.update(|e| {
                e.preedit = None;
                e.place(end, false);
            });
        } else {
            self.edit.update(|e| {
                let chips = e.chips;
                *e = TextEdit::new(text);
                e.chips = chips;
            });
        }
        // The caret reveal is for this edit only.
        if crate::untracked(|| self.focus.is_focused()) {
            self.reveal();
        }
    }

    /// [`TextEdit::replace`], as an edit by hand: its caret is brought into
    /// view.
    pub fn replace(&self, range: Range<usize>, with: &str, anchor: usize, caret: usize) {
        self.edit.update(|e| e.replace(range, with, anchor, caret));
        self.reveal();
    }

    /// Whether [`Self::undo`] has an edit to take back (reactive).
    #[must_use]
    pub fn can_undo(&self) -> bool {
        self.edit.with(TextEdit::can_undo)
    }

    /// Whether [`Self::redo`] has an edit to do again (reactive).
    #[must_use]
    pub fn can_redo(&self) -> bool {
        self.edit.with(TextEdit::can_redo)
    }

    /// Take the last edit back and bring its caret into view. `false`: there
    /// is none to take back.
    pub fn undo(&self) -> bool {
        self.stepped(TextEdit::can_undo, TextEdit::undo)
    }

    /// Do the edit undone last again and bring its caret into view.
    /// `false`: there is none.
    pub fn redo(&self) -> bool {
        self.stepped(TextEdit::can_redo, TextEdit::redo)
    }

    fn stepped(&self, can: fn(&TextEdit) -> bool, step: fn(&mut TextEdit) -> bool) -> bool {
        // Asked first: an update wakes what reads the edit.
        if !self.edit.with_untracked(can) {
            return false;
        }
        let mut done = false;
        self.edit.update(|e| done = step(e));
        if done {
            self.reveal();
        }
        done
    }

    /// Bring its caret into view as it is next laid out
    /// ([`crate::layout::caret_reveal`]), in its field's box as it is then:
    /// every way of editing it (a key, an input method, a screen reader, a
    /// setter) asks alike. An ask is a new generation: a layout that read
    /// an older one takes only that, never a newer.
    pub(crate) fn reveal(&self) {
        self.view.update(|v| v.reveal = v.reveal.wrapping_add(1));
    }

    /// Its content's scroll offset, in pixels.
    #[cfg(test)]
    pub(crate) fn offset(&self) -> (f32, f32) {
        crate::compositor::motion::px2(self.pos())
    }

    /// Its content's scroll position, exactly ([`crate::compositor::motion`]).
    pub(crate) fn pos(&self) -> crate::compositor::motion::Exact {
        self.view.with_untracked(|v| v.pos)
    }

    /// How many times the UI side jumped its content
    /// ([`FieldView::generation`]).
    pub(crate) fn scroll_generation(&self) -> u64 {
        self.view.with_untracked(|v| v.generation)
    }

    /// Scroll its content to `offset` as a program's jump does, unless it
    /// is there.
    #[cfg(test)]
    pub(crate) fn scroll_to(&self, offset: (f32, f32)) {
        self.put(crate::compositor::motion::units2(offset), crate::scroll::Move::Jump);
    }

    /// Put its content at `pos`, as a jump (a new generation) or a
    /// rebase ([`crate::scroll::Move`], the one rule for both kinds),
    /// unless it is there: an assignment, the last made wins (ADR-0032).
    fn put(&self, pos: crate::compositor::motion::Exact, kind: crate::scroll::Move) {
        if self.pos() == pos {
            return;
        }
        let jump = kind == crate::scroll::Move::Jump;
        self.view.update(|v| {
            v.pos = pos;
            if jump {
                v.generation = v.generation.wrapping_add(1);
            }
        });
    }

    /// The compositor's scroll taken in put its content at `pos`
    /// ([`crate::interact::InputState::take_scroll`]): no new generation.
    pub(crate) fn synced(&self, pos: crate::compositor::motion::Exact) {
        if self.pos() != pos {
            self.view.update(|v| v.pos = pos);
        }
    }

    /// Laid out at `pos`, having taken reveals up to generation
    /// `applied` (a newer ask stays to be taken). A reveal it took that
    /// moved its content is the UI's own write, a jump (what the
    /// compositor flings there stops, ADR-0032 I4); a position only
    /// clamped (its text shrank under it) is not.
    pub(crate) fn settled(&self, pos: crate::compositor::motion::Exact, applied: u64) {
        let revealed = self.view.with_untracked(|v| v.applied != applied);
        if revealed {
            self.put(pos, crate::scroll::Move::Jump);
            self.view.update(|v| v.applied = applied);
        } else {
            self.put(pos, crate::scroll::Move::Rebase);
        }
    }
}

/// How a text field's content is scrolled: its position, and the caret
/// reveals asked (a generation) and taken.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct FieldView {
    /// Exactly ([`crate::compositor::motion`]): its pixels are drawn.
    pub pos: crate::compositor::motion::Exact,
    /// Bumped by each ask to bring the caret into view.
    pub reveal: u64,
    /// The last generation its field took.
    pub applied: u64,
    /// Bumped each time the UI side jumps its content (its own scroll to a
    /// place, a reveal that moved it), never by the compositor's scroll
    /// taken in: the field's [`crate::layout::Scroll::generation`], which
    /// stops what the compositor flings there (ADR-0032 I4), as a scroll
    /// container's handle has its own ([`crate::ScrollHandle`]).
    pub generation: u64,
}

#[cfg_attr(
    not(test),
    expect(clippy::derivable_impls, reason = "a test build counts the views made here")
)]
impl Default for FieldView {
    fn default() -> Self {
        #[cfg(test)]
        VIEWS.with(|n| n.set(n.get().saturating_add(1)));
        Self {
            pos: (0, 0),
            reveal: 0,
            applied: 0,
            generation: 0,
        }
    }
}

#[cfg(test)]
impl Drop for FieldView {
    fn drop(&mut self) {
        // At the thread's end, the count may be gone before the view.
        VIEWS.try_with(|n| n.set(n.get().saturating_sub(1))).unwrap_or_default();
    }
}

#[cfg(test)]
crate::engine::engine_local! {
    /// Field views alive on this thread ([`FieldView::live`]).
    [Fork] static VIEWS: std::cell::Cell<isize> = const { std::cell::Cell::new(0) };
    /// Times the list placing fields fills grew ([`crate::layout::LayoutTree::swap_fields`]).
    [Fork] pub(crate) static FIELD_GROWS: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
    /// Times two shown texts were compared by their bytes ([`same_text`]).
    [Fork] pub(crate) static TEXT_COMPARES: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

crate::engine::engine_local! {
    /// Times the edit path copied a field's text on this thread
    /// ([`copied`], [`text_copies`]).
    [Fork] pub(crate) static TEXT_COPIES: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

/// How many times a field's text was copied on this thread (a value read
/// out with [`TextField::text`], an edit cloned, what a field shows made
/// anew): what reads only the value, or only moves the caret, adds none.
#[must_use]
pub fn text_copies() -> u64 {
    TEXT_COPIES.with(std::cell::Cell::get)
}

#[cfg(test)]
impl FieldView {
    /// How many field views live on this thread.
    pub(crate) fn live() -> isize {
        VIEWS.with(std::cell::Cell::get)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Undo brings back the text and the selection of before the step: typing
    // is one step up to a pause, a line break or a caret moved; a paste, a
    // composition and an app's own edit are each one; a setter ends them all.
    #[test]
    fn undo_joins_typing_and_splits_on_moves() {
        let at = |ms| crate::clock::script(std::time::Duration::from_millis(ms));
        let state = |e: &TextEdit| (e.text().to_owned(), e.anchor, e.caret);
        let typed = |e: &mut TextEdit, s: &str| s.chars().for_each(|c| e.insert(&c.to_string()));
        at(0);
        let mut e = TextEdit::new("");
        let mut steps = vec![state(&e)];
        typed(&mut e, "helo");
        e.delete_to(3);
        typed(&mut e, "lo");
        steps.push(state(&e));
        at(1500);
        typed(&mut e, " you");
        steps.push(state(&e));
        e.insert("\n");
        steps.push(state(&e));
        typed(&mut e, "é");
        steps.push(state(&e));
        // Typed over a selection made backwards.
        e.place(5, false);
        e.place(0, true);
        steps.push(state(&e));
        typed(&mut e, "Hi");
        steps.push(state(&e));
        e.paste(" to");
        steps.push(state(&e));
        e.compose(Preedit {
            text: "日".into(),
            cursor: None,
        });
        assert!(!e.undo(), "a composition is not undone under its input method");
        e.commit("日本");
        steps.push(state(&e));
        // An app's own edit, with the selection it leaves.
        e.replace(0..2, "    Hi", 4, 6);
        steps.push(state(&e));

        // The caret moved between two steps is where the second undoes to.
        let moved = steps.remove(4);
        assert_eq!(moved.0, steps[4].0);
        for want in steps.iter().rev().skip(1) {
            assert!(e.undo());
            assert_eq!(&state(&e), want);
        }
        assert!(!e.undo());
        for want in steps.iter().skip(1) {
            assert!(e.redo());
            assert_eq!(e.text(), want.0);
        }
        assert!(!e.redo());
        assert_eq!((e.anchor, e.caret), (4, 6));

        // An edit after an undo leaves nothing to do again; another text, nothing to undo.
        e.undo();
        e.insert("x");
        assert!(!e.can_redo() && e.can_undo());
        e.set_text("other");
        assert!(!e.can_undo());
    }

    // D258 classes 9, 13 and 19: invalid current offsets, bounded history,
    // and late answers through insertions, replacements and whole-value sets.
    #[test]
    fn text_range_history_maps_late_answers_and_rejects_touched_ranges() {
        let mut edit = TextEdit::new("aa target zz");
        let revision = edit.revision();
        let range = crate::TextRange::at(revision, 3..9);
        edit.place(1, false);
        edit.place(2, true);
        edit.insert("new");
        assert_eq!(
            edit.map_range(range),
            Some(crate::TextRange::at(edit.revision(), 5..11))
        );
        edit.place(edit.text().len(), false);
        edit.insert("!");
        assert_eq!(
            edit.map_range(range),
            Some(crate::TextRange::at(edit.revision(), 5..11))
        );
        for at in [5, 7, 11] {
            let mut changed = edit.clone();
            changed.place(at, false);
            changed.insert("x");
            assert_eq!(changed.map_range(range), None, "touch at {at}");
        }
        assert_eq!(edit.map_range(crate::TextRange::new(0..usize::MAX)), None);
        assert_eq!(
            edit.map_range(crate::TextRange {
                start: 2,
                end: 1,
                revision: None
            }),
            None
        );
        edit.set_text("aa target zz");
        assert_eq!(edit.map_range(range), None, "setting the whole value is a barrier");
    }

    #[test]
    fn text_range_history_retains_256_edits_and_ignores_other_fields() {
        let mut edit = TextEdit::new("target ");
        let original = crate::TextRange::at(edit.revision(), 0..6);
        let other = TextEdit::new("target ");
        for _ in 0..256 {
            edit.insert("!");
        }
        assert_eq!(
            edit.map_range(original),
            Some(crate::TextRange::at(edit.revision(), 0..6))
        );
        assert_eq!(edit.map_range(crate::TextRange::at(other.revision(), 0..6)), None);
        edit.insert("!");
        assert_eq!(edit.map_range(original), None);
    }

    #[test]
    fn text_range_offsets_cover_utf16_and_composition() {
        let text = "a👩‍💻z";
        assert_eq!(crate::TextRange::from_chars(text, 1..4), crate::TextRange::new(1..12));
        assert_eq!(crate::TextRange::from_utf16(text, 1..6), crate::TextRange::new(1..12));
        assert_eq!(crate::TextRange::from_utf16(text, 2..3), crate::TextRange::new(2..5));
        let mut edit = TextEdit::new("aa target zz");
        let old = crate::TextRange::at(edit.revision(), 3..9);
        edit.place(1, false);
        edit.compose(Preedit {
            text: "日本".into(),
            cursor: None,
        });
        let (shown, _) = edit.composed(None);
        assert_eq!(edit.range_value(&shown, None).shown_range(old, &shown), Some(9..15));
        edit.place(3, false);
        let (shown, _) = edit.composed(None);
        assert_eq!(edit.range_value(&shown, None).shown_range(old, &shown), None);
        edit.commit("日本");
        assert_eq!(edit.map_range(old), None);
        let edit = TextEdit::new(text);
        let masked = edit.masked(None);
        let range = crate::TextRange::at(edit.revision(), 2..3);
        assert_eq!(edit.range_value(&masked, None).shown_range(range, &masked), Some(3..12));
    }

    #[test]
    fn typing_replaces_the_selection_and_deleting_keeps_char_boundaries() {
        let mut e = TextEdit::new("chào");
        // Backspace reaches the previous character's start (`TextSystem::step`).
        e.delete_to(e.text.len() - 1);
        assert_eq!(e.text, "chà");
        e.place(1, false);
        e.place(2, true);
        assert_eq!(e.selected_text(), "h");
        e.insert("H");
        assert_eq!(e.text, "cHà");
        e.select_all();
        e.insert("x");
        assert_eq!((e.text.as_str(), e.caret), ("x", 1));
    }

    #[test]
    fn a_masked_edit_keeps_its_caret_and_selection_on_the_same_characters() {
        let mut e = TextEdit::new("pässw");
        e.place(1, false);
        e.place(3, true);
        let m = e.masked(None);
        assert_eq!(&*m.text, "•••••");
        let (a, b) = m.selection();
        assert_eq!(&m.text[a..b], "•");
        assert_eq!(e.unmasked(m.caret), e.caret);
        assert_eq!(e.unmasked(m.text.len()), e.text.len());
        // Masked again, the caret moved: the same bullets, shared.
        e.place(4, false);
        let again = e.masked(Some(&m));
        assert!(std::sync::Arc::ptr_eq(&again.text, &m.text));
        assert_eq!(e.unmasked(again.caret), e.caret);
    }
}
