//! Track changes from the assistant, set inside the document: insertions underlined in green, deletions struck in
//! red, accept or reject each one, a review strip with one tick per change, and accept all.
//!
//! A block is a run of text and changes; each change is an insert, a delete or a replace with an optional reason.
//! Decided changes resolve in place: accepted ones take the new text, rejected ones keep the old. Nothing animates on
//! a decision. Tab moves through the pending changes, each a focus stop named by what it does (`Replace “in order
//! to” with “to”`); Enter or A accepts and moves on, Backspace, Delete or R rejects and moves on, the arrows, J and K
//! move between pending changes. The review bar states the active change in words, with Undo once it is decided.
//! Each decision is announced. [`resolve_suggested_text`] gives the clean text.
//!
//! gui text spans take clicks but not focus, so a change's focus stop is a slim node beside its block, and the
//! change itself is lit in the text while its stop has focus (filed).

use std::collections::BTreeMap;

use gui::component::{each, once, show};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{
    Bind, Callback, Computed, Element, FocusHandle, NamedKey, Role, Signal, div, span, text, text_bound, text_spans,
};
use shadcn::{ButtonSize, ButtonVariant, button};

use super::parts::{Latest, col, glyph, plural, row};
use crate::conversation::parts::announcer;
use crate::evals::scores_parts::OnePress;
use crate::theme::{ChatcnHandle, use_chatcn};

/// What a change does.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ChangeKind {
    /// Adds `text`.
    #[default]
    Insert,
    /// Removes `from`.
    Delete,
    /// Puts `text` where `from` was.
    Replace,
}

/// One suggested change.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct SuggestedChange {
    /// Unique id: decisions are kept by it.
    pub id: String,
    /// What it does.
    pub kind: ChangeKind,
    /// The new text (insert, replace).
    pub text: Option<String>,
    /// The old text (delete, replace).
    pub from: Option<String>,
    /// Why.
    pub reason: Option<String>,
}

impl SuggestedChange {
    /// Insert `text`.
    #[must_use]
    pub fn insert(id: impl Into<String>, text: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            kind: ChangeKind::Insert,
            text: Some(text.into()),
            ..Self::default()
        }
    }

    /// Delete `from`.
    #[must_use]
    pub fn delete(id: impl Into<String>, from: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            kind: ChangeKind::Delete,
            from: Some(from.into()),
            ..Self::default()
        }
    }

    /// Replace `from` with `text`.
    #[must_use]
    pub fn replace(id: impl Into<String>, from: impl Into<String>, text: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            kind: ChangeKind::Replace,
            text: Some(text.into()),
            from: Some(from.into()),
            ..Self::default()
        }
    }

    setters!(reason: Option<String>);

    /// What it does, in words: `Replace “in order to” with “to”`.
    #[must_use]
    pub fn name(&self) -> String {
        let new = self.text.as_deref().unwrap_or_default();
        let old = self.from.as_deref().unwrap_or_default();
        match self.kind {
            ChangeKind::Insert => format!("Insert “{}”", new.trim()),
            ChangeKind::Delete => format!("Delete “{}”", old.trim()),
            ChangeKind::Replace => format!("Replace “{}” with “{}”", old.trim(), new.trim()),
        }
    }

    /// Its text once decided `d` (pending reads as the old text).
    fn resolved(&self, d: Decision) -> &str {
        let new = self.text.as_deref().unwrap_or_default();
        let old = self.from.as_deref().unwrap_or_default();
        match (self.kind, d) {
            (ChangeKind::Insert | ChangeKind::Replace, Decision::Accepted) => new,
            (ChangeKind::Delete, Decision::Accepted) | (ChangeKind::Insert, _) => "",
            (ChangeKind::Delete | ChangeKind::Replace, _) => old,
        }
    }
}

/// A run of a block.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Segment {
    /// Plain text.
    Text(String),
    /// A suggested change.
    Change(SuggestedChange),
}

/// What a block is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SuggestBlockKind {
    /// Body text.
    #[default]
    Paragraph,
    /// A heading.
    Heading,
}

