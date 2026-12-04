//! Canvas: a document for writing with an agent. Title, heading and paragraph blocks; suggested edits that stream in
//! place and are accepted or rejected one by one or all at once; a selection toolbar to ask about a passage; and a
//! version history.
//!
//! Each block is a plain text field while nothing is pending, so the caret, the selection and input methods are the
//! engine's; Enter at the end of a title or heading starts a paragraph. While edits are pending the document is read
//! only and drawn as text: a deletion struck through and dimmed, an insertion underlined, so the difference never rests
//! on colour. Each edit is one Tab stop (a group named Replace, Delete or Insert with its words): Enter accepts it and
//! moves to the next, Delete or Backspace rejects it, the arrows move between edits. The Accept and Reject buttons sit
//! in the margin beside the active edit and move with it at once. An edit accepted with the pointer keeps a fill for
//! 600 ms, then fades over 300 ms; a keyboard accept does not. Streaming status is announced politely.
//!
//! [`use_canvas_suggestions`] keeps the blocks, the edits and the versions for an app that has no store of its own:
//! `suggest` an edit, `append` to it as it streams, `finish` it, then `accept` or `reject`. Offsets are characters in
//! the block's text; an edit whose words changed under it is dropped rather than written over other text.

use std::time::Duration;

use gui::component::{dynamic_view, each, once, show};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{
    Callback, Computed, Div, Element, FocusHandle, Icon, NamedKey, Role, Signal, TextField, div, icon, span, text,
    text_bound, text_input,
};
use shadcn::{ButtonSize, ButtonVariant, MenuItem, ShimmerExt, button};

use crate::hooks::copy::use_copy;
use crate::motion;
use crate::primitives::menu::{menu, menu_content, menu_item, menu_label, menu_trigger};
use crate::research::glyphs;
use crate::research::parts::{Latest, announcer};
use crate::research::selection_toolbar::{SelectionInfo, SelectionToolbarProps, selection_toolbar};
use crate::theme::{ChatcnHandle, ChatcnTokens, use_chatcn};

/// What a block is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum CanvasBlockKind {
    /// The document's title.
    Title,
    /// A section heading.
    Heading,
    /// Body text.
    #[default]
    Paragraph,
}

/// A block of the document.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Default)]
#[non_exhaustive]
pub struct CanvasBlock {
    /// Its id, stable across edits.
    pub id: String,
    /// Title, heading or paragraph.
    pub kind: CanvasBlockKind,
    /// Its text.
    pub text: String,
}

impl CanvasBlock {
    setters!(id: String, kind: CanvasBlockKind, text: String);

    /// Block `id` of `kind` holding `text`.
    #[must_use]
    pub fn new(id: impl Into<String>, kind: CanvasBlockKind, text: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            kind,
            text: text.into(),
        }
    }
}

/// Whether an edit is still arriving.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum CanvasSuggestionStatus {
    /// Its insertion still grows.
    Streaming,
    /// Ready to accept or reject.
    #[default]
    Ready,
}

/// A suggested edit: replace characters `from..to` of a block with `insert`.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Default)]
#[non_exhaustive]
pub struct CanvasSuggestion {
    /// Its id.
    pub id: String,
    /// The block it edits.
    pub block_id: String,
    /// Where the replaced words start, in characters.
    pub from: usize,
    /// Where they end.
    pub to: usize,
    /// What takes their place.
    pub insert: String,
    /// Streaming or ready.
    pub status: CanvasSuggestionStatus,
    /// Why, shown under the buttons.
    pub reason: Option<String>,
}

impl CanvasSuggestion {
    setters!(
        id: String,
        block_id: String,
        from: usize,
        to: usize,
        insert: String,
        status: CanvasSuggestionStatus,
        reason: Option<String>,
    );

    /// An edit of block `block_id` replacing `from..to` with `insert`.
    #[must_use]
    pub fn new(block_id: impl Into<String>, from: usize, to: usize, insert: impl Into<String>) -> Self {
        Self {
            block_id: block_id.into(),
            from,
            to,
            insert: insert.into(),
            ..Self::default()
        }
    }

    /// Replace, Delete or Insert, with the words: the edit's accessible name.
    #[must_use]
    pub fn name(&self, block: &str) -> String {
        let old = chars(block, self.from, self.to);
        match (old.is_empty(), self.insert.is_empty()) {
            (false, false) => format!("Replace \u{201c}{old}\u{201d} with \u{201c}{}\u{201d}", self.insert),
            (false, true) => format!("Delete \u{201c}{old}\u{201d}"),
            _ => format!("Insert \u{201c}{}\u{201d}", self.insert),
        }
    }
}

/// A saved state of the document.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Default)]
#[non_exhaustive]
pub struct CanvasVersion {
    /// Its id.
    pub id: String,
    /// Its name in the History menu.
    pub label: String,
    /// The blocks it holds.
    pub blocks: Vec<CanvasBlock>,
}

impl CanvasVersion {
    /// Version `id` named `label` holding `blocks`.
    #[must_use]
    pub fn new(id: impl Into<String>, label: impl Into<String>, blocks: Vec<CanvasBlock>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            blocks,
        }
    }
}

/// A place in the document: a block and a character offset in it.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Default)]
#[non_exhaustive]
pub struct CanvasPoint {
    /// The block.
    pub block_id: String,
    /// Characters from its start.
    pub offset: usize,
}

/// A selection in the document.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct CanvasSelection {
    /// The selected text.
    pub text: String,
    /// The blocks it spans.
    pub block_ids: Vec<String>,
    /// Where it starts.
    pub start: CanvasPoint,
    /// Where it ends.
    pub end: CanvasPoint,
}

/// The characters `from..to` of `s`.
fn chars(s: &str, from: usize, to: usize) -> String {
    s.chars().skip(from).take(to.saturating_sub(from)).collect()
}

/// The byte offset of character `n` of `s` (its end when past it).
fn byte_at(s: &str, n: usize) -> usize {
    s.char_indices().nth(n).map_or(s.len(), |(b, _)| b)
}

/// The character offset of byte `b` of `s`.
fn char_at(s: &str, b: usize) -> usize {
    s.get(..b).map_or(0, |p| p.chars().count())
}

fn selection_of(blocks: &[CanvasBlock], info: SelectionInfo) -> CanvasSelection {
    let id = info.source.unwrap_or_default();
    let text = blocks
        .iter()
        .find(|b| b.id == id)
        .map(|b| b.text.clone())
        .unwrap_or_default();
    CanvasSelection {
        text: info.text,
        block_ids: vec![id.clone()],
        start: CanvasPoint {
            block_id: id.clone(),
            offset: char_at(&text, info.start),
        },
        end: CanvasPoint {
            block_id: id,
            offset: char_at(&text, info.end),
        },
    }
}

