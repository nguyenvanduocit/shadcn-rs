//! Selecting text that is no input, in an area (ADR-0059): the gestures and
//! the keys of [`crate::SelectionArea`]. Every point is hit in the frame the
//! event was routed in, by [`super::Shown::paragraph`].

use std::ops::Range;
use std::rc::Rc;

use crate::edit::APPLE;
use crate::element::Handlers;
use crate::events::{Key, KeyEvent, NamedKey, PointerId, TouchEvent};
use crate::geometry::{Bounds, NodeId};
use crate::layout::{Content, Frame};
use crate::selection::{Cell, InArea, Piece, SelectionArea, SelectionGroup};
use crate::text::handle::with_knobs;
use crate::text::unit::{Grain, Place, Unit};
use crate::text::{Caret, Paragraph, Step, TextSystem};
use crate::text_menu::{AreaMenu, MenuOf, TextMenu};

use super::shown::{Shown, laid_content_box, laid_local_point, laid_painted_rect, laid_scroll, laid_viewport};
use super::{InputState, Outcome, interactive, label, moves_back, past, pulls};

/// The press an area's selection started from: kept once it ends, for a
/// Shift press and the keys to extend from and Select all to take the group
/// of.
pub(super) struct AreaPress {
    area: SelectionArea,
    group: Option<SelectionGroup>,
    /// The text the selection was begun in, and what it was begun with there:
    /// kept selected however it is extended.
    text: NodeId,
    grain: Grain,
    /// The end that moves: a text and a byte of it. `None` while the
    /// selection has no direction yet, as one just made.
    end: Option<(NodeId, usize)>,
    /// The pointer that selects, while it is down.
    by: Option<PointerId>,
    /// The frame whose texts between the ends are all selected
    /// ([`Frame::epoch`]).
    filled: Option<u64>,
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
fn part(frame: &Frame, i: usize, from: usize, to: Option<usize>) -> Option<Piece> {
    let node = frame.node(i)?;
    let Content::Text { content, .. } = &node.content else {
        return None;
    };
    let within = text_in(frame, i)?;
    Some(Piece {
        id: node.id,
        group: within.group.clone(),
        lines: within.lines,
        cells: cells_of(frame, i, within),
        content: std::sync::Arc::clone(content),
        from,
        to: to.unwrap_or(content.len()),
    })
}

/// The cells text `i` is in, the outermost first: of each row it is `within`,
/// the child it is under, by the columns `frame` has there. A cell without
/// text counts, as only the row knows of it.
fn cells_of(frame: &Frame, i: usize, within: &InArea) -> Rc<[Cell]> {
    if within.rows.is_empty() {
        return Rc::default();
    }
    let mut cells: Vec<Cell> = frame
        .ancestors(i)
        .zip(frame.ancestors(i).skip(1))
        .filter_map(|(child, parent)| {
            let id = frame.node(parent)?.id;
            let row = within.rows.iter().find(|row| row.id == id)?.clone();
            let (mut column, mut columns) = (0_usize, 0_usize);
            for (cell, _) in frame.children(parent) {
                if cell == child {
                    column = columns;
                }
                let takes = frame.behaviour(cell).map_or(0, |b| b.columns);
                columns = columns.saturating_add(usize::from(takes));
            }
            Some(Cell { row, column, columns })
        })
        .collect();
    cells.reverse();
    cells.into()
}

/// All that Select all takes in `area`: the texts of `group`, or every text.
fn whole(frame: &Frame, area: SelectionArea, group: Option<&SelectionGroup>) -> Vec<Piece> {
    texts(frame, area)
        .into_iter()
        .filter(|&i| group.is_none() || text_in(frame, i).is_some_and(|t| t.group.as_ref() == group))
        .filter_map(|i| part(frame, i, 0, None))
        .collect()
}

/// The area whose text a press on node `h` is for, unless a node from `h` up
/// to the area's own has a handler `own` of the press.
fn area_of(frame: &Frame, h: usize, own: impl Fn(&Handlers) -> bool) -> Option<SelectionArea> {
    let area = frame.behaviour(h).filter(|b| !b.disabled)?.selects.as_ref()?.area;
    let taken = frame
        .ancestors(h)
        .map_while(|i| {
            frame
                .behaviour(i)
                .filter(|b| b.selects.as_ref().is_some_and(|s| s.area == area))
        })
        .any(|b| own(&b.handlers));
    (area.is_alive() && !taken).then_some(area)
}

/// The texts whose rows a list keeps built ([`crate::focus::WindowSignals`]):
/// the first and the last with a part in `area`'s selection, a place alone
/// included, as a Shift press extends from it.
fn note_ends(frame: &Frame, area: Option<SelectionArea>) {
    let parts = area
        .filter(SelectionArea::is_alive)
        .map(|a| a.parts())
        .unwrap_or_default();
    let path = |part: &Piece| frame.index_of(part.id).map(|i| frame.path_of(i));
    let ends = match (parts.first(), parts.last()) {
        (Some(first), Some(last)) => match (path(first), path(last)) {
            (Some(first), Some(last)) => Some((first, last)),
            // Not in this frame: what is known of them stands.
            _ => return,
        },
        _ => None,
    };
    if crate::reactive::untracked(|| crate::focus::window_signals().selected.get()) != ends
        && let Some(s) = crate::focus::window_signals_to_write()
    {
        crate::engine::commit_here(|c| s.selected.put(ends, c));
    }
}

/// Select `parts` of the texts of `area`.
fn select(frame: &Frame, area: SelectionArea, parts: Vec<Piece>, settled: bool) {
    let group = parts.first().and_then(|p| p.group.clone());
    let whole = group.is_some()
        && parts.iter().all(|p| p.group == group && p.is_whole())
        && texts(frame, area)
            .into_iter()
            .filter(|&i| text_in(frame, i).is_some_and(|t| t.group == group))
            .count()
            == parts.len();
    area.select(parts, |a, b| space(frame, a, b), whole, settled);
    note_ends(frame, Some(area));
}

/// The space between part `a` and `b`, the one after it, that is selected
/// with them: how far below `a`'s text `b`'s starts, in `a`'s own space. 0
/// for a text beside or above it, of another group, or with the edge of a box
/// between them ([`open_between`]).
fn space(frame: &Frame, a: &Piece, b: &Piece) -> f32 {
    let below = || {
        let (i, next) = (frame.index_of(a.id)?, frame.index_of(b.id)?);
        if !open_between(frame, i, next) {
            return None;
        }
        let end = laid_content_box(frame.node(i)?).bottom();
        let next = laid_painted_rect(frame, next, laid_content_box(frame.node(next)?));
        let (_, start) = laid_local_point(frame, i, (next.x, next.y))?;
        Some((start - end).max(0.0))
    };
    (a.group == b.group).then(below).flatten().unwrap_or_default()
}

/// Whether no edge that shows lies between texts `a` and `b`: no box from
/// either up to the nearest one that holds both, that one aside, paints itself
/// or clips. A table's cells, a code block and a quote's bar keep the space
/// around their text; paragraphs and list items share theirs.
fn open_between(frame: &Frame, a: usize, b: usize) -> bool {
    let clipper = |i| frame.node(i).and_then(|n| n.clipper);
    // From the root down, so that what holds both comes first in each.
    let down = |i| {
        let mut path: Vec<usize> = frame.ancestors(i).collect();
        path.reverse();
        path
    };
    let (to_a, to_b) = (down(a), down(b));
    let both = to_a.iter().zip(&to_b).take_while(|(a, b)| a == b).count();
    // A node's clipper is the nearest box above it that clips: one between
    // them is above one text alone.
    both > 0
        && clipper(a) == clipper(b)
        && !to_a
            .iter()
            .skip(both)
            .chain(to_b.iter().skip(both))
            .any(|&i| frame.node(i).is_some_and(crate::paint::paints_box))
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
        self.leave_area(area);
        let Some(area) = area else { return };
        if self.modifiers.shift && self.area_press.is_some() {
            if let Some(press) = &mut self.area_press {
                press.by = Some(id);
            }
            area.give_handles(false);
            if APPLE {
                self.keep_far_end(frame, text, at);
            }
            self.extend_area(frame, text, at);
            return;
        }
        let Some((i, place)) = self.nearest_text(frame, text, area, chain.first().copied(), at) else {
            return;
        };
        let unit = Unit::of_clicks(self.clicks_of(id));
        self.start_area(
            frame,
            area,
            (i, Grain::new(unit, around(frame, i, unit, place))),
            Some(id),
        );
    }

