//! Inline hunk review: an agent's edit reviewed hunk by hunk inside the whole file it changed. Each change sits in
//! place with its removed and added lines; an accepted one settles into the file with a green edge, a rejected one
//! brings its old lines back with a gray edge, and the mark in the gutter undoes either. Save file hands over the
//! file the decisions make, once every change has one.
//!
//! Y accepts and N rejects the active change and both move on to the next that needs a decision; J, K and the
//! up and down arrows step between changes; Shift Y and Shift N decide all; U undoes the last step and goes back to
//! the change it touched. Changes swap in place without motion: they are decided many times in a row. Each change
//! is a group named Change n of m with its line, its buttons name it too, and every decision is said politely.

use gui::component::{Row, each, once, show};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{
    Bind, Callback, Computed, Div, Element, FocusHandle, Icon, Model, NamedKey, Role, Signal, div, icon, text,
    text_bound,
};

use crate::agents::{DiffKind, DiffLine};
use crate::code::diff::{DiffFile, DiffHunk, HunkDecision, HunkDecisions, apply_hunks, diff_text};
use crate::code::parts::{announcer, bar, card, ghost, is_letter, once_per, outline, path_text, solid};
use shadcn::ShimmerExt;

use crate::motion;
use crate::theme::{ChatcnHandle, use_chatcn};

/// A run of the file: lines no change touches, or one change.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FileBlock {
    /// Unchanged lines.
    Same(Vec<DiffLine>),
    /// The change `index` (from 0).
    Change {
        /// Its place among the changes.
        index: usize,
        /// Its lines.
        hunk: DiffHunk,
        /// The agent is still writing it: it takes no decision yet.
        writing: bool,
    },
}

impl FileBlock {
    /// A key that stays while the block does: the hunk id, or the first old line of an unchanged run.
    #[must_use]
    pub fn key(&self) -> String {
        match self {
            Self::Same(lines) => format!("same-{}", lines.first().and_then(|l| l.old_line).unwrap_or(0)),
            Self::Change { hunk, .. } => hunk.id.clone(),
        }
    }
}

/// The whole file of `file` (a diff with no context) as unchanged runs and changes, `old` filling the runs.
#[must_use]
pub fn file_blocks(file: &DiffFile, old: &str) -> Vec<FileBlock> {
    let olds: Vec<&str> = old.lines().collect();
    let mut out = Vec::new();
    let (mut at_old, mut at_new) = (0_usize, 0_usize);
    let same = |from: usize, to: usize, at_new: usize| -> Vec<DiffLine> {
        (from.saturating_add(1)..=to)
            .map(|n| {
                let text = olds.get(n.saturating_sub(1)).copied().unwrap_or_default();
                let new = at_new.saturating_add(n.saturating_sub(from));
                DiffLine::new(DiffKind::Context, text, Some(n), Some(new))
            })
            .collect()
    };
    for (index, hunk) in file.hunks.iter().enumerate() {
        // The old line the change follows: before its first removed line, or the line it inserts after.
        let anchor = hunk
            .lines
            .iter()
            .find(|l| l.kind == DiffKind::Removed)
            .and_then(|l| l.old_line)
            .map_or(hunk.old_start, |n| n.saturating_sub(1))
            .max(at_old);
        let run = same(at_old, anchor, at_new);
        at_new = at_new.saturating_add(run.len());
        if !run.is_empty() {
            out.push(FileBlock::Same(run));
        }
        let (added, removed) = hunk.stats();
        at_old = anchor.saturating_add(removed);
        at_new = at_new.saturating_add(added);
        out.push(FileBlock::Change {
            index,
            hunk: hunk.clone(),
            writing: false,
        });
    }
    let tail = same(at_old, olds.len(), at_new);
    if !tail.is_empty() {
        out.push(FileBlock::Same(tail));
    }
    out
}

/// What an inline hunk review shows.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct InlineHunkReviewProps {
    /// The file's path.
    pub path: String,
    /// The file before.
    pub old_text: String,
    /// The file after.
    pub new_text: String,
    /// The agent is still writing: the last change is not final.
    pub streaming: bool,
    /// Read only.
    pub disabled: bool,
    /// The save is under way.
    pub saving: bool,
    /// The file was saved.
    pub saved: bool,
    /// Why the save failed and what to do.
    pub error: Option<String>,
    /// Not loaded: a skeleton.
    pub loading: bool,
    /// The body's height before it scrolls.
    pub height: f32,
}

