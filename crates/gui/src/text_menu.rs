//! What a finger or a pen selected in a text input, and what can be done
//! with it: an app draws a bar over [`TextMenu::bounds`] while
//! [`text_menu`] holds one (`shadcn::text_menu_bar`).
//!
//! A contact held on an input selects the word there, and moving it extends
//! the selection (`interact.rs`, `hold_text`). As it lifts the menu opens. It
//! stands for one selection of one value: it closes once either is another,
//! the input loses focus or goes, or the user scrolls what the input is in.

use crate::edit::TextField;
use crate::element::{InputMode, InputType};
use crate::geometry::Bounds;

/// The commands for what a contact selected in a text input ([`text_menu`]).
#[derive(Clone, Copy, PartialEq)]
pub struct TextMenu {
    pub(crate) field: TextField,
    pub(crate) mode: InputMode,
    pub(crate) multiline: bool,
    /// The value and the selection it is for.
    pub(crate) revision: u64,
    pub(crate) selection: (usize, usize),
    pub(crate) bounds: Bounds,
}

impl std::fmt::Debug for TextMenu {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TextMenu")
            .field("selection", &self.selection)
            .field("bounds", &self.bounds)
            .finish_non_exhaustive()
    }
}

/// The menu for what a finger or a pen selected in a text input of this
/// window, or where it was held with no word there, once it lifted (tracked).
#[must_use]
pub fn text_menu() -> Option<TextMenu> {
    crate::focus::window_signals().text_menu.get()
}

/// The menu open now (not tracked).
pub(crate) fn open() -> Option<TextMenu> {
    crate::focus::window_signals().text_menu.get_untracked()
}

/// Open `menu`, or close the one open.
pub(crate) fn set(menu: Option<TextMenu>) {
    if open() == menu {
        return;
    }
    if let Some(s) = crate::focus::window_signals_to_write() {
        crate::engine::commit_here(|c| s.text_menu.put(menu, c));
    }
}

impl TextMenu {
    /// The selection, or the caret, as the window shows it: the part of it
    /// inside the input's box.
    #[must_use]
    pub fn bounds(&self) -> Bounds {
        self.bounds
    }

    /// Whether any text is selected.
    #[must_use]
    pub fn has_selection(&self) -> bool {
        self.selection.0 != self.selection.1
    }

    /// Whether the input takes edits.
    #[must_use]
    pub fn editable(&self) -> bool {
        !self.mode.read_only
    }

    /// Whether the selection may be copied out: not a password's.
    #[must_use]
    pub fn copyable(&self) -> bool {
        copyable(self.mode)
    }

    /// Whether [`Self::select_all`] would select more.
    #[must_use]
    pub fn can_select_all(&self) -> bool {
        self.field.is_alive()
            && self
                .field
                .edit
                .with_untracked(|e| self.selection != (0, e.text().len()))
    }

    /// Put the selection on the clipboard and delete it, as ⌘X does.
    pub fn cut(&self) {
        if self.editable() && self.field.is_alive() {
            copy_selection(self.field, self.mode, true);
        }
        set(None);
    }

    /// Put the selection on the clipboard, as ⌘C does.
    pub fn copy(&self) {
        if self.field.is_alive() {
            copy_selection(self.field, self.mode, false);
        }
        set(None);
    }

    /// Put the clipboard's text in place of the selection, as ⌘V does.
    pub fn paste(&self) {
        if self.editable() && self.field.is_alive() {
            let pasted = pasted(self.multiline);
            if !pasted.is_empty() {
                self.field.edit.update(|e| {
                    e.paste(&pasted);
                    if !self.copyable() {
                        e.clear_history();
                    }
                });
                self.field.reveal();
            }
        }
        set(None);
    }

    /// Select the whole value; the menu stays, for all of it.
    pub fn select_all(&self) {
        if !self.field.is_alive() {
            return set(None);
        }
        self.field.edit.update(crate::edit::TextEdit::select_all);
        let selection = self.field.edit.with_untracked(crate::edit::TextEdit::selection);
        set(Some(Self { selection, ..*self }));
    }

    /// Close it, the selection left as it is.
    pub fn close(&self) {
        set(None);
    }
}

/// Whether an input of `mode` lets its value be copied out: a password's
/// never is, as browsers keep it.
pub(crate) fn copyable(mode: InputMode) -> bool {
    mode.input_type != InputType::Password
}

/// Put what `field` has selected on the clipboard. A `cut` deletes it on the
/// clipboard's answer, and only what was copied, at the revision it was
/// copied from (ADR-0028: confirm-then-act): never on a stale answer.
pub(crate) fn copy_selection(field: TextField, mode: InputMode, cut: bool) {
    if !copyable(mode) {
        return;
    }
    let edit = field.edit;
    let (out, from) = edit.with_untracked(|e| (e.selected_text().to_owned(), (e.revision(), e.selection())));
    if out.is_empty() {
        return;
    }
    crate::clipboard::answered(out, from, move |wrote, (revision, (from, to))| {
        if !cut || wrote.is_err() || !edit.is_alive() || edit.with_untracked(|e| e.revision()) != revision {
            return;
        }
        edit.update(|e| e.replace(from..to, "", from, from));
    });
}

/// The clipboard's text as an input takes it: on one line, unless it is
/// `multiline`.
pub(crate) fn pasted(multiline: bool) -> String {
    let pasted = crate::clipboard::paste().unwrap_or_default();
    if multiline {
        pasted
    } else {
        pasted.replace(['\n', '\r'], " ")
    }
}