    /// Before a Shift press at `at` extends what is selected: of its two ends
    /// the one farther from the press stays, as macOS has it, where a
    /// selection has no direction.
    fn keep_far_end(&mut self, frame: &Frame, text: &mut TextSystem, at: (f32, f32)) {
        let Some(area) = self.area_press.as_ref().map(|p| p.area).filter(SelectionArea::is_alive) else {
            return;
        };
        let hit = self.locate(frame, at.0, at.1).0;
        let Some((i, place)) = self.nearest_text(frame, text, area, hit, at) else {
            return;
        };
        let order = texts(frame, area);
        // Bytes from the area's first text, to compare places by.
        let far = |i: usize, byte: usize| {
            let before = order.iter().take_while(|&&t| t != i);
            before
                .map(|&t| content_of(frame, t).len())
                .fold(byte, usize::saturating_add)
        };
        let parts = area.parts();
        let end = |part: Option<&Piece>, byte: fn(&Piece) -> usize| {
            let part = part?;
            Some((frame.index_of(part.id)?, byte(part)))
        };
        let (Some(first), Some(last)) = (end(parts.first(), |p| p.from), end(parts.last(), |p| p.to)) else {
            return;
        };
        let pressed = far(i, place.caret);
        let to_first = pressed.abs_diff(far(first.0, first.1));
        let to_last = pressed.abs_diff(far(last.0, last.1));
        self.fix_end(frame, if to_first <= to_last { last } else { first });
    }

    /// Extend from `fixed`, a text and a byte of it, from here on: by the
    /// unit and with what the selection was begun with, when that ends there.
    fn fix_end(&mut self, frame: &Frame, (i, byte): (usize, usize)) {
        if let Some(press) = &mut self.area_press
            && let Some(id) = frame.node(i).map(|n| n.id)
            && (press.text != id || ![press.grain.from, press.grain.to].contains(&byte))
        {
            press.text = id;
            press.grain = Grain::new(press.grain.unit, byte..byte);
        }
    }