impl Default for InlineHunkReviewProps {
    fn default() -> Self {
        Self {
            path: String::new(),
            old_text: String::new(),
            new_text: String::new(),
            streaming: false,
            disabled: false,
            saving: false,
            saved: false,
            error: None,
            loading: false,
            height: 420.0,
        }
    }
}

impl InlineHunkReviewProps {
    setters!(
        path: String,
        old_text: String,
        new_text: String,
        streaming: bool,
        disabled: bool,
        saving: bool,
        saved: bool,
        error: Option<String>,
        loading: bool,
        height: f32,
    );

    /// `path` from `old` to `new`.
    #[must_use]
    pub fn new(path: impl Into<String>, old: impl Into<String>, new: impl Into<String>) -> Self {
        Self {
            path: path.into(),
            old_text: old.into(),
            new_text: new.into(),
            ..Self::default()
        }
    }
}

/// An inline hunk review being built.
#[must_use]
pub struct InlineHunkReview {
    props: Value<InlineHunkReviewProps>,
    decisions: Bind<HunkDecisions>,
    on_save: Option<Callback<String>>,
}

/// An inline hunk review of `props` (a value, or a closure that reads the texts as they stream).
pub fn inline_hunk_review<M>(props: impl IntoValue<InlineHunkReviewProps, M>) -> InlineHunkReview {
    InlineHunkReview {
        props: props.into_value(),
        decisions: Bind::default(),
        on_save: None,
    }
}

impl InlineHunkReview {
    /// The decisions are the caller's, both ways.
    pub fn decisions(mut self, model: impl Into<Model<HunkDecisions>>) -> Self {
        self.decisions = self.decisions.with_model(model);
        self
    }

    /// The decisions at first.
    pub fn default_decisions(mut self, d: HunkDecisions) -> Self {
        self.decisions = self.decisions.with_default(d);
        self
    }

    /// Hears the decisions change.
    pub fn on_decisions_change(mut self, f: impl Into<Callback<HunkDecisions>>) -> Self {
        self.decisions = self.decisions.on_change(f);
        self
    }

    /// Hears Save file, with the file the decisions make.
    pub fn on_save(mut self, f: impl Fn(String) + 'static) -> Self {
        self.on_save = Some(Callback::new(f));
        self
    }
}

/// One step to undo: each change it decided, with the decision it replaced.
type UndoStep = Vec<(String, Option<HunkDecision>)>;

/// The review's state behind its blocks. `Copy`.
#[derive(Clone, Copy)]
struct Review {
    c: ChatcnHandle,
    data: Computed<InlineHunkReviewProps>,
    file: Computed<DiffFile>,
    decisions: once::UseModel<HunkDecisions>,
    /// The change the keys act on, as asked; `active` checks it is still there.
    asked: Signal<Option<String>>,
    active: Computed<Option<String>>,
    /// Steps to undo, each the decisions it replaced.
    undo: Signal<Vec<UndoStep>>,
    /// The last decision, said politely.
    said: Signal<String>,
    /// A change to focus: it focuses itself.
    want: Signal<Option<String>>,
}

impl Review {
    fn ids(self) -> Vec<String> {
        self.file
            .with_untracked(|f| f.hunks.iter().map(|h| h.id.clone()).collect())
    }

    /// The ids that take a decision: all but a last one still being written.
    fn open_ids(self) -> Vec<String> {
        let mut ids = self.ids();
        if self.data.with_untracked(|p| p.streaming) {
            ids.pop();
        }
        ids
    }

    fn total(self) -> usize {
        self.file.with(|f| f.hunks.len())
    }

    fn name_of(self, id: &str) -> String {
        let (n, line) = self.file.with(|f| {
            f.hunks.iter().position(|h| h.id == id).map_or((0, 0), |i| {
                (i.saturating_add(1), f.hunks.get(i).map_or(0, |h| h.new_start.max(1)))
            })
        });
        format!("change {n} of {}, line {line}", self.total())
    }

    fn decision(self, id: &str) -> Option<HunkDecision> {
        self.decisions.with(|d| d.get(id).copied()).flatten()
    }

