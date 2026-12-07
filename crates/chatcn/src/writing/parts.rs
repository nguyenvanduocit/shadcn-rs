//! What the Writing elements share: word counts and their words, and the chrome other categories already hold.

pub(crate) use crate::agents::parts::Latest;
pub(crate) use crate::observability::parts::{col, glyph, row};

/// How many words `text` holds: runs of characters between whitespace.
#[must_use]
pub fn word_count(text: &str) -> usize {
    text.split_whitespace().count()
}

/// `1 word`, `57 words`.
pub(crate) fn words(n: usize) -> String {
    plural(n, "word", "words")
}

/// `n` and the noun that fits it.
pub(crate) fn plural(n: usize, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

/// A count as a float for layout fractions, saturating far past any list a person reads.
pub(crate) fn fl(n: usize) -> f32 {
    f32::from(u16::try_from(n).unwrap_or(u16::MAX))
}

/// A row of a windowed list (`gui::list::virtual_each`): its item, read through the row's current index, so a row
/// keyed by id follows its item when rows move.
pub(crate) struct Win<T: 'static> {
    item: gui::Computed<T>,
}

impl<T: 'static> Clone for Win<T> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<T: 'static> Copy for Win<T> {}

impl<T: Clone + PartialEq + 'static> Win<T> {
    /// The row whose item `item()` reads (tracked).
    pub(crate) fn new(item: impl Fn() -> T + 'static) -> Self {
        Self {
            item: gui::Computed::new(item),
        }
    }

    /// Read the item (tracked).
    pub(crate) fn with_item<R>(self, f: impl FnOnce(&T) -> R) -> R {
        self.item.with(f)
    }

    /// The item now, untracked.
    pub(crate) fn item_untracked(self) -> T {
        self.item.get_untracked()
    }
}

/// A list position as an index, saturating far past any list.
pub(crate) fn at(i: u64) -> usize {
    usize::try_from(i).unwrap_or(usize::MAX)
}

/// A count as a list length.
pub(crate) fn rows(n: usize) -> u64 {
    u64::try_from(n).unwrap_or(u64::MAX)
}