    /// Clear what is selected, unless it is in `area`: a window has one
    /// selection at a time.
    pub(super) fn leave_area(&mut self, area: Option<SelectionArea>) {
        if let Some(old) = self.area_press.as_ref().filter(|p| Some(p.area) != area) {
            if old.area.is_alive() {
                old.area.clear();
            }
            self.area_press = None;
        }
    }

    /// A tap on `chain`: what is selected clears, unless the tap is a
    /// control's outside any area, which may use it.
    pub(super) fn tap_area(&mut self, frame: &Frame, chain: &[usize]) {
        let in_area = chain
            .first()
            .is_some_and(|&i| frame.behaviour(i).is_some_and(|b| b.selects.is_some()));
        if in_area || !chain.iter().filter_map(|&i| frame.behaviour(i)).any(interactive) {
            self.leave_area(None);
        }
    }

    /// Select `grain` of text `i` of `area`, `by` the pointer that goes on
    /// selecting from it (`None`: the press is over).
    fn start_area(&mut self, frame: &Frame, area: SelectionArea, (i, grain): (usize, Grain), by: Option<PointerId>) {
        let Some(node) = frame.node(i) else { return };
        let parts = part(frame, i, grain.from, Some(grain.to)).into_iter().collect();
        area.give_handles(matches!(by, Some(PointerId::Contact(_))));
        select(frame, area, parts, by.is_none());
        self.area_press = Some(AreaPress {
            area,
            group: text_in(frame, i).and_then(|t| t.group.clone()),
            text: node.id,
            grain,
            end: None,
            by,
            filled: None,
        });
    }

    /// Select the bytes between `anchor` and `caret` of text `i`, as a screen
    /// reader asks; whether `i` is a text of an area.
    pub(super) fn select_said(&mut self, frame: &Frame, i: usize, (anchor, caret): (usize, usize)) -> bool {
        let Some(area) = text_in(frame, i).map(|t| t.area).filter(SelectionArea::is_alive) else {
            return false;
        };
        self.leave_area(Some(area));
        let grain = Grain::new(Unit::Character, anchor.min(caret)..anchor.max(caret));
        self.start_area(frame, area, (i, grain), None);
        true
    }

    /// Contact `id`, held on `h` at `at` on screen into a long press, selects
    /// the `unit` there (a word, or a paragraph). Its moves extend it by that
    /// ([`Self::area_moved`]) and its lift opens the menu. `None` where there
    /// is no word, or for a press that is another node's. What has focus
    /// keeps it: a phone's keyboard going down would move the text from under
    /// the finger.
    pub(super) fn hold_area(
        &mut self,
        frame: &Frame,
        text: &mut TextSystem,
        h: usize,
        id: PointerId,
        at: (f32, f32),
        unit: Unit,
    ) -> Option<Outcome> {
        let area = area_of(frame, h, |h| {
            h.long_press.is_some() || h.secondary_click.is_some() || h.drag_after_long_press
        })?;
        let i = frame.ancestors(h).find(|&i| text_in(frame, i).is_some())?;
        let word = self.word_of(frame, text, i, at)?;
        let range = if unit == Unit::Word {
            word
        } else {
            let (_, place) = self.nearest_text(frame, text, area, Some(h), at)?;
            around(frame, i, unit, place)
        };
        crate::text_menu::set(None);
        self.leave_area(Some(area));
        self.start_area(frame, area, (i, Grain::new(unit, range)), Some(id));
        Some(Outcome::by(format!(
            "long press ({:.0},{:.0}) selects in {}",
            at.0,
            at.1,
            label(frame, i)
        )))
    }

    /// Whether a tap on `h` at `at` on screen is one on text an area has
    /// selected. A link or another control there takes its tap itself.
    pub(super) fn tap_is_on_selection(
        &self,
        frame: &Frame,
        text: &mut TextSystem,
        h: usize,
        at: (f32, f32),
    ) -> Option<SelectionArea> {
        let area = area_of(frame, h, |h| h.click.is_some())?;
        frame.ancestors(h).find(|&i| text_in(frame, i).is_some())?;
        let (i, Place { caret, .. }) = self.nearest_text(frame, text, area, Some(h), at)?;
        let id = frame.node(i)?.id;
        let parts = area.parts();
        let n = parts.iter().position(|p| p.id == id && p.from < p.to)?;
        let part = parts.get(n)?;
        // At an end of it, a tap is beside it.
        let after = part.from < caret || (n > 0 && part.from == caret);
        let before = caret < part.to || (n.saturating_add(1) < parts.len() && caret == part.to);
        (after && before).then_some(area)
    }

    /// A contact that was held on an area's text ([`Self::hold_area`]) moved:
    /// the selection follows it. `None` for any other contact.
    pub(super) fn area_moved(&mut self, frame: &Frame, text: &mut TextSystem, ev: &TouchEvent) -> Option<Outcome> {
        let id = PointerId::Contact(ev.id);
        self.selecting_area(id)?;
        if let Some(p) = self.pointers.iter_mut().find(|p| p.id == id) {
            p.last = (ev.x, ev.y);
        }
        if let Some(f) = self.raw_of(frame, id) {
            f(ev);
        }
        self.extend_area(frame, text, (ev.x, ev.y));
        Some(Outcome::redraw())
    }