/// A block of the document.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct SuggestBlock {
    /// Unique id.
    pub id: String,
    /// What it is.
    pub kind: SuggestBlockKind,
    /// Its text and changes, in order.
    pub segments: Vec<Segment>,
}

impl SuggestBlock {
    /// A paragraph `id` of `segments`.
    #[must_use]
    pub fn new(id: impl Into<String>, segments: Vec<Segment>) -> Self {
        Self {
            id: id.into(),
            kind: SuggestBlockKind::Paragraph,
            segments,
        }
    }

    setters!(kind: SuggestBlockKind);
}

/// Where a change stands.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Decision {
    /// Not reviewed.
    #[default]
    Pending,
    /// Taken.
    Accepted,
    /// Turned down.
    Rejected,
}

/// What a decision was made about: a change's kind and words. A change whose words moved under the same id is new to
/// the reviewer.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Reviewed {
    kind: ChangeKind,
    from: Option<String>,
    text: Option<String>,
}

impl Reviewed {
    fn of(c: &SuggestedChange) -> Self {
        Self {
            kind: c.kind,
            from: c.from.clone(),
            text: c.text.clone(),
        }
    }
}

/// Decisions by change, each kept with the change as it was reviewed: a change revised since reads as pending.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SuggestDecisions {
    by_id: BTreeMap<String, (Decision, Reviewed)>,
}

impl SuggestDecisions {
    /// No decisions: every change pending.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// These decisions with `change` decided `d`.
    #[must_use]
    pub fn with(mut self, change: &SuggestedChange, d: Decision) -> Self {
        self.set(change, d);
        self
    }

    /// Decide `change` as `d`; pending forgets it.
    pub fn set(&mut self, change: &SuggestedChange, d: Decision) {
        if d == Decision::Pending {
            self.by_id.remove(&change.id);
        } else {
            self.by_id.insert(change.id.clone(), (d, Reviewed::of(change)));
        }
    }

    /// Where `change` stands.
    #[must_use]
    pub fn get(&self, change: &SuggestedChange) -> Decision {
        match self.by_id.get(&change.id) {
            Some((d, seen)) if *seen == Reviewed::of(change) => *d,
            _ => Decision::Pending,
        }
    }

    /// Whether a decision was made about words `changes` no longer hold under the same id.
    fn has_stale(&self, changes: &[SuggestedChange]) -> bool {
        changes
            .iter()
            .any(|c| self.by_id.get(&c.id).is_some_and(|(_, seen)| *seen != Reviewed::of(c)))
    }

    /// Forget the decisions made about words that have since been revised.
    fn drop_stale(&mut self, changes: &[SuggestedChange]) {
        for c in changes {
            if self.by_id.get(&c.id).is_some_and(|(_, seen)| *seen != Reviewed::of(c)) {
                self.by_id.remove(&c.id);
            }
        }
    }

    /// Whether nothing is decided.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.by_id.is_empty()
    }

    /// How many changes are decided.
    #[must_use]
    pub fn len(&self) -> usize {
        self.by_id.len()
    }

    /// The decisions by change id.
    pub fn iter(&self) -> impl Iterator<Item = (&str, Decision)> {
        self.by_id.iter().map(|(id, (d, _))| (id.as_str(), *d))
    }
}

/// Where the suggestions are.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SuggestStatus {
    /// All here.
    #[default]
    Idle,
    /// Nothing yet.
    Loading,
    /// Still arriving: Accept all waits.
    Streaming,
    /// Stopped with an error; the changes so far stay reviewable.
    Error,
}

/// The clean text of `blocks` under `decisions`: accepted changes applied, the rest left as they were, blocks parted
/// by a blank line.
#[must_use]
pub fn resolve_suggested_text(blocks: &[SuggestBlock], decisions: &SuggestDecisions) -> String {
    blocks
        .iter()
        .map(|b| {
            b.segments
                .iter()
                .map(|s| match s {
                    Segment::Text(t) => t.as_str(),
                    Segment::Change(c) => c.resolved(decisions.get(c)),
                })
                .collect::<String>()
        })
        .collect::<Vec<_>>()
        .join("\n\n")
}

