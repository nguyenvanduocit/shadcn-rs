//! Selecting text that is no input, in an area (ADR-0059): the gestures and
//! the keys of [`crate::SelectionArea`]. Every point is hit in the frame the
//! event was routed in, by [`super::Shown::paragraph`].

use crate::events::{Key, KeyEvent, PointerId};
use crate::geometry::NodeId;
use crate::layout::{Content, Frame};
use crate::selection::{InArea, Part, SelectionArea, SelectionGroup};
use crate::text::{Paragraph, TextSystem};

use super::{InputState, Outcome, interactive};

/// The press an area's selection started from: kept once it ends, for a
/// Shift press to extend from and Select all to take the group of.
pub(super) struct AreaPress {
    area: SelectionArea,
    group: Option<SelectionGroup>,
    /// The text pressed, and the bytes kept selected however the press
    /// moves: a word, a line, or nothing at the place pressed.
    text: NodeId,
    from: usize,
    to: usize,
    /// The pointer that selects, while it is down.
    by: Option<PointerId>,
}

/// The area text `i` of `frame` is selected in, `None` for a node that has no
/// text or is in none.
fn text_in(frame: &Frame, i: usize) -> Option<&InArea> {
    matches!(&frame.node(i)?.content, Content::Text { content, .. } if !content.is_empty())
        .then(|| frame.behaviour(i)?.selects.as_deref())
        .flatten()
}

/// The texts of `area` that show, in reading order.
fn texts(frame: &Frame, area: SelectionArea) -> Vec<usize> {
    frame
        .entries()
        .map(|(i, _)| i)
        .filter(|&i| text_in(frame, i).is_some_and(|t| t.area == area) && frame.shown(i))
        .collect()
}

/// The bytes `from..to` of text `i`.
fn part(frame: &Frame, i: usize, from: usize, to: Option<usize>) -> Option<Part> {
    let node = frame.node(i)?;
    let Content::Text { content, .. } = &node.content else {
        return None;
    };
    Some(Part {
        id: node.id,
        group: text_in(frame, i)?.group.clone(),
        content: std::sync::Arc::clone(content),
        from,
        to: to.unwrap_or(content.len()),
    })
}

/// Select `parts` of the texts of `area`.
fn select(frame: &Frame, area: SelectionArea, parts: Vec<Part>, settled: bool) {
    let group = parts.first().and_then(|p| p.group.clone());
    let whole = group.is_some()
        && parts.iter().all(|p| p.group == group && p.is_whole())
        && texts(frame, area)
            .into_iter()
            .filter(|&i| text_in(frame, i).is_some_and(|t| t.group == group))
            .count()
            == parts.len();
    area.select(parts, whole, settled);
}

impl InputState {
    /// A primary press on `chain` (the node hit and those above it) at `at`
    /// on screen starts, extends or ends a selection. A control under it
    /// keeps the press, and what is selected stays for the control to use.
    pub(super) fn press_area(
        &mut self,
        frame: &Frame,
        text: &mut TextSystem,
        id: PointerId,
        chain: &[usize],
        at: (f32, f32),
    ) {
        let area = chain
            .first()
            .and_then(|&i| frame.behaviour(i)?.selects.as_ref().map(|s| s.area))
            .filter(SelectionArea::is_alive);
        if area.is_none() && chain.iter().filter_map(|&i| frame.behaviour(i)).any(interactive) {
            return;
        }
        if let Some(old) = self.area_press.as_ref().filter(|p| Some(p.area) != area) {
            if old.area.is_alive() {
                old.area.clear();
            }
            self.area_press = None;
        }
        let Some(area) = area else { return };
        if self.modifiers.shift && self.area_press.is_some() {
            if let Some(press) = &mut self.area_press {
                press.by = Some(id);
            }
            self.extend_area(frame, text, at);
            return;
        }
        let Some((i, offset)) = self.nearest_text(frame, text, area, chain.first().copied(), at) else {
            return;
        };
        let Some(node) = frame.node(i) else { return };
        let (from, to) = match self.clicks_of(id) {
            0 | 1 => (offset, offset),
            2 => self.word_of(frame, text, i, at).unwrap_or((offset, offset)),
            _ => line_of(&node.content, offset),
        };
        select(frame, area, part(frame, i, from, Some(to)).into_iter().collect(), false);
        self.area_press = Some(AreaPress {
            area,
            group: text_in(frame, i).and_then(|t| t.group.clone()),
            text: node.id,
            from,
            to,
            by: Some(id),
        });
    }

    /// Whether pointer `id` is selecting in an area.
    pub(super) fn selects_area(&self, id: PointerId) -> bool {
        self.area_press.as_ref().is_some_and(|p| p.by == Some(id))
    }

    /// Select from the press to `at` on screen.
    pub(super) fn extend_area(&mut self, frame: &Frame, text: &mut TextSystem, at: (f32, f32)) {
        let Some(press) = self.area_press.as_ref().filter(|p| p.area.is_alive()) else {
            return;
        };
        let area = press.area;
        let (from, to) = (press.from, press.to);
        let Some(start) = frame.index_of(press.text) else {
            return;
        };
        let hit = self.locate(frame, at.0, at.1).0;
        let Some((end, offset)) = self.nearest_text(frame, text, area, hit, at) else {
            return;
        };
        let order = texts(frame, area);
        let place = |i| order.iter().position(|&t| t == i);
        let (Some(a), Some(b)) = (place(start), place(end)) else {
            return;
        };
        let covered = order.get(a.min(b)..=a.max(b)).unwrap_or_default();
        let parts = covered
            .iter()
            .filter_map(|&i| match (i == start, i == end) {
                (true, true) => part(frame, i, from.min(offset), Some(to.max(offset))),
                (true, false) if a < b => part(frame, i, from, None),
                (true, false) => part(frame, i, 0, Some(to)),
                (false, true) if a < b => part(frame, i, 0, Some(offset)),
                (false, true) => part(frame, i, offset, None),
                (false, false) => part(frame, i, 0, None),
            })
            .collect();
        select(frame, area, parts, false);
    }