/// What a canvas shows.
#[derive(Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub struct CanvasProps {
    /// The name in the header.
    pub title: String,
    /// The blocks.
    pub blocks: Vec<CanvasBlock>,
    /// The suggested edits.
    pub suggestions: Vec<CanvasSuggestion>,
    /// The saved versions, for the History menu.
    pub versions: Vec<CanvasVersion>,
    /// The version shown.
    pub current_version_id: Option<String>,
    /// A line above the document, such as the agent's status.
    pub notice: Option<String>,
    /// An empty paragraph's words.
    pub placeholder: String,
    /// The status while edits stream; "Writing…" by default.
    pub writing_label: Option<String>,
    /// No editing, even with `on_blocks_change`.
    pub read_only: bool,
    /// The text changed; without it the canvas is read only.
    pub on_blocks_change: Option<Callback<Vec<CanvasBlock>>>,
    /// Accept an edit.
    pub on_accept: Option<Callback<String>>,
    /// Reject an edit.
    pub on_reject: Option<Callback<String>>,
    /// Accept every ready edit.
    pub on_accept_all: Option<Callback<()>>,
    /// Reject every ready edit.
    pub on_reject_all: Option<Callback<()>>,
    /// Stop the edits streaming.
    pub on_stop: Option<Callback<()>>,
    /// Restore a version.
    pub on_restore_version: Option<Callback<String>>,
    /// Ask about a selection.
    pub on_ask: Option<Callback<(String, CanvasSelection)>>,
    /// Rewrite, Explain (and Copy, after copying) on a selection.
    pub on_selection_action: Option<Callback<(String, CanvasSelection)>>,
}

impl CanvasProps {
    setters!(
        title: String,
        blocks: Vec<CanvasBlock>,
        suggestions: Vec<CanvasSuggestion>,
        versions: Vec<CanvasVersion>,
        current_version_id: Option<String>,
        notice: Option<String>,
        placeholder: String,
        writing_label: Option<String>,
        read_only: bool,
    );

    /// A canvas titled `title` holding `blocks`.
    #[must_use]
    pub fn new(title: impl Into<String>, blocks: Vec<CanvasBlock>) -> Self {
        Self {
            title: title.into(),
            blocks,
            ..Self::default()
        }
    }

    /// Set [`on_blocks_change`](Self::on_blocks_change).
    #[must_use]
    pub fn on_blocks_change(mut self, f: impl Fn(Vec<CanvasBlock>) + 'static) -> Self {
        self.on_blocks_change = Some(Callback::new(f));
        self
    }

    /// Set [`on_accept`](Self::on_accept).
    #[must_use]
    pub fn on_accept(mut self, f: impl Fn(String) + 'static) -> Self {
        self.on_accept = Some(Callback::new(f));
        self
    }

    /// Set [`on_reject`](Self::on_reject).
    #[must_use]
    pub fn on_reject(mut self, f: impl Fn(String) + 'static) -> Self {
        self.on_reject = Some(Callback::new(f));
        self
    }

    /// Set [`on_accept_all`](Self::on_accept_all).
    #[must_use]
    pub fn on_accept_all(mut self, f: impl Fn() + 'static) -> Self {
        self.on_accept_all = Some(Callback::new(move |()| f()));
        self
    }

    /// Set [`on_reject_all`](Self::on_reject_all).
    #[must_use]
    pub fn on_reject_all(mut self, f: impl Fn() + 'static) -> Self {
        self.on_reject_all = Some(Callback::new(move |()| f()));
        self
    }

    /// Set [`on_stop`](Self::on_stop).
    #[must_use]
    pub fn on_stop(mut self, f: impl Fn() + 'static) -> Self {
        self.on_stop = Some(Callback::new(move |()| f()));
        self
    }

    /// Set [`on_restore_version`](Self::on_restore_version).
    #[must_use]
    pub fn on_restore_version(mut self, f: impl Fn(String) + 'static) -> Self {
        self.on_restore_version = Some(Callback::new(f));
        self
    }

    /// Set [`on_ask`](Self::on_ask): `f(question, selection)`.
    #[must_use]
    pub fn on_ask(mut self, f: impl Fn(String, CanvasSelection) + 'static) -> Self {
        self.on_ask = Some(Callback::new(move |(q, s)| f(q, s)));
        self
    }

    /// Set [`on_selection_action`](Self::on_selection_action): `f(action, selection)`.
    #[must_use]
    pub fn on_selection_action(mut self, f: impl Fn(String, CanvasSelection) + 'static) -> Self {
        self.on_selection_action = Some(Callback::new(move |(a, s)| f(a, s)));
        self
    }

    /// The edits in reading order: by block, then by place.
    #[must_use]
    pub fn ordered(&self) -> Vec<CanvasSuggestion> {
        let at = |id: &str| self.blocks.iter().position(|b| b.id == id).unwrap_or(usize::MAX);
        let mut all = self.suggestions.clone();
        all.sort_by_key(|s| (at(&s.block_id), s.from));
        all
    }

    /// Words in the document.
    #[must_use]
    pub fn word_count(&self) -> usize {
        self.blocks.iter().map(|b| b.text.split_whitespace().count()).sum()
    }
}

/// The document's state for an app without a store of its own: blocks, edits and versions. `Copy`; make it in setup.
#[derive(Clone, Copy, Debug)]
pub struct CanvasDoc {
    blocks: Signal<Vec<CanvasBlock>>,
    suggestions: Signal<Vec<CanvasSuggestion>>,
    /// The words each edit replaces, as they were when it was suggested.
    expected: Signal<Vec<(String, String)>>,
    versions: Signal<Vec<CanvasVersion>>,
    current: Signal<Option<String>>,
    next: Signal<u64>,
}

/// A document holding `initial`, saved as the version "First draft".
#[must_use]
pub fn use_canvas_suggestions(initial: Vec<CanvasBlock>) -> CanvasDoc {
    CanvasDoc {
        blocks: Signal::new(initial.clone()),
        suggestions: Signal::new(Vec::new()),
        expected: Signal::new(Vec::new()),
        versions: Signal::new(vec![CanvasVersion::new("v1", "First draft", initial)]),
        current: Signal::new(Some("v1".to_owned())),
        next: Signal::new(1),
    }
}

impl CanvasDoc {
    /// The blocks (tracked).
    #[must_use]
    pub fn blocks(self) -> Vec<CanvasBlock> {
        self.blocks.get()
    }