/// What suggest changes shows.
#[derive(Clone, Debug, Default, PartialEq)]
#[non_exhaustive]
pub struct SuggestChangesProps {
    /// Names the region.
    pub title: String,
    /// The document.
    pub blocks: Vec<SuggestBlock>,
    /// Where the suggestions are.
    pub status: SuggestStatus,
    /// What streaming is doing (`Reading section 3`).
    pub progress_label: Option<String>,
    /// What went wrong.
    pub error: Option<String>,
    /// View only.
    pub disabled: bool,
    /// Retry after an error.
    pub on_retry: Option<Callback<()>>,
}

impl SuggestChangesProps {
    /// `blocks` under `title`.
    #[must_use]
    pub fn new(title: impl Into<String>, blocks: Vec<SuggestBlock>) -> Self {
        Self {
            title: title.into(),
            blocks,
            ..Self::default()
        }
    }

    setters!(
        title: String,
        blocks: Vec<SuggestBlock>,
        status: SuggestStatus,
        progress_label: Option<String>,
        error: Option<String>,
        disabled: bool,
    );

    /// Retry: `f()`.
    #[must_use]
    pub fn on_retry(mut self, f: impl Fn() + 'static) -> Self {
        self.on_retry = Some(Callback::new(move |()| f()));
        self
    }

    /// Every change, in document order.
    #[must_use]
    pub fn changes(&self) -> Vec<SuggestedChange> {
        self.blocks
            .iter()
            .flat_map(|b| b.segments.iter())
            .filter_map(|s| match s {
                Segment::Change(c) => Some(c.clone()),
                Segment::Text(_) => None,
            })
            .collect()
    }
}

/// Suggest changes being built; see [`suggest_changes`].
#[must_use]
pub struct SuggestChanges {
    props: Value<SuggestChangesProps>,
    decisions: Bind<SuggestDecisions>,
    active: Bind<Option<String>>,
}

/// Track changes set inside the document (`props` a value or a closure).
pub fn suggest_changes<M>(props: impl IntoValue<SuggestChangesProps, M>) -> SuggestChanges {
    SuggestChanges {
        props: props.into_value(),
        decisions: Bind::default_value(SuggestDecisions::new()),
        active: Bind::default_value(None),
    }
}

impl SuggestChanges {
    bind_setters!(decisions: SuggestDecisions, decisions_model, decisions, default_decisions, on_decisions_change);
    bind_setters!(active: Option<String>, active_model, active_id, default_active_id, on_active_id_change);
}

#[derive(Clone, Copy)]
struct Cx {
    c: ChatcnHandle,
    data: Computed<SuggestChangesProps>,
    decided: Computed<SuggestDecisions>,
    changes: Computed<Vec<SuggestedChange>>,
    /// The active change: the one asked for while it exists, else the first pending.
    active: Computed<Option<String>>,
    set_active: Signal<Option<Callback<Option<String>>>>,
    decide: Signal<Option<Callback<(String, Decision)>>>,
    /// A change whose stop should take focus once it can.
    want_focus: Signal<Option<String>>,
    /// Whether focus is on a change's stop.
    in_text: Signal<Option<String>>,
}

impl Cx {
    fn state(self, id: &str) -> Decision {
        self.changes.with(|all| {
            all.iter()
                .find(|c| c.id == id)
                .map_or(Decision::Pending, |c| self.decided.with(|d| d.get(c)))
        })
    }

    fn pick(self, id: Option<String>) {
        if let Some(f) = self.set_active.get_untracked() {
            f.call(id);
        }
    }

    /// The pending change after (or before) `from`, wrapping round.
    fn neighbour(self, from: &str, forward: bool) -> Option<String> {
        let all = self.data.with_untracked(SuggestChangesProps::changes);
        let pending: Vec<String> = self.decided.with_untracked(|d| {
            all.iter()
                .filter(|c| c.id == from || d.get(c) == Decision::Pending)
                .map(|c| c.id.clone())
                .collect()
        });
        let at = pending.iter().position(|x| x == from)?;
        let n = pending.len();
        if n < 2 {
            return None;
        }
        // Wraps round the pending changes.
        let last = n.saturating_sub(1);
        let to = if forward {
            if at >= last { 0 } else { at.saturating_add(1) }
        } else {
            at.checked_sub(1).unwrap_or(last)
        };
        pending.get(to).cloned()
    }