    /// Open the menu of the area under a secondary press on node `h` at `at`
    /// on screen, what is selected as the platform's own text leaves it: a
    /// press inside the selection keeps it; else on macOS and iOS it selects
    /// the word there, or nothing where there is none, and elsewhere what is
    /// selected stays. `None` outside an area, or for a press that is another
    /// node's.
    pub(super) fn press_area_menu(
        &mut self,
        frame: &Frame,
        text: &mut TextSystem,
        h: usize,
        at: (f32, f32),
    ) -> Option<Outcome> {
        let area = area_of(frame, h, |h| h.secondary_click.is_some())?;
        let (i, Place { caret: offset, .. }) = self.nearest_text(frame, text, area, Some(h), at)?;
        let chain: Vec<usize> = frame.ancestors(h).collect();
        self.apply_press_focus(frame, &chain);
        self.leave_area(Some(area));
        let line = self.line_at(frame, text, (i, offset), at);
        let id = frame.node(i)?.id;
        let inside = line.is_some()
            && area
                .parts()
                .iter()
                .any(|p| p.id == id && p.from < p.to && (p.from..=p.to).contains(&offset));
        if !inside && (APPLE || area.is_empty()) {
            let word = APPLE.then(|| self.word_of(frame, text, i, at)).flatten();
            let grain = word.map_or(Grain::new(Unit::Character, offset..offset), |w| {
                Grain::new(Unit::Word, w)
            });
            self.start_area(frame, area, (i, grain), None);
        }
        let menu = self.area_menu(frame, text, area)?;
        crate::text_menu::set(Some(TextMenu {
            pointer: Some(line.unwrap_or(Bounds {
                x: at.0,
                y: at.1,
                width: 0.0,
                height: 0.0,
            })),
            ..menu
        }));
        Some(Outcome::by(format!(
            "secondary press ({:.0},{:.0}) -> text menu of {}",
            at.0,
            at.1,
            label(frame, i)
        )))
    }

    /// The pointer's place at `at` on the line of byte `offset` of text `i`,
    /// on screen: no width, that line's height. `None` for a press beside the
    /// text, whose nearest byte is not what was pressed.
    fn line_at(
        &self,
        frame: &Frame,
        text: &mut TextSystem,
        (i, offset): (usize, usize),
        at: (f32, f32),
    ) -> Option<Bounds> {
        let shown = self.shown(frame);
        let p = shown.paragraph(i)?;
        let (x, y) = shown.to_node(i, at);
        let caret = text.caret_in_paragraph(p.paragraph(), &p.text, p.width, offset);
        let cy = p.origin.1 + caret.y;
        caret.is_beside(x - p.origin.0, y - p.origin.1).then(|| {
            shown.rect_on_screen(
                i,
                Bounds {
                    x,
                    y: cy,
                    width: 0.0,
                    height: caret.height,
                },
            )
        })
    }

    /// What the area `chain` is in has selected, as Copy has it, when its
    /// letters are at `at` on screen.
    pub(super) fn area_selected_at(
        &self,
        frame: &Frame,
        text: &mut TextSystem,
        chain: &[usize],
        at: (f32, f32),
    ) -> Option<String> {
        let h = *chain.first()?;
        let area = area_of(frame, h, |_| false)?;
        let (i, Place { caret, on }) = self.nearest_text(frame, text, area, Some(h), at)?;
        self.line_at(frame, text, (i, caret), at)?;
        let id = frame.node(i)?.id;
        let inside = area.parts().iter().any(|p| p.id == id && (p.from..p.to).contains(&on));
        let selected = inside.then(|| crate::untrack(|| area.selected())).flatten()?;
        Some(selected.copies)
    }

    /// What of the window the frame laid out shows of its own: all but what
    /// the system draws over (a phone's status bar).
    pub(super) fn sight(&self, frame: &Frame) -> Bounds {
        let safe = self.state.safe_area;
        laid_viewport(frame).inset(safe.top, safe.right, safe.bottom, safe.left)
    }

