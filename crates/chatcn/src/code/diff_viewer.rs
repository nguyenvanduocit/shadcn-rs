//! Diff viewer: one file's change for review, unified or split. Word-level highlights inside a changed pair,
//! unchanged runs folded behind "Show N unchanged lines" (they unfold when the full text is known), Accept and
//! Reject per hunk (a decided hunk folds to one line with Show and Undo), Accept all and Reject all in the
//! header, a streaming patch drawn as far as it has arrived, and a guard that holds a very large diff behind
//! Show anyway. Red and green by default, or a gray tone; the `+` and `-` glyphs and the start rule carry the
//! meaning either way, and a removed line is never struck through.
//!
//! The diff comes from [`DiffViewerProps::file`], else the first file of a unified `patch`, else `old_text` and
//! `new_text` diffed here. Each hunk is a labelled group ("Change 2 of 4, 3 added, 1 removed, accepted") and
//! the one tab stop: J/K or the arrows move between hunks, Home and End go to the ends, A and R decide and move
//! to the next pending hunk, U puts it back. A line is heard as "Added line 42: …". Decisions and the end of a
//! stream are announced once, politely. Moving, unfolding and switching views are instant; a decision's mark
//! swaps in with the 150 ms crossfade.

use std::collections::BTreeSet;
use std::rc::Rc;

use gui::component::{dynamic_view, each, once, show};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{
    Bind, Callback, Color, Computed, Div, Element, FocusHandle, Icon, Model, NamedKey, Role, Signal, Span, div, icon,
    span, text, text_bound, text_spans,
};

use shadcn::ShimmerExt;

use crate::agents::{DiffKind, DiffLine};
use crate::code::diff::{
    DiffFile, DiffGap, DiffHunk, HunkDecision, HunkDecisions, WordSegment, diff_gaps, diff_text, diff_words, gap_lines,
    pairs, parse_patch, split_rows,
};
use crate::code::glyphs;
use crate::code::parts::{
    FileStatus, announcer, card, copy_button, counts, ghost, is_letter, outline, path_text, pressed, solid,
};
use crate::hooks::use_copy;
use crate::motion;
use crate::theme::{ChatcnHandle, use_chatcn};

/// The layout.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum DiffView {
    /// Removed and added lines in one column.
    #[default]
    Unified,
    /// Removed on the left, added on the right, paired row by row.
    Split,
}

/// The hues.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum DiffTone {
    /// Red and green.
    #[default]
    Color,
    /// Grays and weight only.
    Mono,
}

/// The surface.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum DiffViewerVariant {
    /// A bordered card.
    #[default]
    Card,
    /// No surface: inside one you already have.
    Plain,
}

/// What a diff viewer shows.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct DiffViewerProps {
    /// A parsed file; wins over the other inputs.
    pub file: Option<DiffFile>,
    /// Unified diff text; its first file is shown.
    pub patch: Option<String>,
    /// The text before, diffed here with `new_text`.
    pub old_text: Option<String>,
    /// The text after.
    pub new_text: Option<String>,
    /// The path in the header (overrides the file's).
    pub path: Option<String>,
    /// The path before; a different one means a rename.
    pub old_path: Option<String>,
    /// The unified/split toggle. On by default.
    pub view_toggle: bool,
    /// Red and green, or grays.
    pub tone: DiffTone,
    /// Unchanged lines around each change when diffing two texts. 3 by default.
    pub context: usize,
    /// Word-level highlights. On by default.
    pub words: bool,
    /// The patch is still arriving.
    pub streaming: bool,
    /// Accept and Reject per hunk (also on once decisions are bound or heard).
    pub review: bool,
    /// Accept all and Reject all in the header. On by default.
    pub bulk_actions: bool,
    /// Above this many lines the diff waits behind Show anyway. 1000 by default.
    pub max_lines: usize,
    /// Wrap long lines in the unified view.
    pub wrap: bool,
    /// The file header. On by default.
    pub header: bool,
    /// Card or plain.
    pub variant: DiffViewerVariant,
}

impl Default for DiffViewerProps {
    fn default() -> Self {
        Self {
            file: None,
            patch: None,
            old_text: None,
            new_text: None,
            path: None,
            old_path: None,
            view_toggle: true,
            tone: DiffTone::Color,
            context: 3,
            words: true,
            streaming: false,
            review: false,
            bulk_actions: true,
            max_lines: 1000,
            wrap: false,
            header: true,
            variant: DiffViewerVariant::Card,
        }
    }
}

impl DiffViewerProps {
    setters!(
        file: Option<DiffFile>,
        patch: Option<String>,
        old_text: Option<String>,
        new_text: Option<String>,
        path: Option<String>,
        old_path: Option<String>,
        view_toggle: bool,
        tone: DiffTone,
        context: usize,
        words: bool,
        streaming: bool,
        review: bool,
        bulk_actions: bool,
        max_lines: usize,
        wrap: bool,
        header: bool,
        variant: DiffViewerVariant,
    );

    /// A viewer of `file`.
    #[must_use]
    pub fn of(file: DiffFile) -> Self {
        Self {
            file: Some(file),
            ..Self::default()
        }
    }

    /// A viewer of the first file of a unified diff.
    #[must_use]
    pub fn of_patch(patch: impl Into<String>) -> Self {
        Self {
            patch: Some(patch.into()),
            ..Self::default()
        }
    }