    fn reviewed(self) -> usize {
        let ids = self
            .file
            .with(|f| f.hunks.iter().map(|h| h.id.clone()).collect::<Vec<_>>());
        self.decisions
            .with(|d| ids.iter().filter(|id| d.contains_key(*id)).count())
            .unwrap_or(0)
    }

    fn can_decide(self) -> bool {
        self.data.with_untracked(|p| !p.disabled && !p.loading)
    }

    /// Set `ids` to `to`, as one step to undo.
    fn decide(self, ids: &[String], to: Option<HunkDecision>) {
        let mut now = self.decisions.get_untracked().unwrap_or_default();
        let mut step = Vec::new();
        for id in ids {
            let before = now.get(id).copied();
            if before == to {
                continue;
            }
            step.push((id.clone(), before));
            match to {
                Some(d) => now.insert(id.clone(), d),
                None => now.remove(id),
            };
        }
        if step.is_empty() {
            return;
        }
        self.undo.update(|u| u.push(step));
        self.decisions.set(now);
    }

    /// Decide the active change and move to the next that needs a decision.
    fn answer(self, d: HunkDecision) {
        let Some(id) = gui::untrack(move || self.active.get()) else {
            return;
        };
        if !self.open_ids().contains(&id) {
            return;
        }
        self.decide(std::slice::from_ref(&id), Some(d));
        let words = match d {
            HunkDecision::Accepted => "Accepted",
            HunkDecision::Rejected => "Rejected",
        };
        let named = id.clone();
        self.said
            .set(format!("{words} {}", gui::untrack(move || self.name_of(&named))));
        let open = self.open_ids();
        let decided = self.decisions.get_untracked().unwrap_or_default();
        let from = open.iter().position(|o| o == &id).unwrap_or(0);
        let next = open
            .iter()
            .cycle()
            .skip(from.saturating_add(1))
            .take(open.len())
            .find(|o| !decided.contains_key(*o))
            .cloned();
        if let Some(next) = next {
            self.go(next);
        }
    }

    fn all(self, d: HunkDecision) {
        let open = self.open_ids();
        self.decide(&open, Some(d));
        let words = match d {
            HunkDecision::Accepted => "Accepted",
            HunkDecision::Rejected => "Rejected",
        };
        self.said.set(format!("{words} all {} changes", open.len()));
    }

    fn step_undo(self) {
        let mut stack = self.undo.get_untracked();
        let Some(step) = stack.pop() else {
            return;
        };
        self.undo.set(stack);
        let mut now = self.decisions.get_untracked().unwrap_or_default();
        for (id, before) in &step {
            match before {
                Some(d) => now.insert(id.clone(), *d),
                None => now.remove(id),
            };
        }
        self.decisions.set(now);
        if let Some((id, _)) = step.first() {
            let id = id.clone();
            self.said
                .set(format!("Undid {}", gui::untrack(move || self.name_of(&id))));
            self.go(step.first().map(|s| s.0.clone()).unwrap_or_default());
        }
    }

    /// Make `id` active and focus it.
    fn go(self, id: String) {
        self.asked.set(Some(id.clone()));
        self.want.set(Some(id));
    }

    fn walk(self, forward: bool) {
        let ids = self.ids();
        let now = gui::untrack(move || self.active.get());
        let at = now.and_then(|a| ids.iter().position(|i| i == &a)).unwrap_or(0);
        let to = if forward {
            at.saturating_add(1).min(ids.len().saturating_sub(1))
        } else {
            at.saturating_sub(1)
        };
        if let Some(id) = ids.get(to) {
            self.go(id.clone());
        }
    }

    fn keys(self, ev: &gui::KeyEvent) -> bool {
        let shift = ev.modifiers.shift;
        if ev.is(NamedKey::ArrowDown) || is_letter(ev, "j") {
            self.walk(true);
            return true;
        }
        if ev.is(NamedKey::ArrowUp) || is_letter(ev, "k") {
            self.walk(false);
            return true;
        }
        if !self.can_decide() {
            return false;
        }
        if is_letter(ev, "y") {
            if shift {
                self.all(HunkDecision::Accepted)
            } else {
                self.answer(HunkDecision::Accepted)
            }
            return true;
        }
        if is_letter(ev, "n") {
            if shift {
                self.all(HunkDecision::Rejected)
            } else {
                self.answer(HunkDecision::Rejected)
            }
            return true;
        }
        if is_letter(ev, "u") {
            self.step_undo();
            return true;
        }
        false
    }
}