    /// The menu for what `area` has selected, where the frame laid out has
    /// it; `None` once that is cleared. A text in no row a list has built is
    /// out of sight.
    pub(super) fn area_menu(&self, frame: &Frame, text: &mut TextSystem, area: SelectionArea) -> Option<TextMenu> {
        let press = self.area_press.as_ref().filter(|p| p.area == area && area.is_alive())?;
        let parts = area.parts();
        // One with a place and nothing selected has a menu, as a right click
        // beside the text opens it.
        if parts.is_empty() {
            return None;
        }
        let laid = Shown::new(frame, None, &self.hit_keys);
        let window = self.sight(frame);
        let mut bounds: Option<Bounds> = None;
        for (n, part) in parts.iter().enumerate() {
            let shown = frame
                .index_of(part.id)
                .and_then(|i| Some((i, frame.node(i)?, laid.paragraph(i)?)));
            let Some((i, node, p)) = shown else { continue };
            let mut caret = |at| -> Caret { text.caret_in_paragraph(p.paragraph(), &p.text, p.width, at) };
            let ends = (n == 0).then(|| caret(part.from));
            let to = (n.saturating_add(1) == parts.len()).then(|| caret(part.to));
            let area = laid_content_box(node);
            let top = ends.as_ref().map_or(area.y, |c| p.origin.1 + c.y);
            let bottom = to.as_ref().map_or(area.bottom(), |c| p.origin.1 + c.y + c.height);
            // On one line, from one end to the other; on several, the text's width.
            let (left, right) = match (&ends, &to) {
                (Some(a), Some(b)) if (a.y - b.y).abs() < 0.5 => (p.origin.0 + a.x.min(b.x), p.origin.0 + a.x.max(b.x)),
                _ => (area.x, area.right()),
            };
            let rect = Bounds {
                x: left,
                y: top,
                width: right - left,
                height: bottom - top,
            };
            let sight = frame.window_clip(node).map_or(window, |clip| window.intersect(&clip));
            if let Some(seen) = seen_in(laid_painted_rect(frame, i, rect), &sight) {
                bounds = Some(bounds.map_or(seen, |b| b.union(&seen)));
            }
        }
        let in_sight = bounds.is_some();
        let bounds = bounds.unwrap_or_default();
        let whole = whole(frame, area, press.group.as_ref());
        Some(TextMenu {
            of: MenuOf::Area(AreaMenu {
                area,
                revision: area.revision(),
                more: *parts != *whole,
            }),
            bounds: within(if area.has_handles() { with_knobs(bounds) } else { bounds }, &window),
            pointer: None,
            by_mouse: false,
            in_sight,
        })
    }

    /// Do the Select all a menu asked of the area last pressed; whether it
    /// was asked.
    pub(super) fn select_all_asked(&mut self, frame: &Frame) -> bool {
        let Some(press) = self
            .area_press
            .as_mut()
            .filter(|p| p.area.is_alive() && p.area.all_asked())
        else {
            return false;
        };
        press.select_all(frame);
        true
    }

    /// The text the selection of `area` started in.
    pub(super) fn area_text(&self, frame: &Frame, area: SelectionArea) -> Option<usize> {
        let press = self.area_press.as_ref().filter(|p| p.area == area)?;
        frame.index_of(press.text)
    }

    /// The area pointer `id` is selecting in.
    pub(super) fn selecting_area(&self, id: PointerId) -> Option<SelectionArea> {
        self.area_press.as_ref().filter(|p| p.by == Some(id)).map(|p| p.area)
    }

    /// Select from the press to `at` on screen, by the unit it was begun with.
    pub(super) fn extend_area(&mut self, frame: &Frame, text: &mut TextSystem, at: (f32, f32)) {
        let Some(press) = self.area_press.as_ref().filter(|p| p.area.is_alive()) else {
            return;
        };
        let (area, unit) = (press.area, press.grain.unit);
        let (fixed, by) = ((press.text, press.grain.from), press.by);
        let grab = self.pointers.iter().find(|p| Some(p.id) == by).and_then(|p| p.grab);
        let at = grab.map_or(at, |g| g.moves_to(at));
        let hit = self.locate(frame, at.0, at.1).0;
        let Some((i, place)) = self.nearest_text(frame, text, area, hit, at) else {
            return;
        };
        // A handle leaves something selected: at the other end it stays.
        if grab.is_some() && frame.node(i).map(|n| (n.id, place.caret)) == Some(fixed) {
            return;
        }
        let was = area.revision();
        if let Some(press) = &mut self.area_press {
            press.reach(frame, i, &around(frame, i, unit, place), false);
        }
        if matches!(by, Some(PointerId::Contact(_))) && area.revision() != was {
            crate::haptic::selection();
        }
    }

    /// The area whose selection has handles and that no pointer selects in.
    pub(super) fn area_at_rest(&self) -> Option<SelectionArea> {
        let press = self.area_press.as_ref().filter(|p| p.by.is_none())?;
        (press.area.is_alive() && press.area.has_handles()).then_some(press.area)
    }