    /// The edits (tracked).
    #[must_use]
    pub fn suggestions(self) -> Vec<CanvasSuggestion> {
        self.suggestions.get()
    }

    /// The versions (tracked).
    #[must_use]
    pub fn versions(self) -> Vec<CanvasVersion> {
        self.versions.get()
    }

    /// The version shown (tracked).
    #[must_use]
    pub fn current_version_id(self) -> Option<String> {
        self.current.get()
    }

    /// Replace the blocks (an edit by hand).
    ///
    /// Pending edits move with the text: a change wholly before an edit's range shifts it, one wholly after leaves it,
    /// and one that touches it (or removes its block) drops it as stale. Ranges are carried through the change, never
    /// found again by their words, so an edit never lands on another copy of the same word.
    pub fn set_blocks(self, blocks: Vec<CanvasBlock>) {
        let old = self.blocks.get_untracked();
        let text_of = |all: &[CanvasBlock], id: &str| all.iter().find(|b| b.id == id).map(|b| b.text.clone());
        let mut moved: Vec<(String, usize, usize)> = Vec::new();
        let mut gone: Vec<String> = Vec::new();
        self.suggestions.with_untracked(|all| {
            for s in all {
                let (Some(was), now) = (text_of(&old, &s.block_id), text_of(&blocks, &s.block_id)) else {
                    continue;
                };
                let Some(now) = now else {
                    gone.push(s.id.clone());
                    continue;
                };
                if was == now {
                    continue;
                }
                let range = (byte_at(&was, s.from), byte_at(&was, s.to));
                match crate::composer::rebase(&was, &now, range) {
                    Some((a, b)) => moved.push((s.id.clone(), char_at(&now, a), char_at(&now, b))),
                    None => gone.push(s.id.clone()),
                }
            }
        });
        gui::batch(|| {
            self.blocks.set(blocks);
            if !moved.is_empty() {
                self.suggestions.update(|all| {
                    for (id, from, to) in &moved {
                        if let Some(s) = all.iter_mut().find(|s| &s.id == id) {
                            s.from = *from;
                            s.to = *to;
                        }
                    }
                });
            }
            for id in gone {
                self.drop_edit(&id);
            }
        });
    }

    /// A new id with `prefix` used by no edit and no version.
    fn fresh(self, prefix: &str) -> String {
        loop {
            let n = self.next.get_untracked();
            self.next.set(n.saturating_add(1));
            let id = format!("{prefix}{n}");
            let taken = self.suggestions.with_untracked(|s| s.iter().any(|x| x.id == id))
                || self.versions.with_untracked(|v| v.iter().any(|x| x.id == id));
            if !taken {
                return id;
            }
        }
    }

    /// Suggest `s` (its id is replaced by a fresh one); returns the id. An edit of a missing block or a range past
    /// the block's end is not added (`None`).
    pub fn suggest(self, s: CanvasSuggestion) -> Option<String> {
        let block = self
            .blocks
            .with_untracked(|b| b.iter().find(|x| x.id == s.block_id).cloned())?;
        let len = block.text.chars().count();
        if s.from > s.to || s.to > len {
            return None;
        }
        let id = self.fresh("edit-");
        let old = chars(&block.text, s.from, s.to);
        self.expected.update(|e| e.push((id.clone(), old)));
        self.suggestions
            .update(|all| all.push(CanvasSuggestion { id: id.clone(), ..s }));
        Some(id)
    }

    /// Grow edit `id`'s insertion by `chunk`.
    pub fn append(self, id: &str, chunk: &str) {
        self.suggestions.update(|all| {
            if let Some(s) = all.iter_mut().find(|s| s.id == id) {
                s.insert.push_str(chunk);
            }
        });
    }

    /// Make edit `id` reviewable.
    pub fn finish(self, id: &str) {
        self.suggestions.update(|all| {
            if let Some(s) = all.iter_mut().find(|s| s.id == id) {
                s.status = CanvasSuggestionStatus::Ready;
            }
        });
    }

    fn drop_edit(self, id: &str) {
        self.suggestions.update(|all| all.retain(|s| s.id != id));
        self.expected.update(|e| e.retain(|(x, _)| x != id));
    }

    /// Reject edit `id`.
    pub fn reject(self, id: &str) {
        self.drop_edit(id);
    }

    /// Accept edit `id`: its words take the range's place, and the other edits of the block move with the text. An
    /// edit whose words changed since it was made is dropped instead (it would overwrite other text). Whether it
    /// applied.
    pub fn accept(self, id: &str) -> bool {
        let Some(s) = self
            .suggestions
            .with_untracked(|all| all.iter().find(|x| x.id == id).cloned())
        else {
            return false;
        };
        if s.status == CanvasSuggestionStatus::Streaming {
            return false;
        }
        let expected = self
            .expected
            .with_untracked(|e| e.iter().find(|(x, _)| x == id).map(|(_, o)| o.clone()));
        let text = self
            .blocks
            .with_untracked(|b| b.iter().find(|x| x.id == s.block_id).map(|x| x.text.clone()));
        let Some(text) = text else {
            self.drop_edit(id);
            return false;
        };
        if expected.is_some_and(|e| chars(&text, s.from, s.to) != e) {
            self.drop_edit(id);
            return false;
        }
        let (a, b) = (byte_at(&text, s.from), byte_at(&text, s.to));
        let new_text = format!(
            "{}{}{}",
            text.get(..a).unwrap_or_default(),
            s.insert,
            text.get(b..).unwrap_or_default()
        );
        let grew = s.insert.chars().count();
        let removed = s.to.saturating_sub(s.from);
        gui::batch(|| {
            self.blocks.update(|all| {
                if let Some(x) = all.iter_mut().find(|x| x.id == s.block_id) {
                    x.text = new_text;
                }
            });
            self.drop_edit(id);
            // Rebase the block's later edits; an overlapping one no longer applies.
            let mut gone = Vec::new();
            self.suggestions.update(|all| {
                for o in all.iter_mut().filter(|o| o.block_id == s.block_id) {
                    if o.from >= s.to {
                        o.from = o.from.saturating_add(grew).saturating_sub(removed);
                        o.to = o.to.saturating_add(grew).saturating_sub(removed);
                    } else if o.to > s.from {
                        gone.push(o.id.clone());
                    }
                }
            });
            for g in gone {
                self.drop_edit(&g);
            }
        });
        true
    }