    fn go(self, id: Option<String>) {
        self.pick(id.clone());
        self.want_focus.set(id);
    }

    fn decide_now(self, id: &str, d: Decision, move_on: bool) {
        if self.data.with_untracked(|p| p.disabled) {
            return;
        }
        let next = move_on.then(|| self.neighbour(id, true)).flatten();
        if !move_on && self.active.get_untracked().as_deref() == Some(id) {
            // A decision from the bar pins the bar to that change, so its Undo names and undoes it.
            self.pick(Some(id.to_owned()));
        }
        if let Some(f) = self.decide.get_untracked() {
            f.call((id.to_owned(), d));
        }
        if move_on && let Some(n) = next {
            self.go(Some(n));
        }
    }
}

/// A change's spans in its block's text: old struck, new underlined, each as the decision leaves it.
fn change_spans(cx: Cx, ch: &SuggestedChange, out: &mut Vec<gui::Span>) {
    let t = cx.c.get();
    let d = cx.state(&ch.id);
    let lit = cx.active.with(|a| a.as_deref() == Some(ch.id.as_str()));
    let id = ch.id.clone();
    let click = move |_: &gui::ClickEvent| cx.go(Some(id.clone()));
    if d != Decision::Pending {
        let words = ch.resolved(d).to_owned();
        if !words.is_empty() {
            out.push(
                span(words)
                    .text_color(t.fg)
                    .background(lit.then_some(t.fill_active))
                    .on_click(click),
            );
        }
        return;
    }
    let old = ch.from.clone().unwrap_or_default();
    let new = ch.text.clone().unwrap_or_default();
    let ring = lit.then_some(t.fill_active);
    if !old.is_empty() && ch.kind != ChangeKind::Insert {
        out.push(
            span(old)
                .text_color(t.status.red.fg)
                .line_through(true)
                .background(ring.or(Some(t.status.red.bg)))
                .radius(2.0)
                .on_click(click.clone()),
        );
    }
    if !new.is_empty() && ch.kind != ChangeKind::Delete {
        out.push(
            span(new)
                .text_color(t.status.green.fg)
                .underline(true)
                .background(ring.or(Some(t.status.green.bg)))
                .radius(2.0)
                .on_click(click),
        );
    }
}

/// A block: its text with the changes set in, and one focus stop per change.
fn block(cx: Cx, row: gui::component::Row<SuggestBlock, String>) -> gui::Div {
    let c = cx.c;
    let heading = move || row.with_item(|b| b.kind == SuggestBlockKind::Heading);
    let para = text_spans(move || {
        row.with_item(|b| {
            let mut out = Vec::new();
            for s in &b.segments {
                match s {
                    Segment::Text(t) => out.push(span(t.clone())),
                    Segment::Change(ch) => change_spans(cx, ch, &mut out),
                }
            }
            out
        })
    })
    .named("suggest-changes-text")
    .text_size(move || if heading() { 18.0 } else { 15.0 })
    .font_weight(move || if heading() { 600 } else { 400 })
    .line_height(move || LineHeight::Px(if heading() { 28.0 } else { 27.0 }))
    .text_color(move || c.get().fg);
    div()
        .named("suggest-changes-block")
        .position(Position::Relative)
        .role(move || if heading() { Role::Heading } else { Role::Paragraph })
        .child(para)
        .child(
            div()
                .position(Position::Absolute)
                .left(0.0)
                .top(0.0)
                .width(1.0)
                .child(each(
                    move || {
                        row.with_item(|b| {
                            b.segments
                                .iter()
                                .filter_map(|s| match s {
                                    Segment::Change(ch) => Some(ch.clone()),
                                    Segment::Text(_) => None,
                                })
                                .collect::<Vec<_>>()
                        })
                    },
                    |ch: &SuggestedChange| ch.id.clone(),
                    move |r| stop(cx, r),
                )),
        )
}