    /// Pointer `by` selects by the character from `far`, a text and a byte of
    /// it, from here on; whether that text is still there.
    pub(super) fn select_from(&mut self, frame: &Frame, far: (NodeId, usize), by: PointerId) -> bool {
        let Some(press) = self.area_press.as_mut().filter(|_| frame.index_of(far.0).is_some()) else {
            return false;
        };
        press.text = far.0;
        press.grain = Grain::new(Unit::Character, far.1..far.1);
        press.end = None;
        press.by = Some(by);
        true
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
    /// selected, and take in the texts that came between its ends since: a
    /// list builds the rows of a selection extended past what it had built,
    /// and a message can grow a paragraph.
    pub(super) fn keep_area(&mut self, frame: &Frame) {
        let Some(press) = self.area_press.as_mut().filter(|p| p.area.is_alive()) else {
            return note_ends(frame, None);
        };
        let mut same = press.filled == Some(frame.epoch());
        press.area.keep(|part| {
            let Some(i) = frame.index_of(part.id) else { return false };
            let Some(Content::Text { content, .. }) = frame.node(i).map(|n| &n.content) else {
                return false;
            };
            // A cell before it can take more columns in a frame of the same
            // nodes.
            if text_in(frame, i).is_some_and(|within| cells_of(frame, i, within) != part.cells) {
                same = false;
            }
            if std::sync::Arc::ptr_eq(content, &part.content) {
                return true;
            }
            same = false;
            content.get(part.from..part.to) == part.content.get(part.from..part.to)
        });
        let parts = press.area.parts();
        if let [first, .., last] = &*parts
            && !same
        {
            press.filled = Some(frame.epoch());
            let order = texts(frame, press.area);
            let place = |p: &Piece| order.iter().position(|&i| frame.node(i).is_some_and(|n| n.id == p.id));
            let between = place(first).zip(place(last)).and_then(|(a, b)| order.get(a..=b));
            let now: Vec<Piece> = between
                .unwrap_or_default()
                .iter()
                .filter_map(|&i| {
                    let id = frame.node(i)?.id;
                    let from = if id == first.id { first.from } else { 0 };
                    part(frame, i, from, (id == last.id).then_some(last.to))
                })
                .collect();
            if !now.is_empty() && *now != *parts {
                select(frame, press.area, now, press.area.is_settled());
            }
        }
        // The same parts can lie further apart now.
        press.area.space(|a, b| space(frame, a, b));
        note_ends(frame, Some(press.area));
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
    /// pressed, or the whole area, and Shift with a key that moves a caret
    /// extends the selection as it does in an input.
    pub(super) fn area_key(&mut self, frame: &Frame, text: &mut TextSystem, ev: &KeyEvent) -> Option<Outcome> {
        let press = self.area_with_keys(frame)?;
        let area = press.area;
        let command =
            |key: &str| ev.modifiers.primary() && matches!(&ev.key, Key::Character(c) if c.eq_ignore_ascii_case(key));
        if command("a") {
            self.area_press.as_mut()?.select_all(frame);
            return Some(Outcome::by("select all of a selection area".to_owned()));
        }
        if command("c") && !area.is_empty() {
            area.copy();
            return Some(Outcome::by("copy of a selection area".to_owned()));
        }
        let back = moves_back(ev).filter(|_| ev.modifiers.shift)?;
        // The end that moves: of a selection with no direction yet, the one
        // the key goes to.
        let (first, last) = {
            let parts = area.parts();
            let (first, last) = (parts.first()?, parts.last()?);
            (
                (frame.index_of(first.id)?, first.from),
                (frame.index_of(last.id)?, last.to),
            )
        };
        let end = press.end.and_then(|(id, byte)| Some((frame.index_of(id)?, byte)));
        let (from, fixed) = match end {
            Some(end) if end == first && end != last => (first, last),
            Some(_) => (last, first),
            None if back && (APPLE || first == last) => (first, last),
            None => (last, first),
        };
        let to = self.step_area(frame, text, area, from, ev)?;
        self.fix_end(frame, fixed);
        self.area_press.as_mut()?.reach(frame, to.0, &(to.1..to.1), true);
        self.reveal_byte(frame, text, to);
        Some(Outcome::by(format!("key {:?} -> selection area", ev.key)))
    }

    /// Where a caret at byte `at` of text `i` of `area` goes by `ev`, over
    /// the ends of the area's texts.
    fn step_area(
        &self,
        frame: &Frame,
        text: &mut TextSystem,
        area: SelectionArea,
        (i, at): (usize, usize),
        ev: &KeyEvent,
    ) -> Option<(usize, usize)> {
        let order = texts(frame, area);
        let here = order.iter().position(|&t| t == i)?;
        let (first, last) = (*order.first()?, *order.last()?);
        let start = (first, 0);
        let end = (last, content_of(frame, last).len());
        let word = ev.modifiers.word();
        let line = cfg!(target_os = "macos") && ev.modifiers.command;
        let Key::Named(key) = ev.key else { return None };
        let step = match key {
            NamedKey::ArrowUp if line => return Some(start),
            NamedKey::ArrowDown if line => return Some(end),
            NamedKey::Home if ev.modifiers.primary() => return Some(start),
            NamedKey::End if ev.modifiers.primary() => return Some(end),
            NamedKey::ArrowLeft if line => Step::LineStart,
            NamedKey::ArrowRight if line => Step::LineEnd,
            NamedKey::ArrowLeft if word => Step::WordLeft,
            NamedKey::ArrowRight if word => Step::WordRight,
            NamedKey::ArrowLeft => Step::Left,
            NamedKey::ArrowRight => Step::Right,
            NamedKey::ArrowUp => Step::Up,
            NamedKey::ArrowDown => Step::Down,
            NamedKey::Home => Step::LineStart,
            NamedKey::End => Step::LineEnd,
            _ => return None,
        };
        let shown = self.shown(frame);
        let p = shown.paragraph(i)?;
        let to = text.step_in(p.paragraph(), &p.text, p.width, at, step);
        let mut caret = |i: usize, at| -> Option<Bounds> {
            let p = shown.paragraph(i)?;
            let c = text.caret_in_paragraph(p.paragraph(), &p.text, p.width, at);
            Some(Bounds {
                x: p.origin.0 + c.x,
                y: p.origin.1 + c.y,
                width: 0.0,
                height: c.height,
            })
        };
        // Whether the step leaves the text, which has no more that way.
        let leaves = match step {
            Step::Up | Step::Down => (caret(i, at)?.y - caret(i, to)?.y).abs() < 0.5,
            Step::LineStart | Step::LineEnd => false,
            _ => to == at,
        };
        let beside = match step {
            _ if !leaves => None,
            Step::Left | Step::WordLeft | Step::Up => here.checked_sub(1).and_then(|n| order.get(n)),
            _ => order.get(here.saturating_add(1)),
        };
        let Some(&beside) = beside else { return Some((i, to)) };
        let len = content_of(frame, beside).len();
        let at = match step {
            Step::Left => len,
            Step::Right => 0,
            Step::WordLeft | Step::WordRight => {
                let p = shown.paragraph(beside)?;
                let from = if step == Step::WordLeft { len } else { 0 };
                text.step_in(p.paragraph(), &p.text, p.width, from, step)
            }
            // Its line nearest to this one, at the same x on screen.
            _ => {
                let from = shown.rect_on_screen(i, caret(i, at)?);
                let line = caret(beside, if step == Step::Up { len } else { 0 })?;
                let x = shown.to_node(beside, (from.x, from.y)).0;
                let p = shown.paragraph(beside)?;
                let y = line.y + line.height / 2.0 - p.origin.1;
                text.hit_paragraph(p.paragraph(), &p.text, p.width, x - p.origin.0, y)
            }
        };
        Some((beside, at))
    }

    /// Scroll what byte `at` of text `i` is in until it shows.
    fn reveal_byte(&mut self, frame: &Frame, text: &mut TextSystem, (i, at): (usize, usize)) {
        let Some(p) = Shown::new(frame, None, &self.hit_keys).paragraph(i) else {
            return;
        };
        let caret = text.caret_in_paragraph(p.paragraph(), &p.text, p.width, at);
        let line = Bounds {
            x: p.origin.0 + caret.x,
            y: p.origin.1 + caret.y,
            width: 1.0,
            height: caret.height,
        };
        self.scroll_to_show(frame, i, line, super::ScrollFor::Selection);
    }

    /// The text of `area` nearest to `at` on screen, and where that is in
    /// it: the one hit, else of those in sight the one on the line
    /// pressed, else the closest above or below, at the place in sight
    /// closest to `at`.
    fn nearest_text(
        &self,
        frame: &Frame,
        text: &mut TextSystem,
        area: SelectionArea,
        hit: Option<usize>,
        at: (f32, f32),
    ) -> Option<(usize, Place)> {
        let shown = self.shown(frame);
        let own = hit
            .into_iter()
            .flat_map(|h| frame.ancestors(h))
            .find(|&i| text_in(frame, i).is_some_and(|t| t.area == area))
            .map(|i| (i, at));
        let (i, at) = own.or_else(|| {
            let away = |p: f32, lo: f32, hi: f32| (lo - p).max(p - hi).max(0.0);
            texts(frame, area)
                .into_iter()
                .filter(|&i| shown.paragraph(i).is_some())
                .filter_map(|i| {
                    let seen = in_sight(frame, &shown, i)?;
                    let far = (away(at.1, seen.y, seen.bottom()), away(at.0, seen.x, seen.right()));
                    let to = (at.0.clamp(seen.x, seen.right()), at.1.clamp(seen.y, seen.bottom()));
                    Some(((i, to), far))
                })
                .min_by(|(_, a), (_, b)| a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1)))
                .map(|(found, _)| found)
        })?;
        let p = shown.paragraph(i)?;
        let (x, y) = shown.to_node(i, at);
        let place = text.place_in(p.paragraph(), &p.text, p.width, x - p.origin.0, y - p.origin.1);
        Some((i, place))
    }

