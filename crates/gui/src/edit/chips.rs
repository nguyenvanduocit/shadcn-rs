//! A chip replaces a range only for layout. History, the clipboard and input
//! methods keep the original text. A frame owns both sides of its offset map.
use super::{Shown, TextEdit};
use crate::{Color, Icon};
use std::{ops::Range, sync::Arc};

/// An atomic label for a range of the field's UTF-8 value.
#[derive(Clone, Debug)]
pub struct InputChip {
    /// Source bytes, excluding any separator after the chip.
    pub range: Range<usize>,
    /// Short, single-line caption.
    pub label: String,
    /// Leading glyph.
    pub icon: Icon,
    /// Foreground and the source of the background tint.
    pub color: Color,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Segment {
    pub source: Range<usize>,
    pub shown: Range<usize>,
    pub composition: bool,
}

/// The substitutions made in a particular input frame, in reading order.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ChipMap(Arc<Projection>);

#[derive(Clone, Debug, Default)]
struct Projection {
    parts: Vec<Segment>,
    labels: Vec<InputChip>,
    revision: u64,
}
impl PartialEq for Projection {
    fn eq(&self, other: &Self) -> bool {
        self.revision == other.revision && self.parts == other.parts
    }
}
impl Eq for Projection {}
impl Shown {
    pub(crate) fn labels(&self) -> &[InputChip] {
        self.map.as_ref().map_or(&[], |map| &map.0.labels)
    }
}

impl ChipMap {
    pub(super) fn value(&self, at: usize, from: Option<usize>) -> usize {
        let mut ends = (0usize, 0usize);
        for part in &self.0.parts {
            let (s, v) = (&part.shown, &part.source);
            if at <= s.start {
                break;
            }
            if at < s.end {
                if part.composition {
                    return v.start;
                }
                let right = from.map_or_else(
                    || at.saturating_sub(s.start) >= s.end.saturating_sub(at),
                    |pos| pos <= v.start,
                );
                return if right { v.end } else { v.start };
            }
            ends = (s.end, v.end);
        }
        ends.1.saturating_add(at.saturating_sub(ends.0))
    }

    pub(super) fn display(&self, at: usize) -> usize {
        let mut ends = (0usize, 0usize);
        for part in &self.0.parts {
            if at <= part.source.start {
                break;
            }
            if at < part.source.end {
                return part.shown.start;
            }
            ends = (part.source.end, part.shown.end);
        }
        ends.1.saturating_add(at.saturating_sub(ends.0))
    }
}

impl TextEdit {
    /// Render sorted, disjoint source ranges as chips. The parser must depend
    /// only on the supplied value. Invalid or overlapping ranges are ignored.
    pub fn set_chips(&mut self, parse: fn(&str) -> Vec<InputChip>) {
        self.chips = Some(parse);
        self.rev = super::revision();
    }

    /// Word and paragraph gestures operate on the underlying value.
    /// A partial selection must include the entire chip at either edge.
    pub(super) fn expand_chips(&mut self) {
        let Some(parse) = self.chips else { return };
        if !self.has_selection() {
            return;
        }
        let (mut first, mut last) = self.selection();
        for chip in parse(&self.text) {
            if self.text.get(chip.range.clone()).is_some() && first < chip.range.end && last > chip.range.start {
                first = first.min(chip.range.start);
                last = last.max(chip.range.end);
            }
        }
        (self.anchor, self.caret) = if self.caret > self.anchor {
            (first, last)
        } else {
            (last, first)
        };
    }

    pub(crate) fn displayed(&self, last: Option<&Shown>) -> (Shown, Option<(usize, usize)>) {
        let Some(parse) = self.chips else {
            return self.composed(last);
        };
        let chips = parse(&self.text);
        if chips.is_empty() {
            return self.composed(last.filter(|s| s.map.is_none()));
        }
        let (mut shown, mut marked) = self.composed(None);
        let mut parts = Vec::new();
        let mut labels = Vec::new();
        let mut content = String::new();
        let mut previous = 0;
        let (a, b) = self.selection();
        let mut pending = marked;
        for mut chip in chips {
            let range = chip.range.clone();
            if range.is_empty()
                || range.start < previous
                || self.text.get(range.clone()).is_none()
                || chip.label.is_empty()
                || chip.label.contains(['\n', '\r'])
            {
                continue;
            }
            if let Some((_, end)) = pending {
                if range.start >= b {
                    content.push_str(self.text.get(previous..a).unwrap_or_default());
                    let start = content.len();
                    content.push_str(shown.text.get(a..end).unwrap_or_default());
                    marked = Some((start, content.len()));
                    parts.push(Segment {
                        source: a..b,
                        shown: start..content.len(),
                        composition: true,
                    });
                    previous = b;
                    pending = None;
                } else if range.end > a {
                    continue;
                }
            }
            content.push_str(self.text.get(previous..range.start).unwrap_or_default());
            let start = content.len();
            // Reserve the icon and insets in the same text used for hit testing.
            content.push_str("\u{a0}\u{a0}\u{a0}\u{a0}\u{a0}\u{a0}");
            content.push_str(&chip.label.replace(' ', "\u{a0}"));
            content.push_str("\u{a0}\u{a0}");
            chip.range = start..content.len();
            previous = range.end;
            parts.push(Segment {
                source: range,
                shown: chip.range.clone(),
                composition: false,
            });
            labels.push(chip);
        }
        if labels.is_empty() {
            return (shown, marked);
        }
        if let Some((_, end)) = pending {
            content.push_str(self.text.get(previous..a).unwrap_or_default());
            let start = content.len();
            content.push_str(shown.text.get(a..end).unwrap_or_default());
            marked = Some((start, content.len()));
            parts.push(Segment {
                source: a..b,
                shown: start..content.len(),
                composition: true,
            });
            previous = b;
        }
        content.push_str(self.text.get(previous..).unwrap_or_default());
        let map = ChipMap(Arc::new(Projection {
            parts,
            labels,
            revision: self.rev,
        }));
        if let Some((start, _)) = marked {
            shown.caret = start.saturating_add(shown.caret.saturating_sub(a));
            shown.anchor = shown.caret;
        } else {
            shown.caret = map.display(self.caret);
            shown.anchor = map.display(self.anchor);
        }
        shown.text = content.into();

        shown.map = Some(map);
        (shown, marked)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inline_chip_offsets_survive_composition_delete_and_undo() {
        let mut edit = TextEdit::new("é [original] ok");
        edit.set_chips(|s| {
            s.match_indices("[original]")
                .map(|(at, word)| InputChip {
                    range: at..at.saturating_add(word.len()),
                    label: "@x".into(),
                    color: Color::hex(0x123456),
                    icon: Icon::Folder,
                })
                .collect()
        });
        edit.place(13, false);
        let (shown, _) = edit.displayed(None);
        assert!(!shown.text.contains("original"));
        assert_eq!(shown.offsets(None).value_offset(edit.text(), shown.caret), 13);
        let start = edit.displayed_offset(shown.caret.saturating_sub(2), Some(edit.caret));
        assert_eq!(start, 3);
        edit.delete_to(start);
        assert_eq!(edit.text(), "é  ok");
        assert!(edit.undo());
        assert_eq!(edit.text(), "é [original] ok");
        edit.compose(crate::Preedit {
            text: "ữ".into(),
            cursor: None,
        });
        let (after, mark) = edit.displayed(None);
        assert_eq!(
            after.offsets(mark).value_offset(edit.text(), after.text.len()),
            edit.text().len()
        );
        assert!(after.text.ends_with("ữ ok"));
    }
}
