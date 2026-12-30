//! Typing at a phone's on-screen keyboard ([`TextInput`]).
//!
//! iOS's keyboard edits a document: it reads the word before the caret to
//! compose Telex, and it goes on deleting while delete is held only as long
//! as there is text to take. So a view of ours has a copy of the text that is
//! typed into for it to read ([`Doc`]). What the keyboard does to the copy
//! goes to the app as keys and composed text ([`Typed`]), and the app's
//! answer, its text as it is then, corrects the copy. A browser's page has the
//! same copy, in a text field of its own ([`Doc::became`]).

use unicode_segmentation::{GraphemeCursor, UnicodeSegmentation as _};

/// The text that is typed into, as the app has it. Offsets are bytes of
/// `text`.
#[derive(Clone, Default, PartialEq, Eq)]
pub struct Field {
    /// Its whole text, what is being composed included.
    pub text: String,
    /// What is selected, or the caret twice.
    pub selection: (usize, usize),
    /// What an input method is composing.
    pub marked: Option<(usize, usize)>,
    /// It is a password: the keyboard neither learns nor suggests.
    pub secret: bool,
}

impl std::fmt::Debug for Field {
    /// Without the text: it is the user's.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Field")
            .field("bytes", &self.text.len())
            .field("selection", &self.selection)
            .field("marked", &self.marked)
            .finish_non_exhaustive()
    }
}

/// What the keyboard did, as the keys and the composed text it stands for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Typed {
    /// Text typed at the caret, in place of what is selected.
    Text(String),
    /// Backspace.
    Backspace,
    /// The left arrow.
    Left,
    /// The right arrow.
    Right,
    /// An input method composes `text`, its caret or selection at these
    /// bytes of it.
    Compose(String, (usize, usize)),
    /// What was composed is typed as this.
    Commit(String),
}

/// The keyboard's view, on the main thread: it is up while the view has the
/// focus. iOS only; elsewhere [`Self::new`] gives `None`.
pub struct TextInput {
    #[cfg(target_os = "ios")]
    view: crate::uitext::Input,
}

impl TextInput {
    /// A view in the key window that tells `on` what is typed, each time with
    /// its number, one more than the last. `None` off the main thread, with
    /// no key window, and elsewhere than iOS.
    #[must_use]
    pub fn new(on: impl Fn(u64, Vec<Typed>) + 'static) -> Option<Self> {
        #[cfg(target_os = "ios")]
        {
            crate::uitext::Input::new(Box::new(on)).map(|view| Self { view })
        }
        #[cfg(not(target_os = "ios"))]
        {
            let _elsewhere = on;
            None
        }
    }

    /// Bring the keyboard up for another input than the last.
    pub fn begin(&self) {
        #[cfg(target_os = "ios")]
        self.view.begin();
    }

    /// Put the keyboard away.
    pub fn end(&self) {
        #[cfg(target_os = "ios")]
        self.view.end();
    }

    /// What is typed into, once what was told as number `after` is in it; an
    /// older answer than the last thing typed is passed over. `None` for an
    /// input whose text is not known (a terminal).
    pub fn follow(&self, after: u64, field: Option<&Field>) {
        #[cfg(target_os = "ios")]
        self.view.follow(after, field);
        #[cfg(not(target_os = "ios"))]
        let _elsewhere = (after, field);
    }

    /// The caret, in points from the window's corner: its corner and size.
    pub fn place(&self, caret: [f64; 4]) {
        #[cfg(target_os = "ios")]
        self.view.place(caret);
        #[cfg(not(target_os = "ios"))]
        let _elsewhere = caret;
    }
}

/// What stands before what is typed where the app's text is not known: with
/// no character before the caret a held delete stops after one. It changes
/// with each delete, as the keyboard stops where nothing changes.
const BLANKS: [char; 2] = ['\u{200b}', '\u{2060}'];

/// The copy of the text the keyboard edits. Offsets are bytes.
pub struct Doc {
    text: String,
    /// What the keyboard has selected.
    selection: (usize, usize),
    /// What the app has selected: the keyboard selects what it is about to
    /// replace, which the app is told only as it does.
    told: (usize, usize),
    marked: Option<(usize, usize)>,
    /// The app's own text; else only what was typed, after a blank.
    known: bool,
    out: Vec<Typed>,
}