impl IntoElement for InlineHunkReview {
    fn into_element(self) -> Element {
        let Self {
            props,
            decisions,
            on_save,
        } = self;
        once::component(move || {
            let c = use_chatcn();
            let data = Computed::new(move || crate::read(&props));
            let file = Computed::new(move || data.with(|p| diff_text(&p.old_text, &p.new_text, p.path.clone(), 0)));
            let blocks = Computed::new(move || {
                let (old, streaming) = data.with(|p| (p.old_text.clone(), p.streaming));
                let mut blocks = file.with(|f| file_blocks(f, &old));
                // The last change waits while the agent writes; rows read this from their item.
                if let Some(FileBlock::Change { writing, .. }) =
                    blocks.iter_mut().rev().find(|b| matches!(b, FileBlock::Change { .. }))
                {
                    *writing = streaming;
                }
                blocks
            });
            let decisions = once::use_model(decisions);
            let asked: Signal<Option<String>> = Signal::new(None);
            let active = Computed::new(move || {
                file.with(|f| {
                    let decided = decisions.get().unwrap_or_default();
                    asked
                        .get()
                        .filter(|a| f.hunks.iter().any(|h| &h.id == a))
                        .or_else(|| {
                            f.hunks
                                .iter()
                                .find(|h| !decided.contains_key(&h.id))
                                .map(|h| h.id.clone())
                        })
                        .or_else(|| f.hunks.first().map(|h| h.id.clone()))
                })
            });
            let r = Review {
                c,
                data,
                file,
                decisions,
                asked,
                active,
                undo: Signal::new(Vec::new()),
                said: Signal::new(String::new()),
                want: Signal::new(None),
            };
            let done = move || {
                let open = r.total().saturating_sub(usize::from(data.with(|p| p.streaming)));
                !data.with(|p| p.streaming) && r.reviewed() >= open
            };
            let save = on_save;
            card(c, "inline-hunk-review")
                .child(announcer("inline-hunk-review-said", move || r.said.get()))
                .child(header(r))
                .child(
                    show(
                        move || data.with(|p| p.loading),
                        move || {
                            div()
                                .named("inline-hunk-review-skeleton")
                                .aria_label("Loading the file")
                                .display(Display::Flex)
                                .flex_direction(FlexDirection::Column)
                                .gap(10.0)
                                .padding(16.0)
                                .child(bar(c, 320.0))
                                .child(bar(c, 260.0))
                                .child(bar(c, 380.0))
                                .child(bar(c, 200.0))
                        },
                    )
                    .or_else(move || {
                        // Read off the texts, not the diff: a show over a Computed that re-runs to an equal value
                        // stalls its branch (GUI-SHOW-DEDUP), and the diff re-runs on every streamed chunk.
                        show(
                            move || data.with(|p| p.old_text == p.new_text),
                            move || {
                                text("No changes in this file")
                                    .named("inline-hunk-review-empty")
                                    .padding(20.0)
                                    .text_size(13.0)
                                    .text_color(move || c.get().fg_muted)
                            },
                        )
                        .or_else(move || {
                            div()
                                .named("inline-hunk-review-body")
                                .display(Display::Flex)
                                .flex_direction(FlexDirection::Column)
                                .padding_y(6.0)
                                .max_height(move || data.with(|p| p.height))
                                .overflow_y(Overflow::Scroll)
                                .font_family(move || c.mono())
                                .text_size(12.5)
                                .line_height(20.0)
                                .on_key_down(move |ev| r.keys(ev))
                                .child(each(
                                    move || blocks.get(),
                                    FileBlock::key,
                                    move |row| {
                                        if gui::untrack(move || row.with_item(|b| matches!(b, FileBlock::Same(_)))) {
                                            same_block(c, row)
                                        } else {
                                            once::component(move || change_block(r, row)).into_element()
                                        }
                                    },
                                ))
                        })
                    }),
                )
                .child(footer(r, done, save))
        })
        .into_element()
    }
}

