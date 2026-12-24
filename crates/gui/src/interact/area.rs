//! Selecting text that is no input, in an area (ADR-0059): the gestures and
//! the keys of [`crate::SelectionArea`]. Every point is hit in the frame the
//! event was routed in, by [`super::Shown::paragraph`].

use crate::element::Handlers;
use crate::events::{Key, KeyEvent, PointerId, TouchEvent};
use crate::geometry::{Bounds, NodeId};
use crate::layout::{Content, Frame};
use crate::selection::{InArea, Part, SelectionArea, SelectionGroup};
use crate::text::{Caret, Paragraph, TextSystem};
use crate::text_menu::{AreaMenu, MenuOf, TextMenu};

use super::shown::{Shown, laid_content_box, laid_painted_rect, laid_scroll, laid_viewport};
use super::{InputState, Outcome, interactive, label, past, pulls};

/// Whether the platform's own text selects the word under a secondary press.
const APPLE: bool = cfg!(any(target_os = "macos", target_os = "ios"));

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
fn part(frame: &Frame, i: usize, from: usize, to: Option<usize>) -> Option<Part> {
    let node = frame.node(i)?;
    let Content::Text { content, .. } = &node.content else {
        return None;
    };
    let within = text_in(frame, i)?;
    Some(Part {
        id: node.id,
        group: within.group.clone(),
        lines: within.lines,
        content: std::sync::Arc::clone(content),
        from,
        to: to.unwrap_or(content.len()),
    })
}

