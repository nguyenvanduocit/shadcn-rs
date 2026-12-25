//! What can be done with what is selected in a text input or in a
//! [`SelectionArea`], by touch or by a right click: an app draws it while [`text_menu`] holds one
//! (`shadcn::text_menu_bar`), a bar over [`TextMenu::bounds`] for a touch, a
//! menu at [`TextMenu::pointer`] for a right click.
//!
//! A contact held on an input selects the word there, and moving it extends
//! the selection by the word (`interact.rs`, `hold_text`). On macOS and iOS
//! one held on an input that takes edits brings the caret along instead, and
//! its lift opens the menu only where there is no text. Two taps select a
//! word and three a paragraph. As the contact lifts the menu opens; a tap on
//! what is selected, or at an input's caret, closes and opens it. It stands
//! for one selection of one value: it closes once either is another, or the
//! input loses focus or goes. While the user scrolls what the text is in it is
//! away, and it comes back once the scroll rests with some of the selection in
//! sight; a right click's stays closed.
//!
//! A secondary press on an input opens it at once (`interact.rs`,
//! `press_text_menu`), after selecting as the platform's own fields do: on
//! macOS and iOS the word pressed, elsewhere nothing. A press inside the
//! selection keeps it. The input keeps its focus.
//!
//! An area's text is selected and served the same way (`interact/area.rs`).
//! It takes no edits, and an app adds commands of its own to the bar
//! ([`SelectionArea::actions`]). Those also open as a mouse has selected.

use crate::edit::TextField;
use crate::element::{InputMode, InputType};
use crate::geometry::Bounds;
use crate::selection::{SelectionArea, TextAction};
use crate::services::{Service, ask};

/// The commands for what is selected in a text input or an area
/// ([`text_menu`]).
#[derive(Clone, Copy, PartialEq)]
pub struct TextMenu {
    pub(crate) of: MenuOf,
    pub(crate) bounds: Bounds,
    pub(crate) pointer: Option<Bounds>,
    pub(crate) by_mouse: bool,
    /// Some of what it is for is in sight. One for what is not waits
    /// (`interact.rs`, `settle_text_menu`), its bounds no place at all.
    pub(crate) in_sight: bool,
}

/// The selection a menu is for.
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum MenuOf {
    Field(FieldMenu),
    Area(AreaMenu),
}

/// One selection of one value of a text input.
#[derive(Clone, Copy, PartialEq)]
pub(crate) struct FieldMenu {
    pub(crate) field: TextField,
    pub(crate) mode: InputMode,
    pub(crate) multiline: bool,
    /// The value and the selection it is for.
    pub(crate) revision: u64,
    pub(crate) selection: (usize, usize),
}

/// One selection of an area.
#[derive(Clone, Copy, PartialEq)]
pub(crate) struct AreaMenu {
    pub(crate) area: SelectionArea,
    /// Which of the area's selections ([`SelectionArea::revision`]).
    pub(crate) revision: u64,
    /// Select all would select more.
    pub(crate) more: bool,
}

impl MenuOf {
    /// Whether `other` is for the same selection of the same text.
    pub(crate) fn is_for(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Field(a), Self::Field(b)) => {
                a.field == b.field && (a.revision, a.selection) == (b.revision, b.selection)
            }
            (Self::Area(a), Self::Area(b)) => a.area == b.area && a.revision == b.revision,
            _ => false,
        }
    }
}

impl std::fmt::Debug for TextMenu {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TextMenu")
            .field("selected", &self.has_selection())
            .field("bounds", &self.bounds)
            .field("pointer", &self.pointer)
            .finish_non_exhaustive()
    }
}