    /// A viewer of two texts of `path`.
    #[must_use]
    pub fn of_texts(path: impl Into<String>, old: impl Into<String>, new: impl Into<String>) -> Self {
        Self {
            path: Some(path.into()),
            old_text: Some(old.into()),
            new_text: Some(new.into()),
            ..Self::default()
        }
    }

    /// The file shown: [`Self::file`], else the patch's first, else the two texts diffed; the path overrides.
    #[must_use]
    pub fn shown_file(&self) -> DiffFile {
        // A file given whole keeps its own hunk ids; one made here takes them from the path it ends with.
        let made = self.file.is_none();
        let mut f = if let Some(f) = &self.file {
            f.clone()
        } else if let Some(p) = &self.patch {
            parse_patch(p, self.streaming).into_iter().next().unwrap_or_default()
        } else if self.old_text.is_some() || self.new_text.is_some() {
            diff_text(
                self.old_text.as_deref().unwrap_or_default(),
                self.new_text.as_deref().unwrap_or_default(),
                "",
                self.context,
            )
        } else {
            DiffFile::default()
        };
        if let Some(p) = &self.path {
            f.path = p.clone();
        }
        if let Some(old) = &self.old_path
            && Some(old) != self.path.as_ref()
        {
            f.old_path = Some(old.clone());
            if f.status == FileStatus::Modified {
                f.status = FileStatus::Renamed;
            }
        }
        if made {
            f.rekey();
        }
        f
    }
}

/// Hears a hunk's id and its decision (`None`: pending again).
type DecisionHeard = Callback<(String, Option<HunkDecision>)>;

/// A diff viewer being built.
#[must_use]
pub struct DiffViewer {
    props: Value<DiffViewerProps>,
    view: Bind<DiffView>,
    decisions: Bind<HunkDecisions>,
    bound: bool,
    on_decision_change: Option<DecisionHeard>,
    on_decide_all: Option<Callback<Option<HunkDecision>>>,
    actions: Option<Rc<dyn Fn() -> Element>>,
}

/// A diff viewer showing `props` (a value, or a closure that reads a stream); its view and decisions are its own
/// until bound.
pub fn diff_viewer<M>(props: impl IntoValue<DiffViewerProps, M>) -> DiffViewer {
    DiffViewer {
        props: props.into_value(),
        view: Bind::default_value(DiffView::Unified),
        decisions: Bind::default_value(HunkDecisions::new()),
        bound: false,
        on_decision_change: None,
        on_decide_all: None,
        actions: None,
    }
}

impl DiffViewer {
    /// The view is the caller's, both ways.
    pub fn view(mut self, model: impl Into<Model<DiffView>>) -> Self {
        self.view = self.view.with_model(model);
        self
    }

    /// The view at first, kept by the viewer.
    pub fn default_view(mut self, view: DiffView) -> Self {
        self.view = self.view.with_default(view);
        self
    }

    /// Hears every change of view.
    pub fn on_view_change(mut self, f: impl Into<Callback<DiffView>>) -> Self {
        self.view = self.view.on_change(f);
        self
    }

    /// The decisions are the caller's, both ways; review turns on.
    pub fn decisions_model(mut self, model: impl Into<Model<HunkDecisions>>) -> Self {
        self.decisions = self.decisions.with_model(model);
        self.bound = true;
        self
    }

    /// The decisions are the caller's (a value or a closure): the viewer shows them and reports changes through
    /// [`Self::on_decisions_change`] and [`Self::on_decision_change`]; review turns on.
    pub fn decisions<M>(mut self, value: impl IntoValue<HunkDecisions, M>) -> Self {
        self.decisions = self.decisions.with_value(value);
        self.bound = true;
        self
    }

    /// Hears every change of the decisions, whole.
    pub fn on_decisions_change(mut self, f: impl Into<Callback<HunkDecisions>>) -> Self {
        self.decisions = self.decisions.on_change(f);
        self.bound = true;
        self
    }

    /// The decisions at first, kept by the viewer; review turns on.
    pub fn default_decisions(mut self, decisions: HunkDecisions) -> Self {
        self.decisions = self.decisions.with_default(decisions);
        self.bound = true;
        self
    }

    /// Hears a hunk decided, or put back to pending (`None`); review turns on.
    pub fn on_decision_change(mut self, f: impl Fn(String, Option<HunkDecision>) + 'static) -> Self {
        self.on_decision_change = Some(Callback::new(move |(id, d)| f(id, d)));
        self.bound = true;
        self
    }

    /// Hears Accept all or Reject all (and `None` for an undo of all).
    pub fn on_decide_all(mut self, f: impl Fn(Option<HunkDecision>) + 'static) -> Self {
        self.on_decide_all = Some(Callback::new(f));
        self
    }

    /// Extra controls at the end of the header.
    pub fn actions<E: IntoElement>(mut self, f: impl Fn() -> E + 'static) -> Self {
        self.actions = Some(Rc::new(move || f().into_element()));
        self
    }
}