/// A change's focus stop: named by what it does, a Tab stop while pending.
fn stop(cx: Cx, r: gui::component::Row<SuggestedChange, String>) -> gui::Div {
    let focus = FocusHandle::new();
    let i = Interaction::new();
    let id = r.key();
    let pending = {
        let id = id.clone();
        move || cx.state(&id) == Decision::Pending
    };
    let mine = id.clone();
    let _seen = gui::watch(
        move || i.focused(),
        move |f, _| {
            if *f {
                cx.in_text.set(Some(mine.clone()));
                if cx.active.get_untracked().as_deref() != Some(mine.as_str()) {
                    cx.pick(Some(mine.clone()));
                }
            } else if cx.in_text.get_untracked().as_deref() == Some(mine.as_str()) {
                cx.in_text.set(None);
            }
        },
    );
    let want = id.clone();
    let _want = gui::watch(
        move || cx.want_focus.get(),
        move |w, _| {
            if w.as_deref() == Some(want.as_str()) {
                cx.want_focus.set(None);
                focus.focus();
            }
        },
    );
    let gone = id.clone();
    gui::on_cleanup(move || {
        if cx.in_text.is_alive() && cx.in_text.get_untracked().as_deref() == Some(gone.as_str()) {
            cx.in_text.set(None);
        }
    });
    let key_id = id;
    div()
        .named("suggest-changes-change")
        .role(Role::Button)
        .track_focus(focus)
        .interaction(i)
        .focusable()
        .tab_stop(move || pending() && !cx.data.with(|p| p.disabled))
        .aria_label(move || Some(r.with_item(SuggestedChange::name)))
        .aria_description(move || {
            r.with_item(|ch| match cx.state(&ch.id) {
                Decision::Pending => "Enter accepts, Delete rejects".to_owned(),
                Decision::Accepted => "Accepted".to_owned(),
                Decision::Rejected => "Rejected".to_owned(),
            })
        })
        .size(1.0)
        .on_key_down(move |e| {
            let ch = e.text.as_deref().map(str::to_lowercase);
            let plain = !e.modifiers.control && !e.modifiers.alt && !e.modifiers.command;
            let is = |c: &str| plain && ch.as_deref() == Some(c);
            if e.is(NamedKey::Enter) || is("a") {
                cx.decide_now(&key_id, Decision::Accepted, true);
            } else if e.is(NamedKey::Backspace) || e.is(NamedKey::Delete) || is("r") {
                cx.decide_now(&key_id, Decision::Rejected, true);
            } else if e.is(NamedKey::ArrowDown) || e.is(NamedKey::ArrowRight) || is("j") {
                cx.go(cx.neighbour(&key_id, true));
            } else if e.is(NamedKey::ArrowUp) || e.is(NamedKey::ArrowLeft) || is("k") {
                cx.go(cx.neighbour(&key_id, false));
            } else {
                return false;
            }
            true
        })
}

/// The review strip: one tick per change, its state in its look and its name.
fn strip(cx: Cx) -> gui::Div {
    let c = cx.c;
    row(6.0)
        .named("suggest-changes-strip")
        .role(Role::List)
        .aria_label("Changes")
        .height(14.0)
        .child(each(
            move || cx.data.with(SuggestChangesProps::changes),
            |ch: &SuggestedChange| ch.id.clone(),
            move |r| {
                let id = r.key();
                let id2 = id.clone();
                let lit = Computed::new(move || cx.active.with(|a| a.as_deref() == Some(id.as_str())));
                let state = Computed::new(move || cx.state(&id2));
                let (lit, state) = (move || lit.get(), move || state.get());
                div()
                    .named("suggest-changes-tick")
                    .role(Role::ListItem)
                    .aria_label(move || {
                        let s = match state() {
                            Decision::Pending => "pending",
                            Decision::Accepted => "accepted",
                            Decision::Rejected => "rejected",
                        };
                        Some(format!("{}, {s}", r.with_item(SuggestedChange::name)))
                    })
                    .width(3.0)
                    .height(14.0)
                    .radius(1.5)
                    .hit_slop(4.0)
                    .cursor(Cursor::Pointer)
                    .scale(move || if lit() { 1.0 } else { 0.72 })
                    .transition(Properties::TRANSFORM)
                    .duration_ms(150.0)
                    .background(move || match (lit(), state()) {
                        (true, _) => c.get().fg,
                        (false, Decision::Pending) => c.get().fg_faint,
                        (false, Decision::Accepted) => c.get().status.green.fg,
                        (false, Decision::Rejected) => c.get().status.red.fg,
                    })
                    .on_click(move |_| cx.pick(Some(r.key())))
            },
        ))
}

