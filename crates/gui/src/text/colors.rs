//! Colours over the text of an input, line by line (syntax colours). They
//! are read as the text is painted: a new value shapes and lays out nothing.

use std::sync::Arc;

use crate::color::Color;
use crate::edit::Offsets;

/// One colour in a line, from where the run before it ends.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ColorRun {
    /// Where the run ends, a byte offset in its line.
    pub end: u32,
    /// What its glyphs are painted in.
    pub color: Color,
}

/// The colours of each hard line of an input's value (the parts between its
/// line breaks): a line's runs in order, the text's own colour past the last
/// one. Two are equal when they are the same allocation, so comparing them
/// reads no line; a line unchanged is shared between them.
#[derive(Clone, Debug)]
pub struct LineColors(Arc<Vec<Arc<[ColorRun]>>>);

impl LineColors {
    /// The runs of each line, the first line first.
    #[must_use]
    pub fn new(lines: Vec<Arc<[ColorRun]>>) -> Self {
        Self(Arc::new(lines))
    }

    /// The runs of each line, the first line first.
    #[must_use]
    pub fn lines(&self) -> &[Arc<[ColorRun]>] {
        &self.0
    }
}

impl PartialEq for LineColors {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

/// [`LineColors`] over what an input shows of its value.
#[derive(Clone)]
pub(crate) struct Shades<'a> {
    pub colors: &'a LineColors,
    /// How an offset shown falls in the value.
    pub offsets: Offsets,
}

/// The colours of one line shown.
#[derive(Clone, Copy)]
pub(super) struct LineShades<'a> {
    runs: &'a [ColorRun],
    /// The composition in the line, from its start: where it is, and what it
    /// stands in for when that lay in this line alone.
    composed: Option<(usize, usize, Option<usize>)>,
}

impl<'a> Shades<'a> {
    /// The colours of the line shown at `index` of `shown`, which starts at
    /// `start`; `None` for a line without any.
    pub(super) fn line(&self, index: usize, start: usize, end: usize, shown: usize) -> Option<LineShades<'a>> {
        let mut at = index;
        let mut composed = None;
        match self.offsets {
            // Bullets say nothing of what they hide.
            Offsets::Masked | Offsets::Chips(_) => return None,
            Offsets::Plain => {}
            Offsets::Composed {
                start: from,
                shown: len,
                replaced,
            } => {
                // The lines the composition stands in for besides its own.
                let gone = if replaced == 0 {
                    0
                } else {
                    self.colors.0.len().saturating_sub(shown)
                };
                if from < start {
                    at = index.saturating_add(gone);
                } else if from <= end {
                    let from = from.saturating_sub(start);
                    composed = Some((from, from.saturating_add(len), (gone == 0).then_some(replaced)));
                }
            }
        }
        let runs = self.colors.0.get(at)?;
        (!runs.is_empty()).then_some(LineShades { runs, composed })
    }
}

impl LineShades<'_> {
    /// The colour at `at`, a byte offset in the line; `None` for the text's.
    pub fn at(&self, at: usize) -> Option<Color> {
        let at = match self.composed {
            Some((from, to, replaced)) if at >= from => {
                let past = at.checked_sub(to)?;
                from.saturating_add(replaced?).saturating_add(past)
            }
            _ => at,
        };
        let run = self
            .runs
            .partition_point(|r| usize::try_from(r.end).is_ok_and(|end| end <= at));
        self.runs.get(run).map(|r| r.color)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The colours of the value stay on its characters while an input method
    /// composes among them, and what it composes has none.
    #[test]
    fn a_composition_moves_the_colours_after_it() {
        let [a, b] = [0xff0000, 0x00ff00].map(Color::hex);
        let run = |end, color| ColorRun { end, color };
        // "aabb\nab\nbb"
        let colors = LineColors::new(vec![
            Arc::from([run(2, a), run(4, b)]),
            Arc::from([run(1, a), run(2, b)]),
            Arc::from([run(2, b)]),
        ]);
        let shades = |start, shown, replaced| Shades {
            colors: &colors,
            offsets: Offsets::Composed { start, shown, replaced },
        };
        let read = |s: Shades<'_>, index, start, end, lines| -> Vec<Option<Color>> {
            let line = s.line(index, start, end, lines).unwrap();
            (0..end - start).map(|at| line.at(at)).collect()
        };
        // Three bytes composed in place of the first line's "ab".
        let s = shades(1, 3, 2);
        assert_eq!(read(s.clone(), 0, 0, 5, 3), [Some(a), None, None, None, Some(b)]);
        assert_eq!(read(s, 1, 6, 8, 3), [Some(a), Some(b)]);
        // One in place of "b\na", over the line break: the lines below move up.
        let s = shades(3, 1, 3);
        assert_eq!(read(s.clone(), 0, 0, 5, 2), [Some(a), Some(a), Some(b), None, None]);
        assert_eq!(read(s, 1, 6, 8, 2), [Some(b), Some(b)]);
    }
}