/// The viewer's state behind its hunks. `Copy`.
#[derive(Clone, Copy)]
struct Viewer {
    c: ChatcnHandle,
    data: Computed<DiffViewerProps>,
    file: Computed<DiffFile>,
    view: once::UseModel<DiffView>,
    decisions: once::UseModel<HunkDecisions>,
    review: Computed<bool>,
    hear: Signal<Option<DecisionHeard>>,
    /// The hunk holding the tab stop.
    active: Signal<Option<String>>,
    /// A hunk to focus: it focuses itself.
    want: Signal<Option<String>>,
    /// Gaps unfolded, by their first new line.
    unfolded: Signal<BTreeSet<usize>>,
    /// Decided hunks shown in full again.
    reopened: Signal<BTreeSet<String>>,
    /// What the live region says.
    said: Signal<String>,
}

impl Viewer {
    fn ids(self) -> Vec<String> {
        self.file
            .with_untracked(|f| f.hunks.iter().map(|h| h.id.clone()).collect())
    }

    fn decision(self, id: &str) -> Option<HunkDecision> {
        self.decisions.get().and_then(|d| d.get(id).copied())
    }

    fn decide(self, id: &str, d: Option<HunkDecision>) {
        let mut all = self.decisions.get_untracked().unwrap_or_default();
        let before = all.get(id).copied();
        match d {
            Some(d) => {
                all.insert(id.to_owned(), d);
            }
            None => {
                all.remove(id);
            }
        }
        if before == d {
            return;
        }
        self.reopened.update(|r| {
            r.remove(id);
        });
        self.decisions.set(all);
        let n = self
            .ids()
            .iter()
            .position(|i| i == id)
            .map_or(0, |p| p.saturating_add(1));
        self.said.set(match d {
            Some(d) => format!("Change {n} {}", d.word()),
            None => format!("Change {n} back to pending"),
        });
        if let Some(f) = self.hear.get_untracked() {
            let _ = f.call((id.to_owned(), d));
        }
    }

    /// Move to the hunk `key` names from `id`: next, previous, first, last, or the next pending one.
    fn go(self, id: &str, key: Go) {
        let ids = self.ids();
        let Some(at) = ids.iter().position(|i| i == id) else {
            return;
        };
        let last = ids.len().saturating_sub(1);
        let to = match key {
            Go::Next => Some(at.saturating_add(1).min(last)),
            Go::Prev => Some(at.saturating_sub(1)),
            Go::First => Some(0),
            Go::Last => Some(last),
            Go::Pending => {
                let d = self.decisions.get_untracked().unwrap_or_default();
                let pending = |i: &usize| ids.get(*i).is_some_and(|h| !d.contains_key(h));
                (at.saturating_add(1)..ids.len())
                    .find(pending)
                    .or_else(|| (0..at).find(pending))
            }
        };
        if let Some(next) = to.and_then(|t| ids.get(t)) {
            self.active.set(Some(next.clone()));
            self.want.set(Some(next.clone()));
        }
    }

    /// The hunk holding the tab stop: the active one if listed, else the first.
    fn tab_stop(self) -> Option<String> {
        let ids = self
            .file
            .with(|f| f.hunks.iter().map(|h| h.id.clone()).collect::<Vec<_>>());
        self.active
            .get()
            .filter(|a| ids.contains(a))
            .or_else(|| ids.first().cloned())
    }

    fn tone(self) -> DiffTone {
        self.data.with(|p| p.tone)
    }

    /// The fill of a line of `kind`.
    fn fill(self, kind: DiffKind) -> Option<Color> {
        let t = self.c.get();
        let mono = self.tone() == DiffTone::Mono;
        match kind {
            DiffKind::Context => None,
            DiffKind::Added if mono => Some(t.fill_active),
            DiffKind::Removed if mono => Some(t.fill),
            DiffKind::Added => Some(t.status.green.bg),
            DiffKind::Removed => Some(t.status.red.bg),
        }
    }

    /// The ink of a line's sign and start rule.
    fn ink(self, kind: DiffKind) -> Color {
        let t = self.c.get();
        let mono = self.tone() == DiffTone::Mono;
        match kind {
            DiffKind::Context => t.fg_subtle,
            DiffKind::Added if mono => t.fg,
            DiffKind::Removed if mono => t.fg_muted,
            DiffKind::Added => t.status.green.fg,
            DiffKind::Removed => t.status.red.fg,
        }
    }

    /// The fill behind a changed word.
    fn word_fill(self, kind: DiffKind) -> Color {
        let t = self.c.get();
        if self.tone() == DiffTone::Mono {
            return t.fg.opacity(0.16);
        }
        match kind {
            DiffKind::Removed => t.status.red.fg.opacity(0.3),
            _ => t.status.green.fg.opacity(0.3),
        }
    }
}

/// What the body shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Body {
    Binary,
    Waiting,
    Empty,
    Large,
    Hunks,
}

#[derive(Clone, Copy)]
enum Go {
    Next,
    Prev,
    First,
    Last,
    Pending,
}