fn header(r: Review) -> Div {
    let c = r.c;
    let data = r.data;
    div()
        .named("inline-hunk-review-header")
        .display(Display::Flex)
        .align_items(Align::Center)
        .gap(8.0)
        .padding_left(14.0)
        .padding_right(8.0)
        .height(44.0)
        .border_bottom(1.0)
        .border_color(move || c.get().border)
        .child(
            path_text(c, move || data.with(|p| p.path.clone()), || false)
                .named("inline-hunk-review-path")
                .text_size(12.5)
                .flex_grow(1.0),
        )
        .child(show(
            move || data.with(|p| p.old_text != p.new_text),
            move || {
                text_bound(move || format!("{} of {} changes reviewed", r.reviewed(), r.total()))
                    .named("inline-hunk-review-count")
                    .text_size(12.0)
                    .tabular_nums(true)
                    .text_color(move || c.get().fg_muted)
            },
        ))
        .child(show(
            move || data.with(|p| p.old_text != p.new_text && !p.disabled),
            move || {
                div()
                    .display(Display::Flex)
                    .align_items(Align::Center)
                    .gap(4.0)
                    .child(
                        shadcn::button(shadcn::ButtonVariant::Ghost, shadcn::ButtonSize::IconXs)
                            .named("inline-hunk-review-undo")
                            .into_div()
                            .aria_label("Undo the last decision")
                            .unavailable(move || r.undo.with(Vec::is_empty))
                            .text_color(move || c.get().fg_subtle)
                            .on_click(move |_| r.step_undo())
                            .child(icon(Icon::RotateCcw).size(14.0)),
                    )
                    .child(
                        ghost("inline-hunk-review-reject-all")
                            .aria_label("Reject all changes")
                            .on_click(move |_| r.all(HunkDecision::Rejected))
                            .child(text("Reject all")),
                    )
                    .child(
                        outline("inline-hunk-review-accept-all")
                            .aria_label("Accept all changes")
                            .on_click(move |_| r.all(HunkDecision::Accepted))
                            .child(text("Accept all")),
                    )
            },
        ))
}

fn footer(r: Review, done: impl Fn() -> bool + Copy + 'static, on_save: Option<Callback<String>>) -> Div {
    let c = r.c;
    let data = r.data;
    let hint = move |key: &'static str, words: &'static str| {
        div()
            .display(Display::Flex)
            .align_items(Align::Center)
            .gap(6.0)
            .child(shadcn::kbd().aria_hidden(true).child(text(key)))
            .child(text(words))
    };
    let has_save = on_save.is_some();
    div()
        .named("inline-hunk-review-footer")
        .display(Display::Flex)
        .align_items(Align::Center)
        .gap(14.0)
        .padding_x(12.0)
        .min_height(44.0)
        .border_top(1.0)
        .border_color(move || c.get().border)
        .text_size(12.0)
        .text_color(move || c.get().fg_muted)
        .child(
            show(
                move || data.with(|p| p.error.is_some()),
                move || {
                    div()
                        .named("inline-hunk-review-error")
                        .role(Role::Alert)
                        .display(Display::Flex)
                        .align_items(Align::Center)
                        .gap(6.0)
                        .flex_grow(1.0)
                        .min_width(0.0)
                        .text_color(move || c.get().status.red.fg)
                        .child(icon(Icon::CircleAlert).size(14.0).flex_shrink(0.0))
                        .child(text_bound(move || data.with(|p| p.error.clone().unwrap_or_default())))
                },
            )
            .or_else(move || {
                div()
                    .named("inline-hunk-review-keys")
                    .aria_hidden(true)
                    .display(Display::Flex)
                    .align_items(Align::Center)
                    .flex_wrap(true)
                    .gap(14.0)
                    .flex_grow(1.0)
                    .child(hint("Y", "accept"))
                    .child(hint("N", "reject"))
                    .child(hint("J K", "next and previous"))
                    .child(hint("U", "undo"))
            }),
        )
        .child(show(
            move || has_save && !data.with(|p| p.disabled),
            move || {
                let save = on_save.clone();
                // One save per set of decisions until the host answers (saving, saved, an error).
                let save_sent =
                    once_per(move || (data.with(|p| (p.saving, p.saved, p.error.clone())), r.decisions.get()));
                solid("inline-hunk-review-save")
                    .aria_label(move || {
                        Some(if data.with(|p| p.saved) {
                            "Saved".to_owned()
                        } else if data.with(|p| p.saving) {
                            "Saving the file".to_owned()
                        } else {
                            "Save file".to_owned()
                        })
                    })
                    .aria_description(move || {
                        if done() {
                            String::new()
                        } else {
                            "Decide every change first".to_owned()
                        }
                    })
                    .unavailable(move || !done() || data.with(|p| p.saving || p.saved) || save_sent.sent())
                    .on_click(move |_| {
                        if !gui::untrack(done) || data.with_untracked(|p| p.saving || p.saved) || !save_sent.take() {
                            return;
                        }
                        let decided = r.decisions.get_untracked().unwrap_or_default();
                        let text = r
                            .file
                            .with_untracked(|f| r.data.with_untracked(|p| apply_hunks(f, &decided, Some(&p.old_text))));
                        if let Some(f) = &save {
                            let _ = f.call(text);
                        }
                    })
                    .child(text_bound(move || {
                        if data.with(|p| p.saved) {
                            "Saved"
                        } else if data.with(|p| p.saving) {
                            "Saving…"
                        } else {
                            "Save file"
                        }
                        .to_owned()
                    }))
            },
        ))
}