    /// Accept every ready edit, in reading order; streaming ones stay. Saves a version when any applied.
    pub fn accept_all(self) {
        let ids: Vec<String> = self.suggestions.with_untracked(|all| {
            let mut ready: Vec<&CanvasSuggestion> = all
                .iter()
                .filter(|s| s.status == CanvasSuggestionStatus::Ready)
                .collect();
            // From the end of each block back, so earlier offsets stay true.
            ready.sort_by_key(|s| std::cmp::Reverse(s.from));
            ready.into_iter().map(|s| s.id.clone()).collect()
        });
        let applied = ids.iter().filter(|id| self.accept(id)).count();
        if applied > 0 {
            let id = self.fresh("v");
            let label = if applied == 1 {
                "Accepted 1 edit".to_owned()
            } else {
                format!("Accepted {applied} edits")
            };
            let blocks = self.blocks.get_untracked();
            self.versions
                .update(|v| v.push(CanvasVersion::new(id.clone(), label, blocks)));
            self.current.set(Some(id));
        }
    }

    /// Reject every ready edit; streaming ones stay.
    pub fn reject_all(self) {
        let ids: Vec<String> = self.suggestions.with_untracked(|all| {
            all.iter()
                .filter(|s| s.status == CanvasSuggestionStatus::Ready)
                .map(|s| s.id.clone())
                .collect()
        });
        for id in ids {
            self.drop_edit(&id);
        }
    }

    /// Show version `id`: its blocks, no edits. Restoring the version already shown changes nothing.
    pub fn restore_version(self, id: &str) {
        let Some(v) = self
            .versions
            .with_untracked(|all| all.iter().find(|v| v.id == id).cloned())
        else {
            return;
        };
        if self.current.get_untracked().as_deref() == Some(id) && self.blocks.with_untracked(|b| *b == v.blocks) {
            return;
        }
        gui::batch(|| {
            self.blocks.set(v.blocks);
            self.suggestions.set(Vec::new());
            self.expected.set(Vec::new());
            self.current.set(Some(v.id));
        });
    }

    /// Canvas props wired to this document (tracked): blocks, edits, versions and every handler.
    #[must_use]
    pub fn props(self, title: impl Into<String>) -> CanvasProps {
        CanvasProps::new(title, self.blocks())
            .suggestions(self.suggestions())
            .versions(self.versions())
            .current_version_id(self.current_version_id())
            .on_blocks_change(move |b| self.set_blocks(b))
            .on_accept(move |id| {
                let _ = self.accept(&id);
            })
            .on_reject(move |id| self.reject(&id))
            .on_accept_all(move || self.accept_all())
            .on_reject_all(move || self.reject_all())
            .on_restore_version(move |id| self.restore_version(&id))
    }
}

/// The canvas's shared state, `Copy`.
#[derive(Clone, Copy)]
struct Cx {
    c: ChatcnHandle,
    data: Computed<CanvasProps>,
    latest: Latest<CanvasProps>,
    /// The edit the keyboard is on.
    active: Signal<Option<String>>,
    /// An edit to focus once its anchor is mounted.
    focus_edit: Signal<Option<String>>,
    /// A block to focus once its field is mounted.
    focus_block: Signal<Option<String>>,
    /// The words a pointer accept just wrote: block, char range, and whether it is fading.
    flash: Signal<Option<(String, usize, usize, bool)>>,
    fields: Signal<Vec<(String, TextField)>>,
    /// The canvas's own scope, for timers that outlive the node whose handler starts them.
    home: gui::Scope,
}

impl Cx {
    fn editing(self) -> bool {
        self.data
            .with(|p| !p.read_only && p.on_blocks_change.is_some() && p.suggestions.is_empty())
    }

    /// The active edit, or the first.
    fn shown_active(self) -> Option<String> {
        let ordered = self.data.with(CanvasProps::ordered);
        let want = self.active.get();
        want.filter(|a| ordered.iter().any(|s| &s.id == a))
            .or_else(|| ordered.first().map(|s| s.id.clone()))
    }

    fn call(self, pick: impl FnOnce(&CanvasProps) -> Option<Callback<String>>, id: String) {
        if let Some(f) = self.latest.now(pick) {
            let _ = f.call(id);
        }
    }

    /// The edit after (or before) `id` in reading order.
    fn neighbour(self, id: &str, forward: bool) -> Option<String> {
        let ordered = self.latest.now(CanvasProps::ordered);
        let at = ordered.iter().position(|s| s.id == id)?;
        let next = if forward { at.checked_add(1) } else { at.checked_sub(1) }?;
        ordered.get(next).map(|s| s.id.clone())
    }

    /// Accept `id` if it is ready; by key, move on to the next edit; by pointer, flash the new words.
    fn accept(self, id: &str, by_pointer: bool) {
        let Some(s) = self.latest.now(|p| p.suggestions.iter().find(|s| s.id == id).cloned()) else {
            return;
        };
        if s.status == CanvasSuggestionStatus::Streaming {
            return;
        }
        let next = self.neighbour(id, true).or_else(|| self.neighbour(id, false));
        self.call(|p| p.on_accept.clone(), id.to_owned());
        if by_pointer {
            if !motion::reduced() {
                // One flash at a time: a timer acts only on the flash it was set for.
                let end = s.from.saturating_add(s.insert.chars().count());
                let lit = (s.block_id, s.from, end, false);
                self.flash.set(Some(lit.clone()));
                let flash = self.flash;
                // Owned by the canvas: the button that started it may be gone before it ends.
                let _ = self.home.run(|| {
                    gui::clock::after(Duration::from_millis(600), move || {
                        if !flash.is_alive() || flash.get_untracked().as_ref() != Some(&lit) {
                            return;
                        }
                        let fading = (lit.0.clone(), lit.1, lit.2, true);
                        flash.set(Some(fading.clone()));
                        let _ = gui::clock::after(Duration::from_millis(300), move || {
                            if flash.is_alive() && flash.get_untracked().as_ref() == Some(&fading) {
                                flash.set(None);
                            }
                        });
                    })
                });
            }
        } else {
            self.focus_soon(next.clone());
        }
        self.active.set(next);
    }

    /// Focus edit `id` once the edits drawn after this turn are mounted (an accept redraws its block, so the anchor
    /// that holds focus now is gone by then, and with it what it owns: the timer belongs to the canvas).
    fn focus_soon(self, id: Option<String>) {
        let f = self.focus_edit;
        let _ = self.home.run(|| {
            gui::clock::after(Duration::ZERO, move || {
                if f.is_alive() {
                    f.set(id.clone());
                }
            })
        });
    }