impl IntoElement for DiffViewer {
    fn into_element(self) -> Element {
        let Self {
            props,
            view,
            decisions,
            bound,
            on_decision_change,
            on_decide_all,
            actions,
        } = self;
        once::component(move || {
            let c = use_chatcn();
            let data = Computed::new(move || crate::read(&props));
            let file = Computed::new(move || data.with(DiffViewerProps::shown_file));
            let review = Computed::new(move || bound || data.with(|p| p.review));
            let v = Viewer {
                c,
                data,
                file,
                view: once::use_model(view),
                decisions: once::use_model(decisions),
                review,
                hear: Signal::new(on_decision_change),
                active: Signal::new(None),
                want: Signal::new(None),
                unfolded: Signal::new(BTreeSet::new()),
                reopened: Signal::new(BTreeSet::new()),
                said: Signal::new(String::new()),
            };
            // The end of a stream is said once.
            let streaming = move || data.with(|p| p.streaming);
            let _end = gui::watch(streaming, move |on, was| {
                if *was && !*on {
                    let (add, del) = file.with_untracked(DiffFile::stats);
                    v.said.set(format!("Diff complete, {add} added, {del} removed"));
                }
            });
            // Review state belongs to one file: another file (its path or its old path) starts with none, even when
            // its hunks look the same as the last one's.
            let _file = gui::watch(
                move || file.with(|f| (f.path.clone(), f.old_path.clone())),
                move |_, _| {
                    if v.decisions.get_untracked().is_some_and(|d| !d.is_empty()) {
                        v.decisions.set(HunkDecisions::new());
                    }
                    v.reopened.set(BTreeSet::new());
                    v.unfolded.set(BTreeSet::new());
                    v.active.set(None);
                    v.want.set(None);
                },
            );
            // A decision lives as long as its hunk: ids that left the file are dropped, decisions and reopened
            // marks alike (an id is the hunk's content, so a changed hunk is pending again).
            let _prune = gui::watch(
                move || file.with(|f| f.hunks.iter().map(|h| h.id.clone()).collect::<BTreeSet<_>>()),
                move |ids, _| {
                    if let Some(d) = v.decisions.get_untracked()
                        && d.keys().any(|k| !ids.contains(k))
                    {
                        v.decisions
                            .set(d.into_iter().filter(|(k, _)| ids.contains(k)).collect());
                    }
                    if v.reopened.with_untracked(|r| r.iter().any(|k| !ids.contains(k))) {
                        v.reopened.update(|r| r.retain(|k| ids.contains(k)));
                    }
                },
            );
            // Unfolded gaps are kept by their first line: one no longer there is forgotten.
            let _gaps = gui::watch(
                move || file.with(|f| diff_gaps(f).iter().map(|g| g.new_start).collect::<BTreeSet<_>>()),
                move |starts, _| {
                    if v.unfolded.with_untracked(|u| !u.is_subset(starts)) {
                        v.unfolded.update(|u| u.retain(|s| starts.contains(s)));
                    }
                },
            );
            let anyway = Signal::new(false);
            let total = Computed::new(move || file.with(|f| f.hunks.iter().map(|h| h.lines.len()).sum::<usize>()));
            let large = move || !anyway.get() && total.get() > data.with(|p| p.max_lines);
            let is_card = move || data.with(|p| p.variant) == DiffViewerVariant::Card;
            card(c, "diff-viewer")
                .border(move || if is_card() { 1.0 } else { 0.0 })
                .background(move || is_card().then(|| c.get().card))
                .radius(move || if is_card() { c.get().radius.xl } else { 0.0 })
                .child(announcer("diff-viewer-status", move || v.said.get()))
                .child(show(
                    move || data.with(|p| p.header),
                    move || header(v, on_decide_all.clone(), actions.clone()),
                ))
                .child(
                    // One kind of body at a time, remounted only when the kind changes.
                    dynamic_view(
                        move || {
                            if file.with(|f| f.binary) {
                                Body::Binary
                            } else if file.with(|f| f.hunks.is_empty()) {
                                if streaming() { Body::Waiting } else { Body::Empty }
                            } else if large() {
                                Body::Large
                            } else {
                                Body::Hunks
                            }
                        },
                        move |kind| match kind {
                            Body::Binary => note(c, "diff-viewer-binary", "Binary file not shown").into_element(),
                            Body::Empty => note(c, "diff-viewer-empty", "No changes").into_element(),
                            Body::Waiting => div()
                                .named("diff-viewer-waiting")
                                .padding(16.0)
                                .child(
                                    text("Waiting for changes…")
                                        .text_size(13.0)
                                        .text_color(move || c.get().fg_muted)
                                        .shimmer(motion::shimmer()),
                                )
                                .into_element(),
                            Body::Large => div()
                                .named("diff-viewer-large")
                                .display(Display::Flex)
                                .align_items(Align::Center)
                                .gap(12.0)
                                .padding(16.0)
                                .child(
                                    text_bound(move || format!("Large diff: {} lines are hidden.", total.get()))
                                        .text_size(13.0)
                                        .text_color(move || c.get().fg_muted),
                                )
                                .child(
                                    outline("diff-viewer-show-anyway")
                                        .child("Show anyway")
                                        .on_click(move |_| anyway.set(true)),
                                )
                                .into_element(),
                            Body::Hunks => body(v).into_element(),
                        },
                    ),
                )
        })
        .into_element()
    }
}

/// A one-line note in place of the body.
fn note(c: ChatcnHandle, name: &'static str, words: &'static str) -> Div {
    div()
        .named(name)
        .padding(16.0)
        .child(text(words).text_size(13.0).text_color(move || c.get().fg_muted))
}

