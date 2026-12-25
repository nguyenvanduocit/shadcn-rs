//! A finger moves an end of a selection by its handle (ADR-0059). The contact
//! that goes down on one stays a tap until it moves or is held; from then on
//! it selects as a finger held on the text does ([`super::area`],
//! [`InputState::held_moved`]), by the character and from the other end.

use crate::edit::{Holds, TextEdit, TextField};
use crate::events::{PointerId, TouchEvent};
use crate::layout::Frame;
use crate::selection::SelectionArea;
use crate::text::TextSystem;
use crate::text::handle::{End, takes, tapped};

use super::shown::laid_content_box;
use super::touch::control;
use super::{Held, InputState, Outcome, disabled, focused_node};

/// What a selection is made in.
#[derive(Clone, Copy, PartialEq)]
enum Of {
    Area(SelectionArea),
    Field(TextField),
}

/// A handle a contact went down on.
#[derive(Clone, Copy)]
pub(super) struct Grab {
    of: Of,
    end: End,
    /// From the contact to the middle of the line the handle is at: the end
    /// goes where that comes, and the finger hides no text.
    by: (f32, f32),
    /// It went down on the knob: a tap there is the selection's.
    knob: bool,
}

impl Grab {
    /// The place in the text that a contact at `at` moves the end to.
    pub(super) fn moves_to(&self, at: (f32, f32)) -> (f32, f32) {
        (at.0 + self.by.0, at.1 + self.by.1)
    }
}

impl InputState {
    /// The input whose selection has handles and that no contact selects in,
    /// and its node.
    fn field_at_rest(&self, frame: &Frame) -> Option<(usize, TextField)> {
        if self.pointers.iter().any(|p| p.word.is_some()) {
            return None;
        }
        let i = focused_node(frame, crate::focus::focused()?).filter(|&i| !disabled(frame, i))?;
        let field = frame.behaviour(i)?.field.filter(TextField::is_alive)?;
        field.edit.with_untracked(TextEdit::has_handles).then_some((i, field))
    }

    /// Whether what is selected in `of` has handles still, and no pointer
    /// selects there.
    fn at_rest(&self, frame: &Frame, of: Of) -> bool {
        match of {
            Of::Area(area) => self.area_at_rest() == Some(area),
            Of::Field(field) => self.field_at_rest(frame).is_some_and(|(_, f)| f == field),
        }
    }

    /// The handle a contact at `at` on screen, over node `h`, goes down on:
    /// the nearest in reach, where the text it belongs to shows and nothing in
    /// a layer above it lies there.
    pub(super) fn handle_at(&self, frame: &Frame, h: Option<usize>, at: (f32, f32)) -> Option<Grab> {
        let area = self.area_at_rest().map(|area| {
            let parts = area.parts();
            let node = |part: Option<&crate::selection::Piece>| frame.index_of(part?.id);
            (Of::Area(area), node(parts.first()), node(parts.last()))
        });
        let field = self
            .field_at_rest(frame)
            .map(|(i, field)| (Of::Field(field), Some(i), Some(i)));
        let layer = |i: usize| frame.node(i).map(|n| frame.layer_number(n));
        let shown = self.shown(frame);
        [area, field]
            .into_iter()
            .flatten()
            .flat_map(|(of, first, last)| [(of, End::First, first), (of, End::Last, last)])
            .filter_map(|(of, end, i)| {
                let i = i?;
                if !frame.shown(i) || self.layers.blocked(frame, i) || h.is_some_and(|h| layer(h) > layer(i)) {
                    return None;
                }
                let node = frame.node(i)?;
                let handle = node.text_marks.as_ref()?.handles.iter().find(|h| h.end == end)?;
                let text = laid_content_box(node);
                let line = shown.rect_on_screen(i, handle.at.translated(text.x, text.y));
                let middle = line.y + line.height / 2.0;
                let seen = super::area::in_sight(frame, &shown, i)?;
                if middle < seen.y || middle > seen.bottom() {
                    return None;
                }
                let far = takes(end, line, at)?;
                let grab = Grab {
                    of,
                    end,
                    by: (line.x - at.0, middle - at.1),
                    knob: tapped(end, line, at),
                };
                Some((far, grab))
            })
            .min_by(|(a, _), (b, _)| a.total_cmp(b))
            .map(|(_, grab)| grab)
    }