    fn reject(self, id: &str, by_pointer: bool) {
        let Some(ready) = self.latest.now(|p| {
            p.suggestions
                .iter()
                .find(|s| s.id == id)
                .map(|s| s.status == CanvasSuggestionStatus::Ready)
        }) else {
            return;
        };
        if !ready {
            return;
        }
        let next = self.neighbour(id, true).or_else(|| self.neighbour(id, false));
        self.call(|p| p.on_reject.clone(), id.to_owned());
        if !by_pointer {
            self.focus_soon(next.clone());
        }
        self.active.set(next);
    }
}

/// A canvas showing `props` (a value or a closure).
#[must_use]
pub fn canvas<M>(props: impl IntoValue<CanvasProps, M>) -> Element {
    let props: Value<CanvasProps> = props.into_value();
    once::component(move || {
        let c = use_chatcn();
        let cx = Cx {
            c,
            data: Computed::new({
                let props = props.clone();
                move || crate::read(&props)
            }),
            latest: Latest::new(props),
            active: Signal::new(None),
            focus_edit: Signal::new(None),
            focus_block: Signal::new(None),
            flash: Signal::new(None),
            fields: Signal::new(Vec::new()),
            home: gui::Scope::new(),
        };
        let data = cx.data;
        // Plain reads of `data`, not deduped Computeds: a branch under a condition on an equal-deduped Computed misses
        // its own updates (issue 310, GUI-SHOW-DEDUP).
        let count = move || data.with(|p| p.suggestions.len());
        let streaming = move || {
            data.with(|p| {
                p.suggestions
                    .iter()
                    .any(|s| s.status == CanvasSuggestionStatus::Streaming)
            })
        };
        let body = div()
            .named("canvas-document")
            .role(Role::TextInput)
            .aria_label(move || Some(data.with(|p| p.title.clone())))
            .aria_readonly(move || !cx.editing())
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .gap(14.0)
            .width(pct(100.0))
            .max_width(560.0)
            .padding_x(16.0)
            .padding_y(28.0)
            .child(show(
                move || data.with(|p| p.notice.is_some()),
                move || {
                    text_bound(move || data.with(|p| p.notice.clone().unwrap_or_default()))
                        .named("canvas-notice")
                        .text_size(12.0)
                        .text_color(move || c.get().fg_muted)
                },
            ))
            .child(each(
                move || data.with(|p| p.blocks.clone()),
                |b| b.id.clone(),
                move |row| block_row(cx, row),
            ));
        let with_toolbar = selection_toolbar(
            move || {
                let p = SelectionToolbarProps::default();
                let p = if data.with(|p| p.on_ask.is_some()) {
                    p.on_ask(move |q, info| {
                        let sel = cx.latest.now(|p| selection_of(&p.blocks, info));
                        if let Some(f) = cx.latest.now(|p| p.on_ask.clone()) {
                            let _ = f.call((q, sel));
                        }
                    })
                } else {
                    p
                };
                p.on_action(move |a, info| {
                    let sel = cx.latest.now(|p| selection_of(&p.blocks, info));
                    if let Some(f) = cx.latest.now(|p| p.on_selection_action.clone()) {
                        let _ = f.call((a, sel));
                    }
                })
            },
            body,
        )
        .targets(move || cx.fields.get());
        div()
            .named("canvas")
            .position(Position::Relative)
            .flex_grow(1.0)
            .min_height(0.0)
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .border(1.0)
            .border_color(move || c.get().border)
            .radius(move || c.get().radius.xl)
            .background(move || c.get().card)
            .text_color(move || c.get().fg)
            .overflow(Overflow::Hidden)
            .child(header(cx))
            .child(show(move || count() > 0, move || review_bar(cx, count, streaming)))
            .child(
                div()
                    .flex_grow(1.0)
                    .min_height(0.0)
                    .overflow(Overflow::Scroll)
                    .display(Display::Flex)
                    .flex_direction(FlexDirection::Column)
                    .align_items(Align::Center)
                    .child(with_toolbar),
            )
            .child(footer(cx, count))
            .child(announcer("canvas-announce", move || {
                if streaming() {
                    Some(data.with(|p| p.writing_label.clone().unwrap_or_else(|| "Writing\u{2026}".to_owned())))
                } else {
                    match count() {
                        0 => None,
                        1 => Some("1 suggested edit".to_owned()),
                        n => Some(format!("{n} suggested edits")),
                    }
                }
            }))
    })
    .into_element()
}

/// The title, the version shown, History and Copy.
fn header(cx: Cx) -> Div {
    let Cx { c, data, latest, .. } = cx;
    let copier = use_copy();
    div()
        .named("canvas-header")
        .display(Display::Flex)
        .align_items(Align::Center)
        .gap(8.0)
        .height(48.0)
        .padding_x(16.0)
        .border_bottom(1.0)
        .border_color(move || c.get().border)
        .child(
            text_bound(move || data.with(|p| p.title.clone()))
                .named("canvas-title")
                .role(Role::Heading)
                .text_size(13.0)
                .font_weight(500)
                .line_clamp(1),
        )
        .child(
            text_bound(move || {
                data.with(|p| {
                    let id = p.current_version_id.as_deref();
                    p.versions
                        .iter()
                        .find(|v| Some(v.id.as_str()) == id)
                        .map(|v| v.label.clone())
                        .unwrap_or_default()
                })
            })
            .named("canvas-version")
            .flex_grow(1.0)
            .text_size(11.0)
            .text_color(move || c.get().fg_subtle),
        )
        .child(show(
            move || data.with(|p| !p.versions.is_empty() && p.on_restore_version.is_some()),
            move || history(cx),
        ))
        .child(
            button(ButtonVariant::Ghost, ButtonSize::IconXs)
                .named("canvas-copy")
                .aria_label(move || Some(if copier.copied() { "Copied" } else { "Copy document" }.to_owned()))
                .child(dynamic_view(
                    move || copier.copied(),
                    |done: &bool| icon(if *done { Icon::Check } else { Icon::Copy }),
                ))
                .on_click(move |_| {
                    let all = latest.now(|p| p.blocks.iter().map(|b| b.text.clone()).collect::<Vec<_>>().join("\n\n"));
                    copier.copy(all);
                }),
        )
}