/// The header: the path and copy, the counts, the bulk actions and the view toggle.
fn header(
    v: Viewer,
    on_decide_all: Option<Callback<Option<HunkDecision>>>,
    actions: Option<Rc<dyn Fn() -> Element>>,
) -> Div {
    let c = v.c;
    let copier = use_copy();
    let file = v.file;
    let bulk = move || v.review.get() && v.data.with(|p| p.bulk_actions) && file.with(|f| !f.hunks.is_empty());
    let all = move |d: Option<HunkDecision>| {
        let ids = v.ids();
        let mut next = v.decisions.get_untracked().unwrap_or_default();
        for id in &ids {
            match d {
                Some(d) => {
                    next.insert(id.clone(), d);
                }
                None => {
                    next.remove(id);
                }
            }
        }
        v.decisions.set(next);
        v.said.set(match d {
            Some(d) => format!("All changes {}", d.word()),
            None => "All changes back to pending".to_owned(),
        });
        if let Some(f) = &on_decide_all {
            let _ = f.call(d);
        }
    };
    let all2 = all.clone();
    let view_button = move |name: &'static str, which: DiffView, glyph: gui::Icon, label: &'static str| {
        let on = move || v.view.get() == Some(which);
        shadcn::button(shadcn::ButtonVariant::Ghost, shadcn::ButtonSize::IconXs)
            .named(name)
            .into_div()
            .aria_label(label)
            .aria_pressed(move || pressed(on()))
            .background(move || on().then(|| c.get().fill_active))
            .text_color(move || if on() { c.get().fg } else { c.get().fg_subtle })
            .on_click(move |_| v.view.set(which))
            .child(icon(glyph).size(14.0))
    };
    div()
        .named("diff-viewer-header")
        .display(Display::Flex)
        .align_items(Align::Center)
        .gap(8.0)
        .min_height(44.0)
        .padding_x(14.0)
        .border_bottom(1.0)
        .border_color(move || c.get().border)
        .child(
            path_text(
                c,
                move || file.with(|f| f.path.clone()),
                move || file.with(|f| f.status == FileStatus::Deleted),
            )
            .named("diff-viewer-path")
            .text_size(13.0)
            .min_width(0.0),
        )
        .child(show(
            move || file.with(|f| f.old_path.is_some()),
            move || {
                text_bound(move || format!("from {}", file.with(|f| f.old_path.clone().unwrap_or_default())))
                    .named("diff-viewer-old-path")
                    .font_family(move || c.mono())
                    .text_size(12.0)
                    .nowrap(true)
                    .truncate(true)
                    .min_width(0.0)
                    .text_color(move || c.get().fg_subtle)
            },
        ))
        .child(copy_button(
            c,
            "diff-viewer-copy-path",
            copier,
            || "Copy path".to_owned(),
            move || file.with_untracked(|f| f.path.clone()),
        ))
        .child(div().flex_grow(1.0))
        .child(counts(c, move || file.with(DiffFile::stats)).named("diff-viewer-counts"))
        .child(show(bulk, move || {
            let (reject, accept) = (all.clone(), all2.clone());
            div()
                .display(Display::Flex)
                .gap(4.0)
                .child(
                    ghost("diff-viewer-reject-all")
                        .child("Reject all")
                        .on_click(move |_| reject(Some(HunkDecision::Rejected))),
                )
                .child(
                    solid("diff-viewer-accept-all")
                        .child("Accept all")
                        .on_click(move |_| accept(Some(HunkDecision::Accepted))),
                )
        }))
        .child(show(
            move || v.data.with(|p| p.view_toggle),
            move || {
                div()
                    .named("diff-viewer-views")
                    .role(Role::Group)
                    .aria_label("Layout")
                    .display(Display::Flex)
                    .gap(2.0)
                    .child(view_button(
                        "diff-viewer-unified",
                        DiffView::Unified,
                        glyphs::rows(),
                        "Unified",
                    ))
                    .child(view_button(
                        "diff-viewer-split",
                        DiffView::Split,
                        glyphs::columns(),
                        "Split",
                    ))
            },
        ))
        .children(actions.map(|f| f()))
}

/// The hunks with the folded runs between them.
fn body(v: Viewer) -> Div {
    let file = v.file;
    let tail = move || {
        let n = file.with(|f| f.hunks.len());
        file.with(diff_gaps).into_iter().find(|g| g.before == n)
    };
    div()
        .named("diff-viewer-body")
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .font_family(move || v.c.mono())
        .text_size(12.0)
        .line_height(LineHeight::Px(20.0))
        .child(each(
            move || file.with(|f| f.hunks.iter().map(|h| h.id.clone()).collect::<Vec<_>>()),
            Clone::clone,
            move |row| {
                let id = row.key();
                once::component(move || hunk_view(v, id)).into_element()
            },
        ))
        .child(dynamic_view(tail, move |g| match g {
            Some(g) => gap_view(v, *g).into_element(),
            None => div().into_element(),
        }))
}