impl Default for Doc {
    fn default() -> Self {
        Self::new()
    }
}

impl Doc {
    /// The text of an input that is not known: a blank.
    #[must_use]
    pub fn new() -> Self {
        let mut doc = Self {
            text: String::new(),
            selection: (0, 0),
            told: (0, 0),
            marked: None,
            known: false,
            out: Vec::new(),
        };
        doc.blank(0);
        doc
    }

    #[must_use]
    pub fn text(&self) -> &str {
        &self.text
    }

    #[must_use]
    pub fn selection(&self) -> (usize, usize) {
        self.selection
    }

    #[must_use]
    pub fn marked(&self) -> Option<(usize, usize)> {
        self.marked
    }

    /// What was done to it since the last call.
    pub fn take(&mut self) -> Vec<Typed> {
        std::mem::take(&mut self.out)
    }

    /// Whether it is the app's own text.
    #[must_use]
    pub fn is_known(&self) -> bool {
        self.known
    }

    /// Whether the app's text is another than this. What the keyboard has
    /// selected to replace it is not the app's to know.
    #[must_use]
    pub fn differs(&self, field: Option<&Field>) -> bool {
        field.map_or(self.known, |f| {
            !self.known
                || self.text != f.text
                || self.told != placed(&f.text, f.selection)
                || self.marked != f.marked.map(|m| placed(&f.text, m))
        })
    }

    /// Take the app's text.
    pub fn follow(&mut self, field: Option<&Field>) {
        let Some(field) = field else {
            *self = Self::new();
            return;
        };
        self.text.clone_from(&field.text);
        self.selection = placed(&field.text, field.selection);
        self.told = self.selection;
        self.marked = field.marked.map(|m| placed(&field.text, m));
        self.known = true;
    }

    /// Text typed at the selection.
    pub fn insert(&mut self, text: &str) {
        if let Some(marked) = self.marked.take() {
            self.out.push(Typed::Commit(text.to_owned()));
            self.put(marked, text);
            return;
        }
        self.reach();
        if text.is_empty() {
            return;
        }
        self.out.push(Typed::Text(text.to_owned()));
        self.put(self.selection, text);
        // Sent, or a new line begun: the word before the caret is over.
        if !self.known && text.contains(['\n', '\r']) {
            self.blank(0);
        }
    }

    /// Delete was pressed.
    pub fn delete(&mut self) {
        if let Some((from, to)) = self.marked {
            let left = before(&self.text, to).max(from);
            self.put((left, to), "");
            self.marked = (left > from).then_some((from, left));
            let text = self.text.get(from..left).unwrap_or_default().to_owned();
            self.out.push(Typed::Compose(
                text,
                (left.saturating_sub(from), left.saturating_sub(from)),
            ));
            return;
        }
        if self.selection.0 != self.selection.1 {
            self.reach();
            return;
        }
        let (_, at) = self.selection;
        self.out.push(Typed::Backspace);
        let left = before(&self.text, at);
        if !self.known && left == 0 {
            self.swap();
        } else {
            self.put((left, at), "");
        }
    }

    /// The keyboard selects `range`: a caret moves there at once.
    pub fn select(&mut self, range: (usize, usize)) {
        let (a, b) = (floor(&self.text, range.0), floor(&self.text, range.1));
        // Whole characters, and never half a blank's place.
        let (a, b) = (a.min(b).max(self.start()), a.max(b).max(self.start()));
        self.selection = (a, b);
        if a == b && self.marked.is_none() {
            self.go(b);
        }
    }

    /// The keyboard puts `text` in place of `range`.
    pub fn replace(&mut self, range: (usize, usize), text: &str) {
        self.select(range);
        if text.is_empty() {
            self.reach();
        } else {
            self.insert(text);
        }
    }

