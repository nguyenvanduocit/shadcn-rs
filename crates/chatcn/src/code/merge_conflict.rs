//! Merge conflict: a file's conflicts one decision at a time. Each shows ours and theirs side by side with the
//! lines that differ marked by an edge and a fill, the agent's merged version with its reasoning (or the reason it
//! could not merge, or the merge still arriving), and Keep ours, Keep theirs, Use merge, Keep both or Edit by hand.
//! A resolved conflict folds to its result with Change and Edit; Use all merges takes every ready merge at once;
//! Mark resolved hands over the answers once every conflict has one.
//!
//! Every choice is a button in reading order, each named for the conflict it acts on; the header's previous and
//! next buttons move focus between conflicts. Each conflict is a region headed Conflict n of m, and its state is
//! words with a glyph. A merge still arriving shimmers its label over a static skeleton; choices swap in place.

use std::collections::BTreeMap;

use gui::component::{Row, each, once, show};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{
    Bind, Callback, Computed, Div, Element, FocusHandle, Icon, Model, Role, Signal, div, icon, text, text_bound,
};
use shadcn::ShimmerExt;

use crate::agents::{DiffKind, DiffLine, diff_lines};
use crate::code::glyphs;
use crate::code::inline_hunk_review::{Edge, line_list};
use crate::code::parts::{announcer, bar, card, ghost, once_per, outline, path_text, solid};
use crate::motion;
use crate::theme::{ChatcnHandle, use_chatcn};

/// The agent's merge of one conflict.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MergeSuggestion {
    /// Still merging.
    Loading,
    /// Merged: the text and why it is right.
    Ready {
        /// The merged lines.
        text: String,
        /// Why.
        why: String,
    },
    /// It could not merge, and why.
    Failed {
        /// Why not.
        why: String,
    },
}

/// One conflict of a file.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct ConflictHunk {
    /// Stable id.
    pub id: String,
    /// Its first line in the file.
    pub start_line: usize,
    /// The function or type it sits in.
    pub scope: String,
    /// Our side.
    pub ours: String,
    /// Their side.
    pub theirs: String,
    /// The agent's merge.
    pub suggestion: Option<MergeSuggestion>,
}

impl ConflictHunk {
    /// Conflict `id` at `start_line` between `ours` and `theirs`.
    #[must_use]
    pub fn new(id: impl Into<String>, start_line: usize, ours: impl Into<String>, theirs: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            start_line,
            ours: ours.into(),
            theirs: theirs.into(),
            ..Self::default()
        }
    }

    setters!(scope: String, suggestion: Option<MergeSuggestion>,);

    fn merged(&self) -> Option<&str> {
        match &self.suggestion {
            Some(MergeSuggestion::Ready { text, .. }) => Some(text),
            _ => None,
        }
    }

    /// The text `choice` makes (a hand edit keeps its own).
    #[must_use]
    pub fn text_for(&self, choice: ConflictChoice) -> String {
        match choice {
            ConflictChoice::Ours => self.ours.clone(),
            ConflictChoice::Theirs => self.theirs.clone(),
            ConflictChoice::Both => {
                let mut s = self.ours.clone();
                if !s.is_empty() && !s.ends_with('\n') {
                    s.push('\n');
                }
                s.push_str(&self.theirs);
                s
            }
            ConflictChoice::Merge => self.merged().unwrap_or_default().to_owned(),
            ConflictChoice::Manual => self.ours.clone(),
        }
    }
}

/// How a conflict was answered.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ConflictChoice {
    /// Our side.
    Ours,
    /// Their side.
    Theirs,
    /// Ours, then theirs.
    Both,
    /// The agent's merge.
    Merge,
    /// Edited by hand.
    Manual,
}

impl ConflictChoice {
    /// Its state in words.
    #[must_use]
    pub const fn words(self) -> &'static str {
        match self {
            Self::Ours => "Kept ours",
            Self::Theirs => "Kept theirs",
            Self::Both => "Kept both",
            Self::Merge => "Used the agent's merge",
            Self::Manual => "Edited by hand",
        }
    }
}

