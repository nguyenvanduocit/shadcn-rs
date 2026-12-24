//! What the system's magnifier shows as a finger selects (iOS's text loupe):
//! the finger covers the very letters it is choosing between. It is a value of
//! the frame on screen, as the input method's area is; the platform thread
//! shows it (`gui_display::Loupe`).

use crate::events::PointerId;
use crate::geometry::{Bounds, NodeId};
use crate::layer::PointerKind;
use crate::layout::{Frame, input_text};
use crate::text::TextSystem;

use super::{InputState, Pointer};

/// Where the system magnifies text, in window coordinates.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct Loupe {
    /// Where the finger selects to: itself, or, holding a handle, that end's
    /// line by it.
    pub at: (f32, f32),
    /// The caret, or the end of the selection that moves, where one shows.
    pub caret: Option<Bounds>,
}

impl InputState {
    /// Whether contact `p` selects: held on a text input or an area, or on a
    /// handle.
    fn is_selecting(&self, p: &Pointer) -> bool {
        p.id != PointerId::Mouse && (p.word.is_some() || self.selecting_area(p.id).is_some())
    }

    /// What the magnifier shows: the text at the finger that selects. A pen
    /// hides nothing, and the mouse has none.
    pub fn loupe(&self, frame: &Frame, text: &mut TextSystem) -> Option<Loupe> {
        let p = self
            .pointers
            .iter()
            .find(|p| p.kind == PointerKind::Touch && self.is_selecting(p))?;
        let at = p.selects_at();
        let ends = match p.selects_in(frame) {
            Some((i, _)) => self.ends_in_field(frame, text, i),
            None => self.ends_in_area(frame, text, p.id),
        };
        let far = |b: &Bounds| (b.x - at.0).hypot(b.y + b.height / 2.0 - at.1);
        let caret = ends.into_iter().flatten().min_by(|a, b| far(a).total_cmp(&far(b)));
        Some(Loupe { at, caret })
    }

    /// Whether a contact holds the caret of a text input: it does not blink.
    pub(crate) fn holds_caret(&self) -> bool {
        self.pointers.iter().any(|p| p.word.is_some())
    }

    /// Both ends of what text input `i` has selected, on screen.
    fn ends_in_field(&self, frame: &Frame, text: &mut TextSystem, i: usize) -> [Option<Bounds>; 2] {
        let shown = self.shown(frame);
        let Some(f) = shown.field(i) else { return [None; 2] };
        let it = input_text(text, &f.content, &f.text, f.area, f.multiline, f.focused, f.scrolled);
        [f.selection.0, f.selection.1].map(|offset| {
            let c = text.caret(&f.content, &it.t, it.width, offset);
            Some(shown.rect_on_screen(i, line(it.origin, (c.x, c.y), c.height)))
        })
    }

    /// Both ends of what contact `id` has selected in an area, on screen;
    /// none for one in a row that is not built.
    fn ends_in_area(&self, frame: &Frame, text: &mut TextSystem, id: PointerId) -> [Option<Bounds>; 2] {
        let Some(area) = self.selecting_area(id).filter(|a| a.is_alive()) else {
            return [None; 2];
        };
        let parts = area.parts();
        let shown = self.shown(frame);
        let mut end = |id: NodeId, offset: usize| {
            let i = frame.index_of(id)?;
            let p = shown.paragraph(i)?;
            let c = text.caret_in_paragraph(p.paragraph(), &p.text, p.width, offset);
            Some(shown.rect_on_screen(i, line(p.origin, (c.x, c.y), c.height)))
        };
        [
            parts.first().and_then(|p| end(p.id, p.from)),
            parts.last().and_then(|p| end(p.id, p.to)),
        ]
    }
}

/// The caret at `at` of a text whose corner is at `origin`.
fn line(origin: (f32, f32), at: (f32, f32), height: f32) -> Bounds {
    Bounds {
        x: origin.0 + at.0,
        y: origin.1 + at.1,
        width: 2.0,
        height,
    }
}