/// All that Select all takes in `area`: the texts of `group`, or every text.
fn whole(frame: &Frame, area: SelectionArea, group: Option<&SelectionGroup>) -> Vec<Part> {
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
    let path = |part: &Part| frame.index_of(part.id).map(|i| frame.path_of(i));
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
    note_ends(frame, Some(area));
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
        self.start_area(frame, area, (i, from, to), Some(id));
    }

    /// Clear what is selected, unless it is in `area`: a window has one
    /// selection at a time.
    fn leave_area(&mut self, area: Option<SelectionArea>) {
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

    /// Select bytes `from..to` of text `i` of `area`, `by` the pointer that
    /// goes on selecting from them (`None`: the press is over).
    fn start_area(
        &mut self,
        frame: &Frame,
        area: SelectionArea,
        (i, from, to): (usize, usize, usize),
        by: Option<PointerId>,
    ) {
        let Some(node) = frame.node(i) else { return };
        let parts = part(frame, i, from, Some(to)).into_iter().collect();
        select(frame, area, parts, by.is_none());
        self.area_press = Some(AreaPress {
            area,
            group: text_in(frame, i).and_then(|t| t.group.clone()),
            text: node.id,
            from,
            to,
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
        self.start_area(frame, area, (i, anchor.min(caret), anchor.max(caret)), None);
        true
    }

    /// Contact `id`, held on `h` at `at` on screen into a long press, selects
    /// the word there. Its moves extend from that word ([`Self::area_moved`])
    /// and its lift opens the menu. `None` where there is no word, or for a
    /// press that is another node's. What has focus keeps it: a phone's
    /// keyboard going down would move the text from under the finger.
    pub(super) fn hold_area(
        &mut self,
        frame: &Frame,
        text: &mut TextSystem,
        h: usize,
        id: PointerId,
        at: (f32, f32),
    ) -> Option<Outcome> {
        let area = area_of(frame, h, |h| {
            h.long_press.is_some() || h.secondary_click.is_some() || h.drag_after_long_press
        })?;
        let i = frame.ancestors(h).find(|&i| text_in(frame, i).is_some())?;
        let (from, to) = self.word_of(frame, text, i, at)?;
        crate::text_menu::set(None);
        self.leave_area(Some(area));
        self.start_area(frame, area, (i, from, to), Some(id));
        Some(Outcome::by(format!(
            "long press ({:.0},{:.0}) selects in {}",
            at.0,
            at.1,
            label(frame, i)
        )))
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
        let (i, offset) = self.nearest_text(frame, text, area, Some(h), at)?;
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
            let (from, to) = word.unwrap_or((offset, offset));
            self.start_area(frame, area, (i, from, to), None);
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
        let (cx, cy) = (p.origin.0 + caret.x, p.origin.1 + caret.y);
        let on_text = (cy..=cy + caret.height).contains(&y) && (x - cx).abs() <= caret.height;
        on_text.then(|| {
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

    /// The menu for what `area` has selected, where the frame laid out has
    /// it; `None` once that is cleared or not in the frame.
    pub(super) fn area_menu(&self, frame: &Frame, text: &mut TextSystem, area: SelectionArea) -> Option<TextMenu> {
        let press = self.area_press.as_ref().filter(|p| p.area == area && area.is_alive())?;
        let parts = area.parts();
        let laid = Shown::new(frame, None, &self.hit_keys);
        let mut bounds: Option<Bounds> = None;
        for (n, part) in parts.iter().enumerate() {
            let i = frame.index_of(part.id)?;
            let (node, p) = (frame.node(i)?, laid.paragraph(i)?);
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
            let mut seen = laid_painted_rect(frame, i, rect);
            if let Some(clip) = frame.window_clip(node) {
                seen = within(seen, &clip);
            }
            bounds = Some(bounds.map_or(seen, |b| b.union(&seen)));
        }
        let whole = whole(frame, area, press.group.as_ref());
        Some(TextMenu {
            of: MenuOf::Area(AreaMenu {
                area,
                revision: area.revision(),
                more: *parts != *whole,
            }),
            bounds: within(bounds?, &laid_viewport(frame)),
            pointer: None,
            by_mouse: false,
        })
    }

    /// Do the Select all a menu asked of the area last pressed; whether it
    /// was asked.
    pub(super) fn select_all_asked(&self, frame: &Frame) -> bool {
        let Some(press) = self
            .area_press
            .as_ref()
            .filter(|p| p.area.is_alive() && p.area.all_asked())
        else {
            return false;
        };
        select(frame, press.area, whole(frame, press.area, press.group.as_ref()), true);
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
    /// selected, and take in the texts that came between its ends since: a
    /// list builds the rows of a selection extended past what it had built,
    /// and a message can grow a paragraph.
    pub(super) fn keep_area(&mut self, frame: &Frame) {
        let Some(press) = self.area_press.as_mut().filter(|p| p.area.is_alive()) else {
            return note_ends(frame, None);
        };
        let mut same = press.filled == Some(frame.epoch());
        press.area.keep(|part| {
            let node = frame.index_of(part.id).and_then(|i| frame.node(i));
            let Some(Content::Text { content, .. }) = node.map(|n| &n.content) else {
                return false;
            };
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
            let place = |p: &Part| order.iter().position(|&i| frame.node(i).is_some_and(|n| n.id == p.id));
            let between = place(first).zip(place(last)).and_then(|(a, b)| order.get(a..=b));
            let now: Vec<Part> = between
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
    /// pressed, or the whole area.
    pub(super) fn area_key(&self, frame: &Frame, ev: &KeyEvent) -> Option<Outcome> {
        let press = self.area_with_keys(frame)?;
        let command =
            |key: &str| ev.modifiers.primary() && matches!(&ev.key, Key::Character(c) if c.eq_ignore_ascii_case(key));
        if command("a") {
            select(frame, press.area, whole(frame, press.area, press.group.as_ref()), true);
            return Some(Outcome::by("select all of a selection area".to_owned()));
        }
        if command("c") && !press.area.is_empty() {
            press.area.copy();
            return Some(Outcome::by("copy of a selection area".to_owned()));
        }
        None
    }

    /// The text of `area` nearest to `at` on screen, and the byte of it
    /// there: the one hit, else of those in sight the one on the line
    /// pressed, else the closest above or below, at the place in sight
    /// closest to `at`.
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
        let offset = text.hit_paragraph(p.paragraph(), &p.text, p.width, x - p.origin.0, y - p.origin.1);
        Some((i, offset))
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
    fn word_of(&self, frame: &Frame, text: &mut TextSystem, i: usize, at: (f32, f32)) -> Option<(usize, usize)> {
        let shown = self.shown(frame);
        let p = shown.paragraph(i)?;
        let (x, y) = shown.to_node(i, at);
        text.word_in_paragraph(p.paragraph(), &p.text, p.width, x - p.origin.0, y - p.origin.1)
    }
}

/// The part of text `i` on screen that what it scrolls in shows, `None` for
/// one scrolled out of it: a row a list keeps built out of sight is nowhere
/// a pointer can be near.
fn in_sight(frame: &Frame, shown: &Shown<'_>, i: usize) -> Option<Bounds> {
    let own = shown.rect_on_screen(i, shown.bounds(i));
    let seen = frame
        .ancestors(i)
        .filter(|&c| frame.node(c).and_then(laid_scroll).is_some())
        .fold(own, |seen, c| seen.intersect(&shown.rect_on_screen(c, shown.bounds(c))));
    (seen.height > 0.0 && seen.width > 0.0).then_some(seen)
}

/// `rect` moved and cut to lie within `area`: empty at the nearest edge for
/// one outside it.
fn within(rect: Bounds, area: &Bounds) -> Bounds {
    let (right, bottom) = (area.right().max(area.x), area.bottom().max(area.y));
    let (x, y) = (rect.x.clamp(area.x, right), rect.y.clamp(area.y, bottom));
    Bounds {
        x,
        y,
        width: rect.right().clamp(x, right) - x,
        height: rect.bottom().clamp(y, bottom) - y,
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