/// An unchanged run: plain numbered lines.
fn same_block(c: ChatcnHandle, row: Row<FileBlock, String>) -> Element {
    div()
        .named("inline-hunk-review-same")
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .child(each(
            move || {
                row.with_item(|b| match b {
                    FileBlock::Same(lines) => lines.clone(),
                    FileBlock::Change { .. } => Vec::new(),
                })
            },
            |l: &DiffLine| l.old_line.unwrap_or(0),
            move |line| file_line(c, move || line.with_item(Clone::clone), Edge::None).into_element(),
        ))
        .into_element()
}

/// The left edge of a line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Edge {
    /// None: an unchanged line.
    None,
    /// The added or removed tint of a pending change.
    Diff,
    /// Settled green: an accepted change.
    Accepted,
    /// Settled gray: a rejected change.
    Rejected,
    /// A neutral edge and fill on lines that are not context: one side of a conflict, heard as Differs.
    Differs,
}

/// One numbered line of a file: its number, its glyph (`+`, `-` or none), its text; heard as Added, Removed or
/// Line n with its text.
pub(crate) fn file_line(c: ChatcnHandle, line: impl Fn() -> DiffLine + Copy + 'static, edge: Edge) -> Div {
    let kind = move || line().kind;
    let shown = move || if edge == Edge::Diff { kind() } else { DiffKind::Context };
    let differs = move || edge == Edge::Differs && kind() != DiffKind::Context;
    div()
        .named("file-line")
        .role(Role::Row)
        .aria_label(move || {
            let l = line();
            let n = l.new_line.or(l.old_line).unwrap_or(0);
            Some(match shown() {
                DiffKind::Added => format!("Added line {n}: {}", l.text),
                DiffKind::Removed => format!("Removed line {n}: {}", l.text),
                DiffKind::Context if differs() => format!("Differs, line {n}: {}", l.text),
                DiffKind::Context => format!("Line {n}: {}", l.text),
            })
        })
        .display(Display::Flex)
        .align_items(Align::Start)
        .padding_right(14.0)
        .background(move || {
            let t = c.get();
            match shown() {
                DiffKind::Added => Some(t.status.green.bg),
                DiffKind::Removed => Some(t.status.red.bg),
                DiffKind::Context if differs() => Some(t.fill),
                DiffKind::Context => None,
            }
        })
        .child(
            div()
                .width(2.0)
                .align_self(Align::Stretch)
                .flex_shrink(0.0)
                .background(move || {
                    let t = c.get();
                    match (edge, kind()) {
                        (Edge::None, _) | (Edge::Differs, DiffKind::Context) => None,
                        (Edge::Differs, _) => Some(t.fg_muted),
                        (Edge::Diff, DiffKind::Added) => Some(t.status.green.fg),
                        (Edge::Diff, DiffKind::Removed) => Some(t.status.red.fg),
                        (Edge::Diff, DiffKind::Context) => None,
                        (Edge::Accepted, _) => Some(t.status.green.fg),
                        (Edge::Rejected, _) => Some(t.fg_subtle),
                    }
                }),
        )
        .child(
            text_bound(move || {
                let l = line();
                l.new_line.or(l.old_line).map(|n| n.to_string()).unwrap_or_default()
            })
            .aria_hidden(true)
            .width(44.0)
            .flex_shrink(0.0)
            .padding_right(10.0)
            .text_align(TextAlign::Right)
            .tabular_nums(true)
            .text_color(move || c.get().fg_subtle),
        )
        .child(
            text_bound(move || {
                match shown() {
                    DiffKind::Added => "+",
                    DiffKind::Removed => "-",
                    DiffKind::Context => " ",
                }
                .to_owned()
            })
            .aria_hidden(true)
            .width(16.0)
            .flex_shrink(0.0)
            .text_color(move || {
                let t = c.get();
                match shown() {
                    DiffKind::Added => t.status.green.fg,
                    DiffKind::Removed => t.status.red.fg,
                    DiffKind::Context => t.fg_subtle,
                }
            }),
        )
        .child(
            text_bound(move || {
                let t = line().text;
                if t.is_empty() { " ".to_owned() } else { t }
            })
            .named("file-line-text")
            .aria_hidden(true)
            .min_width(0.0)
            .flex_grow(1.0)
            .text_color(move || match shown() {
                DiffKind::Removed => c.get().fg_muted,
                _ => c.get().fg,
            }),
        )
}