/// The History menu: one row per version, the shown one checked.
fn history(cx: Cx) -> Element {
    let Cx { data, latest, .. } = cx;
    dynamic_view(
        move || {
            data.with(|p| {
                (
                    p.versions
                        .iter()
                        .map(|v| (v.id.clone(), v.label.clone()))
                        .collect::<Vec<_>>(),
                    p.current_version_id.clone(),
                )
            })
        },
        move |(versions, current): &(Vec<(String, String)>, Option<String>)| {
            let content = versions.iter().fold(
                menu_content().align(gui::SideAlign::End).child(menu_label("Versions")),
                |m, (id, label)| {
                    let pick = id.clone();
                    let words = if current.as_deref() == Some(id.as_str()) {
                        format!("{label} \u{2713}")
                    } else {
                        label.clone()
                    };
                    m.child(
                        menu_item(id, MenuItem::default())
                            .on_select(move |_: shadcn::SelectEvent| {
                                if let Some(f) = latest.now(|p| p.on_restore_version.clone()) {
                                    let _ = f.call(pick.clone());
                                }
                            })
                            .child(words),
                    )
                },
            );
            let trigger = button(ButtonVariant::Ghost, ButtonSize::Sm)
                .named("canvas-history")
                .icon_start(icon(glyphs::history()))
                .child("History");
            menu().child(menu_trigger(trigger)).child(content).into_element()
        },
    )
    .into_element()
}

/// "5 suggested edits", the active one's place, Previous and Next, Reject all and Accept all; while edits stream, the
/// writing status and Stop.
fn review_bar(
    cx: Cx,
    count: impl Fn() -> usize + Copy + 'static,
    streaming: impl Fn() -> bool + Copy + 'static,
) -> Div {
    let Cx { c, data, latest, .. } = cx;
    let place = move || {
        let a = cx.shown_active();
        data.with(|p| {
            p.ordered()
                .iter()
                .position(|s| Some(&s.id) == a.as_ref())
                .map_or(0, |i| i.saturating_add(1))
        })
    };
    let go = move |forward: bool| {
        if let Some(a) = gui::untrack(|| cx.shown_active())
            && let Some(n) = cx.neighbour(&a, forward)
        {
            cx.active.set(Some(n.clone()));
            cx.focus_soon(Some(n));
        }
    };
    let call = move |pick: fn(&CanvasProps) -> Option<Callback<()>>| {
        if let Some(f) = latest.now(pick) {
            let _ = f.call(());
        }
    };
    div()
        .named("canvas-review")
        .display(Display::Flex)
        .align_items(Align::Center)
        .gap(8.0)
        .height(44.0)
        .padding_x(16.0)
        .border_bottom(1.0)
        .border_color(move || c.get().border)
        .text_size(12.0)
        .child(
            text_bound(move || match count() {
                1 => "1 suggested edit".to_owned(),
                n => format!("{n} suggested edits"),
            })
            .named("canvas-review-count")
            .font_weight(500),
        )
        .child(
            button(ButtonVariant::Ghost, ButtonSize::IconXs)
                .named("canvas-review-previous")
                .aria_label(Some("Previous edit".to_owned()))
                .child(icon(Icon::ChevronUp))
                .on_click(move |_| go(false)),
        )
        .child(
            text_bound(move || format!("{} of {}", place(), count()))
                .named("canvas-review-place")
                .tabular_nums(true)
                .text_color(move || c.get().fg_subtle),
        )
        .child(
            button(ButtonVariant::Ghost, ButtonSize::IconXs)
                .named("canvas-review-next")
                .aria_label(Some("Next edit".to_owned()))
                .child(icon(Icon::ChevronDown))
                .on_click(move |_| go(true)),
        )
        .child(div().flex_grow(1.0))
        .child(show(streaming, move || {
            div()
                .display(Display::Flex)
                .align_items(Align::Center)
                .gap(8.0)
                .child(
                    text_bound(move || {
                        data.with(|p| p.writing_label.clone().unwrap_or_else(|| "Writing\u{2026}".to_owned()))
                    })
                    .named("canvas-writing")
                    .text_color(move || c.get().fg_muted)
                    .shimmer(motion::shimmer()),
                )
                .child(show(
                    move || data.with(|p| p.on_stop.is_some()),
                    move || {
                        button(ButtonVariant::Ghost, ButtonSize::Sm)
                            .named("canvas-stop")
                            .child("Stop")
                            .on_click(move |_| call(|p| p.on_stop.clone()))
                    },
                ))
        }))
        .child(show(
            move || data.with(|p| p.on_reject_all.is_some()),
            move || {
                button(ButtonVariant::Ghost, ButtonSize::Sm)
                    .named("canvas-reject-all")
                    .child("Reject all")
                    .on_click(move |_| call(|p| p.on_reject_all.clone()))
            },
        ))
        .child(show(
            move || data.with(|p| p.on_accept_all.is_some()),
            move || {
                button(ButtonVariant::Default, ButtonSize::Sm)
                    .named("canvas-accept-all")
                    .child("Accept all")
                    .on_click(move |_| call(|p| p.on_accept_all.clone()))
            },
        ))
}

/// Words and reading time; the review keys while edits are pending.
fn footer(cx: Cx, count: impl Fn() -> usize + Copy + 'static) -> Div {
    let Cx { c, data, .. } = cx;
    let hint = move |key: &'static str, what: &'static str| {
        div()
            .display(Display::Flex)
            .align_items(Align::Center)
            .gap(4.0)
            .child(
                text(key)
                    .padding_x(4.0)
                    .border(1.0)
                    .border_color(move || c.get().border)
                    .radius(move || c.get().radius.xs)
                    .text_size(10.0),
            )
            .child(text(what))
    };
    div()
        .named("canvas-footer")
        .display(Display::Flex)
        .align_items(Align::Center)
        .gap(12.0)
        .height(36.0)
        .padding_x(16.0)
        .border_top(1.0)
        .border_color(move || c.get().border)
        .text_size(11.0)
        .text_color(move || c.get().fg_subtle)
        .child(
            text_bound(move || {
                let words = data.with(CanvasProps::word_count);
                let minutes = words.div_ceil(230).max(1);
                format!("{words} words \u{b7} {minutes} min read")
            })
            .named("canvas-words")
            .flex_grow(1.0)
            .tabular_nums(true),
        )
        .child(show(
            move || count() > 0,
            move || {
                div()
                    .aria_hidden(true)
                    .display(Display::Flex)
                    .gap(10.0)
                    .child(hint("Enter", "accept"))
                    .child(hint("Delete", "reject"))
                    .child(hint("\u{2193}", "next"))
            },
        ))
}

fn block_size(kind: CanvasBlockKind) -> (f32, f32, u16) {
    match kind {
        CanvasBlockKind::Title => (28.0, 36.0, 600),
        CanvasBlockKind::Heading => (18.0, 26.0, 600),
        CanvasBlockKind::Paragraph => (15.0, 26.0, 400),
    }
}

/// What a block in review is drawn from: the block, its edits, the active edit and the pointer-accept fill.
type ReviewKey = (
    CanvasBlock,
    Vec<CanvasSuggestion>,
    Option<String>,
    Option<(String, usize, usize, bool)>,
);