    /// A press selecting in an area, held with its pointer past the edge of
    /// what its text scrolls in, scrolls that and extends the selection to
    /// what comes there, as a text field does ([`Self::autoscroll`]);
    /// whether it did. `None` with no such press.
    pub(super) fn autoscroll_area(&mut self, frame: &Frame, text: &mut TextSystem) -> Option<bool> {
        let press = self.area_press.as_ref().filter(|p| p.area.is_alive())?;
        let at = match press.by? {
            PointerId::Mouse => self.pointer?,
            id @ PointerId::Contact(_) => self.pointers.iter().find(|p| p.id == id)?.last,
        };
        let i = frame.index_of(press.text)?;
        let shown = self.shown(frame);
        // The innermost container the pointer is past an edge of and that
        // can still go that way: a code block sideways, the list down.
        let pulled = frame.ancestors(i).find_map(|c| {
            let node = frame.node(c)?;
            let scroll = laid_scroll(node)?;
            let (x, y) = shown.to_node(c, at);
            let b = shown.bounds(c);
            let axes = scroll.user_scroll();
            let dx = if axes.0 { past(x, b.x, b.right()) } else { 0.0 };
            let dy = if axes.1 { past(y, b.y, b.bottom()) } else { 0.0 };
            let along = if node.look.text.direction == crate::style::Direction::Rtl {
                -dx
            } else {
                dx
            };
            pulls(&scroll, (along, dy)).then_some((c, scroll, (along, dy)))
        });
        // What the last step brought under the pointer, at the end too.
        if self.autoscrolled.is_some() {
            self.extend_area(frame, text, at);
        }
        let Some((c, scroll, pull)) = pulled else {
            self.stop_autoscroll();
            return Some(false);
        };
        let Some(by) = self.autoscroll_step(&scroll, pull) else {
            return Some(false);
        };
        self.queue_autoscroll();
        self.scroll_by(frame, c, by, true);
        Some(true)
    }