/// A conflict's answer: the choice and the text it makes.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct ConflictResolution {
    /// The choice.
    pub choice: ConflictChoice,
    /// The text.
    pub text: String,
}

impl ConflictResolution {
    /// `choice` making `text`.
    #[must_use]
    pub fn new(choice: ConflictChoice, text: impl Into<String>) -> Self {
        Self {
            choice,
            text: text.into(),
        }
    }
}

/// Answers by conflict id; a conflict not here needs a decision.
pub type ConflictResolutions = BTreeMap<String, ConflictResolution>;

/// What a merge conflict shows.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct MergeConflictProps {
    /// The file's path.
    pub path: String,
    /// Its conflicts in file order.
    pub conflicts: Vec<ConflictHunk>,
    /// Our side's name.
    pub ours_label: String,
    /// Their side's name.
    pub theirs_label: String,
    /// The file was marked resolved.
    pub completed: bool,
    /// Not loaded: a skeleton.
    pub loading: bool,
    /// Why the conflicts could not load and what to do.
    pub error: Option<String>,
    /// Read only.
    pub disabled: bool,
}

impl Default for MergeConflictProps {
    fn default() -> Self {
        Self {
            path: String::new(),
            conflicts: Vec::new(),
            ours_label: "HEAD".to_owned(),
            theirs_label: "incoming".to_owned(),
            completed: false,
            loading: false,
            error: None,
            disabled: false,
        }
    }
}

impl MergeConflictProps {
    setters!(
        path: String,
        conflicts: Vec<ConflictHunk>,
        ours_label: String,
        theirs_label: String,
        completed: bool,
        loading: bool,
        error: Option<String>,
        disabled: bool,
    );

    /// The conflicts of `path`.
    #[must_use]
    pub fn new(path: impl Into<String>, conflicts: Vec<ConflictHunk>) -> Self {
        Self {
            path: path.into(),
            conflicts,
            ..Self::default()
        }
    }
}

/// A merge conflict being built.
#[must_use]
pub struct MergeConflict {
    props: Value<MergeConflictProps>,
    resolutions: Bind<ConflictResolutions>,
    on_complete: Option<Callback<ConflictResolutions>>,
    on_retry: Option<Callback<()>>,
}

/// A merge conflict of `props` (a value, or a closure that reads the conflicts as merges arrive).
pub fn merge_conflict<M>(props: impl IntoValue<MergeConflictProps, M>) -> MergeConflict {
    MergeConflict {
        props: props.into_value(),
        resolutions: Bind::default(),
        on_complete: None,
        on_retry: None,
    }
}

impl MergeConflict {
    /// The answers are the caller's, both ways.
    pub fn resolutions(mut self, model: impl Into<Model<ConflictResolutions>>) -> Self {
        self.resolutions = self.resolutions.with_model(model);
        self
    }

    /// The answers at first.
    pub fn default_resolutions(mut self, r: ConflictResolutions) -> Self {
        self.resolutions = self.resolutions.with_default(r);
        self
    }

    /// Hears the answers change.
    pub fn on_resolutions_change(mut self, f: impl Into<Callback<ConflictResolutions>>) -> Self {
        self.resolutions = self.resolutions.on_change(f);
        self
    }

    /// Hears Mark resolved, with every answer.
    pub fn on_complete(mut self, f: impl Fn(ConflictResolutions) + 'static) -> Self {
        self.on_complete = Some(Callback::new(f));
        self
    }

    /// Shows Try again beside an error.
    pub fn on_retry(mut self, f: impl Fn() + 'static) -> Self {
        self.on_retry = Some(Callback::new(move |()| f()));
        self
    }
}

/// The element's state behind its conflicts. `Copy`.
#[derive(Clone, Copy)]
struct Merge {
    c: ChatcnHandle,
    data: Computed<MergeConflictProps>,
    answers: once::UseModel<ConflictResolutions>,
    /// The conflict the header's arrows are at.
    at: Signal<usize>,
    /// A conflict to focus: it focuses itself.
    want: Signal<Option<String>>,
    said: Signal<String>,
}

impl Merge {
    fn total(self) -> usize {
        self.data.with(|p| p.conflicts.len())
    }