/// One block: a field while editing, text with the edits drawn in while reviewing; the margin bar beside it when the
/// active edit is in it.
fn block_row(cx: Cx, row: gui::component::Row<CanvasBlock, String>) -> Div {
    // Plain reads, not deduped Computeds, for what keys structure (issue 310, GUI-SHOW-DEDUP).
    let kind = move || row.with_item(|b| b.kind);
    let mine = move || {
        let id = row.key();
        cx.data.with(|p| {
            let mut s: Vec<CanvasSuggestion> = p.suggestions.iter().filter(|s| s.block_id == id).cloned().collect();
            s.sort_by_key(|s| s.from);
            s
        })
    };
    let bar_here = move || {
        let a = cx.shown_active();
        mine().iter().any(|s| Some(&s.id) == a.as_ref())
    };
    let edit_id = row.key();
    div()
        .named("canvas-block")
        .position(Position::Relative)
        .margin_top(move || if kind() == CanvasBlockKind::Heading { 12.0 } else { 0.0 })
        .child(dynamic_view(
            move || (cx.editing(), kind()),
            move |&(editing, k): &(bool, CanvasBlockKind)| {
                if editing {
                    block_field(cx, row, edit_id.clone(), k).into_element()
                } else {
                    dynamic_view(
                        move || {
                            let flash = cx.flash.get();
                            (row.item(), mine(), cx.shown_active(), flash)
                        },
                        move |(b, subs, active, flash): &ReviewKey| {
                            review_text(cx, b, subs, active.as_deref(), flash.as_ref())
                        },
                    )
                    .into_element()
                }
            },
        ))
        .child(show(bar_here, move || margin_bar(cx)))
}

/// A block as a field: kept equal to the block both ways; Enter at the end of a title or heading starts a paragraph.
fn block_field(cx: Cx, row: gui::component::Row<CanvasBlock, String>, id: String, kind: CanvasBlockKind) -> Element {
    let Cx { c, data, latest, .. } = cx;
    let field = TextField::new(row.item_untracked().text);
    let (size, line, weight) = block_size(kind);
    // The block's text flows in; the field's flows out to the owner.
    gui::watch(
        move || row.with_item(|b| b.text.clone()),
        move |t, _| {
            if field.edit.with_untracked(|e| e.text() != t.as_str()) {
                field.set_text(t.clone());
            }
        },
    );
    let out_id = id.clone();
    gui::watch(
        move || field.text(),
        move |t, _| {
            let changed = latest.now(|p| {
                let mut blocks = p.blocks.clone();
                let b = blocks.iter_mut().find(|b| b.id == out_id)?;
                if b.text == *t {
                    return None;
                }
                b.text = t.clone();
                Some((blocks, p.on_blocks_change.clone()?))
            });
            if let Some((blocks, f)) = changed {
                let _ = f.call(blocks);
            }
        },
    );
    // A block made by Enter takes focus once it is here.
    let me = id.clone();
    let _ = gui::clock::after(Duration::ZERO, {
        let me = me.clone();
        move || {
            if cx.focus_block.is_alive() && cx.focus_block.get_untracked().as_deref() == Some(me.as_str()) {
                cx.focus_block.set(None);
                field.focus.focus();
            }
        }
    });
    let gone = id.clone();
    gui::on_cleanup(move || {
        if cx.fields.is_alive() {
            cx.fields.update(|f| f.retain(|(x, _)| *x != gone));
        }
    });
    let new_after = id;
    let area = text_input(&field)
        .named("canvas-field")
        .aria_label(Some(match kind {
            CanvasBlockKind::Title => "Title".to_owned(),
            CanvasBlockKind::Heading => "Heading".to_owned(),
            CanvasBlockKind::Paragraph => "Paragraph".to_owned(),
        }))
        .placeholder(move || data.with(|p| p.placeholder.clone()))
        .placeholder_color(move || Some(c.get().fg_subtle))
        .selection_color(move || Some(c.get().accent.opacity(0.3)))
        .width(pct(100.0))
        .text_size(size)
        .line_height(LineHeight::Px(line))
        .font_weight(weight)
        .text_color(move || c.get().fg)
        .on_measured(move |_| {
            let known = cx.fields.with_untracked(|f| f.iter().any(|(x, _)| *x == me));
            if !known {
                cx.fields.update(|f| f.push((me.clone(), field)));
            }
        })
        .on_key_down(move |ev| {
            if !ev.is(NamedKey::Enter) || kind == CanvasBlockKind::Paragraph {
                return false;
            }
            let at_end = field
                .edit
                .with_untracked(|e| e.preedit().is_none() && e.selection() == (e.text().len(), e.text().len()));
            if !at_end {
                return true;
            }
            let made = latest.now(|p| {
                let f = p.on_blocks_change.clone()?;
                let mut n = p.blocks.len();
                let fresh = loop {
                    n = n.saturating_add(1);
                    let id = format!("block-{n}");
                    if !p.blocks.iter().any(|b| b.id == id) {
                        break id;
                    }
                };
                let at = p.blocks.iter().position(|b| b.id == new_after)?;
                let mut blocks = p.blocks.clone();
                blocks.insert(
                    at.saturating_add(1),
                    CanvasBlock::new(fresh.clone(), CanvasBlockKind::Paragraph, ""),
                );
                Some((blocks, f, fresh))
            });
            if let Some((blocks, f, fresh)) = made {
                cx.focus_block.set(Some(fresh));
                let _ = f.call(blocks);
            }
            true
        });
    if kind == CanvasBlockKind::Paragraph {
        area.multiline().into_element()
    } else {
        area.into_element()
    }
}