impl IntoElement for SuggestChanges {
    fn into_element(self) -> Element {
        let Self {
            props,
            decisions,
            active,
        } = self;
        once::component(move || {
            let c = use_chatcn();
            let latest = Latest::new(props.clone());
            let data = Computed::new(move || crate::read(&props));
            let decisions = once::use_model(decisions);
            let asked = once::use_model(active);
            let decided = Computed::new(move || decisions.get().unwrap_or_default());
            let changes = Computed::new(move || data.with(SuggestChangesProps::changes));
            // A change revised under its id reads as pending at once; the model forgets the old decision too.
            gui::watch(
                move || changes.get(),
                move |now, _| {
                    if decided.with_untracked(|d| d.has_stale(now)) {
                        decisions.update(|m| m.drop_stale(now));
                    }
                },
            );
            let active = Computed::new(move || {
                let want = asked.get().flatten();
                changes.with(|all| {
                    if let Some(w) = want.filter(|w| all.iter().any(|c| c.id == *w)) {
                        return Some(w);
                    }
                    decided.with(|d| {
                        all.iter()
                            .find(|c| d.get(c) == Decision::Pending)
                            .or_else(|| all.first())
                            .map(|c| c.id.clone())
                    })
                })
            });
            let said = Signal::new(String::new());
            let set_active = Signal::new(Some(Callback::new(move |v: Option<String>| asked.set(v))));
            let decide = Signal::new(Some(Callback::new(move |(id, d): (String, Decision)| {
                let Some(change) = changes.with_untracked(|all| all.iter().find(|c| c.id == id).cloned()) else {
                    return;
                };
                decisions.update(|m| m.set(&change, d));
                {
                    let n = change.name();
                    said.set(match d {
                        Decision::Accepted => format!("Accepted: {n}"),
                        Decision::Rejected => format!("Rejected: {n}"),
                        Decision::Pending => format!("Undone: {n}"),
                    });
                }
            })));
            let cx = Cx {
                c,
                data,
                decided,
                changes,
                active,
                set_active,
                decide,
                want_focus: Signal::new(None),
                in_text: Signal::new(None),
            };
            let disabled = move || data.with(|p| p.disabled);
            let pending = move || {
                changes.with(|all| decided.with(|d| all.iter().filter(|c| d.get(c) == Decision::Pending).count()))
            };
            let all_to = move |d: Decision| {
                if disabled() {
                    return;
                }
                let all = changes.get_untracked();
                decisions.update(|m| {
                    for c in &all {
                        if m.get(c) == Decision::Pending {
                            m.set(c, d);
                        }
                    }
                });
                said.set(if d == Decision::Accepted {
                    "Accepted all".into()
                } else {
                    "Rejected all".into()
                });
            };
            // Retry is answered by the app: held only while its callback runs.
            let retry = OnePress::new(|| ());
            let current = Computed::new(move || {
                let id = active.get()?;
                changes.with(|all| {
                    let at = all.iter().position(|c| c.id == id)?;
                    Some((at, all.len(), all.get(at)?.clone()))
                })
            });
            let header = row(12.0)
                .align_items(Align::Start)
                .child(
                    col(2.0)
                        .flex_grow(1.0)
                        .child(
                            text_bound(move || data.with(|p| p.title.clone()))
                                .text_size(14.0)
                                .font_weight(600),
                        )
                        .child(
                            text_bound(move || {
                                let n = changes.with(Vec::len);
                                let left = pending();
                                match data.with(|p| (p.status, p.progress_label.clone())) {
                                    (SuggestStatus::Streaming, Some(l)) => l,
                                    (SuggestStatus::Loading, _) => "Reading the document".to_owned(),
                                    _ if n == 0 => "No changes suggested".to_owned(),
                                    _ if left == 0 => format!("All {} reviewed", plural(n, "change", "changes")),
                                    _ if left == n => plural(n, "change", "changes"),
                                    _ => format!("{left} of {n} left"),
                                }
                            })
                            .named("suggest-changes-summary")
                            .text_size(12.0)
                            .text_color(move || c.get().fg_muted),
                        ),
                )
                .child(show(
                    move || pending() > 0 && !disabled(),
                    move || {
                        row(6.0)
                            .child(
                                button(ButtonVariant::Ghost, ButtonSize::Sm)
                                    .child(text("Reject all"))
                                    .into_div()
                                    .named("suggest-changes-reject-all")
                                    .on_click(move |_| all_to(Decision::Rejected)),
                            )
                            .child(
                                button(ButtonVariant::Outline, ButtonSize::Sm)
                                    .disabled(move || data.with(|p| p.status == SuggestStatus::Streaming))
                                    .child(glyph(gui::Icon::Check, 14.0))
                                    .child(text("Accept all"))
                                    .into_div()
                                    .named("suggest-changes-accept-all")
                                    .on_click(move |_| {
                                        if data.with_untracked(|p| p.status != SuggestStatus::Streaming) {
                                            all_to(Decision::Accepted);
                                        }
                                    }),
                            )
                    },
                ));
            let bar = move || {
                let decided_now = move || current.with(|c| c.as_ref().map(|(_, _, ch)| cx.state(&ch.id)));
                row(10.0)
                    .named("suggest-changes-bar")
                    .padding(12.0)
                    .radius(move || c.get().radius.xl)
                    .border(1.0)
                    .border_color(move || c.get().border)
                    .background(move || c.get().card)
                    .child(
                        div()
                            .named("suggest-changes-prev")
                            .role(Role::Button)
                            .aria_label("Previous change")
                            .tab_stop(false)
                            .size(24.0)
                            .display(Display::Flex)
                            .align_items(Align::Center)
                            .justify_content(Justify::Center)
                            .icon_size(14.0)
                            .on_click(move |_| {
                                if let Some(id) = active.get_untracked() {
                                    cx.go(cx.neighbour(&id, false));
                                }
                            })
                            .child(gui::icon(gui::Icon::ChevronUp)),
                    )
                    .child(
                        div()
                            .named("suggest-changes-next")
                            .role(Role::Button)
                            .aria_label("Next change")
                            .tab_stop(false)
                            .size(24.0)
                            .display(Display::Flex)
                            .align_items(Align::Center)
                            .justify_content(Justify::Center)
                            .icon_size(14.0)
                            .on_click(move |_| {
                                if let Some(id) = active.get_untracked() {
                                    cx.go(cx.neighbour(&id, true));
                                }
                            })
                            .child(gui::icon(gui::Icon::ChevronDown)),
                    )
                    .child(
                        col(2.0)
                            .flex_grow(1.0)
                            .flex_shrink(1.0)
                            .min_width(0.0)
                            .child(
                                text_bound(move || {
                                    current.with(|c| {
                                        c.as_ref()
                                            .map(|(at, n, ch)| format!("{} of {n} {}", at.saturating_add(1), ch.name()))
                                            .unwrap_or_default()
                                    })
                                })
                                .named("suggest-changes-active")
                                .text_size(13.0),
                            )
                            .child(show(
                                move || current.with(|c| c.as_ref().is_some_and(|(_, _, ch)| ch.reason.is_some())),
                                move || {
                                    text_bound(move || {
                                        current.with(|c| {
                                            c.as_ref().and_then(|(_, _, ch)| ch.reason.clone()).unwrap_or_default()
                                        })
                                    })
                                    .text_size(12.0)
                                    .text_color(move || c.get().fg_subtle)
                                },
                            )),
                    )
                    .child(show(
                        move || decided_now() == Some(Decision::Pending) && !disabled(),
                        move || {
                            row(6.0)
                                .child(
                                    button(ButtonVariant::Ghost, ButtonSize::Sm)
                                        .child(glyph(gui::Icon::X, 14.0))
                                        .child(text("Reject"))
                                        .into_div()
                                        .named("suggest-changes-reject")
                                        .on_click(move |_| {
                                            if let Some(id) = active.get_untracked() {
                                                cx.decide_now(&id, Decision::Rejected, false);
                                            }
                                        }),
                                )
                                .child(
                                    button(ButtonVariant::Default, ButtonSize::Sm)
                                        .child(glyph(gui::Icon::Check, 14.0))
                                        .child(text("Accept"))
                                        .into_div()
                                        .named("suggest-changes-accept")
                                        .on_click(move |_| {
                                            if let Some(id) = active.get_untracked() {
                                                cx.decide_now(&id, Decision::Accepted, false);
                                            }
                                        }),
                                )
                        },
                    ))
                    .child(show(
                        move || matches!(decided_now(), Some(Decision::Accepted | Decision::Rejected)) && !disabled(),
                        move || {
                            row(8.0)
                                .child(
                                    text_bound(move || {
                                        if decided_now() == Some(Decision::Accepted) {
                                            "Accepted".to_owned()
                                        } else {
                                            "Rejected".to_owned()
                                        }
                                    })
                                    .text_size(12.0)
                                    .text_color(move || c.get().fg_muted),
                                )
                                .child(
                                    button(ButtonVariant::Ghost, ButtonSize::Sm)
                                        .child(glyph(gui::Icon::RotateCcw, 14.0))
                                        .child(text("Undo"))
                                        .into_div()
                                        .named("suggest-changes-undo")
                                        .on_click(move |_| {
                                            if let Some(id) = active.get_untracked() {
                                                cx.decide_now(&id, Decision::Pending, false);
                                            }
                                        }),
                                )
                        },
                    ))
            };
            col(16.0)
                .named("suggest-changes")
                .role(Role::Region)
                .aria_label(move || Some(data.with(|p| p.title.clone())))
                .text_color(move || c.get().fg)
                .child(header)
                .child(show(move || changes.with(|v| !v.is_empty()), move || strip(cx)))
                .child(show(
                    move || data.with(|p| p.status == SuggestStatus::Error),
                    move || {
                        row(10.0)
                            .named("suggest-changes-error")
                            .role(Role::Alert)
                            .align_items(Align::Start)
                            .padding(12.0)
                            .radius(move || c.get().radius.lg)
                            .border(1.0)
                            .border_color(move || c.get().status.red.border)
                            .background(move || c.get().status.red.bg)
                            .child(
                                glyph(gui::Icon::CircleAlert, 14.0)
                                    .margin_top(3.0)
                                    .text_color(move || c.get().status.red.fg),
                            )
                            .child(
                                text_bound(move || {
                                    data.with(|p| {
                                        p.error.clone().unwrap_or_else(|| "Suggesting stopped partway.".into())
                                    })
                                })
                                .flex_grow(1.0)
                                .flex_shrink(1.0)
                                .min_width(0.0)
                                .text_size(13.0),
                            )
                            .child(show(
                                move || data.with(|p| p.on_retry.is_some()),
                                move || {
                                    button(ButtonVariant::Outline, ButtonSize::Sm)
                                        .child(text("Retry"))
                                        .into_div()
                                        .named("suggest-changes-retry")
                                        .on_click(move |_| {
                                            retry.run(|| {
                                                if let Some(f) = latest.now(|p| p.on_retry.clone()) {
                                                    f.call(());
                                                }
                                            });
                                        })
                                },
                            ))
                    },
                ))
                .child(show(
                    move || data.with(|p| p.status == SuggestStatus::Loading && p.blocks.is_empty()),
                    move || {
                        col(10.0)
                            .named("suggest-changes-loading")
                            .children([92.0, 80.0, 86.0, 54.0].map(|w| {
                                div()
                                    .aria_hidden(true)
                                    .width(pct(w))
                                    .height(12.0)
                                    .radius(6.0)
                                    .background(move || c.get().fill)
                            }))
                    },
                ))
                .child(
                    col(14.0)
                        .named("suggest-changes-document")
                        .role(Role::Article)
                        .child(each(
                            move || data.with(|p| p.blocks.clone()),
                            |b: &SuggestBlock| b.id.clone(),
                            move |r| block(cx, r),
                        )),
                )
                .child(show(
                    move || changes.with(|v| !v.is_empty()) && current.with(Option::is_some),
                    bar,
                ))
                .child(announcer("suggest-changes-announce", move || said.get()))
        })
        .into_element()
    }
}