    /// The keyboard made the text `now`, its caret at `caret`: a browser's field says what it is, not what was put
    /// where. An edit ends at the caret, so what is after it was there before.
    pub fn became(&mut self, now: &str, caret: usize) {
        let caret = floor(now, caret);
        let (head, tail) = now.split_at(caret);
        let after = same(self.text.graphemes(true).rev(), tail.graphemes(true).rev());
        let end = self.text.len().saturating_sub(after);
        let before = same(
            self.text.get(..end).unwrap_or_default().graphemes(true),
            now.graphemes(true),
        )
        .min(now.len().saturating_sub(after));
        let put = now.get(before..now.len().saturating_sub(after)).unwrap_or(head);
        if before < end || !put.is_empty() {
            let put = put.to_owned();
            self.replace((before, end), &put);
        }
        self.select((caret, caret));
    }

    /// The input method composes `text`, with `caret` selected in it.
    pub fn compose(&mut self, text: &str, caret: (usize, usize)) {
        if self.marked.is_none() {
            self.reach();
        }
        let over = self.marked.unwrap_or(self.selection);
        let caret = (floor(text, caret.0), floor(text, caret.1));
        self.put(over, text);
        let from = over.0;
        self.marked = (!text.is_empty()).then(|| (from, from.saturating_add(text.len())));
        self.selection = (from.saturating_add(caret.0), from.saturating_add(caret.1));
        self.told = self.selection;
        self.out.push(Typed::Compose(text.to_owned(), caret));
    }

    /// What is composed is typed as it stands.
    pub fn commit(&mut self) {
        let Some((from, to)) = self.marked.take() else { return };
        let text = self.text.get(from..to).unwrap_or_default().to_owned();
        self.out.push(Typed::Commit(text));
        (self.selection, self.told) = ((to, to), (to, to));
    }

    /// Bring the app's caret to where the keyboard edits, and delete what it
    /// has selected there.
    fn reach(&mut self) {
        let (from, to) = self.selection;
        if from == to {
            self.go(to);
            return;
        }
        if self.told == self.selection {
            // The app's selection goes at once.
            self.out.push(Typed::Backspace);
        } else {
            self.go(to);
            let mut at = to;
            while at > from {
                at = before(&self.text, at);
                self.out.push(Typed::Backspace);
            }
            self.selection = (at, to);
        }
        self.put(self.selection, "");
    }

    /// Move the app's caret to `to`, by the arrows.
    fn go(&mut self, to: usize) {
        let (from, end) = self.told;
        // An arrow leaves a selection at its end.
        let mut at = if from == end {
            end
        } else if to >= end {
            self.out.push(Typed::Right);
            end
        } else {
            self.out.push(Typed::Left);
            from
        };
        while at < to {
            at = after(&self.text, at);
            self.out.push(Typed::Right);
        }
        while at > to {
            at = before(&self.text, at);
            self.out.push(Typed::Left);
        }
        self.told = (to, to);
    }

    /// Put `text` in place of `range`, the caret after it.
    fn put(&mut self, range: (usize, usize), text: &str) {
        let (from, to) = (floor(&self.text, range.0), floor(&self.text, range.1));
        self.text.replace_range(from.min(to)..to, text);
        let at = from.min(to).saturating_add(text.len());
        (self.selection, self.told) = ((at, at), (at, at));
    }

    /// Where a caret may first be: after the blank.
    fn start(&self) -> usize {
        if self.known { 0 } else { after(&self.text, 0) }
    }

    /// Only the blank of this number.
    fn blank(&mut self, which: usize) {
        self.text = BLANKS.get(which).map(char::to_string).unwrap_or_default();
        let end = self.text.len();
        (self.selection, self.told, self.marked) = ((end, end), (end, end), None);
    }

    /// The other blank in place of this one, nothing else left.
    fn swap(&mut self) {
        let first = BLANKS.first().is_some_and(|b| self.text.starts_with(*b));
        self.blank(usize::from(first));
    }
}

/// How many bytes `a` and `b` begin with alike, by whole characters.
fn same<'a>(a: impl Iterator<Item = &'a str>, b: impl Iterator<Item = &'a str>) -> usize {
    a.zip(b).take_while(|(a, b)| a == b).map(|(a, _)| a.len()).sum()
}