    fn resolved(self) -> usize {
        let ids: Vec<String> = self.data.with(|p| p.conflicts.iter().map(|h| h.id.clone()).collect());
        self.answers
            .with(|a| ids.iter().filter(|id| a.contains_key(*id)).count())
            .unwrap_or(0)
    }

    fn answer(self, id: &str) -> Option<ConflictResolution> {
        self.answers.with(|a| a.get(id).cloned()).flatten()
    }

    fn set(self, id: &str, to: Option<ConflictResolution>) {
        let mut now = self.answers.get_untracked().unwrap_or_default();
        match to {
            Some(r) => now.insert(id.to_owned(), r),
            None => now.remove(id),
        };
        self.answers.set(now);
    }

    fn index_of(self, id: &str) -> usize {
        self.data
            .with(|p| p.conflicts.iter().position(|h| h.id == id))
            .map_or(0, |i| i.saturating_add(1))
    }

    fn choose(self, id: &str, choice: ConflictChoice) {
        let Some(text) = self
            .data
            .with_untracked(|p| p.conflicts.iter().find(|h| h.id == id).map(|h| h.text_for(choice)))
        else {
            return;
        };
        self.set(id, Some(ConflictResolution::new(choice, text)));
        let (n, total) = gui::untrack(move || (self.index_of(id), self.total()));
        self.said.set(format!("Conflict {n} of {total}: {}", choice.words()));
    }

    fn use_all(self) {
        let ready: Vec<(String, String)> = self.data.with_untracked(|p| {
            p.conflicts
                .iter()
                .filter_map(|h| h.merged().map(|t| (h.id.clone(), t.to_owned())))
                .collect()
        });
        let mut now = self.answers.get_untracked().unwrap_or_default();
        let mut n = 0_usize;
        for (id, text) in ready {
            if now.contains_key(&id) {
                continue;
            }
            now.insert(id, ConflictResolution::new(ConflictChoice::Merge, text));
            n = n.saturating_add(1);
        }
        self.answers.set(now);
        self.said.set(format!("Used {n} agent merges"));
    }

    /// Ready merges not yet used on an open conflict.
    fn ready(self) -> usize {
        let a = self.answers.get().unwrap_or_default();
        self.data.with(|p| {
            p.conflicts
                .iter()
                .filter(|h| h.merged().is_some() && !a.contains_key(&h.id))
                .count()
        })
    }

    fn walk(self, forward: bool) {
        let total = gui::untrack(move || self.total());
        if total == 0 {
            return;
        }
        let now = self.at.get_untracked().min(total.saturating_sub(1));
        let to = if forward {
            now.saturating_add(1).min(total.saturating_sub(1))
        } else {
            now.saturating_sub(1)
        };
        self.at.set(to);
        let id = self.data.with_untracked(|p| p.conflicts.get(to).map(|h| h.id.clone()));
        self.want.set(id);
    }
}