/// One change: pending with its two sides and its buttons, or settled with a mark that undoes it.
fn change_block(r: Review, row: Row<FileBlock, String>) -> Div {
    let c = r.c;
    let id = row.key();
    let focus = FocusHandle::new();
    let me = id.clone();
    let wanted = move || r.want.with(|w| w.as_deref() == Some(me.as_str()));
    let w2 = wanted.clone();
    let _w = gui::watch(wanted, move |hit, _| {
        if *hit {
            focus.focus();
            r.want.set(None);
        }
    });
    gui::on_mounted(move || {
        if gui::untrack(w2) {
            focus.focus();
            r.want.set(None);
        }
    });
    let key = Signal::new(id);
    let decision = move || key.with_untracked(|k| r.decision(k));
    let is_active = move || key.with_untracked(|k| r.active.with(|a| a.as_deref() == Some(k.as_str())));
    let writing = move || row.with_item(|b| matches!(b, FileBlock::Change { writing: true, .. }));
    let name = move || key.with_untracked(|k| r.name_of(k));
    let lines = move || {
        let d = decision();
        row.with_item(|b| match b {
            FileBlock::Change { hunk, .. } => hunk
                .lines
                .iter()
                .filter(|l| match d {
                    Some(HunkDecision::Accepted) => l.kind != DiffKind::Removed,
                    Some(HunkDecision::Rejected) => l.kind != DiffKind::Added,
                    None => true,
                })
                .cloned()
                .collect::<Vec<_>>(),
            FileBlock::Same(_) => Vec::new(),
        })
    };
    let edge = move || match decision() {
        Some(HunkDecision::Accepted) => Edge::Accepted,
        Some(HunkDecision::Rejected) => Edge::Rejected,
        None => Edge::Diff,
    };
    let decide = move |d: HunkDecision| {
        let id = key.get_untracked();
        r.asked.set(Some(id));
        r.answer(d);
    };
    div()
        .named("inline-hunk-review-change")
        .role(Role::Group)
        .aria_label(move || {
            let state = match decision() {
                Some(HunkDecision::Accepted) => ", accepted",
                Some(HunkDecision::Rejected) => ", rejected",
                None if writing() => ", still being written",
                None => "",
            };
            let n = name();
            let mut first = n.chars();
            let cap: String = first
                .next()
                .map(|f| f.to_uppercase().chain(first).collect())
                .unwrap_or_default();
            Some(format!("{cap}{state}"))
        })
        .track_focus(focus)
        .focusable()
        .tab_stop(is_active)
        .position(Position::Relative)
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .border(move || if is_active() && decision().is_none() { 1.0 } else { 0.0 })
        .border_color(move || c.get().border_strong)
        .on_mouse_down(move |_| {
            r.asked.set(Some(key.get_untracked()));
        })
        .child(
            div()
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .child(dynamic_lines(c, lines, edge)),
        )
        .child(show(
            move || decision().is_some(),
            move || {
                shadcn::button(shadcn::ButtonVariant::Ghost, shadcn::ButtonSize::IconXs)
                    .named("inline-hunk-review-mark")
                    .into_div()
                    .aria_label(move || {
                        let d = decision().map_or("", HunkDecision::word);
                        Some(format!("Undo {d} of {}", name()))
                    })
                    .position(Position::Absolute)
                    .left(4.0)
                    .top(0.0)
                    .size(20.0)
                    .text_color(move || match decision() {
                        Some(HunkDecision::Accepted) => c.get().status.green.fg,
                        _ => c.get().fg_subtle,
                    })
                    .on_click(move |_| {
                        let id = key.get_untracked();
                        r.decide(std::slice::from_ref(&id), None);
                        r.said.set(format!("Undid {}", name()));
                        r.go(id);
                    })
                    .child(
                        show(
                            move || decision() == Some(HunkDecision::Accepted),
                            || icon(Icon::Check).size(12.0),
                        )
                        .or_else(|| icon(Icon::X).size(12.0)),
                    )
            },
        ))
        .child(show(
            move || decision().is_none(),
            move || {
                div()
                    .named("inline-hunk-review-actions")
                    .display(Display::Flex)
                    .align_items(Align::Center)
                    .justify_content(Justify::End)
                    .gap(6.0)
                    .padding(6.0)
                    .child(
                        show(writing, move || {
                            text("Writing")
                                .named("inline-hunk-review-writing")
                                .text_size(12.0)
                                .text_color(move || c.get().fg_muted)
                                .shimmer(motion::shimmer())
                        })
                        .or_else(move || {
                            show(
                                move || !r.data.with(|p| p.disabled),
                                move || {
                                    div()
                                        .display(Display::Flex)
                                        .gap(6.0)
                                        .child(
                                            ghost("inline-hunk-review-reject")
                                                .aria_label(move || Some(format!("Reject {}", name())))
                                                .on_click(move |_| decide(HunkDecision::Rejected))
                                                .child(text("Reject")),
                                        )
                                        .child(
                                            solid("inline-hunk-review-accept")
                                                .aria_label(move || Some(format!("Accept {}", name())))
                                                .on_click(move |_| decide(HunkDecision::Accepted))
                                                .child(text("Accept")),
                                        )
                                },
                            )
                        }),
                    )
            },
        ))
}