/// `range` in order, on boundaries of characters of `text`.
fn placed(text: &str, (a, b): (usize, usize)) -> (usize, usize) {
    (floor(text, a.min(b)), floor(text, a.max(b)))
}

/// `at` or the nearest boundary of a character before it.
fn floor(text: &str, at: usize) -> usize {
    let mut at = at.min(text.len());
    while !text.is_char_boundary(at) {
        at = at.saturating_sub(1);
    }
    at
}

/// The start of the character that ends at `at`.
pub(crate) fn before(text: &str, at: usize) -> usize {
    text.get(..floor(text, at))
        .and_then(|t| t.grapheme_indices(true).next_back())
        .map_or(0, |(i, _)| i)
}

/// The end of the character that starts at `at`.
pub(crate) fn after(text: &str, at: usize) -> usize {
    let mut cursor = GraphemeCursor::new(floor(text, at), text.len(), true);
    cursor.next_boundary(text, 0).ok().flatten().unwrap_or(text.len())
}

/// Byte `at` of `text` as UIKit counts, in UTF-16.
#[must_use]
pub fn to_utf16(text: &str, at: usize) -> usize {
    text.get(..floor(text, at)).map_or(0, |t| t.encode_utf16().count())
}

/// The byte of `text` UTF-16 offset `at` is in: the end of a character it is
/// inside of where it goes `up`, else its start.
#[must_use]
pub fn from_utf16(text: &str, at: usize, up: bool) -> usize {
    let mut seen = 0_usize;
    for (i, c) in text.grapheme_indices(true) {
        if seen >= at {
            return i;
        }
        let end = seen.saturating_add(c.encode_utf16().count());
        if end > at {
            return if up { i.saturating_add(c.len()) } else { i };
        }
        seen = end;
    }
    text.len()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn known(text: &str) -> Doc {
        let mut doc = Doc::new();
        let end = text.len();
        doc.follow(Some(&Field {
            text: text.to_owned(),
            selection: (end, end),
            ..Field::default()
        }));
        doc
    }

    fn text(s: &str) -> Typed {
        Typed::Text(s.to_owned())
    }

    /// What UIKit was seen to do as delete is held (iOS 26.3): it selects the
    /// character, then the word, and deletes the selection.
    #[test]
    fn a_held_delete_takes_characters_then_words() {
        let mut doc = known("one two");
        doc.select((6, 7));
        assert_eq!(doc.take(), [], "nothing is told of a selection alone");
        doc.delete();
        assert_eq!((doc.take(), doc.text()), (vec![Typed::Backspace], "one tw"));
        doc.select((4, 6));
        doc.delete();
        assert_eq!((doc.take(), doc.text()), (vec![Typed::Backspace; 2], "one "));
    }

    /// Telex, as the plain Vietnamese keyboard was seen to do it.
    #[test]
    fn a_telex_word_is_typed_over() {
        let mut doc = known("a vie");
        doc.select((3, 5));
        doc.delete();
        doc.insert("i");
        doc.insert("ê");
        let back = Typed::Backspace;
        assert_eq!(
            (doc.take(), doc.text()),
            (vec![back.clone(), back, text("i"), text("ê")], "a viê")
        );
    }

    #[test]
    fn a_character_of_several_code_points_goes_at_once() {
        let mut doc = known("a👨‍👩‍👧");
        assert_eq!(from_utf16(doc.text(), 8, false), 1, "inside it, going back");
        assert_eq!(from_utf16(doc.text(), 2, true), doc.text().len());
        assert_eq!(to_utf16(doc.text(), doc.text().len()), 9);
        doc.delete();
        assert_eq!((doc.take(), doc.text()), (vec![Typed::Backspace], "a"));
    }

    #[test]
    fn the_apps_own_selection_goes_by_one_key() {
        let mut doc = known("one two");
        doc.follow(Some(&Field {
            text: "one two".to_owned(),
            selection: (0, 7),
            ..Field::default()
        }));
        doc.delete();
        assert_eq!((doc.take(), doc.text()), (vec![Typed::Backspace], ""));
        let mut doc = known("one two");
        doc.follow(Some(&Field {
            text: "one two".to_owned(),
            selection: (4, 7),
            ..Field::default()
        }));
        doc.insert("x");
        assert_eq!(doc.text(), "one x");
        assert_eq!(doc.take(), [Typed::Backspace, text("x")]);
    }

    #[test]
    fn the_caret_moves_by_the_arrows() {
        let mut doc = known("añ👍b");
        doc.select((1, 1));
        assert_eq!(doc.take(), vec![Typed::Left; 3]);
        doc.replace((3, 7), "x");
        assert_eq!(doc.text(), "añxb");
        assert_eq!(doc.take(), [Typed::Right, Typed::Right, Typed::Backspace, text("x")]);
    }

    #[test]
    fn a_composition_is_told_as_it_changes_and_typed_as_it_ends() {
        let mut doc = known("a ");
        doc.compose("に", (3, 3));
        doc.compose("にほ", (6, 6));
        assert_eq!((doc.text(), doc.marked()), ("a にほ", Some((2, 8))));
        doc.delete();
        doc.commit();
        assert_eq!((doc.text(), doc.marked(), doc.selection()), ("a に", None, (5, 5)));
        let ni = || "に".to_owned();
        assert_eq!(
            doc.take(),
            [
                Typed::Compose(ni(), (3, 3)),
                Typed::Compose("にほ".to_owned(), (6, 6)),
                Typed::Compose(ni(), (3, 3)),
                Typed::Commit(ni())
            ]
        );
    }

    /// What a browser's field was seen to become (iOS 26.3, the plain Vietnamese keyboard): the space bar puts the
    /// word meant in place of the one typed.
    #[test]
    fn a_field_that_changed_tells_what_was_typed() {
        let mut doc = known("a Viee");
        doc.became("a Vieet", 7);
        doc.became("a Vieetj", 8);
        assert_eq!(doc.take(), [text("t"), text("j")]);
        doc.became("a Việt", "a Việt".len());
        assert_eq!(doc.text(), "a Việt");
        let mut told = vec![Typed::Backspace; 4];
        told.push(text("ệt"));
        assert_eq!(doc.take(), told);
        // In the middle, next to the same letter, and a delete forward.
        let mut doc = known("aab");
        doc.became("aaab", 1);
        assert_eq!((doc.text(), doc.selection()), ("aaab", (1, 1)));
        doc.became("aab", 1);
        assert_eq!((doc.text(), doc.selection()), ("aab", (1, 1)));
        // All of it typed over, with a letter it had.
        let mut doc = known("one two");
        doc.became("o", 1);
        assert_eq!((doc.text(), doc.selection()), ("o", (1, 1)));
        // A family is one character, though it shares its first person.
        let mut doc = known("👨‍👩");
        doc.became("👨", "👨".len());
        assert_eq!((doc.take(), doc.text()), (vec![Typed::Backspace, text("👨")], "👨"));
    }

    /// A terminal: always a character to take, and never the same text after.
    #[test]
    fn delete_goes_on_where_the_text_is_not_known() {
        let mut doc = Doc::new();
        doc.insert("vi");
        assert_eq!(doc.take(), [text("vi")]);
        let mut seen = vec![doc.text().to_owned()];
        for _ in 0..5 {
            doc.select((before(doc.text(), doc.selection().1), doc.selection().1));
            doc.delete();
            assert_eq!(doc.take(), [Typed::Backspace]);
            assert!(!doc.text().is_empty());
            assert_ne!(Some(doc.text()), seen.last().map(String::as_str));
            seen.push(doc.text().to_owned());
        }
        doc.insert("ls");
        doc.insert("\n");
        assert_eq!(doc.text().chars().count(), 1, "a new line begins a new word");
    }

    #[test]
    fn the_apps_text_corrects_the_copy() {
        let mut doc = known("hi");
        doc.insert("\n");
        let sent = Field::default();
        assert!(doc.differs(Some(&sent)), "sent and cleared");
        doc.follow(Some(&sent));
        assert_eq!((doc.text(), doc.is_known()), ("", true));
        assert!(!doc.differs(Some(&sent)));
        assert!(doc.differs(None), "then a terminal has the focus");
        doc.follow(None);
        assert!(!doc.differs(None));
    }
}