impl IntoElement for MergeConflict {
    fn into_element(self) -> Element {
        let Self {
            props,
            resolutions,
            on_complete,
            on_retry,
        } = self;
        once::component(move || {
            let c = use_chatcn();
            let data = Computed::new(move || crate::read(&props));
            let m = Merge {
                c,
                data,
                answers: once::use_model(resolutions),
                at: Signal::new(0),
                want: Signal::new(None),
                said: Signal::new(String::new()),
            };
            let complete = on_complete.clone();
            card(c, "merge-conflict")
                .child(announcer("merge-conflict-said", move || m.said.get()))
                .child(header(m))
                .child(
                    show(
                        move || data.with(|p| p.loading),
                        move || {
                            div()
                                .named("merge-conflict-skeleton")
                                .aria_label("Loading the conflicts")
                                .display(Display::Flex)
                                .flex_direction(FlexDirection::Column)
                                .gap(10.0)
                                .padding(16.0)
                                .child(bar(c, 180.0))
                                .child(
                                    div()
                                        .display(Display::Flex)
                                        .gap(12.0)
                                        .child(shadcn::skeleton().flex_grow(1.0).height(96.0))
                                        .child(shadcn::skeleton().flex_grow(1.0).height(96.0)),
                                )
                        },
                    )
                    .or_else(move || {
                        let retry = on_retry.clone();
                        show(
                            move || data.with(|p| p.error.is_some()),
                            move || {
                                let retry = retry.clone();
                                let has = retry.is_some();
                                div()
                                    .named("merge-conflict-error")
                                    .role(Role::Alert)
                                    .display(Display::Flex)
                                    .align_items(Align::Center)
                                    .gap(8.0)
                                    .padding(16.0)
                                    .text_size(13.0)
                                    .child(
                                        icon(Icon::CircleAlert)
                                            .size(14.0)
                                            .text_color(move || c.get().status.red.fg),
                                    )
                                    .child(
                                        text_bound(move || data.with(|p| p.error.clone().unwrap_or_default()))
                                            .flex_grow(1.0),
                                    )
                                    .child(show(
                                        move || has,
                                        move || {
                                            let retry = retry.clone();
                                            outline("merge-conflict-retry")
                                                .aria_label("Try again")
                                                .child(text("Try again"))
                                                .on_click(move |_| {
                                                    if let Some(f) = &retry {
                                                        let _ = f.call(());
                                                    }
                                                })
                                        },
                                    ))
                            },
                        )
                        .or_else(move || {
                            show(
                                move || data.with(|p| p.conflicts.is_empty()),
                                move || {
                                    text("No conflicts in this file")
                                        .named("merge-conflict-empty")
                                        .padding(20.0)
                                        .text_size(13.0)
                                        .text_color(move || c.get().fg_muted)
                                },
                            )
                            .or_else(move || {
                                div()
                                    .named("merge-conflict-list")
                                    .display(Display::Flex)
                                    .flex_direction(FlexDirection::Column)
                                    .child(each(
                                        move || data.with(|p| p.conflicts.clone()),
                                        |h: &ConflictHunk| h.id.clone(),
                                        move |row| once::component(move || conflict(m, row)).into_element(),
                                    ))
                            })
                        })
                    }),
                )
                .child(footer(m, complete))
        })
        .into_element()
    }
}

fn header(m: Merge) -> Div {
    let c = m.c;
    let data = m.data;
    let arrow = move |name: &'static str, glyph: Icon, label: &'static str, forward: bool| {
        shadcn::button(shadcn::ButtonVariant::Ghost, shadcn::ButtonSize::IconXs)
            .named(name)
            .into_div()
            .aria_label(label)
            .text_color(move || c.get().fg_muted)
            .on_click(move |_| m.walk(forward))
            .child(icon(glyph).size(14.0))
    };
    div()
        .named("merge-conflict-header")
        .display(Display::Flex)
        .align_items(Align::Center)
        .gap(8.0)
        .padding_left(14.0)
        .padding_right(8.0)
        .height(48.0)
        .border_bottom(1.0)
        .border_color(move || c.get().border)
        .child(
            icon(glyphs::git_merge())
                .size(14.0)
                .aria_hidden(true)
                .text_color(move || c.get().fg_subtle),
        )
        .child(
            path_text(c, move || data.with(|p| p.path.clone()), || false)
                .named("merge-conflict-path")
                .text_size(12.5)
                .flex_grow(1.0),
        )
        .child(show(
            move || m.total() > 0,
            move || {
                div()
                    .display(Display::Flex)
                    .align_items(Align::Center)
                    .gap(4.0)
                    .child(
                        text_bound(move || format!("{} of {} conflicts resolved", m.resolved(), m.total()))
                            .named("merge-conflict-count")
                            .text_size(12.0)
                            .tabular_nums(true)
                            .margin_right(6.0)
                            .text_color(move || c.get().fg_muted),
                    )
                    .child(arrow(
                        "merge-conflict-previous",
                        Icon::ChevronUp,
                        "Previous conflict",
                        false,
                    ))
                    .child(arrow("merge-conflict-next", Icon::ChevronDown, "Next conflict", true))
            },
        ))
        .child(show(
            move || m.ready() > 0 && !data.with(|p| p.disabled || p.completed),
            move || {
                outline("merge-conflict-use-all")
                    .aria_label(move || Some(format!("Use all {} agent merges", m.ready())))
                    .on_click(move |_| m.use_all())
                    .child(text_bound(move || format!("Use all {} merges", m.ready())))
            },
        ))
}