    /// Pointer `id` came up or was lost: what it selected stays.
    pub(super) fn end_area_press(&mut self, id: PointerId) {
        if let Some(press) = self.area_press.as_mut().filter(|p| p.by == Some(id)) {
            press.by = None;
            if press.area.is_alive() {
                press.area.settle();
            }
        }
    }

    /// Clear a selection whose text has gone or is another where it was
    /// selected.
    pub(super) fn keep_area(&self, frame: &Frame) {
        let Some(press) = self.area_press.as_ref().filter(|p| p.area.is_alive()) else {
            return;
        };
        press.area.keep(|part| {
            let node = frame.index_of(part.id).and_then(|i| frame.node(i));
            let Some(Content::Text { content, .. }) = node.map(|n| &n.content) else {
                return false;
            };
            std::sync::Arc::ptr_eq(content, &part.content)
                || content.get(part.from..part.to) == part.content.get(part.from..part.to)
        });
    }

    /// The press whose area takes keys: the last one, unless a modal layer
    /// lies over it.
    fn area_with_keys(&self, frame: &Frame) -> Option<&AreaPress> {
        let press = self.area_press.as_ref().filter(|p| p.area.is_alive())?;
        let i = frame.index_of(press.text)?;
        (frame.shown(i) && !self.layers.blocked(frame, i)).then_some(press)
    }

    /// Escape, which no layer took, clears what is selected.
    pub(super) fn escape_area(&self, frame: &Frame) -> Option<Outcome> {
        let press = self.area_with_keys(frame).filter(|p| !p.area.is_empty())?;
        press.area.clear();
        Some(Outcome::by("Escape cleared a selection area".to_owned()))
    }

    /// The keys of the area last pressed: ⌘C copies, ⌘A selects the group
    /// pressed, or the whole area.
    pub(super) fn area_key(&self, frame: &Frame, ev: &KeyEvent) -> Option<Outcome> {
        let press = self.area_with_keys(frame)?;
        let command =
            |key: &str| ev.modifiers.primary() && matches!(&ev.key, Key::Character(c) if c.eq_ignore_ascii_case(key));
        if command("a") {
            let parts = texts(frame, press.area)
                .into_iter()
                .filter(|&i| press.group.is_none() || text_in(frame, i).is_some_and(|t| t.group == press.group))
                .filter_map(|i| part(frame, i, 0, None))
                .collect();
            select(frame, press.area, parts, true);
            return Some(Outcome::by("select all of a selection area".to_owned()));
        }
        if command("c") && !press.area.is_empty() {
            press.area.copy();
            return Some(Outcome::by("copy of a selection area".to_owned()));
        }
        None
    }

    /// The text of `area` nearest to `at` on screen, and the byte of it
    /// there: the one hit, else the one on the line pressed, else the
    /// closest above or below.
    fn nearest_text(
        &self,
        frame: &Frame,
        text: &mut TextSystem,
        area: SelectionArea,
        hit: Option<usize>,
        at: (f32, f32),
    ) -> Option<(usize, usize)> {
        let shown = self.shown(frame);
        let own = hit
            .into_iter()
            .flat_map(|h| frame.ancestors(h))
            .find(|&i| text_in(frame, i).is_some_and(|t| t.area == area));
        let i = own.or_else(|| {
            let away = |p: f32, lo: f32, hi: f32| (lo - p).max(p - hi).max(0.0);
            texts(frame, area)
                .into_iter()
                .filter(|&i| shown.paragraph(i).is_some())
                .map(|i| {
                    let b = shown.rect_on_screen(i, shown.bounds(i));
                    (i, (away(at.1, b.y, b.bottom()), away(at.0, b.x, b.right())))
                })
                .min_by(|(_, a), (_, b)| a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1)))
                .map(|(i, _)| i)
        })?;
        let p = shown.paragraph(i)?;
        let (x, y) = shown.to_node(i, at);
        let offset = text.hit_paragraph(p.paragraph(), &p.text, p.width, x - p.origin.0, y - p.origin.1);
        Some((i, offset))
    }

    /// The word of text `i` at `at` on screen.
    fn word_of(&self, frame: &Frame, text: &mut TextSystem, i: usize, at: (f32, f32)) -> Option<(usize, usize)> {
        let shown = self.shown(frame);
        let p = shown.paragraph(i)?;
        let (x, y) = shown.to_node(i, at);
        text.word_in_paragraph(p.paragraph(), &p.text, p.width, x - p.origin.0, y - p.origin.1)
    }
}

/// The line of `content` between the line breaks written around byte `at`.
fn line_of(content: &Content, at: usize) -> (usize, usize) {
    let Content::Text { content, .. } = content else {
        return (at, at);
    };
    let (before, after) = content.split_at_checked(at).unwrap_or((content, ""));
    let from = before.rfind('\n').map_or(0, |n| n.saturating_add(1));
    let to = after.find('\n').map_or(content.len(), |n| at.saturating_add(n));
    (from, to)
}

impl super::shown::ShownParagraph<'_> {
    fn paragraph(&self) -> Paragraph<'_> {
        Paragraph {
            content: self.content,
            runs: self.runs,
            boxes: self.boxes,
        }
    }
}
