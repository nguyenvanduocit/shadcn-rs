//! Text that is no input, selected in an area (ADR-0059).
//!
//! Every text under a node with [`crate::Div::selection_area`] joins that
//! area's one selection, the nearest area's when they nest. The gestures are
//! in `interact.rs`; this holds what is selected, and what a text asks of it
//! where it is placed ([`TextPart`]).
//!
//! A selection is kept as the part of each text it covers, in the order of
//! the tree, with the text it was made in: a part whose text is another now
//! no longer stands for what was selected ([`SelectionArea::keep`]).

use std::rc::Rc;
use std::sync::Arc;

use crate::element::ElementKey;
use crate::geometry::NodeId;
use crate::reactive::{Computed, Signal};

/// One selection over the texts of a subtree ([`crate::Div::selection_area`]).
/// A `Copy` handle, owned by the scope it is made in.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct SelectionArea {
    held: Signal<Held>,
}

/// What an area has selected.
#[derive(Clone, Default, PartialEq)]
struct Held {
    parts: Rc<[Part]>,
    /// They are one group, all of it.
    whole_group: bool,
    /// The press that selects has ended.
    settled: bool,
}

impl Held {
    /// The text Copy writes: a group selected whole gives what it says it
    /// copies.
    fn copied(&self) -> String {
        let group = self.parts.first().and_then(|p| p.group.as_ref());
        match group.and_then(|g| g.copies.as_ref()) {
            Some(typed) if self.whole_group => typed.to_string(),
            _ => joined(&self.parts),
        }
    }
}

/// The part of one text that is selected.
#[derive(Clone, PartialEq)]
pub(crate) struct Part {
    pub(crate) id: NodeId,
    pub(crate) group: Option<SelectionGroup>,
    /// The text it is of, inline objects included.
    pub(crate) content: Arc<str>,
    /// Bytes of `content`.
    pub(crate) from: usize,
    pub(crate) to: usize,
}

impl Part {
    fn text(&self) -> std::borrow::Cow<'_, str> {
        crate::text::readable(self.content.get(self.from..self.to).unwrap_or_default())
    }

    pub(crate) fn is_whole(&self) -> bool {
        self.from == 0 && self.to == self.content.len()
    }
}

/// Texts that are selected as one by Select all: a message of a chat
/// ([`crate::Div::selection_group`]).
#[derive(Clone, Debug, PartialEq)]
pub struct SelectionGroup {
    key: ElementKey,
    copies: Option<Rc<str>>,
}

impl SelectionGroup {
    /// The group an app knows as `key`.
    #[must_use]
    pub fn new(key: impl Into<ElementKey>) -> Self {
        Self {
            key: key.into(),
            copies: None,
        }
    }

    /// Copy `text` for the whole group in place of what it shows: a message
    /// as it was typed.
    #[must_use]
    pub fn copies(mut self, text: impl Into<Rc<str>>) -> Self {
        self.copies = Some(text.into());
        self
    }
}

/// What is selected in an area ([`SelectionArea::selected`]).
#[derive(Clone, Debug, PartialEq)]
pub struct Selected {
    /// The text, separate paragraphs a blank line apart.
    pub text: String,
    /// What Copy writes: `text`, or what a group selected whole says it
    /// copies ([`SelectionGroup::copies`]).
    pub copies: String,
    /// The keys of the groups it touches, in reading order.
    pub groups: Vec<ElementKey>,
    /// Whether the press that selects has ended.
    pub settled: bool,
}

impl std::fmt::Debug for SelectionArea {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SelectionArea").finish_non_exhaustive()
    }
}

impl Default for SelectionArea {
    #[track_caller]
    fn default() -> Self {
        Self::new()
    }
}

impl SelectionArea {
    /// An area with nothing selected.
    #[must_use]
    #[track_caller]
    pub fn new() -> Self {
        Self {
            held: Signal::new(Held::default()),
        }
    }

    /// What is selected (tracked); `None` for nothing.
    #[must_use]
    pub fn selected(&self) -> Option<Selected> {
        self.held.with(|held| {
            let text = joined(&held.parts);
            if text.is_empty() {
                return None;
            }
            let mut groups: Vec<ElementKey> = Vec::new();
            for group in held.parts.iter().filter_map(|p| p.group.as_ref()) {
                if groups.last() != Some(&group.key) {
                    groups.push(group.key);
                }
            }
            Some(Selected {
                copies: held.copied(),
                text,
                groups,
                settled: held.settled,
            })
        })
    }

    /// Select nothing.
    pub fn clear(&self) {
        self.select(Vec::new(), false, true);
    }

    /// Put what is selected on the clipboard, as ⌘C does.
    pub fn copy(&self) {
        let text = self.held.with_untracked(Held::copied);
        if !text.is_empty() {
            crate::clipboard::answered(text, (), |_, ()| {});
        }
    }

    pub(crate) fn is_alive(&self) -> bool {
        self.held.is_alive()
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.held
            .with_untracked(|held| held.parts.iter().all(|p| p.from == p.to))
    }

    /// Select `parts`, in reading order; `whole_group`: they are all of one
    /// group.
    pub(crate) fn select(&self, parts: Vec<Part>, whole_group: bool, settled: bool) {
        let next = Held {
            parts: parts.into(),
            whole_group,
            settled,
        };
        if self.held.with_untracked(|held| *held != next) {
            self.held.set(next);
        }
    }

    /// The press that selects has ended.
    pub(crate) fn settle(&self) {
        if self.held.with_untracked(|held| !held.settled) {
            self.held.update(|held| held.settled = true);
        }
    }

    /// Clear the selection unless `stands` holds for each of its parts.
    pub(crate) fn keep(&self, stands: impl Fn(&Part) -> bool) {
        if self.held.with_untracked(|held| !held.parts.iter().all(stands)) {
            self.clear();
        }
    }
}

/// The text of `parts` as it shows.
fn joined(parts: &[Part]) -> String {
    let texts: Vec<_> = parts.iter().map(Part::text).filter(|t| !t.is_empty()).collect();
    texts.join("\n\n")
}

/// The area and the group a node is in, handed down the tree.
#[derive(Clone, PartialEq)]
pub(crate) struct InArea {
    pub(crate) area: SelectionArea,
    pub(crate) group: Option<SelectionGroup>,
}

/// A text's own part of its area's selection, held by its layout node: a
/// drag places again only the texts whose part changed.
pub(crate) struct TextPart(crate::engine::Ends<Mounted>);

struct Mounted {
    area: SelectionArea,
    range: Computed<Option<(usize, usize)>>,
}

impl TextPart {
    pub(crate) fn mount(area: SelectionArea, id: NodeId) -> Self {
        let range = crate::reactive::detached(|| {
            Computed::new(move || {
                area.held.with(|held| {
                    held.parts
                        .iter()
                        .find(|p| p.id == id)
                        .map(|p| (p.from, p.to))
                        .filter(|(from, to)| from < to)
                })
            })
        });
        Self(crate::engine::Ends::new(Mounted { area, range }))
    }

    pub(crate) fn is_of(&self, area: SelectionArea) -> bool {
        self.0.area == area
    }

    /// The bytes selected (tracked).
    pub(crate) fn range(&self) -> Option<(usize, usize)> {
        self.0.area.is_alive().then(|| self.0.range.get()).flatten()
    }
}

impl crate::engine::Ending for Mounted {
    fn end(self) {
        if self.range.is_alive() {
            self.range.dispose();
        }
    }
}