    /// The word of text `i` at `at` on screen.
    fn word_of(&self, frame: &Frame, text: &mut TextSystem, i: usize, at: (f32, f32)) -> Option<Range<usize>> {
        let shown = self.shown(frame);
        let p = shown.paragraph(i)?;
        let (x, y) = shown.to_node(i, at);
        text.word_in_paragraph(p.paragraph(), &p.text, p.width, x - p.origin.0, y - p.origin.1)
            .map(|(from, to)| from..to)
    }
}

impl AreaPress {
    /// Select from what the selection was begun with to `range` of text `i`.
    fn reach(&mut self, frame: &Frame, i: usize, range: &Range<usize>, settled: bool) {
        let order = texts(frame, self.area);
        let place = |i| order.iter().position(|&t| t == i);
        let Some(start) = frame.index_of(self.text) else { return };
        let (Some(a), Some(b), Some(id)) = (place(start), place(i), frame.node(i).map(|n| n.id)) else {
            return;
        };
        let Grain { from, to, .. } = self.grain;
        let one = self.grain.reach(range);
        let covered = order.get(a.min(b)..=a.max(b)).unwrap_or_default();
        let parts = covered
            .iter()
            .filter_map(|&t| match (t == start, t == i) {
                (true, true) => part(frame, t, one.0.min(one.1), Some(one.0.max(one.1))),
                (true, false) if a < b => part(frame, t, from, None),
                (true, false) => part(frame, t, 0, Some(to)),
                (false, true) if a < b => part(frame, t, 0, Some(range.end)),
                (false, true) => part(frame, t, range.start, None),
                (false, false) => part(frame, t, 0, None),
            })
            .collect();
        let end = match a.cmp(&b) {
            std::cmp::Ordering::Equal => one.1,
            std::cmp::Ordering::Less => range.end,
            std::cmp::Ordering::Greater => range.start,
        };
        self.end = Some((id, end));
        select(frame, self.area, parts, settled);
    }

    /// Select the group pressed, or the whole area.
    fn select_all(&mut self, frame: &Frame) {
        self.end = None;
        select(frame, self.area, whole(frame, self.area, self.group.as_ref()), true);
    }
}

/// The text of node `i`, empty for one that has none.
fn content_of(frame: &Frame, i: usize) -> &str {
    match frame.node(i).map(|n| &n.content) {
        Some(Content::Text { content, .. }) => content,
        _ => "",
    }
}

/// The bytes `unit` has at `place` of text `i`. The break between two texts
/// is in neither, so a paragraph here is without its own.
fn around(frame: &Frame, i: usize, unit: Unit, place: Place) -> Range<usize> {
    let content = content_of(frame, i);
    let range = unit.around(content, place);
    match unit {
        Unit::Paragraph if content.get(..range.end).is_some_and(|t| t.ends_with('\n')) => {
            range.start..range.end.saturating_sub(1)
        }
        _ => range,
    }
}

/// The part of text `i` on screen that what it scrolls in shows, `None` for
/// one scrolled out of it: a row a list keeps built out of sight is nowhere
/// a pointer can be near.
pub(super) fn in_sight(frame: &Frame, shown: &Shown<'_>, i: usize) -> Option<Bounds> {
    let own = shown.rect_on_screen(i, shown.bounds(i));
    let seen = frame
        .ancestors(i)
        .filter(|&c| frame.node(c).and_then(laid_scroll).is_some())
        .fold(own, |seen, c| seen.intersect(&shown.rect_on_screen(c, shown.bounds(c))));
    (seen.height > 0.0 && seen.width > 0.0).then_some(seen)
}

/// The part of `rect` inside `sight`, `None` for one all outside it. A caret,
/// which has no width, is in sight at its sides too.
pub(super) fn seen_in(rect: Bounds, sight: &Bounds) -> Option<Bounds> {
    let down = rect.bottom() > sight.y && rect.y < sight.bottom();
    let across = rect.right() >= sight.x && rect.x <= sight.right();
    (down && across && !sight.is_empty()).then(|| within(rect, sight))
}

/// `rect` moved and cut to lie within `area`: empty at the nearest edge for
/// one outside it.
pub(super) fn within(rect: Bounds, area: &Bounds) -> Bounds {
    let (right, bottom) = (area.right().max(area.x), area.bottom().max(area.y));
    let (x, y) = (rect.x.clamp(area.x, right), rect.y.clamp(area.y, bottom));
    Bounds {
        x,
        y,
        width: rect.right().clamp(x, right) - x,
        height: rect.bottom().clamp(y, bottom) - y,
    }
}

impl super::shown::ShownParagraph<'_> {
    pub(super) fn paragraph(&self) -> Paragraph<'_> {
        Paragraph {
            content: self.content,
            runs: self.runs,
            boxes: self.boxes,
        }
    }
}