/// The menu for what a finger or a pen selected in a text input or an area of
/// this window, or where it was held with no word there, once it lifted (tracked).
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
    /// inside the input's box, or inside what the area's text scrolls in. With
    /// the handles a finger's selection has at its ends.
    #[must_use]
    pub fn bounds(&self) -> Bounds {
        self.bounds
    }

    /// Where a right click opened it: the pointer's place on the line it
    /// pressed, no width and that line's height. `None` for a touch.
    #[must_use]
    pub fn pointer(&self) -> Option<Bounds> {
        self.pointer
    }

    /// Whether it opened as the mouse had selected in an area whose app has
    /// commands of its own ([`Self::actions`]): the rest is a right click's.
    #[must_use]
    pub fn by_mouse(&self) -> bool {
        self.by_mouse
    }

    /// The input it is for, while that is there.
    fn field(&self) -> Option<FieldMenu> {
        match self.of {
            MenuOf::Field(f) => f.field.is_alive().then_some(f),
            MenuOf::Area(_) => None,
        }
    }

    /// The input it is for, if it takes edits.
    fn edited(&self) -> Option<FieldMenu> {
        self.field().filter(|f| !f.mode.read_only)
    }

    /// Whether any text is selected.
    #[must_use]
    pub fn has_selection(&self) -> bool {
        match self.of {
            MenuOf::Field(f) => f.selection.0 != f.selection.1,
            MenuOf::Area(a) => a.area.is_alive() && !a.area.is_empty(),
        }
    }

    /// Whether the text takes edits: an area's never does.
    #[must_use]
    pub fn editable(&self) -> bool {
        match self.of {
            MenuOf::Field(f) => !f.mode.read_only,
            MenuOf::Area(_) => false,
        }
    }

    /// Whether the selection may be copied out: not a password's.
    #[must_use]
    pub fn copyable(&self) -> bool {
        match self.of {
            MenuOf::Field(f) => copyable(f.mode),
            MenuOf::Area(_) => true,
        }
    }

    /// Whether [`Self::select_all`] would select more.
    #[must_use]
    pub fn can_select_all(&self) -> bool {
        match self.of {
            MenuOf::Field(f) => {
                f.field.is_alive() && f.field.edit.with_untracked(|e| f.selection != (0, e.text().len()))
            }
            MenuOf::Area(a) => a.more,
        }
    }

    /// Whether [`Self::undo`] has an edit to take back.
    #[must_use]
    pub fn can_undo(&self) -> bool {
        self.edited()
            .is_some_and(|f| f.field.edit.with_untracked(crate::edit::TextEdit::can_undo))
    }

    /// Whether [`Self::redo`] has an edit to do again.
    #[must_use]
    pub fn can_redo(&self) -> bool {
        self.edited()
            .is_some_and(|f| f.field.edit.with_untracked(crate::edit::TextEdit::can_redo))
    }

    /// The app's own commands for what is selected in an area
    /// ([`SelectionArea::actions`]), none for an input (tracked).
    #[must_use]
    pub fn actions(&self) -> Vec<TextAction> {
        match self.of {
            MenuOf::Field(_) => Vec::new(),
            MenuOf::Area(a) => a.area.actions_now(),
        }
    }

    /// Close it and run `action`, one of [`Self::actions`].
    pub fn act(&self, action: &TextAction) {
        set(None);
        action.run();
    }

    /// Take the last edit back, as ⌘Z does.
    pub fn undo(&self) {
        if let Some(f) = self.edited().filter(|_| self.can_undo()) {
            f.field.undo();
        }
        set(None);
    }

    /// Do the edit undone last again, as ⇧⌘Z does.
    pub fn redo(&self) {
        if let Some(f) = self.edited().filter(|_| self.can_redo()) {
            f.field.redo();
        }
        set(None);
    }

    /// Delete the selection; the clipboard is left as it is.
    pub fn delete(&self) {
        if self.has_selection() {
            self.replace_selection("");
        }
        set(None);
    }

    /// Put the selection on the clipboard and delete it, as ⌘X does.
    pub fn cut(&self) {
        if let Some(f) = self.edited() {
            copy_selection(f.field, f.mode, true);
        }
        set(None);
    }

    /// Put the selection on the clipboard, as ⌘C does.
    pub fn copy(&self) {
        match self.of {
            MenuOf::Field(f) if f.field.is_alive() => copy_selection(f.field, f.mode, false),
            MenuOf::Area(a) if a.area.is_alive() => a.area.copy(),
            MenuOf::Field(_) | MenuOf::Area(_) => {}
        }
        set(None);
    }

    /// Whether [`Self::look_up`] and [`Self::share`] have a text to give the
    /// system, and it takes one: macOS and iOS do. A password is never given.
    #[must_use]
    pub fn has_services(&self) -> bool {
        gui_display::services::SUPPORTED && self.given(Service::LookUp).is_some()
    }

    /// Show what the system knows of the selection: its dictionary, and the
    /// web.
    pub fn look_up(&self) {
        self.give(Service::LookUp);
    }

    /// Let the user send the selection on with the system's share sheet: the
    /// text [`Self::copy`] takes.
    pub fn share(&self) {
        self.give(Service::Share);
    }

    /// The text `service` is given; `None` where there is only blank, and for
    /// a password.
    fn given(&self, service: Service) -> Option<String> {
        let text = match self.of {
            MenuOf::Field(_) => {
                let f = self.field().filter(|f| copyable(f.mode))?;
                f.field.edit.with_untracked(|e| e.selected_text().to_owned())
            }
            MenuOf::Area(a) if a.area.is_alive() => {
                let selected = crate::untrack(|| a.area.selected())?;
                match service {
                    Service::LookUp => selected.text,
                    Service::Share | Service::Drag => selected.copies,
                }
            }
            MenuOf::Area(_) => return None,
        };
        (!text.trim().is_empty()).then_some(text)
    }

    /// Close it and have the system do `service`, beside the selection; for a
    /// selection of several lines beside the line that was pressed.
    fn give(&self, service: Service) {
        let text = self.given(service);
        set(None);
        if let Some(text) = text {
            // A press beside the text has a line of no height: no place.
            let several = |line: &Bounds| line.height > 0.0 && self.bounds.height > line.height * 1.5;
            ask(service, &text, self.pointer.filter(several).unwrap_or(self.bounds));
        }
    }

    /// Put the clipboard's text in place of the selection, as ⌘V does.
    pub fn paste(&self) {
        if let Some(f) = self.edited() {
            let pasted = pasted(f.multiline);
            if !pasted.is_empty() {
                self.replace_selection(&pasted);
            }
        }
        set(None);
    }

    fn replace_selection(&self, with: &str) {
        let Some(f) = self.edited() else { return };
        f.field.edit.update(|e| {
            e.paste(with);
            if !copyable(f.mode) {
                e.clear_history();
            }
        });
        f.field.reveal();
    }

    /// Whether [`Self::select`] would select a word: in an input with nothing
    /// selected. A password's words are not told.
    #[must_use]
    pub fn can_select(&self) -> bool {
        self.field().is_some_and(|f| {
            let word = |e: &crate::edit::TextEdit| e.text().contains(char::is_alphanumeric);
            !self.has_selection() && copyable(f.mode) && f.field.edit.with_untracked(word)
        })
    }

    /// Select the word nearest the caret. The bar of a touch stays, for that.
    pub fn select(&self) {
        let field = self.field().filter(|_| self.can_select());
        if let Some(f) = field {
            f.field.edit.update(|e| {
                e.select_word();
            });
        }
        set(field.and_then(|f| self.stays_for(f)));
    }

    /// This menu for what is selected in its input now, if it is a touch's.
    fn stays_for(&self, f: FieldMenu) -> Option<Self> {
        let selection = f.field.edit.with_untracked(crate::edit::TextEdit::selection);
        self.pointer.is_none().then_some(Self {
            of: MenuOf::Field(FieldMenu { selection, ..f }),
            ..*self
        })
    }

    /// Select the whole value, or the group of an area that was pressed. The
    /// bar of a touch stays, for all of it; the menu of a right click closes,
    /// as each of its commands closes it.
    pub fn select_all(&self) {
        let stays = self.pointer.is_none();
        match self.of {
            MenuOf::Field(f) if f.field.is_alive() => {
                f.field.edit.update(|e| {
                    e.select_all();
                    if stays {
                        e.give_handles();
                    }
                });
                set(self.stays_for(f));
            }
            // Its texts are the frame's: the next layout selects them, and
            // moves the bar that is open to them.
            MenuOf::Area(a) if a.area.is_alive() => {
                a.area.ask_all();
                if !stays {
                    set(None);
                }
            }
            MenuOf::Field(_) | MenuOf::Area(_) => set(None),
        }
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