fn footer(m: Merge, on_complete: Option<Callback<ConflictResolutions>>) -> Div {
    let c = m.c;
    let data = m.data;
    let left = move || m.total().saturating_sub(m.resolved());
    let has = on_complete.is_some();
    div()
        .named("merge-conflict-footer")
        .display(Display::Flex)
        .align_items(Align::Center)
        .gap(12.0)
        .padding_x(14.0)
        .min_height(48.0)
        .border_top(1.0)
        .border_color(move || c.get().border)
        .text_size(12.5)
        .text_color(move || c.get().fg_muted)
        .child(
            text_bound(move || {
                if data.with(|p| p.completed) {
                    "Marked resolved.".to_owned()
                } else {
                    match left() {
                        0 => "Every conflict has an answer.".to_owned(),
                        1 => "Resolve 1 more conflict to finish this file.".to_owned(),
                        n => format!("Resolve {n} more conflicts to finish this file."),
                    }
                }
            })
            .named("merge-conflict-left")
            .flex_grow(1.0),
        )
        .child(show(
            move || has && m.total() > 0 && !data.with(|p| p.disabled),
            move || {
                let done = on_complete.clone();
                // One report per set of answers until the host answers (completed).
                let sent = once_per(move || (data.with(|p| p.completed), m.answers.get()));
                solid("merge-conflict-complete")
                    .aria_label(move || {
                        Some(
                            if data.with(|p| p.completed) {
                                "Resolved"
                            } else {
                                "Mark resolved"
                            }
                            .to_owned(),
                        )
                    })
                    .unavailable(move || left() > 0 || data.with(|p| p.completed) || sent.sent())
                    .on_click(move |_| {
                        if gui::untrack(left) > 0 || data.with_untracked(|p| p.completed) || !sent.take() {
                            return;
                        }
                        if let Some(f) = &done {
                            let _ = f.call(m.answers.get_untracked().unwrap_or_default());
                        }
                    })
                    .child(text_bound(move || {
                        if data.with(|p| p.completed) {
                            "Resolved"
                        } else {
                            "Mark resolved"
                        }
                        .to_owned()
                    }))
            },
        ))
}

/// `text`'s lines numbered from `start`, all unchanged.
fn plain(text: &str, start: usize) -> Vec<DiffLine> {
    text.lines()
        .enumerate()
        .map(|(i, l)| {
            let n = start.saturating_add(i);
            DiffLine::new(DiffKind::Context, l, Some(n), Some(n))
        })
        .collect()
}

/// A side of a conflict: its lines, those that differ from the other side kept as not context.
fn side(h: &ConflictHunk, ours: bool) -> Vec<DiffLine> {
    diff_lines(&h.ours, &h.theirs, h.start_line.max(1))
        .into_iter()
        .filter(|l| l.kind != if ours { DiffKind::Added } else { DiffKind::Removed })
        .map(|mut l| {
            if ours {
                l.new_line = None;
            } else {
                l.old_line = None;
            }
            l
        })
        .collect()
}

/// A bordered panel: its title row (with an action) over its body.
fn panel(c: ChatcnHandle, name: &'static str) -> Div {
    div()
        .named(name)
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .min_width(0.0)
        .border(1.0)
        .border_color(move || c.get().border)
        .radius(move || c.get().radius.lg)
        .overflow(Overflow::Hidden)
}

fn panel_title(c: ChatcnHandle) -> Div {
    div()
        .display(Display::Flex)
        .align_items(Align::Center)
        .gap(6.0)
        .padding_left(10.0)
        .padding_right(6.0)
        .height(38.0)
        .border_bottom(1.0)
        .border_color(move || c.get().border)
        .text_size(12.5)
}

fn code(c: ChatcnHandle, lines: impl Fn() -> Vec<DiffLine> + 'static, edge: Edge) -> Div {
    line_list(c, lines, edge)
        .padding_y(6.0)
        .font_family(move || c.mono())
        .text_size(12.0)
        .line_height(20.0)
}

