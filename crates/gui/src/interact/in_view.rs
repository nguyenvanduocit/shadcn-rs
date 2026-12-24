//! What the user types in is kept in view: a field scrolls into view as it
//! gets the focus, as a phone's keyboard comes up over it and as it is typed
//! in, and what the keyboard moves the focus to does as well. A press moves
//! nothing: what it hit shows already.

use crate::edit::{TextEdit, TextField};
use crate::focus::{self, FocusId};
use crate::geometry::Bounds;
use crate::layout::Frame;
use crate::text::TextSystem;

use super::shown::{Shown, laid_bounds, laid_content_box, laid_scroll};
use super::{InputState, ScrollFor, focused_node, ime_text_of};

/// Room for a focus ring around what is brought into view, in logical pixels.
const RING: f32 = 4.0;

/// What a field's own last ask to show its caret found: the ask, and the
/// value's revision and the selection then.
type Typed = (u64, u64, (usize, usize));

/// What was last brought into view.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct InView {
    focus: Option<FocusId>,
    typed: Option<Typed>,
    /// How much of the window the on-screen keyboard covered.
    keyboard: f32,
}

fn typed(field: &TextField) -> Typed {
    let asked = field.view.with_untracked(|v| v.applied);
    field.edit.with_untracked(|e| (asked, e.revision(), e.selection()))
}

impl InputState {
    /// Scroll to what has the focus, where it came to have it, or was typed
    /// in, since the last pass. Whether anything scrolled.
    pub(super) fn keep_focus_in_view(&mut self, frame: &Frame, text: &mut TextSystem) -> bool {
        let keyboard = crate::untracked(crate::environment::keyboard_inset);
        let Some(id) = focus::focused() else {
            self.in_view = InView {
                keyboard,
                ..InView::default()
            };
            return false;
        };
        // Not laid out yet: once it is.
        let Some(i) = focused_node(frame, id).filter(|&i| frame.shown(i)) else {
            return false;
        };
        let field = frame.behaviour(i).and_then(|b| b.field).filter(TextField::is_alive);
        let now = InView {
            focus: Some(id),
            typed: field.as_ref().map(typed),
            keyboard,
        };
        let was = std::mem::replace(&mut self.in_view, now);
        if !self.pointers.is_empty() {
            return false;
        }
        let moved = was.focus != now.focus;
        let Some(field) = field else {
            return moved
                && focus::focus_visible()
                && frame
                    .node(i)
                    .map(laid_bounds)
                    .is_some_and(|b| self.scroll_to_show(frame, i, b.outset(RING), ScrollFor::Focus));
        };
        let edited = match (was.typed, now.typed) {
            (Some(a), Some(b)) => a.0 != b.0 && (a.1, a.2) != (b.1, b.2) && !field.edit.with_untracked(all_selected),
            _ => false,
        };
        let whole = moved || keyboard > was.keyboard;
        if !whole && !edited {
            return false;
        }
        let boxed = frame.node(i).map(laid_bounds).map(|b| b.outset(RING));
        // Typed in, or longer than the page shows, its caret's line does.
        let b = boxed
            .filter(|b| whole && fits(frame, i, b.height))
            .or_else(|| self.caret_line(frame, text, i));
        b.is_some_and(|b| self.scroll_to_show(frame, i, b, ScrollFor::Focus))
    }

    /// The line of the caret of field `i`, as laid out.
    fn caret_line(&self, frame: &Frame, text: &mut TextSystem, i: usize) -> Option<Bounds> {
        let f = Shown::new(frame, None, &self.hit_keys).field(i)?;
        let (from, caret) = ime_text_of(text, &f);
        Some(
            Bounds {
                x: f.area.x + f.scrolled.0 + from.0 + caret.x,
                y: f.area.y + f.scrolled.1 + from.1 + caret.y,
                width: 1.0,
                height: caret.height,
            }
            .outset(RING),
        )
    }
}

fn all_selected(e: &TextEdit) -> bool {
    e.has_selection() && e.selection() == (0, e.text().len())
}

/// Whether every container around node `i` that scrolls up and down shows as
/// much as `height` at once.
fn fits(frame: &Frame, i: usize, height: f32) -> bool {
    frame
        .ancestors(i)
        .skip(1)
        .filter_map(|a| frame.node(a))
        .filter(|n| laid_scroll(n).is_some_and(|s| s.user_scroll().1))
        .all(|n| laid_content_box(n).height >= height)
}