    /// Contact `ev`, down on a handle, moved: past the slop it moves that end.
    /// `None` for any other contact, and before that.
    pub(super) fn handle_moved(&mut self, frame: &Frame, text: &mut TextSystem, ev: &TouchEvent) -> Option<Outcome> {
        let id = PointerId::Contact(ev.id);
        let k = self.pointers.iter().position(|p| p.id == id)?;
        let p = self.pointers.get(k)?;
        let of = p.grab?.of;
        let far = (ev.x - p.start.0).hypot(ev.y - p.start.1);
        if far <= crate::gesture::SLOP || !self.take_handle(frame, k) {
            return None;
        }
        match of {
            Of::Area(_) => self.area_moved(frame, text, ev),
            Of::Field(_) => self.held_moved(frame, text, ev),
        }
    }

    /// Pointer `k` selects from here on, from the end its handle is not at;
    /// whether it does. The bar goes until it lifts. A handle whose selection
    /// was cleared, or is another contact's, since it went down is none any
    /// more.
    pub(super) fn take_handle(&mut self, frame: &Frame, k: usize) -> bool {
        let Some((id, grab)) = self.pointers.get_mut(k).and_then(|p| Some((p.id, p.grab.take()?))) else {
            return false;
        };
        if !self.at_rest(frame, grab.of) || !self.select_by(frame, (k, id), &grab) {
            return false;
        }
        crate::text_menu::set(None);
        self.away = None;
        if let Some(p) = self.pointers.get_mut(k) {
            p.grab = Some(grab);
            if let Some(g) = p.gesture.as_mut() {
                g.not_single();
            }
        }
        self.end_press(frame, k);
        true
    }

    /// Pointer `k`, `id`, selects from the end that `grab` is not at; whether
    /// that is still there.
    fn select_by(&mut self, frame: &Frame, (k, id): (usize, PointerId), grab: &Grab) -> bool {
        match grab.of {
            Of::Area(area) => {
                let parts = area.parts();
                let far = match grab.end {
                    End::First => parts.last().map(|p| (p.id, p.to)),
                    End::Last => parts.first().map(|p| (p.id, p.from)),
                };
                far.is_some_and(|far| self.select_from(frame, far, id))
            }
            Of::Field(field) => {
                let i = self.field_at_rest(frame).map(|(i, _)| i);
                let Some((i, p)) = i.zip(self.pointers.get_mut(k)) else {
                    return false;
                };
                field.edit.update(|e| e.hold_end(grab.end));
                p.selecting = Held::of(frame, i);
                p.word = Some((field.edit.with_untracked(TextEdit::revision), Holds::End));
                true
            }
        }
    }

    /// A tap of a contact that went down on a knob, over node `h`: the bar
    /// comes or goes, as by a tap on what is selected. `None` where a control
    /// under it takes the tap.
    pub(super) fn tap_handle(
        &mut self,
        frame: &Frame,
        text: &mut TextSystem,
        h: Option<usize>,
        (grab, menu): (Option<Grab>, bool),
    ) -> Option<Outcome> {
        let of = grab.filter(|g| g.knob)?.of;
        if h.is_some_and(|h| control(frame, h).is_some()) || !self.at_rest(frame, of) {
            return None;
        }
        let bar = match of {
            Of::Area(area) => self.area_menu(frame, text, area),
            Of::Field(field) => self.text_menu_of(frame, text, field),
        }?;
        self.away = None;
        crate::text_menu::set((!menu).then_some(bar));
        Some(Outcome::by("tap on a selection's handle".to_owned()))
    }
}