/// A folded run: "Show N unchanged lines" (unfolding when the text is known), or the lines once unfolded.
fn gap_view(v: Viewer, gap: DiffGap) -> Div {
    let c = v.c;
    let file = v.file;
    let open = move || v.unfolded.with(|u| u.contains(&gap.new_start));
    let can = move || file.with(|f| f.new_text.is_some());
    div().named("diff-viewer-gap").child(
        show(
            move || open() && can(),
            move || {
                let lines = Computed::new(move || file.with(|f| gap_lines(f, &gap)));
                each(
                    move || (0..lines.with(Vec::len)).collect::<Vec<usize>>(),
                    |i| *i,
                    move |row| {
                        let at = row.key();
                        let line = Computed::new(move || lines.with(|l| l.get(at).cloned().unwrap_or_default()));
                        unified_line(v, line, Computed::new(|| None))
                    },
                )
            },
        )
        .or_else(move || {
            let i = Interaction::new();
            div()
                .named("diff-viewer-unfold")
                .interaction(i)
                .role(Role::Button)
                .focusable()
                .unavailable(move || !can())
                .display(Display::Flex)
                .align_items(Align::Center)
                .gap(8.0)
                .height(32.0)
                .padding_x(14.0)
                .border_top(1.0)
                .border_bottom(1.0)
                .border_color(move || c.get().border)
                .background(move || i.hovered().then(|| c.get().fill))
                .cursor(Cursor::Pointer)
                .text_size(12.0)
                .font_weight(500)
                .text_color(move || c.get().fg_muted)
                .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
                .on_click(move |_| {
                    if can() {
                        v.unfolded.update(|u| {
                            u.insert(gap.new_start);
                        });
                    }
                })
                .child(icon(glyphs::unfold()).size(12.0))
                .child(text(if gap.count == 1 {
                    "Show 1 unchanged line".to_owned()
                } else {
                    format!("Show {} unchanged lines", gap.count)
                }))
        }),
    )
}

/// One hunk: the gap before it, its header with the review actions, its lines (or one folded line once
/// decided).
fn hunk_view(v: Viewer, id: String) -> Div {
    let c = v.c;
    let key = Signal::new(id);
    let hunk = Computed::new(move || {
        key.with_untracked(|k| {
            v.file
                .with(|f| f.hunks.iter().find(|h| &h.id == k).cloned().unwrap_or_default())
        })
    });
    let index = Computed::new(move || {
        key.with_untracked(|k| v.file.with(|f| f.hunks.iter().position(|h| &h.id == k).unwrap_or(0)))
    });
    let decision = move || key.with_untracked(|k| v.decision(k));
    let folded = move || decision().is_some() && !key.with_untracked(|k| v.reopened.with(|r| r.contains(k)));
    let complete = move || hunk.with(|h| h.complete);
    let can_review = move || v.review.get() && complete();
    let focus = FocusHandle::new();
    let wanted = move || key.with_untracked(|k| v.want.with(|w| w.as_deref() == Some(k.as_str())));
    let _w = gui::watch(wanted, move |hit, _| {
        if *hit {
            focus.focus();
            v.want.set(None);
        }
    });
    let gap = move || {
        let at = index.get();
        v.file.with(diff_gaps).into_iter().find(|g| g.before == at)
    };
    let decide = move |d: Option<HunkDecision>| key.with_untracked(|k| v.decide(k, d));
    let words = Computed::new(move || {
        if !(v.data.with(|p| p.words) && complete()) {
            return Vec::new();
        }
        hunk.with(|h| segments(&h.lines))
    });
    let i = Interaction::new();
    div()
        .named("diff-viewer-hunk-wrap")
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .child(dynamic_view(gap, move |g| match g {
            Some(g) => gap_view(v, *g).into_element(),
            None => div().into_element(),
        }))
        .child(
            div()
                .named("diff-viewer-hunk")
                .role(Role::Group)
                .interaction(i)
                .track_focus(focus)
                .focusable()
                .tab_stop(move || key.with_untracked(|k| v.tab_stop().as_deref() == Some(k.as_str())))
                .aria_label(move || {
                    let n = v.file.with(|f| f.hunks.len());
                    let (add, del) = hunk.with(DiffHunk::stats);
                    let state = match decision() {
                        Some(d) => d.word(),
                        None if !complete() => "being written",
                        None => "pending",
                    };
                    Some(format!(
                        "Change {} of {n}, {add} added, {del} removed, {state}",
                        index.get().saturating_add(1)
                    ))
                })
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
                .on_click(move |_| key.with_untracked(|k| v.active.set(Some(k.clone()))))
                .on_key_down(move |ev| {
                    let k = key.get_untracked();
                    let go = if ev.is(NamedKey::ArrowDown) || is_letter(ev, "j") {
                        Go::Next
                    } else if ev.is(NamedKey::ArrowUp) || is_letter(ev, "k") {
                        Go::Prev
                    } else if ev.is(NamedKey::Home) {
                        Go::First
                    } else if ev.is(NamedKey::End) {
                        Go::Last
                    } else if can_review() && is_letter(ev, "a") {
                        v.decide(&k, Some(HunkDecision::Accepted));
                        Go::Pending
                    } else if can_review() && is_letter(ev, "r") {
                        v.decide(&k, Some(HunkDecision::Rejected));
                        Go::Pending
                    } else if can_review() && is_letter(ev, "u") {
                        v.decide(&k, None);
                        return true;
                    } else {
                        return false;
                    };
                    v.go(&k, go);
                    true
                })
                .child(hunk_header(v, hunk, decision, folded, can_review, decide, key))
                .child(show(
                    move || !folded(),
                    move || {
                        dynamic_view(
                            move || v.view.get().unwrap_or_default(),
                            move |view| match view {
                                DiffView::Unified => unified(v, hunk, words).into_element(),
                                DiffView::Split => split(v, hunk, words).into_element(),
                            },
                        )
                    },
                )),
        )
}