/// One conflict: open with its sides, the agent's merge and the choices; or folded to its answer.
fn conflict(m: Merge, row: Row<ConflictHunk, String>) -> Div {
    let c = m.c;
    let key = Signal::new(row.key());
    let focus = FocusHandle::new();
    let wanted = move || key.with_untracked(|k| m.want.with(|w| w.as_deref() == Some(k.as_str())));
    let _w = gui::watch(wanted, move |hit, _| {
        if *hit {
            focus.focus();
            m.want.set(None);
        }
    });
    let answer = move || key.with_untracked(|k| m.answer(k));
    let n = move || key.with_untracked(|k| m.index_of(k));
    let title = move || format!("conflict {} of {}", n(), m.total());
    let editing = Signal::new(false);
    let draft = Signal::new(String::new());
    let live = move || !m.data.with(|p| p.disabled || p.completed);
    let choose = move |ch: ConflictChoice| key.with_untracked(|k| m.choose(k, ch));
    let choice_button = move |name: &'static str, words: &'static str, ch: ConflictChoice, filled: bool| {
        let b = if filled { outline(name) } else { ghost(name) };
        b.aria_label(move || Some(format!("{words} for {}", title())))
            .on_click(move |_| choose(ch))
            .child(text(words))
    };
    let side_panel = move |ours: bool| {
        let (name, word, ch, button) = if ours {
            ("merge-conflict-ours", "Ours", ConflictChoice::Ours, "Keep ours")
        } else {
            ("merge-conflict-theirs", "Theirs", ConflictChoice::Theirs, "Keep theirs")
        };
        panel(c, name)
            .flex_grow(1.0)
            .flex_basis(0.0)
            .child(
                panel_title(c)
                    .child(text(word).font_weight(500))
                    .child(
                        text_bound(move || {
                            m.data.with(|p| {
                                if ours {
                                    p.ours_label.clone()
                                } else {
                                    p.theirs_label.clone()
                                }
                            })
                        })
                        .font_family(move || c.mono())
                        .text_color(move || c.get().fg_subtle)
                        .truncate(true)
                        .nowrap(true)
                        .flex_grow(1.0)
                        .min_width(0.0),
                    )
                    .child(show(live, move || {
                        choice_button(
                            if ours {
                                "merge-conflict-keep-ours"
                            } else {
                                "merge-conflict-keep-theirs"
                            },
                            button,
                            ch,
                            true,
                        )
                    })),
            )
            .child(code(c, move || row.with_item(|h| side(h, ours)), Edge::Differs))
    };
    let suggestion = move || row.with_item(|h| h.suggestion.clone());
    let agent_panel = move || {
        panel(c, "merge-conflict-agent")
            .child(
                panel_title(c)
                    .child(
                        icon(Icon::Sparkles)
                            .size(13.0)
                            .aria_hidden(true)
                            .text_color(move || c.get().fg_subtle),
                    )
                    .child(text("Agent merge").font_weight(500).flex_grow(1.0))
                    .child(show(
                        move || live() && matches!(suggestion(), Some(MergeSuggestion::Ready { .. })),
                        move || choice_button("merge-conflict-use-merge", "Use merge", ConflictChoice::Merge, true),
                    )),
            )
            .child(
                show(
                    move || matches!(suggestion(), Some(MergeSuggestion::Loading)),
                    move || {
                        div()
                            .named("merge-conflict-merging")
                            .display(Display::Flex)
                            .flex_direction(FlexDirection::Column)
                            .gap(8.0)
                            .padding(12.0)
                            .child(
                                text("Merging")
                                    .text_size(12.5)
                                    .text_color(move || c.get().fg_muted)
                                    .shimmer(motion::shimmer()),
                            )
                            .child(bar(c, 260.0))
                            .child(bar(c, 200.0))
                    },
                )
                .or_else(move || {
                    show(
                        move || matches!(suggestion(), Some(MergeSuggestion::Failed { .. })),
                        move || {
                            div()
                                .named("merge-conflict-failed")
                                .display(Display::Flex)
                                .align_items(Align::Start)
                                .gap(8.0)
                                .padding(12.0)
                                .text_size(12.5)
                                .text_color(move || c.get().fg_muted)
                                .child(
                                    icon(Icon::CircleAlert)
                                        .size(14.0)
                                        .text_color(move || c.get().status.amber.fg),
                                )
                                .child(text_bound(move || match suggestion() {
                                    Some(MergeSuggestion::Failed { why }) => {
                                        format!("The agent could not merge: {why}")
                                    }
                                    _ => String::new(),
                                }))
                        },
                    )
                    .or_else(move || {
                        div()
                            .display(Display::Flex)
                            .flex_direction(FlexDirection::Column)
                            .child(code(
                                c,
                                move || row.with_item(|h| plain(h.merged().unwrap_or_default(), h.start_line.max(1))),
                                Edge::None,
                            ))
                            .child(
                                text_bound(move || match suggestion() {
                                    Some(MergeSuggestion::Ready { why, .. }) => why,
                                    _ => String::new(),
                                })
                                .named("merge-conflict-why")
                                .padding(12.0)
                                .border_top(1.0)
                                .border_color(move || c.get().border)
                                .text_size(12.5)
                                .line_height(20.0)
                                .text_color(move || c.get().fg_muted),
                            )
                    })
                }),
            )
    };
    let editor = move || {
        div()
            .named("merge-conflict-editor")
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .gap(8.0)
            .child(
                shadcn::textarea()
                    .model(draft)
                    .named("merge-conflict-field")
                    .map(move |t| {
                        t.aria_label("Merged text".to_owned())
                            .font_family(move || c.mono())
                            .text_size(12.0)
                    }),
            )
            .child(
                div()
                    .display(Display::Flex)
                    .gap(6.0)
                    .justify_content(Justify::End)
                    .child(
                        ghost("merge-conflict-cancel-edit")
                            .aria_label(move || Some(format!("Cancel editing {}", title())))
                            .on_click(move |_| editing.set(false))
                            .child(text("Cancel")),
                    )
                    .child(
                        solid("merge-conflict-save-edit")
                            .aria_label(move || Some(format!("Save the edit of {}", title())))
                            .on_click(move |_| {
                                let k = key.get_untracked();
                                m.set(
                                    &k,
                                    Some(ConflictResolution::new(ConflictChoice::Manual, draft.get_untracked())),
                                );
                                editing.set(false);
                                m.said.set(format!("{}: Edited by hand", gui::untrack(title)));
                            })
                            .child(text("Save")),
                    ),
            )
    };
    let start_edit = move || {
        let k = key.get_untracked();
        let text = m
            .answer_untracked(&k)
            .map(|a| a.text)
            .or_else(|| row.with_item(|h| h.merged().map(str::to_owned)))
            .unwrap_or_else(|| row.with_item(|h| h.text_for(ConflictChoice::Both)));
        draft.set(text);
        editing.set(true);
    };
    div()
        .named("merge-conflict-item")
        .role(Role::Region)
        .aria_label(move || {
            let t = title();
            let mut cap = t.chars();
            let t: String = cap
                .next()
                .map(|f| f.to_uppercase().chain(cap).collect())
                .unwrap_or_default();
            Some(t)
        })
        .track_focus(focus)
        .focusable()
        .tab_stop(false)
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(12.0)
        .padding(14.0)
        .border_bottom(1.0)
        .border_color(move || c.get().border)
        .child(
            div()
                .display(Display::Flex)
                .align_items(Align::Center)
                .gap(10.0)
                .child(
                    text_bound(move || format!("Conflict {} of {}", n(), m.total()))
                        .named("merge-conflict-title")
                        .role(Role::Heading)
                        .text_size(13.0)
                        .font_weight(600),
                )
                .child(
                    text_bound(move || {
                        row.with_item(|h| {
                            if h.scope.is_empty() {
                                format!("Line {}", h.start_line)
                            } else {
                                format!("Line {} in {}", h.start_line, h.scope)
                            }
                        })
                    })
                    .text_size(12.5)
                    .text_color(move || c.get().fg_subtle)
                    .flex_grow(1.0),
                )
                .child(
                    div()
                        .named("merge-conflict-state")
                        .display(Display::Flex)
                        .align_items(Align::Center)
                        .gap(5.0)
                        .text_size(12.0)
                        .font_weight(500)
                        .text_color(move || {
                            if answer().is_some() {
                                c.get().status.green.fg
                            } else {
                                c.get().status.amber.fg
                            }
                        })
                        .child(
                            show(move || answer().is_some(), || icon(Icon::CircleCheck).size(13.0))
                                .or_else(|| icon(Icon::CircleAlert).size(13.0)),
                        )
                        .child(text_bound(move || {
                            answer().map_or("Needs a decision", |a| a.choice.words()).to_owned()
                        })),
                ),
        )
        .child(show(move || editing.get(), editor).or_else(move || {
            show(
                move || answer().is_some(),
                move || {
                    div()
                        .named("merge-conflict-result")
                        .display(Display::Flex)
                        .flex_direction(FlexDirection::Column)
                        .gap(10.0)
                        .child(panel(c, "merge-conflict-result-code").child(code(
                            c,
                            move || {
                                let start = row.with_item(|h| h.start_line.max(1));
                                answer().map(|a| plain(&a.text, start)).unwrap_or_default()
                            },
                            Edge::None,
                        )))
                        .child(show(live, move || {
                            div()
                                .display(Display::Flex)
                                .gap(6.0)
                                .child(
                                    ghost("merge-conflict-change")
                                        .aria_label(move || Some(format!("Change the answer to {}", title())))
                                        .on_click(move |_| {
                                            key.with_untracked(|k| m.set(k, None));
                                            m.said.set(format!("{}: Needs a decision", gui::untrack(title)));
                                        })
                                        .child(text("Change")),
                                )
                                .child(
                                    ghost("merge-conflict-edit")
                                        .aria_label(move || Some(format!("Edit {}", title())))
                                        .on_click(move |_| start_edit())
                                        .child(icon(Icon::Pencil).size(13.0))
                                        .child(text("Edit")),
                                )
                        }))
                },
            )
            .or_else(move || {
                div()
                    .display(Display::Flex)
                    .flex_direction(FlexDirection::Column)
                    .gap(12.0)
                    .child(
                        div()
                            .display(Display::Flex)
                            .gap(12.0)
                            .align_items(Align::Stretch)
                            .child(side_panel(true))
                            .child(side_panel(false)),
                    )
                    .child(show(move || suggestion().is_some(), agent_panel))
                    .child(show(live, move || {
                        div()
                            .display(Display::Flex)
                            .gap(6.0)
                            .child(choice_button(
                                "merge-conflict-keep-both",
                                "Keep both",
                                ConflictChoice::Both,
                                false,
                            ))
                            .child(
                                ghost("merge-conflict-edit-by-hand")
                                    .aria_label(move || Some(format!("Edit {} by hand", title())))
                                    .on_click(move |_| start_edit())
                                    .child(icon(Icon::Pencil).size(13.0))
                                    .child(text("Edit by hand")),
                            )
                    }))
            })
        }))
}

impl Merge {
    fn answer_untracked(self, id: &str) -> Option<ConflictResolution> {
        gui::untrack(move || self.answer(id))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_choice_makes_its_text_and_sides_mark_what_differs() {
        let h = ConflictHunk::new("c1", 12, "a\nb\n", "a\nc\n").suggestion(Some(MergeSuggestion::Ready {
            text: "a\nbc\n".to_owned(),
            why: "both".to_owned(),
        }));
        assert_eq!(h.text_for(ConflictChoice::Ours), "a\nb\n");
        assert_eq!(h.text_for(ConflictChoice::Both), "a\nb\na\nc\n");
        assert_eq!(h.text_for(ConflictChoice::Merge), "a\nbc\n");
        let ours = side(&h, true);
        assert_eq!(
            ours.iter().map(|l| (l.kind, l.old_line)).collect::<Vec<_>>(),
            [(DiffKind::Context, Some(12)), (DiffKind::Removed, Some(13))]
        );
        let theirs = side(&h, false);
        assert_eq!(
            theirs.iter().map(|l| l.new_line).collect::<Vec<_>>(),
            [Some(12), Some(13)]
        );
    }
}
