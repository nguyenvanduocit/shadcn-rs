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

use crate::Color;
use crate::element::ElementKey;
use crate::geometry::NodeId;
use crate::hash::Map;
use crate::reactive::{Computed, Signal};

/// One selection over the texts of a subtree ([`crate::Div::selection_area`]).
/// A `Copy` handle, owned by the scope it is made in.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct SelectionArea {
    held: Signal<Held>,
    actions: Signal<Option<Actions>>,
    color: Signal<Option<Color>>,
}

/// The commands an app has for what is selected ([`SelectionArea::actions`]).
#[derive(Clone)]
struct Actions(Rc<MakeActions>);

/// Reads what is selected, and what else the app has, into its commands.
type MakeActions = dyn Fn(&Selected) -> Vec<TextAction>;

impl PartialEq for Actions {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

/// A command of an app's own for what is selected in an area, on the bar of a
/// touch after Copy and Select all, and alone on the bar of a mouse
/// ([`SelectionArea::actions`]).
#[derive(Clone)]
pub struct TextAction {
    label: Rc<str>,
    run: Rc<dyn Fn()>,
}

impl TextAction {
    /// A command shown as `label`, which tells it from the others.
    #[must_use]
    pub fn new(label: impl Into<Rc<str>>, run: impl Fn() + 'static) -> Self {
        Self {
            label: label.into(),
            run: Rc::new(run),
        }
    }

    /// What it is shown as.
    #[must_use]
    pub fn label(&self) -> &Rc<str> {
        &self.label
    }

    pub(crate) fn run(&self) {
        let _ran = crate::engine::call_out(crate::engine::Site::Callback, || (self.run)());
    }
}

impl std::fmt::Debug for TextAction {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TextAction")
            .field("label", &self.label)
            .finish_non_exhaustive()
    }
}

/// What an area has selected.
#[derive(Clone, Default, PartialEq)]
struct Held {
    parts: Rc<[Part]>,
    /// The bytes selected of each text with any: each text asks for its own.
    ranges: Rc<Map<NodeId, (usize, usize)>>,
    /// They are one group, all of it.
    whole_group: bool,
    /// The press that selects has ended.
    settled: bool,
    /// New for each selection made.
    revision: u64,
    /// Select all was asked for, and no layout has done it yet.
    all_asked: bool,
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
    /// The node it is a line of ([`crate::Div::selection_lines`]).
    pub(crate) lines: Option<NodeId>,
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
    /// The text, separate paragraphs a blank line apart, the lines of one
    /// text ([`crate::Div::selection_lines`]) a line apart.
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
            actions: Signal::new(None),
            color: Signal::new(None),
        }
    }

    /// Paint `color` behind what is selected.
    pub fn color(&self, color: Color) {
        self.color.set(Some(color));
    }

    /// Offer commands of the app's own for what is selected, on the bar of a
    /// touch and on one that opens as the mouse has selected: `made` gives them, and is asked again for each selection and as
    /// what it reads changes. It only reads; a command writes as it is run.
    pub fn actions(&self, made: impl Fn(&Selected) -> Vec<TextAction> + 'static) {
        self.actions.set(Some(Actions(Rc::new(made))));
    }

    /// Whether the app has commands of its own for what is selected.
    pub(crate) fn has_actions(&self) -> bool {
        self.actions.with_untracked(Option::is_some)
    }

    /// The commands offered for what is selected now (tracked).
    pub(crate) fn actions_now(&self) -> Vec<TextAction> {
        if !self.is_alive() {
            return Vec::new();
        }
        match (self.actions.get(), self.selected()) {
            (Some(made), Some(selected)) => (made.0)(&selected),
            _ => Vec::new(),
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
        let (same, revision) = self.held.with_untracked(|held| {
            let same = *held.parts == *parts && held.whole_group == whole_group;
            (same, held.revision)
        });
        if same
            && self
                .held
                .with_untracked(|held| held.settled == settled && !held.all_asked)
        {
            return;
        }
        let ranges = parts
            .iter()
            .filter(|p| p.from < p.to)
            .map(|p| (p.id, (p.from, p.to)))
            .collect();
        self.held.set(Held {
            parts: parts.into(),
            ranges: Rc::new(ranges),
            whole_group,
            settled,
            revision: if same { revision } else { revision.wrapping_add(1) },
            all_asked: false,
        });
    }

    /// The parts selected, one with no bytes for a place alone (not tracked).
    pub(crate) fn parts(&self) -> Rc<[Part]> {
        self.held.with_untracked(|held| Rc::clone(&held.parts))
    }

    /// Whether the press that selects has ended.
    pub(crate) fn is_settled(&self) -> bool {
        self.held.with_untracked(|held| held.settled)
    }

    /// Which selection it has: another once other text is selected.
    pub(crate) fn revision(&self) -> u64 {
        self.held.with_untracked(|held| held.revision)
    }

    /// Select all of the group last pressed as the next layout settles: which
    /// texts those are is the frame's to say.
    pub(crate) fn ask_all(&self) {
        self.held.update(|held| held.all_asked = true);
    }

    pub(crate) fn all_asked(&self) -> bool {
        self.held.with_untracked(|held| held.all_asked)
    }

    /// The press that selects has ended.
    pub(crate) fn settle(&self) {
        if self.held.with_untracked(|held| !held.settled) {
            self.held.update(|held| held.settled = true);
        }
    }

    /// Clear the selection unless `stands` holds for each of its parts.
    pub(crate) fn keep(&self, stands: impl FnMut(&Part) -> bool) {
        if self.held.with_untracked(|held| !held.parts.iter().all(stands)) {
            self.clear();
        }
    }
}

/// The text of `parts` as it shows: paragraphs a blank line apart, the lines
/// of one text ([`crate::Div::selection_lines`]) a line apart.
fn joined(parts: &[Part]) -> String {
    let mut all = String::new();
    let mut before: Option<&Part> = None;
    for part in parts {
        let text = part.text();
        if text.is_empty() {
            continue;
        }
        if let Some(before) = before {
            let one = part.lines.is_some() && part.lines == before.lines;
            all.push_str(if one { "\n" } else { "\n\n" });
        }
        all.push_str(&text);
        before = Some(part);
    }
    all
}

/// The area and the group a node is in, handed down the tree.
#[derive(Clone, PartialEq)]
pub(crate) struct InArea {
    pub(crate) area: SelectionArea,
    pub(crate) group: Option<SelectionGroup>,
    /// The node whose texts are lines of one.
    pub(crate) lines: Option<NodeId>,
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
        let range =
            crate::reactive::detached(|| Computed::new(move || area.held.with(|held| held.ranges.get(&id).copied())));
        Self(crate::engine::Ends::new(Mounted { area, range }))
    }

    pub(crate) fn is_of(&self, area: SelectionArea) -> bool {
        self.0.area == area
    }

    /// The bytes selected, and what is painted behind them if the app says so
    /// (tracked).
    pub(crate) fn selected(&self) -> Option<((usize, usize), Option<Color>)> {
        let area = Some(self.0.area).filter(SelectionArea::is_alive)?;
        Some((self.0.range.get()?, area.color.get()))
    }
}

impl crate::engine::Ending for Mounted {
    fn end(self) {
        if self.range.is_alive() {
            self.range.dispose();
        }
    }
}