/// The word segments of each line of a hunk, for lines in a changed pair.
fn segments(lines: &[DiffLine]) -> Vec<Option<Vec<WordSegment>>> {
    pairs(lines)
        .into_iter()
        .enumerate()
        .map(|(i, p)| {
            let line = lines.get(i)?;
            let other = lines.get(p?)?;
            Some(match line.kind {
                DiffKind::Removed => diff_words(&line.text, &other.text).0,
                _ => diff_words(&other.text, &line.text).1,
            })
        })
        .collect()
}

/// A hunk's header: its range and, while reviewing, Reject and Accept; once decided, the mark, Show and Undo.
fn hunk_header(
    v: Viewer,
    hunk: Computed<DiffHunk>,
    decision: impl Fn() -> Option<HunkDecision> + Copy + 'static,
    folded: impl Fn() -> bool + Copy + 'static,
    can_review: impl Fn() -> bool + Copy + 'static,
    decide: impl Fn(Option<HunkDecision>) + Copy + 'static,
    key: Signal<String>,
) -> Div {
    let c = v.c;
    div()
        .named("diff-viewer-hunk-header")
        .display(Display::Flex)
        .align_items(Align::Center)
        .gap(8.0)
        .min_height(36.0)
        .padding_x(14.0)
        .background(move || c.get().bg_subtle)
        .border_bottom(1.0)
        .border_color(move || c.get().border)
        .text_size(12.0)
        .child(dynamic_view(decision, move |d| match d {
            Some(d) => {
                let accepted = *d == HunkDecision::Accepted;
                icon(if accepted { Icon::Check } else { Icon::X })
                    .named("diff-viewer-mark")
                    .size(14.0)
                    .text_color(move || {
                        if accepted {
                            c.get().status.green.fg
                        } else {
                            c.get().status.red.fg
                        }
                    })
                    .animation(motion::swap_in(0.9))
                    .into_element()
            }
            None => div().into_element(),
        }))
        .child(
            text_bound(move || {
                let range = hunk.with(DiffHunk::label);
                match decision() {
                    Some(d) => {
                        let (add, del) = hunk.with(DiffHunk::stats);
                        let word = if d == HunkDecision::Accepted {
                            "Accepted"
                        } else {
                            "Rejected"
                        };
                        format!("{word} · {range} · +{add} \u{2212}{del}")
                    }
                    None => range,
                }
            })
            .named("diff-viewer-hunk-label")
            .text_color(move || c.get().fg_muted),
        )
        .child(show(
            move || !hunk.with(|h| h.complete),
            move || {
                text("Writing")
                    .named("diff-viewer-writing")
                    .text_color(move || c.get().fg_muted)
                    .shimmer(motion::shimmer())
            },
        ))
        .child(div().flex_grow(1.0))
        .child(
            show(
                move || decision().is_some(),
                move || {
                    div()
                        .display(Display::Flex)
                        .gap(4.0)
                        .child(
                            ghost("diff-viewer-show")
                                .child(text_bound(move || if folded() { "Show" } else { "Hide" }.to_owned()))
                                .on_click(move |_| {
                                    let k = key.get_untracked();
                                    v.reopened.update(|r| {
                                        if !r.remove(&k) {
                                            r.insert(k);
                                        }
                                    });
                                }),
                        )
                        .child(
                            ghost("diff-viewer-undo")
                                .child(icon(crate::code::glyphs::undo()).size(12.0))
                                .child("Undo")
                                .on_click(move |_| decide(None)),
                        )
                },
            )
            .or_else(move || {
                show(can_review, move || {
                    div()
                        .display(Display::Flex)
                        .gap(4.0)
                        .child(
                            ghost("diff-viewer-reject")
                                .child(icon(Icon::X).size(12.0))
                                .child("Reject")
                                .on_click(move |_| decide(Some(HunkDecision::Rejected))),
                        )
                        .child(
                            outline("diff-viewer-accept")
                                .child(icon(Icon::Check).size(12.0))
                                .child("Accept")
                                .on_click(move |_| decide(Some(HunkDecision::Accepted))),
                        )
                })
            }),
        )
}

/// The hunk's lines in one column.
fn unified(v: Viewer, hunk: Computed<DiffHunk>, words: Computed<Vec<Option<Vec<WordSegment>>>>) -> Div {
    div()
        .named("diff-viewer-lines")
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .padding_y(4.0)
        .child(each(
            move || (0..hunk.with(|h| h.lines.len())).collect::<Vec<usize>>(),
            |i| *i,
            move |row| {
                let at = row.key();
                let line = Computed::new(move || hunk.with(|h| h.lines.get(at).cloned().unwrap_or_default()));
                let segs = Computed::new(move || words.with(|w| w.get(at).cloned().flatten()));
                unified_line(v, line, segs)
            },
        ))
}

/// The text of a line, with its changed words on a stronger fill.
fn line_text(v: Viewer, line: Computed<DiffLine>, segs: Computed<Option<Vec<WordSegment>>>) -> gui::Text {
    let c = v.c;
    text_spans(move || {
        let kind = line.with(|l| l.kind);
        match segs.get() {
            Some(s) => s
                .into_iter()
                .map(|w| {
                    let sp: Span = span(w.text);
                    if w.changed {
                        sp.background(v.word_fill(kind))
                    } else {
                        sp
                    }
                })
                .collect(),
            None => vec![span(line.with(|l| {
                if l.text.is_empty() {
                    " ".to_owned()
                } else {
                    l.text.clone()
                }
            }))],
        }
    })
    .named("diff-viewer-text")
    .aria_hidden(true)
    .min_width(0.0)
    .flex_grow(1.0)
    .text_color(move || match line.with(|l| l.kind) {
        DiffKind::Context => c.get().fg_muted,
        _ => c.get().fg,
    })
}

