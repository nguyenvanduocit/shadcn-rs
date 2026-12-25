//! Dragging selected text out of the window (ADR-0059): the mouse, pressed on
//! what is selected, holds it. What was pressed is known only as it moves or
//! comes up, so until then the selection stays: moved once it has rested, it
//! takes the text along, moved sooner it selects from where it went down, and
//! let go it is a click there. The drag itself is the system's.

use crate::geometry::Bounds;
use crate::layout::Frame;
use crate::services::{Service, ask};
use crate::text::TextSystem;

use super::{InputState, Outcome, PointerId, PointerKind, Reach, drags_anywhere};

/// How long the mouse rests on selected text before a move takes it along,
/// 150 ms as Blink and WebKit have it on macOS (`kTextDragDelay`), where a
/// quicker one selects anew.
const RESTS: u64 = 150_000_000;

/// How far it moves before it is one or the other (Blink's
/// `kTextDragHysteresis`).
const MOVES: f32 = 3.0;

impl InputState {
    /// The press of `id` at `at` on screen, on `chain`, is one on what is
    /// selected there: whether that waits for what the pointer does.
    pub(super) fn holds_selected(
        &mut self,
        frame: &Frame,
        text: &mut TextSystem,
        id: PointerId,
        chain: &[usize],
        at: (f32, f32),
    ) -> bool {
        let once = |p: &super::Pointer| p.id == id && p.kind == PointerKind::Mouse && p.clicks == 1;
        // A node that is dragged itself has the press.
        let dragged = || {
            chain
                .first()
                .is_some_and(|&h| Reach::Gesture.target(frame, h, drags_anywhere).is_some())
        };
        let holds = gui_display::services::DRAGS
            && !self.modifiers.shift
            && self.pointers.iter().any(once)
            && !dragged()
            && self.selected_under(frame, text, chain, at).is_some();
        if holds && let Some(p) = self.pointers.iter_mut().find(|p| p.id == id) {
            p.holds_selected = Some(crate::clock::current_nanos());
        }
        holds
    }

    /// The selected text whose letters are at `at` on screen, as Copy has
    /// it: of the input or the area `chain` is in. A password's is not told.
    fn selected_under(&self, frame: &Frame, text: &mut TextSystem, chain: &[usize], at: (f32, f32)) -> Option<String> {
        let input = chain.iter().find_map(|&i| Some((i, frame.behaviour(i)?.field?)));
        let selected = if let Some((i, field)) = input {
            if Self::is_secret(frame, i) {
                return None;
            }
            let (x, y) = self.shown(frame).to_node(i, at);
            let (place, _) = self.letter_at(frame, text, i, x, y).filter(|(_, over)| *over)?;
            field.edit.with_untracked(|e| {
                let (from, to) = e.selection();
                (from..to).contains(&place.on).then(|| e.selected_text().to_owned())
            })?
        } else {
            self.area_selected_at(frame, text, chain, at)?
        };
        (!selected.trim().is_empty()).then_some(selected)
    }

    /// The mouse, which holds selected text since it went down on it, moved
    /// to `to` on screen: it takes the text along, or selects from there on.
    pub(super) fn carry_selected(&mut self, frame: &Frame, text: &mut TextSystem, to: (f32, f32)) -> Outcome {
        let Some(p) = self.pointers.iter_mut().find(|p| p.id == PointerId::Mouse) else {
            return Outcome::default();
        };
        let start = p.start;
        let Some(since) = p.holds_selected else {
            return Outcome::default();
        };
        if (to.0 - start.0).hypot(to.1 - start.1) <= MOVES {
            return Outcome::default();
        }
        p.holds_selected = None;
        let chain = self.pressed_chain(frame);
        let rested = crate::clock::current_nanos().saturating_sub(since) >= RESTS;
        // Read now: it may have changed since it went down.
        let selected = rested
            .then(|| self.selected_under(frame, text, &chain, start))
            .flatten();
        let Some(selected) = selected else {
            self.press_held(frame, text, &chain, start);
            return Outcome::redraw();
        };
        let at = Bounds {
            x: to.0,
            y: to.1,
            width: 0.0,
            height: 0.0,
        };
        ask(Service::Drag, &selected, at);
        // That press was no click for the next one to count from.
        self.click_run = None;
        // The system has the pointer from here on: its release never comes.
        self.let_go(frame, |p| p.id == PointerId::Mouse)
            .merge(Outcome::by("selected text dragged out".to_owned()))
    }

    /// The mouse comes up on the selected text it holds: a click there.
    pub(super) fn click_selected(&mut self, frame: &Frame, text: &mut TextSystem) {
        let held = self
            .pointers
            .iter_mut()
            .find(|p| p.id == PointerId::Mouse)
            .and_then(|p| p.holds_selected.take().map(|_| p.start));
        if let Some(start) = held {
            let chain = self.pressed_chain(frame);
            self.press_held(frame, text, &chain, start);
        }
    }

    /// The press that waited does what it would have done as it went down,
    /// without a Shift held since.
    fn press_held(&mut self, frame: &Frame, text: &mut TextSystem, chain: &[usize], start: (f32, f32)) {
        let shift = std::mem::take(&mut self.modifiers.shift);
        self.press_text(frame, text, PointerId::Mouse, chain, start);
        self.modifiers.shift = shift;
    }

    /// What the mouse went down on and the nodes above it, innermost first.
    fn pressed_chain(&self, frame: &Frame) -> Vec<usize> {
        self.pointers
            .iter()
            .find(|p| p.id == PointerId::Mouse)
            .and_then(|p| p.hit.as_ref()?.find(frame))
            .map(|h| frame.ancestors(h).collect())
            .unwrap_or_default()
    }
}
