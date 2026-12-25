//! What a phone's keyboard types into, told back to it: it reads the text
//! before the caret, to compose a word and to go on deleting while the key is
//! held (`gui_display::typing`).

use gui_display::typing::Field;

use crate::edit::{Preedit, TextEdit, TextField};
use crate::focus::FocusId;
use crate::layout::Frame;

use super::{InputState, focused_node};

/// What the keyboard types into, after the last thing typed that is in it.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct TypedInto {
    /// The number of that thing ([`gui_display::typing::TextInput::follow`]).
    pub after: u64,
    /// The input's text; `None` for one whose text is its own (a terminal).
    pub field: Option<Field>,
}

/// Which text was last told: the same is not told again, nor copied.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Told {
    after: u64,
    input: FocusId,
    /// The value's revision, its selection and what is composed there.
    text: Option<(u64, (usize, usize), Option<Preedit>)>,
}

impl InputState {
    /// All that the keyboard typed up to `number` is handled.
    pub(crate) fn typed(&mut self, number: u64) {
        self.typed = number;
    }

    /// The text typed into, where the input method was last told it may type,
    /// unless it is as it was last told.
    pub fn typed_into(&mut self, frame: &Frame) -> Option<TypedInto> {
        let Some(target) = self.ime_told else {
            self.typed_told = None;
            return None;
        };
        let field = focused_node(frame, target.field)
            .and_then(|i| frame.behaviour(i)?.field)
            .filter(TextField::is_alive);
        let which = |e: &TextEdit| (e.revision(), e.selection(), e.preedit().cloned());
        let now = Told {
            after: self.typed,
            input: target.field,
            text: field.map(|f| f.edit.with_untracked(which)),
        };
        if self.typed_told.as_ref() == Some(&now) {
            return None;
        }
        self.typed_told = Some(now);
        Some(TypedInto {
            after: self.typed,
            field: field.map(|f| f.edit.with_untracked(|e| shown(e, !target.composes))),
        })
    }
}

/// `edit` with what is composed in it.
fn shown(edit: &TextEdit, secret: bool) -> Field {
    let (shown, marked) = edit.composed(None);
    let cursor = edit.preedit().and_then(|p| p.cursor);
    let selection = match (marked, cursor) {
        (Some((from, _)), Some((a, b))) => (from.saturating_add(a), from.saturating_add(b)),
        _ => shown.selection(),
    };
    Field {
        text: shown.text.to_string(),
        selection,
        marked,
        secret,
    }
}