/// "Added line 42: …", heard before the line.
fn heard(l: &DiffLine) -> String {
    let n = l.number().unwrap_or(0);
    match l.kind {
        DiffKind::Added => format!("Added line {n}: {}", l.text),
        DiffKind::Removed => format!("Removed line {n}: {}", l.text),
        DiffKind::Context => format!("Line {n}: {}", l.text),
    }
}

/// A gutter number, right-aligned in the subtle ink.
fn number(v: Viewer, n: impl Fn() -> Option<usize> + 'static) -> gui::Text {
    text_bound(move || n().map(|n| n.to_string()).unwrap_or_default())
        .aria_hidden(true)
        .width(44.0)
        .flex_shrink(0.0)
        .padding_right(10.0)
        .text_align(TextAlign::Right)
        .tabular_nums(true)
        .text_color(move || v.c.get().fg_subtle)
}

/// A sign: `+`, `-` or a space.
fn sign(v: Viewer, kind: impl Fn() -> DiffKind + Copy + 'static) -> gui::Text {
    text_bound(move || {
        match kind() {
            DiffKind::Added => "+",
            DiffKind::Removed => "-",
            DiffKind::Context => " ",
        }
        .to_owned()
    })
    .aria_hidden(true)
    .width(16.0)
    .flex_shrink(0.0)
    .text_color(move || v.ink(kind()))
}

/// One unified row: the start rule, both numbers, the sign and the text.
fn unified_line(v: Viewer, line: Computed<DiffLine>, segs: Computed<Option<Vec<WordSegment>>>) -> Div {
    let kind = move || line.with(|l| l.kind);
    div()
        .named("diff-viewer-line")
        .role(Role::Row)
        .aria_label(move || Some(line.with(heard)))
        .display(Display::Flex)
        .align_items(Align::Start)
        .padding_right(14.0)
        .background(move || v.fill(kind()))
        .child(
            div()
                .width(1.0)
                .align_self(Align::Stretch)
                .flex_shrink(0.0)
                .background(move || (kind() != DiffKind::Context).then(|| v.ink(kind()))),
        )
        .child(number(v, move || line.with(|l| l.old_line)))
        .child(number(v, move || line.with(|l| l.new_line)))
        .child(sign(v, kind))
        .child(line_text(v, line, segs).nowrap(move || !v.data.with(|p| p.wrap)))
}

/// The hunk side by side: old on the left, new on the right; lines always wrap so the sides stay aligned.
fn split(v: Viewer, hunk: Computed<DiffHunk>, words: Computed<Vec<Option<Vec<WordSegment>>>>) -> Div {
    let rows = Computed::new(move || hunk.with(|h| split_rows(&h.lines)));
    div()
        .named("diff-viewer-split-lines")
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .padding_y(4.0)
        .child(each(
            move || (0..rows.with(Vec::len)).collect::<Vec<usize>>(),
            |i| *i,
            move |row| {
                let at = row.key();
                let pick = move |left: bool| {
                    Computed::new(move || rows.with(|r| r.get(at).and_then(|r| if left { r.left } else { r.right })))
                };
                let (l, r) = (pick(true), pick(false));
                div()
                    .named("diff-viewer-split-row")
                    .display(Display::Flex)
                    .child(half(v, hunk, words, l, true))
                    .child(half(v, hunk, words, r, false))
            },
        ))
}

/// One side of a split row; empty where the other side has no partner.
fn half(
    v: Viewer,
    hunk: Computed<DiffHunk>,
    words: Computed<Vec<Option<Vec<WordSegment>>>>,
    at: Computed<Option<usize>>,
    left: bool,
) -> Div {
    let line = Computed::new(move || {
        at.get()
            .and_then(|i| hunk.with(|h| h.lines.get(i).cloned()))
            .unwrap_or_default()
    });
    let present = move || at.get().is_some();
    let segs = Computed::new(move || at.get().and_then(|i| words.with(|w| w.get(i).cloned().flatten())));
    let kind = move || line.with(|l| l.kind);
    div()
        .named(if left { "diff-viewer-left" } else { "diff-viewer-right" })
        .role(Role::Row)
        .aria_label(move || present().then(|| line.with(heard)))
        .flex_basis(0.0)
        .flex_grow(1.0)
        .min_width(0.0)
        .display(Display::Flex)
        .align_items(Align::Start)
        .padding_right(10.0)
        .border_right(if left { 1.0 } else { 0.0 })
        .border_color(move || v.c.get().border)
        .background(move || {
            if present() {
                v.fill(kind())
            } else {
                Some(v.c.get().bg_subtle)
            }
        })
        .child(
            div()
                .width(1.0)
                .align_self(Align::Stretch)
                .flex_shrink(0.0)
                .background(move || (present() && kind() != DiffKind::Context).then(|| v.ink(kind()))),
        )
        .child(number(v, move || {
            if !present() {
                return None;
            }
            line.with(|l| if left { l.old_line } else { l.new_line })
        }))
        .child(sign(v, kind))
        .child(line_text(v, line, segs))
}
