//! What a selection is made and extended by (ADR-0059): a character, a word
//! or a paragraph. Pure: a text and a place in it give a range. Inputs and
//! selection areas extend by these alone, whether a mouse, a finger, a handle
//! or a Shift press asks.

use std::ops::Range;

use icu_segmenter::WordSegmenter;
use icu_segmenter::options::WordBreakInvariantOptions;

/// What a selection grows by.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Unit {
    /// To the caret's own place, nearest the pointer.
    #[default]
    Character,
    /// By words, and by what lies between them.
    Word,
    /// By lines as they are written, not as they wrap.
    Paragraph,
}

/// Where a pointer is in a text.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Place {
    /// The caret nearest to it.
    pub(crate) caret: usize,
    /// The start of the character it is on, or nearest to: the last one of
    /// a line for a pointer past its end.
    pub(crate) on: usize,
}

impl Unit {
    /// What `clicks` presses in a run select by.
    pub(crate) fn of_clicks(clicks: u32) -> Self {
        match clicks {
            0 | 1 => Self::Character,
            2 => Self::Word,
            _ => Self::Paragraph,
        }
    }

    /// The bytes of `text` this unit has at `at`; a paragraph's line break is
    /// its own.
    pub(crate) fn around(self, text: &str, at: Place) -> Range<usize> {
        match self {
            Self::Character => at.caret..at.caret,
            Self::Word => word(text, at.on),
            Self::Paragraph => paragraph(text, at.on),
        }
    }
}

/// The paragraph of `text` that byte `on` is in, its line break included.
fn paragraph(text: &str, on: usize) -> Range<usize> {
    let (before, after) = text.split_at_checked(on).unwrap_or((text, ""));
    let from = before.rfind('\n').map_or(0, |n| n.saturating_add(1));
    let to = after
        .find('\n')
        .map_or(text.len(), |n| before.len().saturating_add(n).saturating_add(1));
    from..to
}

/// The word of `text` that byte `on` is in, or what lies between two. At a
/// line break, the last word before it; on a blank line, nothing.
fn word(text: &str, on: usize) -> Range<usize> {
    let all = paragraph(text, on);
    let line = text.get(all.clone()).unwrap_or_default().trim_end_matches(['\n', '\r']);
    let end = all.start.saturating_add(line.len());
    let within = on.min(end).saturating_sub(all.start);
    let mut from = 0;
    // Parley's own segmenter for complex scripts, so a word here is one of
    // the words the arrows step by.
    for to in WordSegmenter::new_dictionary(WordBreakInvariantOptions::default()).segment_str(line) {
        if to > within || to == line.len() {
            return all.start.saturating_add(from)..all.start.saturating_add(to);
        }
        from = to;
    }
    end..end
}

/// The word of `text` nearest a caret at `at`: the one it is in or before,
/// else the last one before it, else the first after. `None` where there is
/// no letter and no digit.
pub(crate) fn nearest_word(text: &str, at: usize) -> Option<Range<usize>> {
    let (before, after) = text.split_at_checked(at)?;
    let on = if after.starts_with(char::is_alphanumeric) {
        at
    } else {
        let next = || after.find(char::is_alphanumeric).map(|n| at.saturating_add(n));
        before.rfind(char::is_alphanumeric).or_else(next)?
    };
    Some(word(text, on))
}

/// What a selection was begun with: kept selected whole, however it is
/// extended, and extended by the same unit.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Grain {
    pub(crate) unit: Unit,
    pub(crate) from: usize,
    pub(crate) to: usize,
}

impl Grain {
    pub(crate) fn new(unit: Unit, range: Range<usize>) -> Self {
        Self {
            unit,
            from: range.start,
            to: range.end,
        }
    }

    /// The selection from this to `range` of the same text: its fixed end,
    /// then the one that moves.
    pub(crate) fn reach(self, range: &Range<usize>) -> (usize, usize) {
        if range.start < self.from {
            (self.to, range.start)
        } else {
            (self.from, range.end.max(self.to))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(on: usize) -> Place {
        Place { caret: on, on }
    }

    #[track_caller]
    fn gives(unit: Unit, text: &str, on: usize, expected: &str) {
        assert_eq!(text.get(unit.around(text, at(on))), Some(expected));
    }

    #[test]
    fn a_word_is_what_lies_between_two_breaks() {
        let text = "alpha beta-gamma, don't\nend";
        for (on, expected) in [
            (0, "alpha"),
            (4, "alpha"),
            (5, " "),
            (6, "beta"),
            (10, "-"),
            (16, ","),
            (18, "don't"),
            (23, "don't"),
            (24, "end"),
            (text.len(), "end"),
        ] {
            gives(Unit::Word, text, on, expected);
        }
        // Vietnamese by the space, Thai and Chinese by the dictionary.
        gives(Unit::Word, "người dùng", 3, "người");
        gives(Unit::Word, "ภาษาไทยภาษา", 0, "ภาษา");
        gives(Unit::Word, "", 0, "");
        gives(Unit::Word, "a\n\nb", 2, "");
    }

    #[test]
    fn the_word_nearest_a_caret() {
        for (text, at, expected) in [
            ("alpha beta", 6, Some("beta")),
            ("alpha beta", 8, Some("beta")),
            ("alpha beta", 5, Some("alpha")),
            ("alpha, ", 7, Some("alpha")),
            ("alpha\n\n", 7, Some("alpha")),
            ("  được", 0, Some("được")),
            (" -- ", 2, None),
            ("", 0, None),
        ] {
            let word = nearest_word(text, at).and_then(|r| text.get(r));
            assert_eq!(word, expected, "{text:?} at {at}");
        }
    }

    #[test]
    fn a_paragraph_has_its_line_break() {
        let text = "one\ntwo\n\nthree";
        gives(Unit::Paragraph, text, 1, "one\n");
        gives(Unit::Paragraph, text, 3, "one\n");
        gives(Unit::Paragraph, text, 4, "two\n");
        gives(Unit::Paragraph, text, 8, "\n");
        gives(Unit::Paragraph, text, text.len(), "three");
    }

    #[test]
    fn a_selection_keeps_what_it_began_with() {
        let word = Grain::new(Unit::Word, 6..10);
        assert_eq!(word.reach(&(17..22)), (6, 22));
        assert_eq!(word.reach(&(0..5)), (10, 0));
        assert_eq!(word.reach(&(6..10)), (6, 10));
        let caret = Grain::new(Unit::Character, 6..6);
        assert_eq!(caret.reach(&(2..2)), (6, 2));
        assert_eq!(caret.reach(&(8..8)), (6, 8));
    }
}