/// Numbered lines with one `edge`, keyed by side and number.
pub(crate) fn line_list(c: ChatcnHandle, lines: impl Fn() -> Vec<DiffLine> + 'static, edge: Edge) -> Div {
    div()
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .child(each(
            lines,
            |l: &DiffLine| (l.kind, l.new_line.or(l.old_line).unwrap_or(0)),
            move |line| file_line(c, move || line.with_item(Clone::clone), edge).into_element(),
        ))
}

/// The lines of a change, keyed by side and number so a decision only drops the side it hides.
fn dynamic_lines(
    c: ChatcnHandle,
    lines: impl Fn() -> Vec<DiffLine> + 'static,
    edge: impl Fn() -> Edge + Copy + 'static,
) -> Element {
    div()
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .child(each(
            lines,
            |l: &DiffLine| (l.kind == DiffKind::Added, l.new_line.or(l.old_line).unwrap_or(0)),
            move |line| {
                gui::component::dynamic_view(edge, move |e| {
                    file_line(c, move || line.with_item(Clone::clone), *e).into_element()
                })
            },
        ))
        .into_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blocks_hold_the_whole_file_with_each_change_in_place() {
        let old = "a\nb\nc\nd\n";
        let new = "a\nB\nc\nd\ne\n";
        let file = diff_text(old, new, "f", 0);
        let blocks = file_blocks(&file, old);
        let kinds: Vec<&str> = blocks
            .iter()
            .map(|b| match b {
                FileBlock::Same(_) => "same",
                FileBlock::Change { .. } => "change",
            })
            .collect();
        assert_eq!(kinds, ["same", "change", "same", "change"]);
        let FileBlock::Same(mid) = blocks.get(2).expect("run") else {
            panic!("a run")
        };
        assert_eq!(
            mid.iter().map(|l| (l.old_line, l.new_line)).collect::<Vec<_>>(),
            [(Some(3), Some(3)), (Some(4), Some(4))]
        );
        let shown: usize = blocks
            .iter()
            .map(|b| match b {
                FileBlock::Same(l) => l.len(),
                FileBlock::Change { hunk, .. } => hunk.lines.len(),
            })
            .sum();
        assert_eq!(shown, 6, "4 unchanged, one removed, two added");
        let inserted_first = file_blocks(&diff_text("x\n", "w\nx\n", "f", 0), "x\n");
        assert!(matches!(inserted_first.first(), Some(FileBlock::Change { .. })));
    }
}