/// A block drawn with its edits: deletions struck and dimmed, insertions underlined, each edit preceded by its one
/// Tab stop.
fn review_text(
    cx: Cx,
    b: &CanvasBlock,
    subs: &[CanvasSuggestion],
    active: Option<&str>,
    flash: Option<&(String, usize, usize, bool)>,
) -> Element {
    let c = cx.c;
    let t = c.get_untracked_tokens();
    let (size, line, weight) = block_size(b.kind);
    let text_of = &b.text;
    let mut para = text("");
    let mut at = 0_usize;
    let plain = |s: String| span(s).text_color(t.fg);
    let flashed = flash.filter(|f| f.0 == b.id);
    let push_plain = |para: gui::Text, from: usize, to: usize| -> gui::Text {
        match flashed {
            Some(&(_, fa, fb, fading)) if fb > from && fa < to => {
                let (fa, fb) = (fa.max(from), fb.min(to));
                let fill = t.fill_active.opacity(if fading { 0.5 } else { 1.0 });
                para.span(plain(chars(text_of, from, fa)))
                    .span(plain(chars(text_of, fa, fb)).background(fill))
                    .span(plain(chars(text_of, fb, to)))
            }
            _ => para.span(plain(chars(text_of, from, to))),
        }
    };
    for s in subs {
        let (from, to) = (s.from.max(at), s.to.max(s.from.max(at)));
        para = push_plain(para, at, from);
        para = para.child(anchor(cx, s.id.clone(), s.name(text_of)));
        let on = active == Some(s.id.as_str());
        let fill = on.then_some(t.fill_active);
        let old = chars(text_of, from, to);
        if !old.is_empty() {
            let mut sp = span(old).text_color(t.fg_subtle).line_through(true);
            if let Some(f) = fill {
                sp = sp.background(f);
            }
            para = para.span(sp);
            if !s.insert.is_empty() {
                para = para.span(span(" "));
            }
        }
        if !s.insert.is_empty() || s.status == CanvasSuggestionStatus::Streaming {
            let mut sp = span(s.insert.clone()).text_color(t.fg).underline(true);
            if let Some(f) = fill {
                sp = sp.background(f);
            }
            para = para.span(sp);
            if s.status == CanvasSuggestionStatus::Streaming {
                para = para.span(span("\u{258d}").text_color(t.fg_muted));
            }
        }
        at = to;
    }
    let len = text_of.chars().count();
    para = push_plain(para, at, len);
    para.named("canvas-text")
        .text_size(size)
        .line_height(LineHeight::Px(line))
        .font_weight(weight)
        .into_element()
}

/// An edit's one Tab stop: a group named for the edit, where Enter accepts, Delete rejects and the arrows move.
fn anchor(cx: Cx, id: String, name: String) -> Div {
    let focus = FocusHandle::new();
    let i = Interaction::new();
    let mine = id.clone();
    // Focus coming in makes this the active edit. That redraws the block (the active edit's fill is in its text), so
    // the new anchor takes the focus back once it is mounted.
    let _seen = gui::watch(move || i.focused(), {
        let mine = mine.clone();
        move |f, _| {
            if *f && cx.active.get_untracked().as_deref() != Some(mine.as_str()) {
                cx.active.set(Some(mine.clone()));
                cx.focus_soon(Some(mine.clone()));
            }
        }
    });
    // Focus asked for this edit (after an accept moved on, or Next): take it now it is mounted.
    let want = mine.clone();
    let _ = gui::clock::after(Duration::ZERO, move || {
        if cx.focus_edit.is_alive() && cx.focus_edit.get_untracked().as_deref() == Some(want.as_str()) {
            cx.focus_edit.set(None);
            focus.focus();
        }
    });
    let watch_id = mine;
    let _ask = gui::watch(
        move || cx.focus_edit.get(),
        move |w, _| {
            if w.as_deref() == Some(watch_id.as_str()) {
                cx.focus_edit.set(None);
                focus.focus();
            }
        },
    );
    div()
        .named("canvas-edit")
        .role(Role::Group)
        .aria_label(Some(name))
        .aria_description("Enter accepts, Delete rejects".to_owned())
        .track_focus(focus)
        .interaction(i)
        .inline(true)
        .width(1.0)
        .height(16.0)
        .on_key_down(move |ev| {
            if ev.is(NamedKey::Enter) {
                cx.accept(&id, false);
                true
            } else if ev.is(NamedKey::Delete) || ev.is(NamedKey::Backspace) {
                cx.reject(&id, false);
                true
            } else if ev.is(NamedKey::ArrowDown) || ev.is(NamedKey::ArrowUp) {
                if let Some(n) = cx.neighbour(&id, ev.is(NamedKey::ArrowDown)) {
                    cx.active.set(Some(n.clone()));
                    cx.focus_soon(Some(n));
                }
                true
            } else {
                false
            }
        })
}

/// Reject and Accept for the active edit, in the margin beside its block, with the edit's reason under them.
fn margin_bar(cx: Cx) -> Div {
    let c = cx.c;
    let active = Computed::new(move || {
        let a = cx.shown_active();
        cx.data
            .with(|p| p.suggestions.iter().find(|s| Some(&s.id) == a.as_ref()).cloned())
    });
    let ready = move || active.with(|s| s.as_ref().is_some_and(|s| s.status == CanvasSuggestionStatus::Ready));
    let id_now = move || active.with_untracked(|s| s.as_ref().map(|s| s.id.clone()));
    div()
        .named("canvas-edit-bar")
        .position(Position::Absolute)
        .top(0.0)
        .right(-104.0)
        .width(96.0)
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .align_items(Align::Center)
        .gap(4.0)
        .child(
            div()
                .display(Display::Flex)
                .gap(4.0)
                .child(
                    button(ButtonVariant::Ghost, ButtonSize::IconXs)
                        .named("canvas-reject")
                        .aria_label(Some("Reject edit".to_owned()))
                        .disabled(move || !ready())
                        .child(icon(Icon::X))
                        .on_click(move |_| {
                            if let Some(id) = id_now() {
                                cx.reject(&id, true);
                            }
                        }),
                )
                .child(
                    button(ButtonVariant::Default, ButtonSize::IconXs)
                        .named("canvas-accept")
                        .aria_label(Some("Accept edit".to_owned()))
                        .disabled(move || !ready())
                        .child(icon(Icon::Check))
                        .on_click(move |_| {
                            if let Some(id) = id_now() {
                                cx.accept(&id, true);
                            }
                        }),
                ),
        )
        .child(
            text_bound(move || active.with(|s| s.as_ref().and_then(|s| s.reason.clone()).unwrap_or_default()))
                .named("canvas-edit-reason")
                .text_size(11.0)
                .text_align(TextAlign::Center)
                .text_color(move || c.get().fg_subtle),
        )
}

/// The tokens now, for text built once per change of its key.
trait Tokens {
    fn get_untracked_tokens(self) -> ChatcnTokens;
}

impl Tokens for ChatcnHandle {
    fn get_untracked_tokens(self) -> ChatcnTokens {
        gui::untrack(|| self.get())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn character_offsets_map_to_bytes() {
        assert_eq!(byte_at("héllo", 2), 3);
        assert_eq!(char_at("héllo", 3), 2);
        assert_eq!(chars("héllo", 1, 3), "él");
        let s = CanvasSuggestion::new("b", 0, 5, "");
        assert_eq!(s.name("hello world"), "Delete \u{201c}hello\u{201d}");
    }
}
